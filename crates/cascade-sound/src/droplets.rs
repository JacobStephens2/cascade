//! Droplets: now and then a single one is close enough to be heard over the
//! roar, as a click that rings for a few cycles.
use crate::model::{Droplet, Model, DROPLETS};
use crate::rng::Rng;
use crate::synth::TICK;
use core::f32::consts::TAU;
use libm::{cosf, expf, logf, powf, sinf, sqrtf};

const RINGS: usize = 48;
/// How many times louder than the quietest a droplet may be.
const LOUDEST: f32 = 5.0;
/// How long a droplet takes to swell, as a share of the time it takes to fade.
const EASE: f32 = 0.5;
/// Keeps its energy what a sudden one would have.
const SWELL: f32 = 2.25;

#[derive(Clone, Copy, Default)]
struct Ring {
    left: u32,
    /// A turning pair for each ear; the output is its first part, eased in by
    /// `soft`.
    re: [f32; 2],
    im: [f32; 2],
    turn: [f32; 2],
    soft: f32,
    ease: f32,
}

pub(crate) struct Droplets {
    rng: Rng,
    rate: f32,
    kinds: [Droplet; DROPLETS],
    loud: [f32; DROPLETS],
    /// Samples until the next droplet of each kind.
    wait: [f32; DROPLETS],
    rings: [Ring; RINGS],
}

impl Droplets {
    pub fn new(rng: Rng, rate: f32, model: &Model) -> Self {
        let mut d = Droplets {
            rng,
            rate,
            kinds: model.droplets,
            loud: [0.0; DROPLETS],
            wait: [0.0; DROPLETS],
            rings: [Ring::default(); RINGS],
        };
        for k in 0..DROPLETS {
            d.wait[k] = d.gap(k);
        }
        d
    }

    /// `shape` gives the decibels to add at a frequency.
    pub fn tune(&mut self, model: &Model, shape: impl Fn(f32) -> f32) {
        for (k, p) in model.droplets.iter().enumerate() {
            self.loud[k] = expf(0.115_129_25 * (p.level_db + shape(p.hz)));
            // The same wait at another rate.
            self.wait[k] *= self.kinds[k].rate.max(1e-3) / p.rate.max(1e-3);
        }
        self.kinds = model.droplets;
    }

    /// Time to the next of a kind: arrivals have no memory.
    fn gap(&mut self, k: usize) -> f32 {
        -logf(self.rng.unit() + 1e-7) * self.rate / self.kinds[k].rate.max(1e-3)
    }

    fn strike(&mut self, k: usize, model: &Model) -> Ring {
        let p = self.kinds[k];
        let r = &mut self.rng;
        let size = powf(r.unit().max(1e-6), -0.5 / p.steep).min(LOUDEST);
        let hz = p.hz * expf(0.26 * (r.unit() - 0.5));
        let cycles = p.cycles * powf(4.5, r.unit() - 0.5);
        let lean = 0.23 * r.normal();
        let phase = [TAU * r.unit(), TAU * r.unit()];
        if hz > 0.45 * self.rate {
            return Ring::default();
        }
        // As alike in both ears as the water around it. Over a roar that is the
        // same on both sides, a droplet that differs crackles.
        let [alike, turned] = model.tone(hz).alike;
        let own = sqrtf((1.0 - alike * alike - turned * turned).max(0.0));
        let lean = expf(lean * own);
        let loud = self.loud[k] * size * SWELL;
        let loud = [loud / lean, loud * lean];
        let [a, b] = phase.map(|p| [sinf(p), cosf(p)]);
        let right = [
            alike * a[0] + turned * a[1] + own * b[0],
            alike * a[1] - turned * a[0] + own * b[1],
        ];
        // Time to fall to about a third, in samples.
        let life = cycles / hz * self.rate;
        let fall = expf(-1.0 / life);
        let w = TAU * hz / self.rate;
        // A sudden start would splash every pitch at once: a click, and plain to
        // hear where the water is silent.
        let ease = expf(-1.0 / (EASE * life));
        Ring {
            left: (life * 7.0) as u32 + 1,
            re: [loud[0] * a[0], loud[1] * right[0]],
            im: [loud[0] * a[1], loud[1] * right[1]],
            turn: [fall * cosf(w), fall * sinf(w)],
            soft: ease,
            ease,
        }
    }

    pub fn add(&mut self, model: &Model, block: &mut [[f32; TICK]; 2]) {
        for r in self.rings.iter_mut().filter(|r| r.left > 0) {
            r.add(0, block);
        }
        for k in 0..DROPLETS {
            while self.wait[k] < TICK as f32 {
                let at = self.wait[k] as usize;
                let mut ring = self.strike(k, model);
                if let Some(free) = self.rings.iter_mut().find(|r| r.left == 0) {
                    ring.add(at, block);
                    *free = ring;
                }
                self.wait[k] += self.gap(k);
            }
            self.wait[k] -= TICK as f32;
        }
    }
}

impl Ring {
    /// Add this droplet to the rest of the block, from sample `from`.
    fn add(&mut self, from: usize, block: &mut [[f32; TICK]; 2]) {
        let [c, s] = self.turn;
        for i in from..TICK.min(from + self.left as usize) {
            let rise = 1.0 - self.soft;
            let rise = rise * rise * rise;
            self.soft *= self.ease;
            for (ear, out) in block.iter_mut().enumerate() {
                out[i] += self.re[ear] * rise;
                let re = self.re[ear] * c + self.im[ear] * s;
                self.im[ear] = self.im[ear] * c - self.re[ear] * s;
                self.re[ear] = re;
            }
        }
        self.left = self.left.saturating_sub((TICK - from) as u32);
    }
}

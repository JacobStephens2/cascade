//! Rain: each drop is a short splash of noise, and some ring as they trap a
//! bubble of air. Drops too far away to tell apart are a bed of noise, which
//! the waterfall's own noise paths carry (see [`bed_db`]).
//!
//! A low fall heard from close by is nearly a brook, so the same bubbles, at
//! deeper pitches, serve there too.
use crate::rng::Rng;
use crate::synth::TICK;
use libm::{cosf, expf, logf, powf, sinf, sqrtf};

const DROPS: usize = 40;
/// Drops a second with the slider at the top.
const RATE: f32 = 420.0;
/// Share of drops that land in water and ring.
const RINGING: f32 = 0.16;

/// Bubbles a second in a brook.
const BUBBLES: f32 = 70.0;

/// Loudness of the single drops against the bed, as a power.
pub(crate) const DROPS_TO_BED: f32 = 1.0;

/// Level of the far-off drops, decibels per hertz.
pub(crate) fn bed_db(hz: f32, rain: f32) -> f32 {
    if rain <= 0.0 {
        return -200.0;
    }
    let oct = libm::log2f(hz / 2500.0);
    let shape = if oct < 0.0 { 4.0 * oct } else { -2.2 * oct };
    -71.5 + 14.0 * libm::log10f(rain) + shape
}

/// A resonator, struck by a burst of noise.
#[derive(Clone, Copy, Default)]
struct Drop {
    left: u32,
    /// Loudness of the noise striking it, and how fast that dies away.
    strike: f32,
    fade: f32,
    re: f32,
    im: f32,
    c: f32,
    s: f32,
    /// Turn added to every step: bubbles rise in pitch as they shrink.
    rise: f32,
    pan: [f32; 2],
}

pub(crate) struct Rain {
    rng: Rng,
    rate: f32,
    chance: f32,
    amp: f32,
    bubble_chance: f32,
    bubble_amp: f32,
    /// Samples until the next drop or bubble.
    wait: f32,
    drops: [Drop; DROPS],
}

impl Rain {
    pub fn new(rng: Rng, rate: f32) -> Self {
        Rain {
            rng,
            rate,
            chance: 0.0,
            amp: 0.0,
            bubble_chance: 0.0,
            bubble_amp: 0.0,
            wait: f32::INFINITY,
            drops: [Drop::default(); DROPS],
        }
    }

    /// `brook` is how much of a brook this is, 0 to 1; `level_db` moves the
    /// drops with everything else.
    pub fn tune(&mut self, rain: f32, brook: f32, level_db: f32) {
        self.bubble_chance = BUBBLES * brook / self.rate;
        self.bubble_amp = 0.012 * expf(0.115_129_25 * level_db) * sqrtf(brook);
        self.chance = RATE * rain / self.rate;
        // Heavier rain has more drops and bigger ones.
        self.amp = 0.040 * powf(rain, 0.2) * expf(0.115_129_25 * level_db);
        // Arrivals have no memory, so the wait can simply be drawn again.
        self.wait = self.gap();
    }

    fn drop(&mut self) -> Drop {
        let r = &mut self.rng;
        let (kind, near, tone, length, side) = (r.unit(), r.unit(), r.normal(), r.unit(), r.unit());
        // Drops fall evenly over the ground, so few are close and loud.
        let a = self.amp / sqrtf(near + 0.05);
        let side = 0.1 + 1.37 * side;
        let pan = [cosf(side), sinf(side)];
        let turn = core::f32::consts::TAU / self.rate;
        let samples = |ms: f32| ms * 0.001 * self.rate;
        if kind < RINGING {
            let hz = 2300.0 * expf(0.42 * tone);
            let hz = hz.clamp(700.0, 7000.0);
            let life = samples((2.0 + 7.0 * length) * (2300.0 / hz).min(2.0));
            let shrink = expf(-1.0 / life);
            Drop {
                left: (life * 5.0) as u32,
                strike: 0.0,
                fade: 0.0,
                re: 0.0,
                im: 0.8 * a,
                c: shrink * cosf(hz * turn),
                s: shrink * sinf(hz * turn),
                rise: 0.05 * hz * turn / life,
                pan,
            }
        } else {
            let hz = (3400.0 * expf(0.55 * tone)).clamp(800.0, 0.4 * self.rate);
            let life = samples(0.10 + 0.25 * length * (3400.0 / hz).min(2.0));
            let shrink = expf(-1.0 / life);
            let strike = samples(0.3 + 1.6 * length * length);
            Drop {
                left: (strike * 5.0 + life * 5.0) as u32,
                strike: a / sqrtf(life),
                fade: expf(-1.0 / strike),
                re: 0.0,
                im: 0.0,
                c: shrink * cosf(hz * turn),
                s: shrink * sinf(hz * turn),
                rise: 0.0,
                pan,
            }
        }
    }

    /// Air caught under the surface: a tone that dies away and rises a little.
    fn bubble(&mut self) -> Drop {
        let r = &mut self.rng;
        let (near, tone, length, side) = (r.unit(), r.normal(), r.unit(), r.unit());
        let hz = (900.0 * expf(0.5 * tone)).clamp(280.0, 4500.0);
        let life = (6.0 + 12.0 * length) * sqrtf(900.0 / hz) * 0.001 * self.rate;
        let shrink = expf(-1.0 / life);
        let step = core::f32::consts::TAU * hz / self.rate;
        let side = 0.1 + 1.37 * side;
        Drop {
            left: (life * 5.0) as u32,
            im: self.bubble_amp * sqrtf(900.0 / hz) / sqrtf(near + 0.08),
            c: shrink * cosf(step),
            s: shrink * sinf(step),
            rise: 0.08 * step / life,
            pan: [cosf(side), sinf(side)],
            ..Drop::default()
        }
    }

    pub fn add(&mut self, block: &mut [[f32; TICK]; 2]) {
        for d in self.drops.iter_mut().filter(|d| d.left > 0) {
            d.ring(&mut self.rng, 0, block);
        }
        while self.wait < TICK as f32 {
            let at = self.wait as usize;
            let any = self.chance + self.bubble_chance;
            let mut d = if self.rng.unit() * any < self.chance {
                self.drop()
            } else {
                self.bubble()
            };
            if let Some(free) = self.drops.iter_mut().find(|d| d.left == 0) {
                d.ring(&mut self.rng, at, block);
                *free = d;
            }
            self.wait += self.gap();
        }
        self.wait -= TICK as f32;
    }

    /// Time to the next arrival, as random as rain.
    fn gap(&mut self) -> f32 {
        let any = self.chance + self.bubble_chance;
        if any <= 0.0 {
            return f32::INFINITY;
        }
        -logf(self.rng.unit() + 1e-7) / any
    }
}

impl Drop {
    /// Add this drop to the rest of the block, from sample `from`.
    fn ring(&mut self, rng: &mut Rng, from: usize, block: &mut [[f32; TICK]; 2]) {
        let [left, right] = block;
        for (l, r) in left[from..].iter_mut().zip(&mut right[from..]) {
            if self.left == 0 {
                return;
            }
            self.left -= 1;
            let re = self.re * self.c - self.im * self.s;
            let im = self.im * self.c + self.re * self.s;
            self.re = re;
            self.im = im;
            if self.strike > 0.0 {
                self.im += self.strike * rng.flat();
                self.strike *= self.fade;
            }
            if self.rise > 0.0 {
                let c = self.c - self.rise * self.s;
                self.s += self.rise * self.c;
                self.c = c;
            }
            *l += re * self.pan[0];
            *r += re * self.pan[1];
        }
    }
}

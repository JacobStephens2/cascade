use crate::fft::{Fft, N};
use crate::model::*;
use crate::rng::Rng;
use crate::Scene;
use libm::{cosf, expf, logf, powf, sinf, sqrtf};

const HOP: usize = N / 4;
const BINS: usize = N / 2;
/// Streams per splash band, each at its own place between left and right.
const STREAMS: usize = 3;
const DROPS: usize = 24;

#[inline]
fn db(v: f32) -> f32 {
    expf(v * 0.115_129_25)
}

/// Two-pole resonator used as a band-pass, unit noise gain.
#[derive(Clone, Copy, Default)]
struct Band {
    a1: f32,
    a2: f32,
    g: f32,
    l: [f32; 2],
    r: [f32; 2],
}

impl Band {
    fn tune(&mut self, hz: f32, width: f32, rate: f32) {
        let hz = hz.min(rate * 0.45);
        let r = expf(-core::f32::consts::PI * hz * width.max(0.05) / rate);
        let th = core::f32::consts::TAU * hz / rate;
        self.a1 = 2.0 * r * cosf(th);
        self.a2 = -r * r;
        // Variance of an AR(2) driven by white noise, with a zero pair at DC
        // and Nyquist (1 - z^-2) that doubles as DC blocking.
        let (a1, a2) = (self.a1, self.a2);
        let v0 = (1.0 - a2) / ((1.0 + a2) * ((1.0 - a2) * (1.0 - a2) - a1 * a1));
        let rho1 = a1 / (1.0 - a2);
        let rho2 = a1 * rho1 + a2;
        let var = 2.0 * v0 * (1.0 - rho2);
        self.g = 1.0 / sqrtf(var.max(1e-9));
    }
}

#[derive(Clone, Copy, Default)]
struct Stream {
    env: f32,
    /// Smoothed envelope, so a splash starts without a click.
    soft: f32,
    pan: [f32; 2],
}

struct SplashState {
    band: Band,
    decay: f32,
    attack: f32,
    chance: f32,
    amp: f32,
    spread: f32,
    streams: [Stream; STREAMS],
}

#[derive(Clone, Copy, Default)]
struct Drop {
    left: u32,
    re: f32,
    im: f32,
    c: f32,
    s: f32,
    chirp: f32,
    pan: [f32; 2],
}

/// An endless waterfall. See the crate documentation.
pub struct Waterfall {
    rate: f32,
    rng: Rng,
    model: Model,
    scene: Scene,
    fft: Fft,
    re: [f32; N],
    im: [f32; N],
    window: [f32; N],
    out: [[f32; N]; 2],
    ready: usize,
    pos: usize,
    /// Body gain per bin before wandering, and how alike the sides are.
    bin_gain: [f32; BINS],
    bin_same: [f32; BINS],
    /// Where each bin sits between band centres: index + fraction.
    bin_band: [f32; BINS],
    sway: [[f32; BANDS]; SPEEDS],
    sway_all: [f32; SPEEDS],
    splashes: [SplashState; SPLASHES],
    drops: [Drop; DROPS],
    drop_chance: f32,
    drop_amp: f32,
    tilt: [f32; 2],
}

impl Waterfall {
    /// The waterfall Cascade ships, at `rate` samples a second. The same seed
    /// gives the same sound; pass something different each time.
    pub fn new(rate: f32, seed: u64) -> Self {
        Self::with_model(rate, seed, FALLS)
    }

    pub fn with_model(rate: f32, seed: u64, model: Model) -> Self {
        let rate = if rate.is_finite() {
            rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        let mut w = Waterfall {
            rate,
            rng: Rng::new(seed),
            model,
            scene: Scene::DEFAULT,
            fft: Fft::new(),
            re: [0.0; N],
            im: [0.0; N],
            window: [0.0; N],
            out: [[0.0; N]; 2],
            ready: 0,
            pos: 0,
            bin_gain: [0.0; BINS],
            bin_same: [0.0; BINS],
            bin_band: [0.0; BINS],
            sway: [[0.0; BANDS]; SPEEDS],
            sway_all: [0.0; SPEEDS],
            splashes: core::array::from_fn(|_| SplashState {
                band: Band::default(),
                decay: 0.0,
                attack: 0.0,
                chance: 0.0,
                amp: 0.0,
                spread: 0.0,
                streams: core::array::from_fn(|i| {
                    // Left, middle, right; equal power.
                    let a = core::f32::consts::FRAC_PI_2 * (0.12 + 0.38 * i as f32);
                    Stream {
                        env: 0.0,
                        soft: 0.0,
                        pan: [cosf(a), sinf(a)],
                    }
                }),
            }),
            drops: [Drop::default(); DROPS],
            drop_chance: 0.0,
            drop_amp: 0.0,
            tilt: [1.0; 2],
        };
        for i in 0..N {
            // Sine window: with fresh noise in every frame, its square sums to 2.
            w.window[i] = sinf(core::f32::consts::PI * (i as f32 + 0.5) / N as f32);
        }
        for k in 0..BINS {
            let hz = (k as f32 * rate / N as f32).max(1.0);
            let mut b = 0;
            while b + 2 < BANDS && BAND_HZ[b + 1] < hz {
                b += 1;
            }
            let t = logf(hz / BAND_HZ[b]) / logf(BAND_HZ[b + 1] / BAND_HZ[b]);
            w.bin_band[k] = b as f32 + t.clamp(0.0, 1.0 - 1e-4);
        }
        for s in 0..SPEEDS {
            w.sway_all[s] = w.rng.normal();
            for b in 0..BANDS {
                w.sway[s][b] = w.rng.normal();
            }
        }
        w.retune();
        // Start mid-flow: fill the overlap and let the splashes settle.
        for _ in 0..4 {
            w.frame();
        }
        w.pos = 0;
        let mut sink = [[0.0f32; 64]; 2];
        for _ in 0..(rate as usize / 640) {
            let [l, r] = &mut sink;
            w.splash(l, r);
        }
        w
    }

    pub fn scene(&self) -> Scene {
        self.scene
    }

    /// Move the sliders. Takes effect over the next few hundredths of a second.
    pub fn set_scene(&mut self, scene: Scene) {
        let scene = scene.clamped();
        if scene != self.scene {
            self.scene = scene;
            self.retune();
        }
    }

    fn retune(&mut self) {
        let m = &self.model;
        let Scene {
            height,
            distance,
            rain,
        } = self.scene;
        let (h, d) = (2.0 * height - 1.0, 2.0 * distance - 1.0);
        // Decibels a scene adds at a frequency.
        let shape = |hz: f32| {
            let oct = logf(hz / 700.0) * core::f32::consts::LOG2_E;
            let low = -oct.min(0.0);
            let high = oct.max(0.0);
            h * (1.8 * low - 0.8 * high) - d * (1.6 * high + 0.25 * low)
        };
        let per_bin = sqrtf(self.rate / N as f32) * 0.5;
        for k in 1..BINS {
            let hz = k as f32 * self.rate / N as f32;
            let p = self.bin_band[k];
            let (b, t) = (p as usize, p - (p as usize) as f32);
            let mix = |a: &[f32; BANDS]| a[b] + (a[b + 1] - a[b]) * t;
            let fall = if hz < 20.0 { -(20.0 - hz) * 1.5 } else { 0.0 };
            let rain_db = 10.0 * libm::log10f(1.0 + 0.0 * rain);
            self.bin_gain[k] = db(mix(&m.body_db) + shape(hz) + fall + rain_db) * per_bin;
            self.bin_same[k] = mix(&m.alike).clamp(0.0, 0.999);
        }
        self.bin_gain[0] = 0.0;
        for (s, p) in self.splashes.iter_mut().zip(&m.splashes) {
            s.band.tune(p.hz, p.width, self.rate);
            let near = db(-6.0 * d);
            s.decay = expf(-1000.0 / (p.decay_ms.max(0.2) * self.rate));
            s.attack = 1.0 - expf(-1000.0 / ((p.decay_ms * 0.12).clamp(0.1, 3.0) * self.rate));
            s.chance = p.rate / self.rate;
            s.spread = p.spread;
            // Mean square of shot noise through the decay, so `level_db`
            // stays the level whatever the rate, decay and spread.
            let ms = s.chance * expf(2.0 * p.spread * p.spread) / (1.0 - s.decay * s.decay);
            let mean = s.chance * expf(0.5 * p.spread * p.spread) / (1.0 - s.decay);
            let total = (ms + mean * mean) * STREAMS as f32 * 0.5;
            s.amp = db(p.level_db + shape(p.hz)) * near / sqrtf(total.max(1e-12));
        }
        self.drop_chance = rain * rain * 220.0 / self.rate;
        self.drop_amp = 0.02 * sqrtf(rain) * db(-3.0 * d);
        self.tilt = [db(0.5 * m.tilt_db), db(-0.5 * m.tilt_db)];
    }

    /// Add one frame of body noise to the overlap buffer.
    fn frame(&mut self) {
        let frame_hz = self.rate / HOP as f32;
        let mut gain_db = [0.0f32; BANDS];
        let surge = 0.6 + 0.8 * self.scene.height;
        for s in 0..SPEEDS {
            let a = expf(-core::f32::consts::TAU * SPEED_HZ[s] / frame_hz);
            let n = sqrtf(1.0 - a * a);
            self.sway_all[s] = a * self.sway_all[s] + n * self.rng.normal();
            let share = self.model.together[s].clamp(0.0, 1.0);
            let own = sqrtf(1.0 - share);
            let all = sqrtf(share) * self.sway_all[s];
            for b in 0..BANDS {
                let v = a * self.sway[s][b] + n * self.rng.normal();
                self.sway[s][b] = v;
                gain_db[b] += surge * self.model.sway_db[s][b] * (own * v + all);
            }
        }
        let mut gain = [0.0f32; BANDS];
        for b in 0..BANDS {
            gain[b] = db(gain_db[b].clamp(-18.0, 12.0));
        }
        self.re[0] = 0.0;
        self.im[0] = 0.0;
        self.re[BINS] = 0.0;
        self.im[BINS] = 0.0;
        // Left goes in the real output and right in the imaginary one, so one
        // transform makes both sides.
        for k in 1..BINS {
            let p = self.bin_band[k];
            let (b, t) = (p as usize, p - (p as usize) as f32);
            let g = self.bin_gain[k] * (gain[b] + (gain[b + 1] - gain[b]) * t);
            let same = self.bin_same[k];
            let (c, o) = (sqrtf(same), sqrtf(1.0 - same));
            let r = &mut self.rng;
            let (cr, ci) = (r.normal() * c, r.normal() * c);
            let (lr, li) = (cr + o * r.normal(), ci + o * r.normal());
            let (rr, ri) = (cr + o * r.normal(), ci + o * r.normal());
            self.re[k] = g * (lr - ri);
            self.im[k] = g * (li + rr);
            self.re[N - k] = g * (lr + ri);
            self.im[N - k] = g * (rr - li);
        }
        self.fft.inverse(&mut self.re, &mut self.im);
        let scale = 1.0 / sqrtf(N as f32) / sqrtf(2.0);
        for ch in 0..2 {
            self.out[ch].copy_within(HOP.., 0);
            self.out[ch][N - HOP..].fill(0.0);
        }
        for i in 0..N {
            let w = self.window[i] * scale;
            self.out[0][i] += self.re[i] * w;
            self.out[1][i] += self.im[i] * w;
        }
        self.pos = 0;
        self.ready = HOP;
    }

    fn splash(&mut self, left: &mut [f32], right: &mut [f32]) {
        for s in self.splashes.iter_mut() {
            if s.amp < 1e-7 {
                continue;
            }
            let g = s.band.g * s.amp;
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let (mut xl, mut xr) = (0.0, 0.0);
                for st in s.streams.iter_mut() {
                    st.env *= s.decay;
                    if self.rng.unit() < s.chance {
                        st.env += expf(s.spread * self.rng.normal());
                    }
                    st.soft += s.attack * (st.env - st.soft);
                    let x = self.rng.flat() * st.soft;
                    xl += x * st.pan[0];
                    xr += x * st.pan[1];
                }
                let b = &mut s.band;
                let yl = xl + b.a1 * b.l[0] + b.a2 * b.l[1];
                let yr = xr + b.a1 * b.r[0] + b.a2 * b.r[1];
                *l += g * (yl - b.l[1]);
                *r += g * (yr - b.r[1]);
                b.l = [yl, b.l[0]];
                b.r = [yr, b.r[0]];
            }
        }
    }

    fn rain(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.drop_chance <= 0.0 && self.drops.iter().all(|d| d.left == 0) {
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.rng.unit() < self.drop_chance {
                if let Some(d) = self.drops.iter_mut().find(|d| d.left == 0) {
                    let hz = 900.0 * powf(8.0, self.rng.unit());
                    let ms = 1.5 + 9.0 * self.rng.unit() * (2000.0 / hz).min(1.5);
                    let life = ms * 0.001 * self.rate;
                    let fall = expf(-1.0 / life);
                    let w = core::f32::consts::TAU * hz / self.rate;
                    let a = self.drop_amp * expf(0.9 * self.rng.normal());
                    let p = 0.1 + 1.37 * self.rng.unit();
                    *d = Drop {
                        left: (life * 6.0) as u32,
                        re: 0.0,
                        im: a,
                        c: fall * cosf(w),
                        s: fall * sinf(w),
                        chirp: 0.0,
                        pan: [cosf(p), sinf(p)],
                    };
                }
            }
            for d in self.drops.iter_mut().filter(|d| d.left > 0) {
                d.left -= 1;
                let re = d.re * d.c + d.im * d.s;
                d.im = d.im * d.c - d.re * d.s;
                d.re = re;
                *l += re * d.pan[0];
                *r += re * d.pan[1];
                let _ = d.chirp;
            }
        }
    }

    /// Fill both buffers with the next stretch of sound. If the lengths
    /// differ, only the shorter length is written.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        let (left, right) = (&mut left[..n], &mut right[..n]);
        let mut at = 0;
        while at < n {
            if self.pos >= self.ready {
                self.frame();
            }
            let take = (n - at).min(self.ready - self.pos);
            left[at..at + take].copy_from_slice(&self.out[0][self.pos..self.pos + take]);
            right[at..at + take].copy_from_slice(&self.out[1][self.pos..self.pos + take]);
            self.pos += take;
            at += take;
        }
        self.splash(left, right);
        self.rain(left, right);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = soft_limit(*l * self.tilt[0]);
            *r = soft_limit(*r * self.tilt[1]);
        }
    }

    /// As [`render`](Self::render), for left and right samples in turn.
    pub fn render_interleaved(&mut self, out: &mut [f32]) {
        let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
        for block in out.chunks_mut(256) {
            let n = block.len() / 2;
            self.render(&mut l[..n], &mut r[..n]);
            for i in 0..n {
                block[2 * i] = l[i];
                block[2 * i + 1] = r[i];
            }
        }
    }
}

/// Unchanged up to 0.7, then eased so that nothing passes 1.0.
#[inline]
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 {
        x
    } else {
        let over = (a - 0.7) / 0.3;
        let y = 0.7 + 0.3 * (over / (1.0 + over));
        if x < 0.0 {
            -y
        } else {
            y
        }
    }
}

use crate::droplets::Droplets;
use crate::fft::{Fft, N};
use crate::model::*;
use crate::rain::{self, Rain};
use crate::rng::Rng;
use crate::Scene;
use libm::{cosf, erff, expf, log10f, logf, sinf, sqrtf};

/// Everything advances in steps of this many samples, however the caller
/// slices its buffers.
pub(crate) const TICK: usize = 64;
/// Rates the rumble and the middle are made at. Low, so that bins are narrow
/// where the ear needs them and frames are few.
const LOW_RATE: f32 = 1800.0;
const MID_RATE: f32 = 12_000.0;
const BINS: usize = N / 2;
const HOP: usize = N / 4;
/// The top waits this long for the middle, whose frames are longer.
const WAIT: usize = 6 * TICK;
/// Hand-over between rumble and middle, and between middle and top, in hertz.
const LOW_TO_MID: (f32, f32) = (150.0, 250.0);
const MID_TO_HIGH: (f32, f32) = (1900.0, 2900.0);
/// Strongest level of the boom at middle height, decibels per hertz.
const BOOM_DB: f32 = -42.0;
/// Share of a splash that reaches each next splash band: real ones span an
/// octave or two.
const REACH: f32 = 0.4;
/// Loudest splash, in spreads above the middling one. Without a ceiling a
/// splash hundreds of times too loud would turn up every few minutes.
const LOUDEST: f32 = 2.2;
/// How far from the middle a splash can land, 1 being wholly on one side.
const PLACES: f32 = 0.5;
/// Most samples one tick can become once raised to the caller's rate.
const MAX_UP: usize = 4;
const UP_TAPS: usize = 24;

#[inline]
fn power(v: f32) -> f32 {
    expf(v * 0.230_258_5)
}

/// Square root to a tenth of a percent, for processors that lack one.
#[inline]
fn root(x: f32) -> f32 {
    let y = f32::from_bits((x.to_bits() >> 1) + 0x1fbd_1df5);
    0.5 * (y + x / y)
}

/// Average of `exp(spread * x)` for normal `x` held to at most [`LOUDEST`].
fn mean_size(spread: f32) -> f32 {
    let below = |x: f32| 0.5 * (1.0 + erff(x * core::f32::consts::FRAC_1_SQRT_2));
    expf(0.5 * spread * spread) * below(LOUDEST - spread)
        + expf(spread * LOUDEST) * (1.0 - below(LOUDEST))
}

fn lerp(a: &[f32; BANDS], band: usize, t: f32) -> f32 {
    a[band] + (a[band + 1] - a[band]) * t
}

/// 0 below the hand-over, 1 above it, in power.
fn above((from, to): (f32, f32), hz: f32) -> f32 {
    let t = ((hz - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What one frequency bin needs to know.
#[derive(Clone, Copy, Default)]
struct Bin {
    /// Amplitude on each side.
    gain: [f32; 2],
    /// Right as a mix of left (in step, a quarter turn out) and its own noise.
    alike: f32,
    turned: f32,
    own: f32,
    /// Place between band centres: whole part and fraction.
    band: u32,
    t: f32,
}

impl Bin {
    fn place(&mut self, hz: f32) {
        let at = band_at(hz).min((BANDS - 1) as f32);
        self.band = (at as u32).min(BANDS as u32 - 2);
        self.t = at - self.band as f32;
    }

    /// `water` is the steady sound here and `rain` the power of the rain bed;
    /// `share` the part of this frequency the path carries, `width` hertz per
    /// bin.
    fn tune(&mut self, water: Tone, rain: f32, share: f32, width: f32) {
        // Overlapping squared windows sum to 1.5, every bin counts twice and
        // has two parts.
        let scale = share * width / 6.0;
        let (l, r) = (power(water.left_db), power(water.right_db));
        self.gain = [sqrtf(scale * (l + rain)), sqrtf(scale * (r + rain))];
        // Rain falls all around, unlike on either side.
        let wet = sqrtf(l * r / ((l + rain) * (r + rain)));
        self.alike = water.alike[0] * wet;
        self.turned = water.alike[1] * wet;
        let sum = self.alike * self.alike + self.turned * self.turned;
        self.own = sqrtf((1.0 - sum).max(0.0));
    }
}

/// Fill `re`/`im` with one frame of shaped noise: after the transform the
/// real part is the left side and the imaginary part the right.
fn noise_frame(
    bins: &[Bin; BINS],
    moves: &[[f32; BANDS]; 2],
    rng: &mut Rng,
    fft: &Fft,
    re: &mut [f32; N],
    im: &mut [f32; N],
) {
    re.fill(0.0);
    im.fill(0.0);
    for (k, bin) in bins.iter().enumerate().skip(1) {
        if bin.gain[0] <= 0.0 {
            continue;
        }
        let b = bin.band as usize;
        let gl = bin.gain[0] * lerp(&moves[0], b, bin.t);
        let gr = bin.gain[1] * lerp(&moves[1], b, bin.t);
        let (a, c) = fft.normals(rng.u32());
        let (e, f) = fft.normals(rng.u32());
        let (lr, li) = (gl * a, gl * c);
        let rr = gr * (bin.alike * a - bin.turned * c + bin.own * e);
        let ri = gr * (bin.alike * c + bin.turned * a + bin.own * f);
        re[k] = lr - ri;
        im[k] = li + rr;
        re[N - k] = lr + ri;
        im[N - k] = rr - li;
    }
}

/// How loud each band is right now, as an amplitude around 1.
struct Movement {
    rng: Rng,
    /// Where each pattern has got to: shared by the ears, then side to side.
    drift: [[[f32; PATTERNS]; SPEEDS]; 2],
    /// The same for each band's own movement.
    alone: [[[f32; BANDS]; SPEEDS]; 2],
    /// What each speed comes to at the moment, in nepers of power.
    sum: [[[f32; BANDS]; SPEEDS]; 2],
    /// Each splash swells and dies through three smoothing steps, because real
    /// ones rise about as gently as they fall.
    splash: [[[f32; 2]; 3]; SPLASHES],
    steady: [[f32; BANDS]; 2],
    now: [[f32; BANDS]; 2],
    turn: usize,
    // Tuning.
    keep: [f32; SPEEDS],
    surge: f32,
    /// Takes back the power that wandering adds on average.
    centre: [f32; BANDS],
    chance: [f32; SPLASHES],
    fade: [f32; SPLASHES],
    level: [f32; SPLASHES],
    spread: [f32; SPLASHES],
    share: [f32; BANDS],
    place: [(u32, f32); BANDS],
}

/// Speeds below this one move once every [`TURNS`] ticks, the rest every other.
const QUICK: usize = 3;
const TURNS: usize = 16;

impl Movement {
    fn new(rng: Rng, tick_hz: f32) -> Self {
        let mut w = Movement {
            rng,
            drift: [[[0.0; PATTERNS]; SPEEDS]; 2],
            alone: [[[0.0; BANDS]; SPEEDS]; 2],
            sum: [[[0.0; BANDS]; SPEEDS]; 2],
            splash: [[[1.0; 2]; 3]; SPLASHES],
            steady: [[1.0; BANDS]; 2],
            now: [[1.0; BANDS]; 2],
            turn: 0,
            keep: [0.0; SPEEDS],
            surge: 1.0,
            centre: [0.0; BANDS],
            chance: [0.0; SPLASHES],
            fade: [0.0; SPLASHES],
            level: [0.0; SPLASHES],
            spread: [0.0; SPLASHES],
            share: [0.0; BANDS],
            place: [(0, 0.0); BANDS],
        };
        for (b, p) in w.place.iter_mut().enumerate() {
            let hz = band_hz(b).clamp(SPLASH_HZ[0], SPLASH_HZ[SPLASHES - 1]);
            let mut j = 0;
            while j + 2 < SPLASHES && SPLASH_HZ[j + 1] < hz {
                j += 1;
            }
            let t = logf(hz / SPLASH_HZ[j]) / logf(SPLASH_HZ[j + 1] / SPLASH_HZ[j]);
            *p = (j as u32, t.clamp(0.0, 1.0));
        }
        for s in 0..SPEEDS {
            let ticks = if s < QUICK { TURNS } else { 2 } as f32;
            w.keep[s] = expf(-ticks * core::f32::consts::TAU * SPEED_HZ[s] / tick_hz);
        }
        // Start mid-flow.
        for side in 0..2 {
            for s in 0..SPEEDS {
                for v in w.drift[side][s].iter_mut().chain(&mut w.alone[side][s]) {
                    *v = w.rng.normal();
                }
            }
        }
        w
    }

    /// `surge` scales the wandering, `patter` the share of splashes; `brook`
    /// adds the splashes of shallow water.
    fn tune(&mut self, m: &Model, tick_hz: f32, surge: f32, patter: f32, brook: f32) {
        self.surge = surge;
        for b in 0..BANDS {
            let both = [&m.surge, &m.sway];
            self.centre[b] = both
                .iter()
                .flat_map(|k| *k)
                .flat_map(|s| s[b])
                .map(|v| v * v)
                .sum();
            let (j, t) = (self.place[b].0 as usize, self.place[b].1);
            let share = m.splashes[j].share + (m.splashes[j + 1].share - m.splashes[j].share) * t;
            // Nothing splashes in the rumble.
            let fade = above((120.0, 260.0), band_hz(b));
            self.share[b] = ((share * patter + 0.20 * brook) * fade).clamp(0.0, 0.95);
        }
        let mut mean = [0.0f32; SPLASHES + 4];
        for (j, p) in m.splashes.iter().enumerate() {
            // Shallow water splashes often and gently.
            self.chance[j] = ((p.rate + 24.0 * brook) / tick_hz).clamp(1e-4, 0.9);
            // Three steps in a row last about 1.7 times one.
            self.fade[j] = expf(-1700.0 / (p.decay_ms.max(0.5) * tick_hz));
            self.spread[j] = p.spread * (1.0 - 0.45 * brook);
            let spread = self.spread[j];
            // What arrives from this band, on a side, on average.
            mean[j + 2] = self.chance[j] * 0.5 * mean_size(spread);
        }
        for (j, level) in self.level.iter_mut().enumerate() {
            // So that every band's splashes average 1.
            let near = mean[j + 1] + mean[j + 3];
            let far = mean[j] + mean[j + 4];
            *level = 1.0 / (mean[j + 2] + REACH * (near + REACH * far));
        }
    }

    /// Move one speed of wandering on.
    fn wander(&mut self, s: usize, m: &Model, fft: &Fft) {
        let a = self.keep[s];
        let n = sqrtf(1.0 - a * a);
        for (side, table) in [&m.surge[s], &m.sway[s]].into_iter().enumerate() {
            let drift = &mut self.drift[side][s];
            let alone = &mut self.alone[side][s];
            for two in drift.chunks_mut(2).chain(alone.chunks_exact_mut(2)) {
                let (x, y) = fft.normals(self.rng.u32());
                two[0] = a * two[0] + n * x;
                if let Some(v) = two.get_mut(1) {
                    *v = a * *v + n * y;
                }
            }
            for ((sum, row), own) in self.sum[side][s].iter_mut().zip(table).zip(&*alone) {
                *sum = row[PATTERNS] * own;
                for (r, d) in row[..PATTERNS].iter().zip(&*drift) {
                    *sum += r * d;
                }
            }
        }
    }

    fn step(&mut self, m: &Model, fft: &Fft) {
        // Even the fastest wandering is slow against a tick.
        self.turn = (self.turn + 1) % TURNS;
        if self.turn % 2 == 0 {
            for s in QUICK..SPEEDS {
                self.wander(s, m, fft);
            }
            let k = self.surge;
            for b in 0..BANDS {
                let [both, aside] = [0, 1].map(|i| self.sum[i].iter().map(|s| s[b]).sum::<f32>());
                // Half the spread off keeps the average power unmoved.
                let level = k * both - 0.5 * k * k * self.centre[b];
                self.steady[0][b] = expf((level + k * aside).clamp(-4.0, 3.0));
                self.steady[1][b] = expf((level - k * aside).clamp(-4.0, 3.0));
            }
        } else if self.turn / 4 < QUICK && self.turn % 4 == 1 {
            self.wander(self.turn / 4, m, fft);
        }
        let mut hits = [[0.0f32; 2]; SPLASHES + 4];
        for j in 0..SPLASHES {
            let word = self.rng.u32();
            if ((word >> 8) as f32) < self.chance[j] * 16_777_216.0 {
                // Size and place come from the same word, so that a change of
                // tuning moves the sound without reshuffling it.
                let mix = word.wrapping_mul(0x9E37_79B9) ^ word.rotate_left(13);
                let (size, _) = fft.normals(mix);
                let place = (mix.wrapping_mul(0x85EB_CA6B) >> 8) as f32 / 16_777_216.0;
                let size = expf(self.spread[j] * size.min(LOUDEST));
                let aside = PLACES * (place - 0.5);
                hits[j + 2] = [size * (0.5 + aside), size * (0.5 - aside)];
            }
        }
        for (j, stages) in self.splash.iter_mut().enumerate() {
            for side in 0..2 {
                let h = |k: usize| hits[j + k][side];
                let sum = h(2) + REACH * (h(1) + h(3) + REACH * (h(0) + h(4)));
                let mut x = sum * self.level[j];
                for stage in stages.iter_mut() {
                    x += self.fade[j] * (stage[side] - x);
                    stage[side] = x;
                }
            }
        }
        for (side, now) in self.now.iter_mut().enumerate() {
            for b in 0..BANDS {
                let (j, t) = (self.place[b].0 as usize, self.place[b].1);
                let burst = self.splash[j][2][side] * (1.0 - t) + self.splash[j + 1][2][side] * t;
                now[b] = root((1.0 - self.share[b]) * self.steady[side][b] + self.share[b] * burst);
            }
        }
    }
}

/// Noise made at a low rate and drawn through a smooth curve to the output
/// rate.
struct Slow {
    rate: f32,
    bins: [Bin; BINS],
    sum: [[f32; N]; 2],
    at: usize,
    /// Four neighbouring points on each side, the curve through them, and the
    /// place on it.
    near: [[f32; 4]; 2],
    curve: [[f32; 4]; 2],
    phase: f32,
}

/// Power to add at `hz` to undo the droop of the curve through points at `rate`.
fn lift(rate: f32, hz: f32) -> f32 {
    let x = core::f32::consts::PI * hz / rate;
    let droop = sinf(x) / x;
    let four = droop * droop * droop * droop;
    1.0 / (four * four)
}

impl Slow {
    fn new(rate: f32) -> Self {
        let mut bins = [Bin::default(); BINS];
        for (k, b) in bins.iter_mut().enumerate() {
            b.place(k as f32 * rate / N as f32);
        }
        Slow {
            rate,
            bins,
            sum: [[0.0; N]; 2],
            at: HOP,
            near: [[0.0; 4]; 2],
            curve: [[0.0; 4]; 2],
            phase: 0.0,
        }
    }

    fn frame(&mut self, moves: &[[f32; BANDS]; 2], rng: &mut Rng, fft: &Fft) {
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        noise_frame(&self.bins, moves, rng, fft, &mut re, &mut im);
        fft.inverse(&mut re, &mut im);
        for (sum, from) in self.sum.iter_mut().zip([&re, &im]) {
            sum.copy_within(HOP.., 0);
            sum[N - HOP..].fill(0.0);
            fft.add_windowed(from, sum);
        }
        self.at = 0;
    }

    fn add(
        &mut self,
        step: f32,
        moves: &[[f32; BANDS]; 2],
        rng: &mut Rng,
        fft: &Fft,
        block: &mut [[f32; TICK]; 2],
    ) {
        let [left, right] = block;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            self.phase += step;
            while self.phase >= 1.0 {
                self.phase -= 1.0;
                if self.at >= HOP {
                    self.frame(moves, rng, fft);
                }
                for side in 0..2 {
                    let near = &mut self.near[side];
                    *near = [near[1], near[2], near[3], self.sum[side][self.at]];
                    // Cubic B-spline: smooth enough that nothing is heard at
                    // multiples of the low rate.
                    let [a, b, c, d] = *near;
                    self.curve[side] = [
                        (a + 4.0 * b + c) / 6.0,
                        0.5 * (c - a),
                        0.5 * (a + c) - b,
                        (d - a) / 6.0 + 0.5 * (b - c),
                    ];
                }
                self.at += 1;
            }
            let t = self.phase;
            let [a, b] = &self.curve;
            *l += a[0] + t * (a[1] + t * (a[2] + t * a[3]));
            *r += b[0] + t * (b[1] + t * (b[2] + t * b[3]));
        }
    }
}

/// Doubles the sample rate.
#[derive(Clone, Copy)]
struct Double {
    past: [[f32; UP_TAPS]; 2],
}

impl Double {
    fn push(&mut self, side: usize, taps: &[f32; UP_TAPS], x: f32) -> [f32; 2] {
        let past = &mut self.past[side];
        past.copy_within(1.., 0);
        past[UP_TAPS - 1] = x;
        let between = past.iter().zip(taps).map(|(a, b)| a * b).sum();
        [past[UP_TAPS / 2 - 1], between]
    }
}

/// An endless waterfall. See the crate documentation.
pub struct Waterfall {
    /// Rate the sound is made at; the caller's rate is `up` times this.
    rate: f32,
    up: usize,
    rng: Rng,
    /// The fall from afar, from close by, and as it is heard now.
    far: Model,
    near: Model,
    model: Model,
    /// Power of the boom at middle height, 0 for none.
    boom: f32,
    scene: Scene,
    fft: Fft,
    movement: Movement,
    low: Slow,
    mid: Slow,
    high: [Bin; BINS],
    /// Overlapping frames of the top; the first tick of it is finished.
    sum: [[f32; WAIT + N]; 2],
    rain: Rain,
    droplets: Droplets,
    double: [Double; 2],
    taps: [f32; UP_TAPS],
    out: [[f32; TICK * MAX_UP]; 2],
    /// Samples of `out` already handed over.
    pos: usize,
}

impl Waterfall {
    /// The waterfall Cascade ships, at `rate` samples a second. The same seed
    /// gives the same sound; pass something different each time.
    pub fn new(rate: f32, seed: u64) -> Self {
        Self::build(rate, seed, FALLS, WATER, power(BOOM_DB))
    }

    /// One model at every distance.
    pub fn with_model(rate: f32, seed: u64, model: Model) -> Self {
        Self::with_models(rate, seed, model, model)
    }

    /// The distance slider moves from the `near` model to the `far` one. Just
    /// the models, without the boom, so that they can be fitted.
    pub fn with_models(rate: f32, seed: u64, far: Model, near: Model) -> Self {
        Self::build(rate, seed, far, near, 0.0)
    }

    fn build(rate: f32, seed: u64, far: Model, near: Model, boom: f32) -> Self {
        let rate = if rate.is_finite() {
            rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        // Nothing above 22 kHz can be heard, so high rates are made at a half
        // or a quarter and raised.
        let up = match rate {
            r if r > 100_000.0 => 4,
            r if r > 50_000.0 => 2,
            _ => 1,
        };
        let rate = rate / up as f32;
        let mut w = Waterfall {
            rate,
            up,
            rng: Rng::new(seed),
            far,
            near,
            model: far,
            scene: Scene::DEFAULT,
            boom,
            fft: Fft::new(),
            movement: Movement::new(Rng::new(seed ^ 0x6d6f_7665), rate / TICK as f32),
            low: Slow::new(LOW_RATE),
            mid: Slow::new(MID_RATE),
            high: [Bin::default(); BINS],
            sum: [[0.0; WAIT + N]; 2],
            rain: Rain::new(Rng::new(seed ^ 0x7261_696e), rate),
            droplets: Droplets::new(Rng::new(seed ^ 0x6472_6f70), rate, &far),
            double: [Double {
                past: [[0.0; UP_TAPS]; 2],
            }; 2],
            taps: [0.0; UP_TAPS],
            out: [[0.0; TICK * MAX_UP]; 2],
            pos: 0,
        };
        for (k, b) in w.high.iter_mut().enumerate() {
            b.place(k as f32 * rate / N as f32);
        }
        for (i, t) in w.taps.iter_mut().enumerate() {
            let x = i as f32 - (UP_TAPS as f32 / 2.0 - 0.5);
            let window = cosf(core::f32::consts::PI * x / (UP_TAPS as f32 + 1.0));
            let x = core::f32::consts::PI * x;
            *t = sinf(x) / x * window * window;
        }
        w.retune();
        // Start mid-flow: fill the overlap, the rumble and the splashes.
        for _ in 0..(0.4 * rate) as usize / TICK {
            w.make_tick();
        }
        w.pos = TICK * w.up;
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
        let Scene {
            height,
            distance,
            rain: wet,
        } = self.scene;
        let (h, d) = (2.0 * height - 1.0, 2.0 * distance - 1.0);
        self.model = self
            .far
            .towards(&self.near, above((0.0, 0.6), 1.0 - distance));
        let m = &self.model;
        // Decibels a scene adds at a frequency.
        let shape = |hz: f32| {
            let oct = logf(hz / 700.0) * core::f32::consts::LOG2_E;
            let low = (-oct).clamp(0.0, 3.5);
            let high = oct.max(0.0);
            h * (1.3 * low - 0.7 * high)
        };
        // The boom of heavy water, which the near model lacks: a broad, plain
        // hump below 100 Hz. Taller falls boom more, and a brook hardly does.
        let near_by = above((0.0, 0.6), 1.0 - distance);
        let boom = self.boom * near_by * power(if h < 0.0 { 20.0 * h } else { 8.0 * h });
        let boom = |hz: f32| {
            let (up, down) = (22.0 / hz.max(1.0), hz / 55.0);
            boom / (1.0 + up * up * up * up + down * down * down)
        };
        // A little beyond the last band, to count the top as well.
        let (mut before, mut after) = (0.0, 0.0);
        for hz in (0..BANDS + 3).map(band_hz) {
            let middle = |m: &Model| {
                let tone = m.tone(hz);
                0.5 * (power(tone.left_db) + power(tone.right_db))
            };
            let water = middle(m) * power(shape(hz)) + boom(hz);
            let far = power(rain::bed_db(hz, wet));
            // Bands are about this wide.
            let heard = (hz + 229.0) * loudness(hz);
            before += heard * middle(&self.far);
            after += heard * (water + (1.0 + rain::DROPS_TO_BED) * far);
        }
        // Hold the loudness steady: the recording's own far away, and a little
        // more near.
        let trim = 10.0 * log10f(before / after) + 0.8 * h + 1.2 * (1.0 - d) + 0.5 * wet;
        let tune = |bin: &mut Bin, hz: f32, share: f32, width: f32| {
            if share < 1e-6 {
                return;
            }
            let mut water = m.tone(hz);
            let add = |db: f32| 10.0 * log10f(power(db + shape(hz)) + boom(hz)) + trim;
            water.left_db = add(water.left_db);
            water.right_db = add(water.right_db);
            bin.tune(water, power(rain::bed_db(hz, wet) + trim), share, width);
        };
        for k in 1..BINS {
            let width = LOW_RATE / N as f32;
            let hz = k as f32 * width;
            let sub = (hz / 18.0).min(1.0);
            let share = (1.0 - above(LOW_TO_MID, hz)) * lift(LOW_RATE, hz) * sub * sub;
            tune(&mut self.low.bins[k], hz, share, width);

            let width = MID_RATE / N as f32;
            let hz = k as f32 * width;
            let share = above(LOW_TO_MID, hz) * (1.0 - above(MID_TO_HIGH, hz));
            tune(&mut self.mid.bins[k], hz, share * lift(MID_RATE, hz), width);

            let width = self.rate / N as f32;
            let hz = k as f32 * width;
            tune(&mut self.high[k], hz, above(MID_TO_HIGH, hz), width);
        }
        // Low water close by is a brook.
        let brook = (1.0 - 2.0 * height).max(0.0) * (1.0 - distance);
        // A taller fall surges more; standing right by it, splashes tell.
        let close = 1.0 - above((0.0, 0.45), distance);
        let tick_hz = self.rate / TICK as f32;
        self.movement
            .tune(m, tick_hz, 1.0 + 0.6 * h, 1.0 + 0.35 * close, brook);
        self.rain.tune(wet, brook, trim - 2.0 * d);
        self.droplets.tune(m, |hz| shape(hz) + trim + 3.0 * close);
    }

    /// Make the next [`TICK`] samples (times `up`) in `out`.
    fn make_tick(&mut self) {
        self.movement.step(&self.model, &self.fft);
        let moves = &self.movement.now;
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        noise_frame(
            &self.high,
            moves,
            &mut self.rng,
            &self.fft,
            &mut re,
            &mut im,
        );
        self.fft.inverse(&mut re, &mut im);
        let mut block = [[0.0f32; TICK]; 2];
        for (side, from) in [&re, &im].into_iter().enumerate() {
            let sum = &mut self.sum[side];
            sum.copy_within(TICK.., 0);
            sum[WAIT + N - TICK..].fill(0.0);
            // Held back so that a splash reaches the middle and the top at
            // the same moment.
            self.fft.add_windowed(from, &mut sum[WAIT..]);
            block[side].copy_from_slice(&sum[..TICK]);
        }
        for path in [&mut self.low, &mut self.mid] {
            let step = path.rate / self.rate;
            path.add(step, moves, &mut self.rng, &self.fft, &mut block);
        }
        self.rain.add(&mut block);
        self.droplets.add(&self.model, &mut block);
        for (side, from) in block.iter().enumerate() {
            let out = &mut self.out[side];
            for (i, x) in from.iter().enumerate() {
                let x = *x;
                match self.up {
                    1 => out[i] = x,
                    2 => {
                        let two = self.double[0].push(side, &self.taps, x);
                        out[2 * i..2 * i + 2].copy_from_slice(&two);
                    }
                    _ => {
                        let [a, b] = self.double[0].push(side, &self.taps, x);
                        let a = self.double[1].push(side, &self.taps, a);
                        let b = self.double[1].push(side, &self.taps, b);
                        out[4 * i..4 * i + 4].copy_from_slice(&[a[0], a[1], b[0], b[1]]);
                    }
                }
            }
            for x in out[..TICK * self.up].iter_mut() {
                *x = soft_limit(*x);
            }
        }
        self.pos = 0;
    }

    /// Fill both buffers with the next stretch of sound. If the lengths
    /// differ, only the shorter length is written.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        let mut at = 0;
        while at < n {
            let ready = TICK * self.up;
            if self.pos >= ready {
                self.make_tick();
            }
            let take = (n - at).min(ready - self.pos);
            let from = self.pos..self.pos + take;
            left[at..at + take].copy_from_slice(&self.out[0][from.clone()]);
            right[at..at + take].copy_from_slice(&self.out[1][from]);
            self.pos += take;
            at += take;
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

/// A-weighting, as a power: how much a frequency counts towards loudness.
fn loudness(hz: f32) -> f32 {
    let f = hz * hz;
    let a = f * 148_693_636.0 / ((f + 424.36) * (f + 148_693_636.0));
    a * a * (f / (f + 11_599.29)) * (f / (f + 544_496.4)) * 1.584_9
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

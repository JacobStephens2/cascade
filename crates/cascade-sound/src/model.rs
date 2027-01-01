//! The numbers that describe a waterfall.

/// Points of the tone in the bass, [`LOW_STEP`] hertz apart from 0.
pub const LOWS: usize = 78;
pub const LOW_STEP: f32 = 48_000.0 / 4096.0;
/// Points of the tone above that, [`HIGH_STEP`] hertz apart from 0.
pub const HIGHS: usize = 128;
pub const HIGH_STEP: f32 = 48_000.0 / 512.0;
/// Where the second table takes over, in hertz.
const JOIN: f32 = 850.0;
/// How fast the tone falls beyond the end of the table, decibels per hertz.
const FALL_DB: f32 = 0.0004;

/// Bands whose loudness moves.
pub const BANDS: usize = 24;
/// Speeds they move at.
pub const SPEEDS: usize = 5;
/// Patterns of movement across the bands at each speed.
pub const PATTERNS: usize = 5;
/// Splash bands.
pub const SPLASHES: usize = 12;
/// Kinds of droplet.
pub const DROPLETS: usize = 10;

/// Corner frequency of each speed, in hertz.
pub const SPEED_HZ: [f32; SPEEDS] = [0.3, 1.5, 6.0, 24.0, 90.0];

/// Centre of each splash band in hertz.
pub const SPLASH_HZ: [f32; SPLASHES] = [
    250.0, 400.0, 630.0, 1000.0, 1500.0, 2200.0, 3200.0, 4500.0, 6000.0, 7700.0, 9800.0, 14000.0,
];

/// Centre of band `b` in hertz: evenly spaced to the ear, 80 Hz to 11 kHz and
/// on in the same steps.
pub fn band_hz(b: usize) -> f32 {
    (libm::expf(place(80.0) + b as f32 * gap()) - 1.0) / 0.004_37
}

/// Where a frequency falls among the bands: 0.0 is the first centre.
pub fn band_at(hz: f32) -> f32 {
    ((place(hz) - place(80.0)) / gap()).max(0.0)
}

fn place(hz: f32) -> f32 {
    libm::logf(1.0 + 0.004_37 * hz)
}

fn gap() -> f32 {
    (place(11_000.0) - place(80.0)) / (BANDS - 1) as f32
}

/// The steady sound at one frequency.
#[derive(Debug, Clone, Copy)]
pub struct Tone {
    /// Spectrum level in each ear, decibels per hertz (0 dB is full scale).
    pub left_db: f32,
    pub right_db: f32,
    /// How alike the ears are: a complex coherence, so its angle is the lag.
    pub alike: [f32; 2],
}

/// How strongly each pattern moves each band, in nepers of power. The last
/// number in a row is movement the band makes alone.
pub type Movement = [[[f32; PATTERNS + 1]; BANDS]; SPEEDS];

/// One band of splashes: bursts of hiss that arrive at random moments.
#[derive(Debug, Clone, Copy)]
pub struct Splash {
    /// Splashes per second.
    pub rate: f32,
    /// Roughly how long one lasts, in milliseconds.
    pub decay_ms: f32,
    /// Spread of splash loudness: 0 is all alike, 1.5 has rare loud ones.
    pub spread: f32,
    /// Share of the band's power that arrives as splashes, 0 to 1.
    pub share: f32,
}

/// One kind of droplet: a click that rings for a few cycles.
#[derive(Debug, Clone, Copy)]
pub struct Droplet {
    pub hz: f32,
    /// How many land each second.
    pub rate: f32,
    /// How many cycles they ring for, on average, before falling to a third.
    pub cycles: f32,
    /// Loudness of the quietest, in decibels.
    pub level_db: f32,
    /// How rare loud ones are: ten times the energy is `10^steep` rarer.
    pub steep: f32,
}

/// Tone and movement are kept apart: movement and splashes average out to
/// nothing, so the tables alone set the spectrum.
#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub low: [Tone; LOWS],
    pub high: [Tone; HIGHS],
    /// Movement both ears share, and movement from one side to the other.
    pub surge: Movement,
    pub sway: Movement,
    pub splashes: [Splash; SPLASHES],
    pub droplets: [Droplet; DROPLETS],
}

/// `from` moved a share `t` of the way to `to`.
pub(crate) fn mix(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

impl Model {
    /// This model moved a share `t` of the way to another.
    pub fn towards(&self, to: &Model, t: f32) -> Model {
        let mut m = *self;
        for (a, b) in m.low.iter_mut().zip(&to.low) {
            *a = a.towards(b, t);
        }
        for (a, b) in m.high.iter_mut().zip(&to.high) {
            *a = a.towards(b, t);
        }
        for (a, b) in [(&mut m.surge, &to.surge), (&mut m.sway, &to.sway)] {
            let rows = a.iter_mut().flatten().zip(b.iter().flatten());
            for (a, b) in rows.flat_map(|(a, b)| a.iter_mut().zip(b)) {
                *a = mix(*a, *b, t);
            }
        }
        for (a, b) in m.splashes.iter_mut().zip(&to.splashes) {
            // Rates by their ratio: half way from 1 to 100 a second is 10.
            *a = Splash {
                rate: a.rate * libm::powf(b.rate / a.rate, t),
                decay_ms: mix(a.decay_ms, b.decay_ms, t),
                spread: mix(a.spread, b.spread, t),
                share: mix(a.share, b.share, t),
            };
        }
        for (a, b) in m.droplets.iter_mut().zip(&to.droplets) {
            *a = Droplet {
                hz: mix(a.hz, b.hz, t),
                rate: mix(a.rate, b.rate, t),
                cycles: mix(a.cycles, b.cycles, t),
                level_db: mix(a.level_db, b.level_db, t),
                steep: mix(a.steep, b.steep, t),
            };
        }
        m
    }

    /// The steady sound at any frequency.
    pub fn tone(&self, hz: f32) -> Tone {
        let (table, step): (&[Tone], f32) = if hz < JOIN {
            (&self.low, LOW_STEP)
        } else {
            (&self.high, HIGH_STEP)
        };
        let last = table.len() - 1;
        let at = (hz / step).min(last as f32);
        let i = (at as usize).min(last - 1);
        let mut tone = table[i].towards(&table[i + 1], at - i as f32);
        let fall = (hz - last as f32 * step).max(0.0) * FALL_DB;
        tone.left_db -= fall;
        tone.right_db -= fall;
        tone
    }
}

impl Tone {
    fn towards(&self, to: &Tone, t: f32) -> Tone {
        Tone {
            left_db: mix(self.left_db, to.left_db, t),
            right_db: mix(self.right_db, to.right_db, t),
            alike: [
                mix(self.alike[0], to.alike[0], t),
                mix(self.alike[1], to.alike[1], t),
            ],
        }
    }
}

mod water {
    use super::*;
    include!("water.rs");
}
pub use water::WATER;
mod falls {
    use super::*;
    include!("falls.rs");
}
pub use falls::FALLS;

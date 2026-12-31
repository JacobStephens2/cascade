//! The numbers that describe a waterfall.

/// Bands the body is described in.
pub const BANDS: usize = 32;
/// Speeds a band's level wanders at.
pub const SPEEDS: usize = 4;
/// Splash bands.
pub const SPLASHES: usize = 12;

/// Centre of each band in hertz: about a third of an octave apart.
pub const BAND_HZ: [f32; BANDS] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0,
    8000.0, 10000.0, 12500.0, 14500.0, 17000.0, 20000.0,
];

/// How fast each layer of wandering moves, in hertz.
pub const SPEED_HZ: [f32; SPEEDS] = [0.15, 0.8, 4.0, 16.0];

/// One band of splashes.
#[derive(Debug, Clone, Copy)]
pub struct Splash {
    /// Centre in hertz.
    pub hz: f32,
    /// Width as a fraction of the centre.
    pub width: f32,
    /// Splashes per second in each of the band's streams.
    pub rate: f32,
    /// Time to die away to about a third, in milliseconds.
    pub decay_ms: f32,
    /// Spread of splash loudness: 0 is all alike, 1.5 has rare loud ones.
    pub spread: f32,
    /// Average level of the band in decibels.
    pub level_db: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Model {
    /// Spectrum level of the body at each band, decibels per hertz.
    pub body_db: [f32; BANDS],
    /// How alike left and right are in each band, 0 to 1.
    pub alike: [f32; BANDS],
    /// How far each band's level wanders, in decibels, at each speed.
    pub sway_db: [[f32; BANDS]; SPEEDS],
    /// Share of the wandering that all bands do together, at each speed.
    pub together: [f32; SPEEDS],
    pub splashes: [Splash; SPLASHES],
    /// Left minus right level, decibels.
    pub tilt_db: f32,
}

mod falls {
    use super::*;
    include!("falls.rs");
}
pub use falls::FALLS;

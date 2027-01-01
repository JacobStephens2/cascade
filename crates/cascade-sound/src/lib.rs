//! The live waterfall.
//!
//! [`Waterfall`] fills buffers with stereo sound for as long as it is asked
//! to. Nothing is recorded and nothing loops: every sample comes from random
//! numbers shaped by a [`Model`], a small table of numbers describing how
//! falling water's tone and movement behave. There are two: [`FALLS`], one
//! soft and distant fall, and [`WATER`], heavy water in general from close by.
//! The distance slider moves between them.
//!
//! Water is noise whose level never quite holds still, so that is how it is
//! made:
//!
//! * **tone**: noise shaped in the frequency domain on three paths, each with
//!   bins and windows that suit its part of the range (rumble, middle, top);
//! * **movement**: every band's level, on each side, wanders at several
//!   speeds, in patterns that tie neighbouring bands together;
//! * **droplets**: now and then a single one clicks over the roar;
//! * **rain**: single drops, near and far, over a bed of distant ones.
//!
//! The crate is `no_std`, never allocates and never blocks, so `render` is
//! safe on a real-time audio thread and on a microcontroller.
#![cfg_attr(not(test), no_std)]

mod droplets;
mod fft;
mod model;
mod rain;
mod rng;
mod synth;

pub use model::{
    Droplet, Model, Movement, Splash, Tone, BANDS, DROPLETS, FALLS, HIGHS, HIGH_STEP, LOWS,
    LOW_STEP, PATTERNS, SPEEDS, SPEED_HZ, SPLASHES, SPLASH_HZ, WATER,
};
pub use synth::Waterfall;

/// The three sliders, each 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scene {
    /// How far the water falls: more rumble and larger surges.
    pub height: f32,
    /// How far away the listener stands: from open water close by to a soft,
    /// deep roar.
    pub distance: f32,
    /// How much rain falls around the listener.
    pub rain: f32,
}

impl Scene {
    /// As close to the recording as the live waterfall gets.
    pub const DEFAULT: Scene = Scene {
        height: 0.5,
        distance: 1.0,
        rain: 0.0,
    };

    /// Every slider in range; anything that is not a number becomes the default.
    pub fn clamped(self) -> Self {
        let fix = |v: f32, d: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { d };
        Scene {
            height: fix(self.height, Self::DEFAULT.height),
            distance: fix(self.distance, Self::DEFAULT.distance),
            rain: fix(self.rain, Self::DEFAULT.rain),
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::DEFAULT
    }
}

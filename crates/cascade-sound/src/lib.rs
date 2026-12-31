//! The live waterfall.
//!
//! [`Waterfall`] fills buffers with stereo sound for as long as it is asked
//! to. Nothing is recorded and nothing loops: every sample comes from random
//! numbers shaped by a [`Model`], a small table of numbers describing how a
//! waterfall's tone and movement behave.
//!
//! Three layers are summed:
//!
//! * **body** — noise shaped in the frequency domain, one level per band, with
//!   gains that wander at several speeds (surges, gusts);
//! * **splashes** — bands of noise whose loudness jumps at random moments and
//!   dies away, which gives the fast patter a steady hiss lacks;
//! * **drops** — short ringing tones, used mostly by the rain slider.
//!
//! The crate is `no_std`, never allocates and never blocks, so `render` is
//! safe on a real-time audio thread and on a microcontroller.
#![cfg_attr(not(test), no_std)]

mod fft;
mod model;
mod rng;
mod synth;

pub use model::{Model, Splash, BANDS, BAND_HZ, FALLS, SPEEDS, SPEED_HZ, SPLASHES};
pub use synth::Waterfall;

/// The three sliders, each 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scene {
    /// How far the water falls: more rumble and larger surges.
    pub height: f32,
    /// How far away the listener stands: air and spray soften the top end.
    pub distance: f32,
    /// How much rain falls around the listener.
    pub rain: f32,
}

impl Scene {
    /// The waterfall as fitted, with no rain.
    pub const DEFAULT: Scene = Scene {
        height: 0.5,
        distance: 0.5,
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

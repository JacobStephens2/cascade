//! Which waterfall plays, and how the live one is set.
//!
//! Cascade has two sources: the recording, and the live waterfall made by
//! `cascade-sound` as you listen. The core only remembers the choice and the
//! three sliders; a shell turns them into sound.

use serde::{Deserialize, Serialize};

/// Persisted as part of the settings blob and shown in the snapshot as is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Sound {
    /// Play the live waterfall instead of the recording.
    pub live: bool,
    /// The live waterfall's sliders, 0–100.
    pub height: u8,
    pub distance: u8,
    pub rain: u8,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            live: false,
            // The live waterfall at its closest to the recording.
            height: 50,
            distance: 100,
            rain: 0,
        }
    }
}

impl Sound {
    /// The same choice with every slider in range.
    pub fn clamped(self) -> Self {
        Self {
            live: self.live,
            height: self.height.min(100),
            distance: self.distance.min(100),
            rain: self.rain.min(100),
        }
    }
}

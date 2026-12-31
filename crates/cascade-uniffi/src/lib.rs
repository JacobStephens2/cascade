//! Cascade core ↔ Kotlin bridge via UniFFI.
//!
//! The wire shape mirrors what the WASM crate does: every value crosses the
//! boundary as a JSON string. Two reasons:
//!
//! 1. **One source of truth.** The web and Android shells parse the same
//!    JSON; the Rust core does not have to maintain a parallel typed FFI
//!    surface that drifts away from the serde shape.
//! 2. **Coarse boundary.** A single `dispatch(command_json) -> update_json`
//!    is what the architecture brief recommends — fewer FFI calls, less
//!    chatter, easier to test.
//!
//! Persisted-settings IO is the platform's responsibility (the Android shell
//! stores `Effect::PersistSettings.json` in Jetpack DataStore).
//!
//! All errors come back as [`CascadeError`] so Kotlin can `try { … } catch
//! (CascadeException e) { … }` rather than parsing a string.

use std::sync::Mutex;

use cascade_core::{Command, Core};
use thiserror::Error;

uniffi::setup_scaffolding!();

#[derive(Debug, Error, uniffi::Error)]
pub enum CascadeError {
    // Field is named `reason` (not `message`) so that the generated Kotlin
    // exception class doesn't clash with `kotlin.Exception.message`.
    #[error("bad JSON: {reason}")]
    BadJson { reason: String },
    #[error("internal core error: {reason}")]
    Core { reason: String },
}

/// The UniFFI handle. Kotlin holds one of these; every UI event funnels
/// through `dispatch`, and every render reads from `snapshot`.
#[derive(uniffi::Object)]
pub struct CascadeBridge {
    inner: Mutex<Core>,
}

#[uniffi::export]
impl CascadeBridge {
    /// Fresh session with default settings.
    #[uniffi::constructor]
    pub fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            inner: Mutex::new(Core::new()),
        })
    }

    /// Render the current snapshot as JSON.
    pub fn snapshot(&self) -> Result<String, CascadeError> {
        let core = self.inner.lock().expect("core mutex poisoned");
        serde_json::to_string(&core.snapshot()).map_err(|e| CascadeError::Core {
            reason: e.to_string(),
        })
    }

    /// Dispatch a JSON-encoded [`Command`] and return the resulting `Update`
    /// as JSON. Same wire shape as the WASM dispatch — the two shells share
    /// the same TypeScript / Kotlin DTOs (just regenerated per platform).
    pub fn dispatch(&self, command_json: String) -> Result<String, CascadeError> {
        let command: Command =
            serde_json::from_str(&command_json).map_err(|e| CascadeError::BadJson {
                reason: e.to_string(),
            })?;
        let mut core = self.inner.lock().expect("core mutex poisoned");
        let update = core.dispatch(command);
        serde_json::to_string(&update).map_err(|e| CascadeError::Core {
            reason: e.to_string(),
        })
    }
}

// ---------------------------------------------------------------------------
// C ABI for the Windows shell.
//
// UniFFI doesn't ship first-party C# bindings — `uniffi-bindgen-cs` is a
// community tool and lags Mozilla's other generators. Rather than depend on
// it, the Windows C# project loads this DLL via `[DllImport]` and calls a
// hand-rolled coarse C surface. Same wire shape (JSON in, JSON out) as the
// UniFFI-driven shells; same `Core` underneath.
//
// All returned strings are heap-allocated by Rust and **must** be freed by
// calling `cascade_free_string`. All handles must be freed by
// `cascade_free_handle` exactly once.
// ---------------------------------------------------------------------------

mod c_abi {
    use super::*;
    use std::ffi::{CStr, CString};
    use std::os::raw::c_char;
    use std::ptr;
    use std::sync::Mutex;

    pub struct CoreHandle {
        inner: Mutex<Core>,
    }

    fn into_cstr(s: String) -> *mut c_char {
        match CString::new(s) {
            Ok(c) => c.into_raw(),
            Err(_) => ptr::null_mut(),
        }
    }

    #[no_mangle]
    pub extern "C" fn cascade_new() -> *mut CoreHandle {
        Box::into_raw(Box::new(CoreHandle {
            inner: Mutex::new(Core::new()),
        }))
    }

    /// # Safety
    /// `handle` must come from `cascade_new` and not have been freed.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_snapshot(handle: *mut CoreHandle) -> *mut c_char {
        if handle.is_null() {
            return ptr::null_mut();
        }
        let handle = &*handle;
        let core = handle.inner.lock().expect("core mutex poisoned");
        match serde_json::to_string(&core.snapshot()) {
            Ok(s) => into_cstr(s),
            Err(_) => ptr::null_mut(),
        }
    }

    /// Dispatch a JSON-encoded command and return the JSON-encoded `Update`.
    /// Returns `NULL` if the command JSON is unparseable; check via the
    /// non-null contract.
    ///
    /// # Safety
    /// `handle` and `command_json` must be non-null and valid.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_dispatch(
        handle: *mut CoreHandle,
        command_json: *const c_char,
    ) -> *mut c_char {
        if handle.is_null() || command_json.is_null() {
            return ptr::null_mut();
        }
        let json = match CStr::from_ptr(command_json).to_str() {
            Ok(s) => s,
            Err(_) => return ptr::null_mut(),
        };
        let command: Command = match serde_json::from_str(json) {
            Ok(c) => c,
            Err(_) => return ptr::null_mut(),
        };
        let handle = &*handle;
        let mut core = handle.inner.lock().expect("core mutex poisoned");
        let update = core.dispatch(command);
        match serde_json::to_string(&update) {
            Ok(s) => into_cstr(s),
            Err(_) => ptr::null_mut(),
        }
    }

    /// # Safety
    /// `s` must be a pointer previously returned by `cascade_snapshot` or
    /// `cascade_dispatch`. Calling this twice on the same pointer is UB.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_free_string(s: *mut c_char) {
        if !s.is_null() {
            drop(CString::from_raw(s));
        }
    }

    /// # Safety
    /// `handle` must be a pointer previously returned by `cascade_new`. Calling
    /// this twice on the same handle is UB.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_free_handle(handle: *mut CoreHandle) {
        if !handle.is_null() {
            drop(Box::from_raw(handle));
        }
    }
}

// ---------------------------------------------------------------------------
// C ABI for the live waterfall, used by every native shell.
//
// Sound is made on the platform's audio thread, so this skips UniFFI and its
// allocations: `cascade_sound_render` neither allocates nor locks. The caller
// keeps one handle to one thread at a time; `cascade_sound_set_scene` is the
// exception and may be called from any thread while another renders.
// ---------------------------------------------------------------------------

mod sound_abi {
    use cascade_sound::{Scene, Waterfall};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    pub struct SoundHandle {
        waterfall: Waterfall,
        /// The sliders as last set, as `f32` bits; read before each render.
        scene: [AtomicU32; 3],
    }

    /// A new waterfall at `sample_rate`. The same seed gives the same sound,
    /// so pass something different each time.
    #[no_mangle]
    pub extern "C" fn cascade_sound_new(sample_rate: f32, seed: u64) -> *mut SoundHandle {
        let s = Scene::DEFAULT;
        Box::into_raw(Box::new(SoundHandle {
            waterfall: Waterfall::new(sample_rate, seed),
            scene: [s.height, s.distance, s.rain].map(|v| AtomicU32::new(v.to_bits())),
        }))
    }

    /// Set the sliders, each 0.0–1.0.
    ///
    /// # Safety
    /// `handle` must come from `cascade_sound_new` and not have been freed.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_sound_set_scene(
        handle: *const SoundHandle,
        height: f32,
        distance: f32,
        rain: f32,
    ) {
        if handle.is_null() {
            return;
        }
        // Only the atomics are touched, never the whole struct, because the
        // audio thread may hold the rest.
        let scene = &*std::ptr::addr_of!((*handle).scene);
        for (slot, v) in scene.iter().zip([height, distance, rain]) {
            slot.store(v.to_bits(), Relaxed);
        }
    }

    /// Write the next `frames` frames to `out`: left and right in turn, so
    /// `out` must hold `2 * frames` floats.
    ///
    /// # Safety
    /// `handle` must be live and rendered by one thread at a time; `out` must
    /// be valid for writing `2 * frames` floats.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_sound_render(
        handle: *mut SoundHandle,
        out: *mut f32,
        frames: usize,
    ) {
        if handle.is_null() || out.is_null() {
            return;
        }
        let scene = &*std::ptr::addr_of!((*handle).scene);
        let [height, distance, rain] = [0, 1, 2].map(|i| f32::from_bits(scene[i].load(Relaxed)));
        let waterfall = &mut *std::ptr::addr_of_mut!((*handle).waterfall);
        waterfall.set_scene(Scene {
            height,
            distance,
            rain,
        });
        waterfall.render_interleaved(std::slice::from_raw_parts_mut(out, 2 * frames));
    }

    /// # Safety
    /// `handle` must come from `cascade_sound_new`, be freed once, and not be
    /// rendering.
    #[no_mangle]
    pub unsafe extern "C" fn cascade_sound_free(handle: *mut SoundHandle) {
        if !handle.is_null() {
            drop(Box::from_raw(handle));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_play_emits_start_playback() {
        let bridge = CascadeBridge::new();
        let update_json = bridge.dispatch(r#"{"type":"play"}"#.to_string()).unwrap();
        assert!(update_json.contains(r#""type":"startPlayback""#));
        assert!(update_json.contains(r#""gain":"#));
    }

    #[test]
    fn c_abi_round_trip() {
        use std::ffi::{CStr, CString};

        unsafe {
            let handle = c_abi::cascade_new();
            assert!(!handle.is_null());

            let snap = c_abi::cascade_snapshot(handle);
            assert!(!snap.is_null());
            let snap_str = CStr::from_ptr(snap).to_str().unwrap();
            assert!(snap_str.contains(r#""isPlaying":false"#));
            c_abi::cascade_free_string(snap);

            let cmd = CString::new(r#"{"type":"play"}"#).unwrap();
            let upd = c_abi::cascade_dispatch(handle, cmd.as_ptr());
            assert!(!upd.is_null());
            let upd_str = CStr::from_ptr(upd).to_str().unwrap();
            assert!(upd_str.contains(r#""type":"startPlayback""#));
            c_abi::cascade_free_string(upd);

            c_abi::cascade_free_handle(handle);
        }
    }

    #[test]
    fn sound_abi_renders_stereo() {
        unsafe {
            let handle = sound_abi::cascade_sound_new(48_000.0, 7);
            sound_abi::cascade_sound_set_scene(handle, 0.7, 0.2, 0.5);
            let mut out = vec![0.0f32; 9_600];
            sound_abi::cascade_sound_render(handle, out.as_mut_ptr(), 4_800);
            sound_abi::cascade_sound_free(handle);
            assert!(out.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            assert!(out.iter().step_by(2).any(|v| v.abs() > 0.001));
            assert!(out.iter().skip(1).step_by(2).any(|v| v.abs() > 0.001));
        }
    }
}

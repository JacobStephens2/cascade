//! `cascade-sound` for a web AudioWorklet.
//!
//! A worklet has no `fetch` and no `TextDecoder`, so this exports plain
//! functions over one static engine instead of going through wasm-bindgen.
//! One module instance is one waterfall.
#![cfg_attr(target_arch = "wasm32", no_std)]
#![cfg(target_arch = "wasm32")]

use cascade_sound::{Scene, Waterfall};
use core::ptr::addr_of_mut;

/// Largest block one `render` call fills, per side.
const MAX: usize = 1024;
static mut ENGINE: Option<Waterfall> = None;
static mut OUT: [[f32; MAX]; 2] = [[0.0; MAX]; 2];

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// (Re)start the waterfall at a sample rate. Two 32-bit halves of a seed.
#[no_mangle]
pub extern "C" fn start(rate: f32, seed_low: u32, seed_high: u32) {
    let seed = (seed_high as u64) << 32 | seed_low as u64;
    // SAFETY: wasm32 without threads; nothing else holds a reference.
    unsafe { *addr_of_mut!(ENGINE) = Some(Waterfall::new(rate, seed)) }
}

#[no_mangle]
pub extern "C" fn scene(height: f32, distance: f32, rain: f32) {
    // SAFETY: as in `start`.
    if let Some(w) = unsafe { (*addr_of_mut!(ENGINE)).as_mut() } {
        w.set_scene(Scene {
            height,
            distance,
            rain,
        });
    }
}

/// Address of the left buffer; the right one follows after 1024 samples.
#[no_mangle]
pub extern "C" fn output() -> *const f32 {
    addr_of_mut!(OUT) as *const f32
}

/// Fill the output buffers with `frames` samples a side (at most 1024).
#[no_mangle]
pub extern "C" fn render(frames: usize) {
    let n = frames.min(MAX);
    // SAFETY: as in `start`.
    unsafe {
        let out = &mut *addr_of_mut!(OUT);
        let (l, r) = out.split_at_mut(1);
        if let Some(w) = (*addr_of_mut!(ENGINE)).as_mut() {
            w.render(&mut l[0][..n], &mut r[0][..n]);
        }
    }
}

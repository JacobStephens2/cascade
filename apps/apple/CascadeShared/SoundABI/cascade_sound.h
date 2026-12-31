// The live waterfall's C interface, written by hand to match `sound_abi` in
// crates/cascade-uniffi/src/lib.rs. The functions are in libcascade_uniffi.a,
// but UniFFI's generated header leaves them out: a UniFFI call may allocate,
// which the audio thread must not.
#pragma once

#include <stddef.h>
#include <stdint.h>

typedef struct CascadeSound CascadeSound;

/// A new waterfall at `sample_rate` (8000-192000). The same seed gives the
/// same sound.
CascadeSound *_Nonnull cascade_sound_new(float sample_rate, uint64_t seed);

/// Set the sliders, each 0-1. Safe from any thread, even while rendering.
void cascade_sound_set_scene(const CascadeSound *_Nonnull handle,
                             float height, float distance, float rain);

/// Write `frames` stereo frames (2 * frames floats, left and right in turn).
/// Never allocates or locks. One thread at a time per handle.
void cascade_sound_render(CascadeSound *_Nonnull handle,
                          float *_Nonnull interleaved, size_t frames);

/// Free once, and never while rendering.
void cascade_sound_free(CascadeSound *_Nonnull handle);

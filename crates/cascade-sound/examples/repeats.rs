//! Look for any repeated stretch in HOURS of output, at any offset.
//! `repeats HOURS SEED [LOOP]`. Exits 1 if one is found. With LOOP, the sound
//! starts over every LOOP seconds, to show that the check catches it.
//!
//! Two passes over the same sound. Exact: wherever the samples themselves say
//! so (about every 4,096 samples), remember a hash of the next 32 samples; a
//! repeat of any stretch longer than a second must hit one. Movement: the
//! loudness of four bands every 20 ms, so that a stretch whose surges and
//! splashes come round again is found even when the noise under them is new.
use cascade_sound::*;
use std::collections::HashSet;

const RATE: usize = 48_000;
const STEP: usize = RATE / 50;
/// Ten seconds of movement.
const SPAN: usize = 500;

fn main() {
    let num = |i: usize, d: f64| {
        std::env::args()
            .nth(i)
            .map_or(d, |v| v.parse().expect("a number"))
    };
    let (hours, seed) = (num(1, 1.0), num(2, 1.0) as u64);
    let restart = (num(3, 0.0) * 50.0) as usize;
    let mut w = Waterfall::new(RATE as f32, seed);
    let (mut l, mut r) = ([0f32; STEP], [0f32; STEP]);
    let mut seen = HashSet::new();
    let mut exact = 0u32;
    let mut run: Option<(u64, u32)> = None;
    let mut low = [0f32; 3];
    let mut move_db: [Vec<f32>; 4] = Default::default();
    for step in 0..(hours * 3600.0 * 50.0) as usize {
        if restart > 0 && step % restart == 0 {
            w = Waterfall::new(RATE as f32, seed);
        }
        w.render(&mut l, &mut r);
        let mut power = [1e-12f32; 4];
        for (&a, &b) in l.iter().zip(&r) {
            // Band edges near 150 Hz, 1 kHz and 5 kHz.
            for (y, k) in low.iter_mut().zip([0.0196, 0.123, 0.48]) {
                *y += k * (a - *y);
            }
            for (p, v) in
                power
                    .iter_mut()
                    .zip([low[0], low[1] - low[0], low[2] - low[1], a - low[2]])
            {
                *p += v * v;
            }
            let bits = (u64::from(a.to_bits()) << 32) | u64::from(b.to_bits());
            let mixed = (bits ^ (bits >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            run = match run {
                Some((h, 0)) => {
                    exact += u32::from(!seen.insert(h));
                    None
                }
                Some((h, n)) => Some((
                    (h.rotate_left(7) ^ mixed).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                    n - 1,
                )),
                None => (mixed >> 52 == 0).then_some((mixed, 32)),
            };
        }
        for (v, p) in move_db.iter_mut().zip(power) {
            v.push(p.ln());
        }
    }
    let (best, at) = closest(&move_db);
    println!(
        "{hours} h, seed {seed}: {} places checked, {exact} exact repeats; \
         most alike 10 s of movement: {best:.3} (1 is a repeat), at {:.0} s and {:.0} s",
        seen.len(),
        at.0 as f32 / 50.0,
        at.1 as f32 / 50.0
    );
    if exact > 0 || best > 0.8 {
        std::process::exit(1);
    }
}

/// The highest correlation between ten-second stretches of movement: a sample
/// of stretches, each against every later one, 20 ms apart.
fn closest(bands: &[Vec<f32>; 4]) -> (f32, (usize, usize)) {
    let len = bands[0].len();
    let mut best = (0.0, (0, 0));
    if len < 3 * SPAN {
        return best;
    }
    // Remove the slow drift, so only movement is compared.
    let flat: Vec<Vec<f32>> = bands
        .iter()
        .map(|b| {
            let mut mean = b[0];
            b.iter()
                .map(|v| {
                    mean += 0.02 * (v - mean);
                    v - mean
                })
                .collect()
        })
        .collect();
    let norm = |i: usize| {
        flat.iter()
            .map(|b| b[i..i + SPAN].iter().map(|v| v * v).sum::<f32>())
            .sum::<f32>()
            .sqrt()
    };
    let probes = 24;
    for p in 0..probes {
        let i = 500 + p * (len / 3) / probes;
        let ni = norm(i);
        for j in (i + SPAN)..(len - SPAN) {
            // A cheap first look at a quarter of the stretch.
            let part = |n: usize| {
                flat.iter()
                    .map(|b| {
                        b[i..i + n]
                            .iter()
                            .zip(&b[j..j + n])
                            .map(|(x, y)| x * y)
                            .sum::<f32>()
                    })
                    .sum::<f32>()
            };
            if part(SPAN / 4) > 0.05 * ni * ni {
                let c = part(SPAN) / (ni * norm(j));
                if c > best.0 {
                    best = (c, (i, j));
                }
            }
        }
    }
    best
}

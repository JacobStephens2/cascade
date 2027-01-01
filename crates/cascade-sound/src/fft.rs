use libm::{cosf, logf, sinf, sqrtf};

/// Points in every frame.
pub const N: usize = 256;
const LENGTHS: usize = 2048;
const TURNS: usize = 1024;
/// Butterflies of the three passes that multiply: 4 + 16 + 64.
const TWIDDLES: usize = 84;

/// Inverse complex FFT of [`N`] points, unscaled, four at a time. Its tables
/// also serve the window and random numbers.
pub struct Fft {
    swap: [u8; N],
    /// Cosine and sine of one, two and three steps.
    twiddle: [[f32; 6]; TWIDDLES],
    window: [f32; N],
    /// Evenly likely lengths of a pair of normal numbers, and half a circle
    /// of directions.
    length: [f32; LENGTHS],
    turn: [[f32; 2]; TURNS],
}

impl Fft {
    pub fn new() -> Self {
        let mut f = Fft {
            swap: [0; N],
            twiddle: [[0.0; 6]; TWIDDLES],
            window: [0.0; N],
            length: [0.0; LENGTHS],
            turn: [[0.0; 2]; TURNS],
        };
        for (i, s) in f.swap.iter_mut().enumerate() {
            *s = ((i & 3) << 6 | (i & 12) << 2 | (i & 48) >> 2 | i >> 6) as u8;
        }
        let tau = core::f32::consts::TAU;
        let (mut at, mut quarter) = (0, 4);
        while quarter < N {
            for k in 0..quarter {
                for m in 0..3 {
                    let a = tau * ((m + 1) * k) as f32 / (4 * quarter) as f32;
                    f.twiddle[at + k][2 * m] = cosf(a);
                    f.twiddle[at + k][2 * m + 1] = sinf(a);
                }
            }
            at += quarter;
            quarter *= 4;
        }
        for (i, w) in f.window.iter_mut().enumerate() {
            *w = 0.5 - 0.5 * cosf(tau * i as f32 / N as f32);
        }
        for (i, r) in f.length.iter_mut().enumerate() {
            let u = (i as f32 + 0.5) / LENGTHS as f32;
            *r = sqrtf(-2.0 * logf(u));
        }
        for (i, t) in f.turn.iter_mut().enumerate() {
            let a = 0.5 * tau * i as f32 / TURNS as f32;
            *t = [cosf(a), sinf(a)];
        }
        f
    }

    /// Two independent normal numbers from one random word: a length and a
    /// direction, both looked up.
    #[inline]
    pub fn normals(&self, word: u32) -> (f32, f32) {
        let r = self.length[(word >> 11) as usize % LENGTHS];
        let r = if word & 1 == 0 { r } else { -r };
        let [c, s] = self.turn[(word >> 22) as usize % TURNS];
        (r * c, r * s)
    }

    /// Add `from` under a raised-cosine window to `to`.
    pub fn add_windowed(&self, from: &[f32; N], to: &mut [f32]) {
        for ((t, x), w) in to.iter_mut().zip(from).zip(&self.window) {
            *t += x * w;
        }
    }

    pub fn inverse(&self, re: &mut [f32; N], im: &mut [f32; N]) {
        for i in 0..N {
            let j = self.swap[i] as usize;
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        // The first pass only turns by quarters: no multiplying.
        for (r, i) in re.chunks_exact_mut(4).zip(im.chunks_exact_mut(4)) {
            let (r0, r1) = (r[0] + r[2], r[0] - r[2]);
            let (r2, r3) = (r[1] + r[3], r[1] - r[3]);
            let (i0, i1) = (i[0] + i[2], i[0] - i[2]);
            let (i2, i3) = (i[1] + i[3], i[1] - i[3]);
            (r[0], r[1], r[2], r[3]) = (r0 + r2, r1 - i3, r0 - r2, r1 + i3);
            (i[0], i[1], i[2], i[3]) = (i0 + i2, i1 + r3, i0 - i2, i1 - r3);
        }
        let (mut at, mut q) = (0, 4);
        while q < N {
            let twiddle = &self.twiddle[at..at + q];
            for (re, im) in re.chunks_exact_mut(4 * q).zip(im.chunks_exact_mut(4 * q)) {
                let (ra, re) = re.split_at_mut(q);
                let (rb, re) = re.split_at_mut(q);
                let (rc, rd) = re.split_at_mut(q);
                let (ia, im) = im.split_at_mut(q);
                let (ib, im) = im.split_at_mut(q);
                let (ic, id) = im.split_at_mut(q);
                let (ra, rb, rc, rd) = (&mut ra[..q], &mut rb[..q], &mut rc[..q], &mut rd[..q]);
                let (ia, ib, ic, id) = (&mut ia[..q], &mut ib[..q], &mut ic[..q], &mut id[..q]);
                for (k, t) in twiddle.iter().enumerate() {
                    let (br, bi) = (rb[k] * t[0] - ib[k] * t[1], rb[k] * t[1] + ib[k] * t[0]);
                    let (cr, ci) = (rc[k] * t[2] - ic[k] * t[3], rc[k] * t[3] + ic[k] * t[2]);
                    let (dr, di) = (rd[k] * t[4] - id[k] * t[5], rd[k] * t[5] + id[k] * t[4]);
                    let (r0, r1) = (ra[k] + cr, ra[k] - cr);
                    let (i0, i1) = (ia[k] + ci, ia[k] - ci);
                    let (r2, r3) = (br + dr, br - dr);
                    let (i2, i3) = (bi + di, bi - di);
                    (ra[k], rb[k], rc[k], rd[k]) = (r0 + r2, r1 - i3, r0 - r2, r1 + i3);
                    (ia[k], ib[k], ic[k], id[k]) = (i0 + i2, i1 + r3, i0 - i2, i1 - r3);
                }
            }
            at += q;
            q *= 4;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_plain_sum() {
        let fft = Fft::new();
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        for k in 0..N {
            (re[k], im[k]) = fft.normals((k as u32 + 1).wrapping_mul(0x9E37_79B9));
        }
        let (from_re, from_im) = (re, im);
        fft.inverse(&mut re, &mut im);
        for t in 0..N {
            let (mut r, mut i) = (0.0, 0.0);
            for k in 0..N {
                let (s, c) = (std::f64::consts::TAU * (k * t % N) as f64 / N as f64).sin_cos();
                let (x, y) = (from_re[k] as f64, from_im[k] as f64);
                r += x * c - y * s;
                i += x * s + y * c;
            }
            assert!((r - re[t] as f64).abs() < 1e-3, "{t}: {r} {}", re[t]);
            assert!((i - im[t] as f64).abs() < 1e-3, "{t}: {i} {}", im[t]);
        }
    }
}

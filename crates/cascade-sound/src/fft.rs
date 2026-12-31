use libm::{cosf, sinf};

pub const N: usize = 2048;

/// In-place inverse complex FFT of fixed size [`N`], unscaled.
pub struct Fft {
    cos: [f32; N / 2],
    sin: [f32; N / 2],
}

impl Fft {
    pub fn new() -> Self {
        let mut f = Fft {
            cos: [0.0; N / 2],
            sin: [0.0; N / 2],
        };
        for i in 0..N / 2 {
            let a = core::f32::consts::TAU * i as f32 / N as f32;
            f.cos[i] = cosf(a);
            f.sin[i] = sinf(a);
        }
        f
    }

    pub fn inverse(&self, re: &mut [f32; N], im: &mut [f32; N]) {
        let bits = N.trailing_zeros();
        for i in 0..N {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut half = 1;
        while half < N {
            let step = N / (2 * half);
            let mut start = 0;
            while start < N {
                for k in 0..half {
                    let (c, s) = (self.cos[k * step], self.sin[k * step]);
                    let (a, b) = (start + k, start + k + half);
                    let tr = re[b] * c - im[b] * s;
                    let ti = re[b] * s + im[b] * c;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
                start += 2 * half;
            }
            half *= 2;
        }
    }
}

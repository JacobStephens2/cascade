/// xoshiro128++: small, fast, and with a period no listener will reach.
#[derive(Clone)]
pub struct Rng([u32; 4]);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // SplitMix64 spreads nearby seeds apart.
        let mut z = seed;
        let mut next = || {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^ (x >> 31)
        };
        let (a, b) = (next(), next());
        Rng([a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32 | 1])
    }

    #[inline]
    pub fn u32(&mut self) -> u32 {
        let s = &mut self.0;
        let r = s[0].wrapping_add(s[3]).rotate_left(7).wrapping_add(s[0]);
        let t = s[1] << 9;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(11);
        r
    }

    /// Uniform in 0..1.
    #[inline]
    pub fn unit(&mut self) -> f32 {
        (self.u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// Uniform with mean 0 and variance 1.
    #[inline]
    pub fn flat(&mut self) -> f32 {
        (self.u32() as i32) as f32 * (1.732_050_8 / 2_147_483_648.0)
    }

    /// Close to normal, mean 0 and variance 1 (sum of four 16-bit uniforms).
    #[inline]
    pub fn normal(&mut self) -> f32 {
        let (a, b) = (self.u32(), self.u32());
        let s = (a & 0xFFFF) + (a >> 16) + (b & 0xFFFF) + (b >> 16);
        (s as f32 - 131_070.0) * (1.732_050_8 / 65_536.0)
    }
}

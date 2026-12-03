//! Deterministic RNG (xorshift64*). The whole simulation is reproducible from a
//! single seed, which makes neuro-evolution fitness evaluation stable.

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng { state: seed };
        if r.state == 0 {
            r.state = 0x9E37_79B9_7F4A_7C15;
        }
        // warm up
        for _ in 0..4 {
            r.next_u64();
        }
        r
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform float in [0, 1).
    #[inline]
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / 16_777_216.0
    }

    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    #[inline]
    pub fn int(&mut self, n: u32) -> u32 {
        (self.next_u64() % n as u64) as u32
    }

    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    /// Standard normal via Box-Muller (clamped).
    pub fn gaussian(&mut self) -> f32 {
        let u1 = (self.f32()).max(1e-6);
        let u2 = self.f32();
        let g = (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
        g.clamp(-4.0, 4.0)
    }
}

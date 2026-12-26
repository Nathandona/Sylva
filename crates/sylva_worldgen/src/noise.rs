/// Deterministic hash of a lattice point, in 0..1.
pub fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ (z as u32).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 16)).wrapping_mul(2_246_822_519);
    ((h ^ (h >> 13)) & 0xff_ffff) as f32 / 16_777_216.0
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth 2D value noise in 0..1.
pub fn value(x: f32, z: f32, seed: i32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (u, v) = (smoothstep(0.0, 1.0, x - ix), smoothstep(0.0, 1.0, z - iz));
    let h = |dx: i32, dz: i32| hash(ix as i32 + dx, seed, iz as i32 + dz);
    lerp(
        lerp(h(0, 0), h(1, 0), u),
        lerp(h(0, 1), h(1, 1), u),
        v,
    )
}

/// Three octaves of value noise in 0..1.
pub fn fbm(x: f32, z: f32, seed: i32) -> f32 {
    value(x, z, seed) * 0.57
        + value(x * 2.03 + 11.0, z * 2.03, seed + 1) * 0.29
        + value(x * 4.1, z * 4.1 + 7.0, seed + 2) * 0.14
}

/// Small deterministic generator. The same seed always grows the same tree.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(2_654_435_769) | 1)
    }

    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }

    pub fn index(&mut self, len: usize) -> usize {
        ((self.unit() * len as f32) as usize).min(len - 1)
    }

    pub fn angle(&mut self) -> f32 {
        self.range(0.0, std::f32::consts::TAU)
    }
}

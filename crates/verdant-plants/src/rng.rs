//! Deterministic random numbers and tileable noise. Everything a plant is built from comes
//! from here, so the same seed always gives the same plant on every machine.

use glam::{Vec2, Vec3};

/// Small, fast, seedable generator (SplitMix64).
#[derive(Clone, Debug, PartialEq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut rng = Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03);
        rng.next_u64();
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in `[a, b)`.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }

    /// `v` scaled by a random factor in `[1 - amount, 1 + amount)`.
    pub fn vary(&mut self, v: f32, amount: f32) -> f32 {
        v * (1.0 + self.signed() * amount)
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    /// Uniform integer in `[0, n)`.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as u32
        }
    }

    /// An independent generator; drawing from it does not disturb this one's sequence,
    /// so adding leaves to a branch does not reshuffle the rest of the tree.
    pub fn fork(&mut self) -> Rng {
        Rng::new(self.next_u64())
    }

    /// A random unit vector.
    pub fn unit_vec3(&mut self) -> Vec3 {
        let z = self.signed();
        let a = self.f32() * std::f32::consts::TAU;
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * a.cos(), z, r * a.sin())
    }
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x85EB_CA6B)
        ^ (y as u32).wrapping_mul(0xC2B2_AE35)
        ^ seed.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// `v` within a period of `n` cells. Most are already, and a division costs more than the
/// look.
fn wrap(v: i32, n: i32) -> i32 {
    if v >= 0 && v < n {
        v
    } else {
        v.rem_euclid(n.max(1))
    }
}

/// What [`noise`] is at the corner `p` of its cells, a point of whole numbers.
pub fn noise_corner(p: Vec2, period: (i32, i32), seed: u32) -> f32 {
    hash(wrap(p.x as i32, period.0), wrap(p.y as i32, period.1), seed)
}

/// Smooth value noise in `[0, 1]` that repeats every `period` cells on each axis.
pub fn noise(p: Vec2, period: (i32, i32), seed: u32) -> f32 {
    let xi = p.x.floor();
    let yi = p.y.floor();
    let fx = p.x - xi;
    let fy = p.y - yi;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let (x0, y0) = (wrap(xi as i32, period.0), wrap(yi as i32, period.1));
    let (x1, y1) = (wrap(xi as i32 + 1, period.0), wrap(yi as i32 + 1, period.1));
    let a = hash(x0, y0, seed);
    let b = hash(x1, y0, seed);
    let c = hash(x0, y1, seed);
    let d = hash(x1, y1, seed);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

/// Fractal noise in `[0, 1]`; `uv` in `[0, 1)` tiles seamlessly. `freq` is the number of
/// cells across the tile at the first octave.
pub fn fbm(uv: Vec2, freq: (i32, i32), octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut total = 0.0;
    let mut f = freq;
    for o in 0..octaves {
        let p = Vec2::new(uv.x * f.0 as f32, uv.y * f.1 as f32);
        sum += amp * noise(p, f, seed.wrapping_add(o * 131));
        total += amp;
        amp *= 0.5;
        f = (f.0 * 2, f.1 * 2);
    }
    sum / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_of_the_noise_is_what_the_noise_is_there() {
        for seed in [0, 7, 4_000_000_000] {
            for period in [(1, 1), (6, 9), (64, 3)] {
                for (x, y) in (-9..80).flat_map(|x| (-9..12).map(move |y| (x, y))) {
                    let p = Vec2::new(x as f32, y as f32);
                    assert_eq!(
                        noise_corner(p, period, seed).to_bits(),
                        noise(p, period, seed).to_bits(),
                        "{p} in {period:?}"
                    );
                }
            }
        }
    }
}

//! # ex06 — Array-of-Structs vs Struct-of-Arrays
//!
//! **Difficulty:** ★★
//!
//! **Goal:** convert a particle system from AoS (`Vec<Particle>`) to SoA (one `Vec` per field)
//! and implement the two hot operations on it. In SoA, `step` streams through exactly the bytes
//! it needs (positions and velocities), every cache line it loads is 100% useful, and the
//! loops are trivially auto-vectorizable.
//!
//! ```text
//! AoS: [x y z vx vy vz m a|x y z vx vy vz m a|...]   one 32-byte Particle after another
//!                                                    step() touches 24 of every 32 bytes
//! SoA: x:  [x x x x x x x x ...]
//!      vx: [vx vx vx vx ...]                         step() reads x,vx,... contiguously:
//!      ...                                           4 f32 per 16-byte SIMD register
//! ```
//!
//! **Concepts:** data-oriented design, cache-line utilisation, `iter_mut().zip()`, auto-
//! vectorization, keeping parallel arrays in sync (one `len`, one invariant).
//!
//! **Hints (progressive):**
//! 1. `from_aos`: `with_capacity(ps.len())` for every field, then push field by field.
//! 2. `step`: zip `x.iter_mut()` with `vx.iter()` and `alive.iter()`; repeat for y and z. Three
//!    simple loops vectorize better than one loop doing everything. Zipped iterators have no
//!    bounds checks. Inside, *always* store: `*p = if a { *p + v * dt } else { *p }`. A
//!    conditional store (`if a { *p += v * dt }`) blocks vectorization; on an M-series Mac that
//!    one change is worth ~3x for this loop. Benchmark both!
//! 3. `kinetic_energy`: sum `0.5 * m * (vx² + vy² + vz²)` over alive particles, in index order so
//!    the floating-point result equals the AoS version.
//!
//! **Run:** `cargo test -p m13-exercises ex06`

/// AoS element. 7 × f32 + bool = 29 bytes of data, padded to 32.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Particle {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub mass: f32,
    pub alive: bool,
}

/// Provided AoS version: advance alive particles by `vel * dt`.
pub fn step_aos(ps: &mut [Particle], dt: f32) {
    for p in ps.iter_mut().filter(|p| p.alive) {
        for k in 0..3 {
            p.pos[k] += p.vel[k] * dt;
        }
    }
}

/// Provided AoS version: total kinetic energy of alive particles.
pub fn kinetic_energy_aos(ps: &[Particle]) -> f32 {
    ps.iter()
        .filter(|p| p.alive)
        .map(|p| 0.5 * p.mass * (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2]))
        .sum()
}

/// SoA: invariant — all eight Vecs always have the same length.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Particles {
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub z: Vec<f32>,
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    pub vz: Vec<f32>,
    pub mass: Vec<f32>,
    pub alive: Vec<bool>,
}

impl Particles {
    pub fn from_aos(ps: &[Particle]) -> Self {
        let n = ps.len();
        let mut s = Self {
            x: Vec::with_capacity(n),
            y: Vec::with_capacity(n),
            z: Vec::with_capacity(n),
            vx: Vec::with_capacity(n),
            vy: Vec::with_capacity(n),
            vz: Vec::with_capacity(n),
            mass: Vec::with_capacity(n),
            alive: Vec::with_capacity(n),
        };
        for p in ps {
            s.push(*p);
        }
        s
    }

    /// The only way to add a particle, so the equal-length invariant cannot be broken.
    pub fn push(&mut self, p: Particle) {
        self.x.push(p.pos[0]);
        self.y.push(p.pos[1]);
        self.z.push(p.pos[2]);
        self.vx.push(p.vel[0]);
        self.vy.push(p.vel[1]);
        self.vz.push(p.vel[2]);
        self.mass.push(p.mass);
        self.alive.push(p.alive);
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    /// Gather element `i` back into a `Particle`.
    pub fn get(&self, i: usize) -> Particle {
        Particle {
            pos: [self.x[i], self.y[i], self.z[i]],
            vel: [self.vx[i], self.vy[i], self.vz[i]],
            mass: self.mass[i],
            alive: self.alive[i],
        }
    }

    pub fn to_aos(&self) -> Vec<Particle> {
        (0..self.len()).map(|i| self.get(i)).collect()
    }

    /// Same semantics as [`step_aos`].
    pub fn step(&mut self, dt: f32) {
        // One tight loop per axis: each reads two contiguous f32 streams + the alive mask and
        // writes one. No bounds checks (zip), simple enough for LLVM to vectorize with a select.
        fn axis(pos: &mut [f32], vel: &[f32], alive: &[bool], dt: f32) {
            for ((p, v), &a) in pos.iter_mut().zip(vel).zip(alive) {
                // Write unconditionally, *select* the value. `if a { *p += .. }` would be a
                // conditional store, which NEON cannot vectorize (no masked stores).
                let moved = *p + v * dt;
                *p = if a { moved } else { *p };
            }
        }
        axis(&mut self.x, &self.vx, &self.alive, dt);
        axis(&mut self.y, &self.vy, &self.alive, dt);
        axis(&mut self.z, &self.vz, &self.alive, dt);
    }

    /// Same value as [`kinetic_energy_aos`] (same summation order).
    pub fn kinetic_energy(&self) -> f32 {
        self.vx
            .iter()
            .zip(&self.vy)
            .zip(&self.vz)
            .zip(&self.mass)
            .zip(&self.alive)
            .filter(|&(_, &a)| a)
            .map(|((((vx, vy), vz), m), _)| 0.5 * m * (vx * vx + vy * vy + vz * vz))
            .sum()
    }
}

// Alternative approaches:
// - Drop `alive` entirely: keep alive particles in [0, n_alive) and swap-remove dead ones to the
//   end. Then the loops have no branch at all ("partition by state" beats "flag per item").
// - Hybrid "AoSoA": blocks of 8 particles per field, so one block = a few cache lines and a
//   SIMD register's worth of each field.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_util::Lcg;
    use std::mem::size_of;

    fn sample(n: usize) -> Vec<Particle> {
        let mut rng = Lcg(42);
        let mut f = || (rng.below(2000) as f32 - 1000.0) / 100.0;
        (0..n)
            .map(|i| Particle {
                pos: [f(), f(), f()],
                vel: [f(), f(), f()],
                mass: 1.0 + (i % 5) as f32,
                alive: i % 7 != 3,
            })
            .collect()
    }

    #[test]
    fn particle_is_32_bytes() {
        assert_eq!(size_of::<Particle>(), 32);
    }

    #[test]
    fn round_trip() {
        let ps = sample(100);
        let soa = Particles::from_aos(&ps);
        assert_eq!(soa.len(), 100);
        assert!(!soa.is_empty());
        assert_eq!(soa.to_aos(), ps);
        assert_eq!(soa.get(10), ps[10]);
    }

    #[test]
    fn empty() {
        let soa = Particles::from_aos(&[]);
        assert!(soa.is_empty());
        assert_eq!(soa.kinetic_energy(), 0.0);
        assert_eq!(soa, Particles::default());
    }

    #[test]
    fn step_matches_aos_bit_for_bit() {
        let mut ps = sample(257);
        let mut soa = Particles::from_aos(&ps);
        for _ in 0..10 {
            step_aos(&mut ps, 0.016);
            soa.step(0.016);
        }
        assert_eq!(soa.to_aos(), ps);
    }

    #[test]
    fn dead_particles_do_not_move() {
        let p = Particle {
            pos: [1.0, 2.0, 3.0],
            vel: [10.0, 10.0, 10.0],
            mass: 1.0,
            alive: false,
        };
        let mut soa = Particles::from_aos(&[p]);
        soa.step(1.0);
        assert_eq!(soa.get(0), p);
    }

    #[test]
    fn energy_matches_aos() {
        let ps = sample(1000);
        let soa = Particles::from_aos(&ps);
        assert_eq!(soa.kinetic_energy(), kinetic_energy_aos(&ps));
        let one = Particle {
            pos: [0.0; 3],
            vel: [1.0, 2.0, 2.0],
            mass: 2.0,
            alive: true,
        };
        assert_eq!(Particles::from_aos(&[one]).kinetic_energy(), 9.0);
    }

    #[test]
    #[ignore]
    fn bench_soa() {
        use crate::bench_util::bench;
        let mut ps = sample(1_000_000);
        let mut soa = Particles::from_aos(&ps);
        bench("ex06 step_aos (1M)", 30, || step_aos(&mut ps, 0.016));
        bench("ex06 step SoA (1M)", 30, || soa.step(0.016));
        bench("ex06 energy_aos (1M)", 30, || kinetic_energy_aos(&ps));
        bench("ex06 energy SoA (1M)", 30, || soa.kinetic_energy());
    }
}

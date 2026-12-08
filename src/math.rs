//! Small vector and matrix helpers. Matrices are column-major like raylib's.

use raylib_sys::Matrix;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-6 {
            self * (1.0 / l)
        } else {
            V3::ZERO
        }
    }
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn floor_i(self) -> (i32, i32, i32) {
        (self.x.floor() as i32, self.y.floor() as i32, self.z.floor() as i32)
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self + (o - self) * t
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

/// A 4×4 matrix, column-major: `m[col * 4 + row]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M4(pub [f32; 16]);

impl M4 {
    pub const ID: M4 = M4([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]);

    pub fn perspective(fovy_deg: f32, aspect: f32, near: f32, far: f32) -> M4 {
        let f = 1.0 / (fovy_deg.to_radians() * 0.5).tan();
        let mut m = [0.0; 16];
        m[0] = f / aspect;
        m[5] = f;
        m[10] = (far + near) / (near - far);
        m[11] = -1.0;
        m[14] = 2.0 * far * near / (near - far);
        M4(m)
    }

    pub fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> M4 {
        let mut m = M4::ID.0;
        m[0] = 2.0 / (r - l);
        m[5] = 2.0 / (t - b);
        m[10] = -2.0 / (f - n);
        m[12] = -(r + l) / (r - l);
        m[13] = -(t + b) / (t - b);
        m[14] = -(f + n) / (f - n);
        M4(m)
    }

    /// A camera at the origin looking along `fwd` with `up`.
    pub fn look_dir(fwd: V3, up: V3) -> M4 {
        let f = fwd.norm();
        let s = f.cross(up).norm();
        let u = s.cross(f);
        M4([s.x, u.x, -f.x, 0., s.y, u.y, -f.y, 0., s.z, u.z, -f.z, 0., 0., 0., 0., 1.])
    }

    pub fn translate(t: V3) -> M4 {
        let mut m = M4::ID.0;
        m[12] = t.x;
        m[13] = t.y;
        m[14] = t.z;
        M4(m)
    }

    pub fn scale(s: V3) -> M4 {
        let mut m = M4::ID.0;
        m[0] = s.x;
        m[5] = s.y;
        m[10] = s.z;
        M4(m)
    }

    pub fn rot_y(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        M4([c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., 0., 0., 0., 1.])
    }

    pub fn rot_x(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        M4([1., 0., 0., 0., 0., c, s, 0., 0., -s, c, 0., 0., 0., 0., 1.])
    }

    pub fn rot_z(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        M4([c, s, 0., 0., -s, c, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.])
    }

    pub fn mul(&self, o: &M4) -> M4 {
        let (a, b) = (&self.0, &o.0);
        let mut m = [0.0; 16];
        for c in 0..4 {
            for r in 0..4 {
                m[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
            }
        }
        M4(m)
    }

    pub fn transform(&self, p: V3) -> V3 {
        let m = &self.0;
        v3(
            m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12],
            m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13],
            m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14],
        )
    }

    pub fn to_raylib(&self) -> Matrix {
        let m = &self.0;
        Matrix {
            m0: m[0],
            m1: m[1],
            m2: m[2],
            m3: m[3],
            m4: m[4],
            m5: m[5],
            m6: m[6],
            m7: m[7],
            m8: m[8],
            m9: m[9],
            m10: m[10],
            m11: m[11],
            m12: m[12],
            m13: m[13],
            m14: m[14],
            m15: m[15],
        }
    }

    /// The six clip planes (a, b, c, d) of a view-projection matrix, normalized.
    pub fn frustum(&self) -> [[f32; 4]; 6] {
        let m = &self.0;
        let row = |r: usize| [m[r], m[4 + r], m[8 + r], m[12 + r]];
        let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
        let mut p = [[0.0; 4]; 6];
        for i in 0..4 {
            p[0][i] = r3[i] + r0[i];
            p[1][i] = r3[i] - r0[i];
            p[2][i] = r3[i] + r1[i];
            p[3][i] = r3[i] - r1[i];
            p[4][i] = r3[i] + r2[i];
            p[5][i] = r3[i] - r2[i];
        }
        for q in &mut p {
            let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            for v in q.iter_mut() {
                *v /= l;
            }
        }
        p
    }
}

/// Whether the box `lo..hi` is at least partly inside the planes.
pub fn box_visible(planes: &[[f32; 4]; 6], lo: V3, hi: V3) -> bool {
    for p in planes {
        let x = if p[0] >= 0.0 { hi.x } else { lo.x };
        let y = if p[1] >= 0.0 { hi.y } else { lo.y };
        let z = if p[2] >= 0.0 { hi.z } else { lo.z };
        if p[0] * x + p[1] * y + p[2] * z + p[3] < 0.0 {
            return false;
        }
    }
    true
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn smooth(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Moves `a` toward `b` by at most `step`.
pub fn approach(a: f32, b: f32, step: f32) -> f32 {
    if a < b {
        (a + step).min(b)
    } else {
        (a - step).max(b)
    }
}

/// The shortest signed difference between two angles in radians.
pub fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d
}

/// A small fast deterministic random generator (xorshift64*).
#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// A float in `0..1`.
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// An integer in `0..n`.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            ((self.next() >> 32) % n as u64) as u32
        }
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
}

/// Mixes integers into a well-spread 64-bit hash.
pub fn hash(a: u64, b: u64) -> u64 {
    let mut h = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^= h >> 33;
    h
}

pub fn hash3(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    hash(hash(hash(seed, x as u32 as u64), y as u32 as u64), z as u32 as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_identity_and_translate() {
        let t = M4::translate(v3(1.0, 2.0, 3.0));
        assert_eq!(t.mul(&M4::ID), t);
        assert_eq!(t.transform(V3::ZERO), v3(1.0, 2.0, 3.0));
    }

    #[test]
    fn frustum_sees_what_is_ahead() {
        let vp = M4::perspective(70.0, 4.0 / 3.0, 0.1, 100.0).mul(&M4::look_dir(v3(0.0, 0.0, -1.0), v3(0.0, 1.0, 0.0)));
        let f = vp.frustum();
        assert!(box_visible(&f, v3(-1.0, -1.0, -11.0), v3(1.0, 1.0, -9.0)));
        assert!(!box_visible(&f, v3(-1.0, -1.0, 9.0), v3(1.0, 1.0, 11.0)));
    }
}

//! 3D maths, easing, angles and the camera (see math3d.js).

use std::f64::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

pub const COS_P: f64 = 0.904751663219963; // the camera looks down at 0.44 radians
pub const SIN_P: f64 = 0.42593946506599967;

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn ease_in_out_cubic(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
}

pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub fn ease_out_back(t: f64) -> f64 {
    let c = 1.70158;
    let x = t.clamp(0.0, 1.0) - 1.0;
    1.0 + (c + 1.0) * x.powi(3) + c * x.powi(2)
}

pub fn wrap_angle(a: f64) -> f64 {
    (a + PI).rem_euclid(TAU) - PI
}

pub fn lerp_angle(a: f64, b: f64, t: f64) -> f64 {
    a + wrap_angle(b - a) * t
}

#[derive(Clone, Copy, Default, Debug)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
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

impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}

impl V3 {
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn unit(self) -> V3 {
        let len = self.dot(self).sqrt();
        self * (1.0 / if len == 0.0 { 1.0 } else { len })
    }
    pub fn lerp(self, o: V3, t: f64) -> V3 {
        self + (o - self) * t
    }
    /// Rolls: positive tilts the right side down.
    pub fn rot_x(self, a: f64) -> V3 {
        let (s, c) = a.sin_cos();
        v3(self.x, self.y * c - self.z * s, self.y * s + self.z * c)
    }
    /// Pitches: positive lifts the nose.
    pub fn rot_z(self, a: f64) -> V3 {
        let (s, c) = a.sin_cos();
        v3(self.x * c - self.y * s, self.x * s + self.y * c, self.z)
    }
    /// Turns on the floor.
    pub fn rot_y(self, a: f64) -> V3 {
        let (s, c) = a.sin_cos();
        v3(self.x * c - self.z * s, self.y, self.x * s + self.z * c)
    }
    /// How near the viewer it is, or for a direction how far it points at the viewer.
    pub fn depth(self) -> f64 {
        self.z * COS_P + self.y * SIN_P
    }
}

/// A point on screen. `z` is its depth: higher is nearer and drawn later.
#[derive(Clone, Copy, Default, Debug)]
pub struct P {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub fn project(p: V3, x: f64, y: f64, scale: f64) -> P {
    P { x: x + p.x * scale, y: y + (-p.y * COS_P + p.z * SIN_P) * scale, z: p.depth() }
}

/// A direction as seen from the front, without a place.
pub fn project_dir(p: V3) -> P {
    project(p, 0.0, 0.0, 1.0)
}

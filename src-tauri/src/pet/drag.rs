//! Dragging: the pet is towed along behind the pointer with its front paws hooked over it. The heading follows the path of
//! the drag (measured over distance, so hand jitter can't twitch it) and swings round on a spring, while the body trails a
//! little more the faster it is pulled, stretching out its arms (see updateDrag in overlay.js).

use super::clips::{cycle_length, Clip, Options};
use super::math::{lerp, wrap_angle, COS_P, SIN_P};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The body that is towed: where it is, how fast, which way it faces and how far it is in its step.
pub struct Body<'a> {
    pub x: &'a mut f64,
    pub y: &'a mut f64,
    pub vx: &'a mut f64,
    pub vy: &'a mut f64,
    pub yaw: &'a mut f64,
    pub phase: &'a mut f64,
}

pub struct Grip {
    pub chasing: bool, // the pointer is too far away to hold on to
    pub holding: bool, // got hold of it at least once
    pub opts: Options,
    x: f64,
    y: f64,
    pointer: (f64, f64),
    vx: f64,
    vy: f64,
    path: (f64, f64),
    spin: f64,
    rump: (f64, f64), // smoothed velocity of the hindquarters, for foot placement
}

/// The camera flattens downward reach. When heading up, it hangs back so the body doesn't cover the pointer.
fn flat(yaw: f64) -> f64 {
    0.87 - 0.39 * yaw.sin()
}

impl Grip {
    pub fn new(body: &Body, pointer: (f64, f64), scale: f64) -> Self {
        let (hold, memory) = (34.0 * scale, 46.0 * scale);
        let (sin, cos) = body.yaw.sin_cos();
        Self {
            chasing: false,
            holding: false,
            opts: Options::default(),
            x: *body.x + cos * hold,
            y: *body.y + sin * hold * flat(*body.yaw),
            pointer,
            vx: 0.0,
            vy: 0.0,
            path: (cos * memory, sin * memory * 0.75),
            spin: 0.0,
            rump: (0.0, 0.0),
        }
    }

    /// `size` is pixels per rig unit. Returns whether it just got hold of it.
    pub fn step(&mut self, dt: f64, body: Body, pointer: (f64, f64), scale: f64, size: f64) -> bool {
        let hold = 34.0 * scale; // arm's length from the body to the paws
        let memory = 46.0 * scale; // how much recent travel decides the heading
        let (px, py) = pointer;

        // Follow the pointer's smoothed velocity, plus a gentle pull back toward it
        let (mx, my) = (px - self.pointer.0, py - self.pointer.1);
        self.pointer = pointer;
        let track = 1.0 - (-16.0 * dt).exp();
        self.vx = lerp(self.vx, mx / dt, track);
        self.vy = lerp(self.vy, my / dt, track);
        let mut pull = self.vx.hypot(self.vy);
        if pull > 1600.0 {
            self.vx *= 1600.0 / pull;
            self.vy *= 1600.0 / pull;
            pull = 1600.0;
        }
        let trail = 13.0 * scale / (pull + 320.0);
        let (off_x, off_y) = (px - self.vx * trail - self.x, py - self.vy * trail - self.y);
        let off = off_x.hypot(off_y);
        let fix = if off > 0.01 { (off * track).min(1250.0 * dt) / off } else { 0.0 };
        self.x += self.vx * dt + off_x * fix;
        self.y += self.vy * dt + off_y * fix;
        self.chasing = off > if self.chasing { 20.0 } else { 44.0 } * scale; // too far to hold on: run to catch up first
        let got_it = !self.chasing && !self.holding;
        self.holding |= got_it;
        // When the pointer stops dead, stop with it rather than coasting past
        if !self.chasing && pull > 1.0 {
            let past = ((self.x - px) * self.vx + (self.y - py) * self.vy) / pull - 5.0 * scale;
            if past > 0.0 {
                self.x -= self.vx / pull * past;
                self.y -= self.vy / pull * past;
            }
        }

        let keep = (-mx.hypot(my) / memory).exp();
        self.path = (self.path.0 * keep + mx, self.path.1 * keep + my);
        let aim = if self.chasing { (px - *body.x, py - *body.y) } else { self.path };
        let before = *body.yaw;
        let mut turn = 0.0;
        if aim.0.hypot(aim.1) > 10.0 * scale {
            let down = if aim.1 < 0.0 { 0.95 } else { 0.55 };
            turn = wrap_angle((aim.1 / down).atan2(aim.0) - before);
            // On an about-turn, swing round through the front so you see its face rather than its back
            if turn.abs() > 2.2 && wrap_angle(FRAC_PI_2 - before) * turn < 0.0 {
                turn -= turn.signum() * TAU;
            }
        }
        let h = dt.min(1.0 / 30.0); // keeps the spring steady through slow frames
        self.spin = (self.spin + (turn * 150.0 - self.spin * 20.0) * h).clamp(-9.5, 9.5);
        *body.yaw = wrap_angle(before + self.spin * h);

        let yaw = *body.yaw;
        let (sin, cos) = yaw.sin_cos();
        let (from_x, from_y) = (*body.x, *body.y);
        let rump = 9.0 * size;
        let rump_was = (from_x - before.cos() * rump, from_y - before.sin() * rump * SIN_P);
        *body.x = self.x - cos * hold;
        *body.y = self.y - sin * hold * flat(yaw);
        let follow = 1.0 - (-30.0 * dt).exp();
        *body.vx = lerp(*body.vx, (*body.x - from_x) / dt, follow);
        *body.vy = lerp(*body.vy, (*body.y - from_y) / dt, follow);
        let settle = 1.0 - (-26.0 * dt).exp();
        self.rump.0 = lerp(self.rump.0, (*body.x - cos * rump - rump_was.0) / dt, settle);
        self.rump.1 = lerp(self.rump.1, (*body.y - sin * rump * SIN_P - rump_was.1) / dt, settle);
        if self.chasing {
            return got_it;
        }

        // Hind paws step whichever way the rump is really going: forward, sideways round a turn, or backward
        let (floor_x, floor_z) = (self.rump.0 / size, self.rump.1 * 1.5 / size);
        let pace = floor_x.hypot(floor_z);
        let energy = (pace / 300.0).clamp(0.0, 1.0);
        let step = if pace > 1.0 {
            ((floor_x * cos + floor_z * sin) / pace, (floor_z * cos - floor_x * sin) / pace)
        } else {
            (1.0, 0.0)
        };
        *body.phase = (*body.phase + (pace / cycle_length(Clip::Drag, energy)).min(5.5) * dt) % 1.0;

        // Place the paws on the real pointer, raising them when it is up-screen
        let (dx, dy) = ((px - *body.x) / size, (py - *body.y) / size);
        let reach = (dx * cos + dy / flat(yaw) * sin).clamp(21.0, 34.0);
        let grip_y = (reach * sin * SIN_P - dy) / COS_P;
        self.opts = Options { energy, stride: 1.0, reach, grip_y, turn: self.spin / 8.0, step };
        got_it
    }
}

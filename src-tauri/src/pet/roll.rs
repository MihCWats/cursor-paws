//! The scroll somersault. The pet tucks into a ball with its weight at the bottom, like a roly-poly toy: a small scroll rocks
//! it, a bigger one carries it over the top, and it always comes to rest on its feet (see roll.js).

use super::clips::{evaluate, Clip, Options};
use super::math::{lerp, smoothstep};
use super::skeleton::{build, Mood, Pose, BL, FL};
use super::skins::skin;
use std::f64::consts::{PI, TAU};

const WEIGHT: f64 = 30.0; // how strongly it is pulled back upright; going over the top takes a spin of 2 * sqrt(WEIGHT)
const NOTCH: f64 = 5.2; // spin (rad/s) that one notch of the wheel adds
const TOP_SPIN: f64 = 21.0;

pub struct Roll {
    pub active: bool,
    pub tuck: f64, // 0 = on its feet, 1 = curled into a ball
    pub spin: f64, // rad/s
    pub landed: u32, // how many whole turns it had done when it got back on its feet
    angle: f64, // how far it has tumbled forward, 0 = upright
    push: f64,  // how far the rolling carries it forward
    press: f64, // squash from the last notch or landing
    press_speed: f64,
    since_notch: f64,
    turns: u32, // whole turns since it last stood
}

impl Default for Roll {
    fn default() -> Self {
        Self {
            active: false,
            tuck: 0.0,
            spin: 0.0,
            landed: 0,
            angle: 0.0,
            push: 0.0,
            press: 0.0,
            press_speed: 0.0,
            since_notch: 1.0,
            turns: 0,
        }
    }
}

/// As in JavaScript, where nothing has no sign.
fn sign(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v.signum() }
}

impl Roll {
    /// Scrolls the pet by `notches` of the wheel: above 0 rolls it forward, below 0 backward. Parts of a notch count too.
    pub fn push(&mut self, notches: f64) {
        let n = notches.clamp(-6.0, 6.0);
        let speed = self.spin * sign(n);
        // Against the roll it brakes hard first; along with it, it gets harder to speed up the faster it goes
        if speed < 0.0 {
            self.spin *= 0.45f64.powf(n.abs().min(1.0));
        }
        let room = 1.0 - (speed / TOP_SPIN).clamp(0.0, 1.0).powi(2);
        // Once it is tipping, the next notch carries it further, so slow steady scrolling keeps it tumbling
        let tipping = (self.angle.sin() * sign(n)).max(0.0);
        self.spin = (self.spin + n * NOTCH * room * (1.0 + 0.55 * tipping)).clamp(-TOP_SPIN, TOP_SPIN);
        self.press_speed += 1.5 * n.abs().min(1.6) * (0.35 + 0.65 * room);
        self.since_notch = 0.0;
        self.active = true;
    }

    /// How hard it is rolling: up to 1 it only rocks, above 1 it goes over the top.
    fn energy(&self) -> f64 {
        (self.spin * self.spin * 0.5 + WEIGHT * (1.0 - self.angle.cos())) / (2.0 * WEIGHT)
    }

    /// `hurry` brings the pet back on its feet quickly, for when it has something else to do. `pace` is how fast it moves
    /// over the floor (rig units per second), so a ball that travels rolls as fast as it goes.
    pub fn step(&mut self, dt: f64, hurry: bool, pace: f64) {
        if !self.active {
            return;
        }
        self.since_notch += dt;
        let steps = (dt / 0.006).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as usize {
            let e = self.energy();
            // Rolls on freely while you scroll, then loses speed and catches itself when it comes upright
            let tipped = self.angle.abs();
            let drag = match () {
                _ if hurry && tipped < 1.2 => 18.0,
                _ if hurry => 3.0,
                _ if self.since_notch < 0.36 => 1.0,
                _ if e < 1.0 && tipped < 1.1 => 9.0,
                _ => 2.8,
            };
            self.spin += (-WEIGHT * if hurry { 3.0 } else { 1.0 } * self.angle.sin() - drag * self.spin) * h;
            if pace > 40.0 && self.since_notch < 0.5 && !hurry {
                self.spin += ((pace / 12.0).min(TOP_SPIN) - self.spin) * (1.0 - (-8.0 * h).exp());
            }
            // Never hangs upside down. In a hurry it swings back if it has only just tipped, or else whips round to its feet
            let least = match () {
                _ if !hurry => 7.5 * smoothstep(0.2, 0.9, -self.angle.cos()),
                _ if tipped < 1.5 && self.spin.abs() < 10.0 => 0.0,
                _ => 16.0 * smoothstep(1.0, 1.5, tipped),
            };
            if self.spin.abs() < least {
                self.spin = if self.spin < 0.0 { -least } else { least };
            }
            self.angle += self.spin * h;
            if self.angle.abs() > PI {
                self.angle -= sign(self.angle) * TAU;
                self.turns += 1;
            }

            let tuck_to = if hurry { smoothstep(0.5, 1.2, tipped) } else { smoothstep(0.012, 0.15, e) };
            let was_tucked = self.tuck > 0.45;
            self.tuck += (tuck_to - self.tuck) * (1.0 - (if tuck_to > self.tuck { -24.0 } else { -12.0 } * h).exp());
            if was_tucked && self.tuck <= 0.45 {
                self.press_speed += 1.7; // lands on its feet
                self.landed = self.turns;
                self.turns = 0;
            }

            let rocking = 1.0 - smoothstep(0.8, 1.3, e);
            let push_to = (11.0 * (self.spin / 13.0).tanh() + 8.0 * self.angle.sin() * rocking) * self.tuck;
            self.push += (push_to - self.push) * (1.0 - (-13.0 * h).exp());

            self.press_speed += (-420.0 * self.press - 15.0 * self.press_speed) * h;
            self.press = (self.press + self.press_speed * h).clamp(-0.1, 0.17);
        }
        // Not between the tiny steps of a touchpad, so that they add up
        let still = self.tuck < 0.02 && self.press.abs() < 0.004 && self.press_speed.abs() < 0.08;
        if self.since_notch > 0.2 && self.energy() < 0.002 && still {
            *self = Self::default();
        }
    }

    /// Lays the roll over the pose the pet would have without it.
    pub fn pose(&self, base: &Pose, time: f64) -> Pose {
        let w = self.tuck;
        let mut pose = base.lerp(&evaluate(Clip::Roll, 0.0, time, 1.0, Options::default()), w);
        let fast = smoothstep(9.0, 18.0, self.spin.abs()) * w;
        pose.body_pitch = base.body_pitch * (1.0 - w) - self.angle;
        pose.body.x += self.push;
        pose.press = self.press;
        pose.ear_flat = (pose.ear_flat + 0.6 * w * smoothstep(0.1, 0.8, -(self.angle - 0.35).cos())).min(1.0); // folds on the floor
        pose.roll = fast * sign(self.spin);

        // While it only rocks it keeps its head up and its eyes open; going over, it tucks in its chin and closes them
        let rocking = 1.0 - smoothstep(0.75, 1.1, self.energy());
        let look_up = w * rocking;
        pose.head_pitch += look_up * (0.35 + 0.85 * self.angle.clamp(-0.4, 1.2));
        pose.head.x += 2.6 * look_up;
        pose.head.y += 3.4 * look_up;
        pose.tail_tuck *= 1.0 - 0.8 * rocking * smoothstep(1.2, 0.7, self.angle.abs());
        pose.eyes = [0, 1].map(|i| lerp(pose.eyes[i], base.eyes[i], rocking));
        if w < 0.5 || pose.eyes[0] > 0.5 {
            pose.mood = base.mood;
        } else {
            pose.mood = Mood::Happy;
        }

        // Whatever part is lowest touches the floor, so its weight goes up and down as it rolls
        let k = build(&pose, 0.0, 0.0, 0.0, 1.0, skin("marmalade"));
        let parts = [(k.pelvisW, 8.4), (k.midW, 9.2), (k.chestW, 8.4), (k.headW, 10.9), (k.pawW[FL], 3.2), (k.pawW[BL], 3.2)];
        let lowest = parts.iter().map(|(p, r)| p.y - r).fold(f64::MAX, f64::min);
        pose.body.y -= (lowest + 0.4) * smoothstep(0.0, 0.3, w);
        // At speed it hops once a turn
        pose.body.y += 4.2 * fast * (self.angle / 2.0).sin().abs();
        pose
    }
}

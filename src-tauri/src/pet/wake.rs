//! Waking up. Lies over whatever the pet does next, starting from the exact pose it slept in, so it never cuts (see wake.js).

use super::clips::place_paw;
use super::math::{lerp, smoothstep, v3};
use super::skeleton::{Mood, Pose, BL, BR, FL, FR};
use std::f64::consts::TAU;

const HEAD_UP: f64 = 0.3; // seconds until it looks up,
const REACHED: f64 = 0.72; // until it is fully stretched,
const HOLD: f64 = 0.42; // and how long a whole yawn holds it there
const CROUCH: f64 = 0.05;

#[derive(Clone, Copy, PartialEq)]
pub enum How {
    Uncurl,  // it only has to get up
    Stretch, // a gentle wake: lifts its head, a long stretch with a yawn
    Startle, // a sudden one: hops up wide-eyed
}

pub struct Wake {
    pub active: bool,
    pub how: How,
    pub awake: f64, // how much of the body already does what comes next
    from: Pose,     // the pose it slept in
    strength: f64,  // how long the stretch or how high the hop is, 0 to 1
    time: f64,
    rate: f64, // above 1 while it is in a hurry
    landed: bool,
    press: f64, // squash from landing
    press_speed: f64,
}

impl Default for Wake {
    fn default() -> Self {
        Self {
            active: false,
            how: How::Uncurl,
            awake: 1.0,
            from: Pose::default(),
            strength: 0.0,
            time: 0.0,
            rate: 1.0,
            landed: false,
            press: 0.0,
            press_speed: 0.0,
        }
    }
}

impl Wake {
    pub fn start(&mut self, from: &Pose, how: How, strength: f64) {
        *self = Self { active: true, how, awake: 0.0, from: from.clone(), strength: strength.clamp(0.0, 1.0), ..Default::default() };
    }

    fn air_time(&self) -> f64 {
        0.13 + 0.12 * self.strength
    }

    /// Too early to do anything else.
    pub fn is_getting_up(&self) -> bool {
        self.active && self.awake < 0.35
    }

    /// `hurry` (0 to 1) cuts a stretch short, because there is a click to answer or a pointer to catch up with.
    pub fn step(&mut self, dt: f64, hurry: f64) {
        if !self.active {
            return;
        }
        let mut calm = true;
        match self.how {
            How::Startle => {
                self.time += dt;
                let lands = CROUCH + self.air_time();
                self.awake = smoothstep(lands - 0.11, lands + 0.05, self.time);
                if !self.landed && self.time >= lands {
                    self.landed = true;
                    self.press_speed += 1.1 + 1.5 * self.strength;
                }
                // The wide eyes stay a moment longer
                calm = self.time > lands + 0.25 + 0.45 * self.strength;
            }
            How::Stretch => {
                self.rate += (1.0 + 3.2 * hurry - self.rate) * (1.0 - (-14.0 * dt).exp());
                if self.time < REACHED {
                    self.strength = self.strength.min((1.0 - hurry).max(self.time / REACHED));
                }
                self.time += dt * self.rate;
                let end = REACHED + HOLD * self.strength;
                self.awake = smoothstep(end, end + 0.34, self.time);
            }
            How::Uncurl => {
                self.time += dt * (1.0 + hurry);
                self.awake = smoothstep(0.0, 0.26, self.time);
            }
        }
        let h = dt / 3.0;
        for _ in 0..3 {
            self.press_speed += (-420.0 * self.press - 17.0 * self.press_speed) * h;
            self.press = (self.press + self.press_speed * h).clamp(-0.08, 0.16);
        }
        if self.awake >= 1.0 && calm && self.press.abs() < 0.004 && self.press_speed.abs() < 0.08 {
            *self = Self::default();
        }
    }

    /// The waking pet over `base`, the pose of whatever it does next.
    pub fn pose(&self, base: &Pose) -> Pose {
        let t = self.time;
        match self.how {
            How::Uncurl => self.from.lerp(base, self.awake),
            How::Startle => {
                let f = ((t - CROUCH) / self.air_time()).clamp(0.0, 1.0);
                let mut pose = self.from.lerp(&startled(), smoothstep(0.0, CROUCH + 0.06, t)).lerp(base, self.awake);
                pose.body.y += 4.0 * f * (1.0 - f) * (4.0 + 8.0 * self.strength);
                pose.zzz *= 1.0 - smoothstep(0.0, 0.05, t);
                pose
            }
            How::Stretch => {
                let end = REACHED + HOLD * self.strength;
                let yawn = self.strength * smoothstep(REACHED - 0.2, REACHED + 0.06, t) * smoothstep(end + 0.12, end - 0.06, t);
                let reach = smoothstep(HEAD_UP - 0.06, REACHED, t) * lerp(0.55, 1.0, self.strength);
                let mut pose = self
                    .from
                    .lerp(&head_up(&self.from), smoothstep(0.0, HEAD_UP, t))
                    .lerp(&stretched(yawn, (t * 46.0).sin() * yawn), reach)
                    .lerp(base, self.awake);
                // Shakes the sleep off as it stands up
                let shake = self.strength * smoothstep(end + 0.1, end + 0.2, t) * smoothstep(end + 0.62, end + 0.3, t);
                pose.head_roll += ((t - end) * TAU * 6.0).sin() * 0.16 * shake;
                pose
            }
        }
    }

    /// The wide eyes and the squash of the landing stay a moment, on top of what it already does again.
    pub fn after(&self, pose: &mut Pose) {
        pose.press = self.press;
        if self.how == How::Startle && pose.mood == Mood::Normal {
            pose.mood = Mood::Wide;
        }
    }
}

/// Still lying down, but with its head up and blinking.
fn head_up(from: &Pose) -> Pose {
    let mut p = from.lerp(&Pose::default(), 0.12);
    p.head.x = -2.0;
    p.head.y = -0.5;
    p.head_pitch = 0.05;
    p.head_roll = if from.head_roll == 0.0 { 0.0 } else { -0.06 * from.head_roll.signum() };
    p.ear_flat = 0.0;
    p.eyes = [0.55; 2];
    p.mood = Mood::Normal;
    p.zzz = 0.0;
    p
}

/// Front paws far out, chest on the floor, rump and tail up.
fn stretched(yawn: f64, shiver: f64) -> Pose {
    let mut p = Pose {
        pelvis_y: 18.2,
        mid_y: 14.6,
        chest_y: 9.6,
        arch: -1.2,
        body: v3(-2.6, shiver * 0.18, 0.0),
        head: v3(1.4, -4.6 + yawn * 1.6, 0.0),
        head_pitch: 0.06 + yawn * 0.34,
        head_roll: shiver * 0.03,
        ear_flat: 0.2 + yawn * 0.35,
        mood: Mood::Happy,
        eyes: [0.0; 2],
        mouth: yawn,
        tail_pitch: 1.22,
        tail_curl_pitch: 0.2,
        tail_wave: 0.12,
        shadow: [1.12, 1.0],
        ..Default::default()
    };
    place_paw(&mut p, FL, 18.6 + shiver * 0.15, 2.8, -4.8);
    place_paw(&mut p, FR, 18.6 - shiver * 0.15, 2.8, 4.8);
    place_paw(&mut p, BL, -9.6, 2.8, -4.7);
    place_paw(&mut p, BR, -9.6, 2.8, 4.7);
    p
}

/// Up in the air with its legs out, back arched and tail like a bottle brush.
fn startled() -> Pose {
    let mut p = Pose {
        arch: 3.4,
        pelvis_y: 17.4,
        chest_y: 18.2,
        head: v3(-1.6, 1.2, 0.0),
        head_pitch: 0.12,
        mood: Mood::Wide,
        ear_twitch: [0.15; 2],
        tail_pitch: 1.38,
        tail_curl_pitch: 0.02,
        tail_wave: 0.05,
        ..Default::default()
    };
    p.legs[FL].paw = v3(11.6, 3.2, -6.8);
    p.legs[FR].paw = v3(11.6, 3.2, 6.8);
    p.legs[BL].paw = v3(-12.2, 3.2, -7.0);
    p.legs[BR].paw = v3(-12.2, 3.2, 7.0);
    p
}

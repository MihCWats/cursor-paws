//! Hiding and coming back. It crouches, wiggles and dashes off the screen. When you call it back it peeks in over the edge
//! (upside down from the top one), looks around, hops in and lands on its feet (see hiding.js).

use super::clips::place_paw;
use super::math::{lerp, smoothstep, v3, COS_P};
use super::skeleton::{Mood, Pose, BL, BR, FL, FR};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const CROUCH: f64 = 0.26; // seconds it gathers itself before the dash
const FRIGHT: f64 = 0.24; // before that, if it was asleep
const IN: f64 = 0.2; // seconds until its head is in,
const LOOK: f64 = 0.42; // it looks around,
const BACK: f64 = 0.12; // ducks,
const JUMP: f64 = 0.25; // and hops in
const HEAD_IN: f64 = 7.0; // how far its feet stay behind the top or bottom edge while it peeks in

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Leave,
    Return,
    Duck, // sent away again while it peeks in
}

/// Where it is, which way it faces, and whether it hangs upside down from its feet.
#[derive(Clone, Copy, Default)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub yaw: f64,
    pub flip: bool,
}

#[derive(Clone)]
pub struct Hiding {
    pub active: bool,
    pub kind: Kind,
    pub edge: Edge,
    pub called_back: bool, // comes straight back once it is gone
    pub heard: bool,       // its dash has made its sound
    pub landed: bool,
    time: f64,
    wait: f64, // seconds before it crouches
    crouch: f64,
    along: f64, // where along that edge it comes in
    side: f64,  // the pointer is to its right (1) or left (-1)
    from: Place, // where it was and how it looked when it ducked
    pose: Pose,
    press: f64, // squash from landing
    press_speed: f64,
}

impl Default for Hiding {
    fn default() -> Self {
        Self {
            active: false,
            kind: Kind::Leave,
            edge: Edge::Top,
            called_back: false,
            heard: false,
            landed: false,
            time: 0.0,
            wait: 0.0,
            crouch: CROUCH,
            along: 0.0,
            side: 1.0,
            from: Place::default(),
            pose: Pose::default(),
            press: 0.0,
            press_speed: 0.0,
        }
    }
}

/// How far a part of coming in is, 0 to 1.
fn part(time: f64, start: f64, length: f64) -> f64 {
    ((time - start) / length).clamp(0.0, 1.0)
}

impl Hiding {
    /// Off it goes. `speed` is how fast it already is (0 to 1), which leaves less time to crouch.
    pub fn leave(&mut self, asleep: bool, speed: f64) {
        *self = Self {
            active: true,
            kind: Kind::Leave,
            wait: if asleep { FRIGHT } else { 0.0 },
            crouch: lerp(CROUCH, 0.1, speed),
            ..Default::default()
        };
    }

    pub fn come_back(&mut self, edge: Edge, along: f64, side: f64) {
        *self = Self { active: true, kind: Kind::Return, edge, along, side, ..Default::default() };
    }

    /// Back behind the edge, if it only had its head in.
    pub fn duck(&mut self, from: Place, pose: &Pose) -> bool {
        if !self.active || self.kind != Kind::Return || self.time >= IN + LOOK + BACK {
            return false;
        }
        (self.kind, self.time, self.from, self.pose) = (Kind::Duck, 0.0, from, pose.clone());
        true
    }

    pub fn is_leaving(&self) -> bool {
        self.active && self.kind == Kind::Leave
    }
    pub fn is_ducking(&self) -> bool {
        self.active && self.kind == Kind::Duck
    }
    pub fn is_dashing(&self) -> bool {
        self.is_leaving() && self.time >= self.wait + self.crouch
    }
    pub fn has_ducked(&self) -> bool {
        self.is_ducking() && self.time >= 0.15
    }

    /// `hurry` (0 to 1) keeps the look around short, because the pointer is already far away.
    pub fn step(&mut self, dt: f64, hurry: f64) {
        if !self.active {
            return;
        }
        let returns = self.kind == Kind::Return;
        self.time += dt * if returns && self.time < IN + LOOK { 1.0 + 1.6 * hurry } else { 1.0 };
        let lands = IN + LOOK + BACK + JUMP;
        if returns && !self.landed && self.time >= lands {
            self.landed = true;
            self.press_speed = if self.edge == Edge::Top { 2.6 } else { 1.7 };
        }
        let h = dt / 3.0;
        for _ in 0..3 {
            self.press_speed += (-420.0 * self.press - 17.0 * self.press_speed) * h;
            self.press = (self.press + self.press_speed * h).clamp(-0.08, 0.17);
        }
        if self.landed && self.time > lands + 0.3 && self.press.abs() < 0.004 && self.press_speed.abs() < 0.08 {
            *self = Self::default();
        }
    }

    /// Where it is while it comes in or ducks, on a screen of w by h. `size` is pixels per rig unit.
    pub fn place(&self, w: f64, h: f64, size: f64) -> Place {
        if self.kind != Kind::Duck {
            return self.place_at(self.time, w, h, size);
        }
        let gone = self.place_at(0.0, w, h, size);
        let t = smoothstep(0.0, 0.15, self.time);
        Place { x: lerp(self.from.x, gone.x, t), y: lerp(self.from.y, gone.y, t), ..self.from }
    }

    fn place_at(&self, time: f64, w: f64, h: f64, size: f64) -> Place {
        let (come, back, jump) = (part(time, 0.0, IN), part(time, IN + LOOK, BACK), part(time, IN + LOOK + BACK, JUMP));
        let out = 1.0 + 2.4 * (come - 1.0).powi(3) + 1.4 * (come - 1.0).powi(2); // a little too far, then it settles
        let across = |room: f64| self.along.min(w - room * size).max(room * size);
        match self.edge {
            // Hangs down head first, then drops in feet first
            Edge::Top if jump > 0.0 => Place { x: across(34.0), y: 64.0 * size, yaw: FRAC_PI_2 - self.side * 0.3, flip: false },
            Edge::Top => Place { x: across(34.0), y: -lerp(46.0, HEAD_IN, out * (1.0 - back)) * size, yaw: FRAC_PI_2, flip: true },
            Edge::Bottom => Place {
                x: across(34.0),
                y: h + lerp(lerp(46.0, HEAD_IN, out) + 9.0 * back, -12.0, jump) * size,
                yaw: FRAC_PI_2 - self.side * 0.2 * jump,
                flip: false,
            },
            Edge::Left | Edge::Right => {
                let y = self.along.min(h - 10.0 * size).max(48.0 * size);
                let x = lerp(lerp(-28.0, 0.0, out) - 5.0 * back, 44.0, jump) * size;
                if self.edge == Edge::Left {
                    Place { x, y, yaw: 0.5, flip: false }
                } else {
                    Place { x: w - x, y, yaw: PI - 0.5, flip: false }
                }
            }
        }
    }

    /// The hiding pet over `base`, the pose of whatever it does next.
    pub fn pose(&self, base: &Pose) -> Pose {
        let t = self.time;
        match self.kind {
            Kind::Duck => self.pose.lerp(&crouched(0.0), 0.4 * smoothstep(0.0, 0.15, t)),
            Kind::Leave => {
                let since = t - self.wait;
                let off = since - self.crouch;
                let low = smoothstep(0.0, self.crouch.min(0.11), since) * (1.0 - smoothstep(0.0, 0.13, off));
                let mut pose = base.lerp(&crouched((since * TAU * 7.5).sin() * smoothstep(0.05, 0.12, since)), low);
                // Takes off in one long leap
                let leap = (off / 0.24).clamp(0.0, 1.0);
                pose.body.y += 5.0 * 4.0 * leap * (1.0 - leap);
                pose.stretch += 0.12 * (PI * leap).sin();
                pose
            }
            Kind::Return => {
                let (back, jump) = (part(t, IN + LOOK, BACK), part(t, IN + LOOK + BACK, JUMP));
                let top = self.edge == Edge::Top;
                let mut pose = self
                    .peeking()
                    .lerp(&crouched(0.0), if top { 0.0 } else { back * 0.8 })
                    .lerp(&leaping(), if top { (jump * 1e3).min(1.0) } else { smoothstep(0.0, 0.35, jump) })
                    .lerp(base, smoothstep(0.0, 0.2, t - (IN + LOOK + BACK + JUMP)));
                if !top {
                    pose.body.y += 4.0 * jump * (1.0 - jump) * if self.edge == Edge::Bottom { 26.0 } else { 13.0 };
                } else if jump > 0.0 {
                    pose.body.y += 70.0 / COS_P * (1.0 - jump * jump);
                    pose.shadow = pose.shadow.map(|wide| wide * lerp(0.2, 1.0, jump * jump));
                }
                pose.press += self.press;
                pose
            }
        }
    }

    /// Head over the edge: first towards the pointer, then at you with a tilt.
    fn peeking(&self) -> Pose {
        let mut p = Pose::default();
        let t = self.time - IN;
        let there = smoothstep(-0.05, 0.08, t);
        let you = smoothstep(0.2, 0.32, t);
        let blink = 1.0 - smoothstep(0.17, 0.22, t) * smoothstep(0.31, 0.25, t);
        p.mood = if t < 0.22 { Mood::Wide } else { Mood::Normal };
        p.eyes = [blink; 2];
        p.ear_twitch[0] = if t > 0.02 && t < 0.1 { ((t - 0.02) * 40.0).sin().max(0.0) * 0.6 } else { 0.0 };
        if matches!(self.edge, Edge::Top | Edge::Bottom) {
            let way = if self.edge == Edge::Top { 1.0 } else { -1.0 };
            p.head_yaw = way * self.side * lerp(0.45 * there, 0.05, you);
            p.head_roll = self.side * 0.2 * you;
            // Its front paws hold on to the edge
            let height = HEAD_IN / COS_P + 3.0;
            place_paw(&mut p, FL, 9.5, height, -9.5);
            place_paw(&mut p, FR, 9.5, height, 9.5);
            p.tail_tuck = 1.0;
        } else {
            let way = if self.edge == Edge::Left { 1.0 } else { -1.0 };
            p.head_yaw = way * lerp(-0.3 * there, 0.42, you);
            p.head_roll = way * 0.18 * you;
            p.head.x = 2.2;
        }
        p
    }
}

/// Chest down, rump up and wiggling, ears back.
fn crouched(wiggle: f64) -> Pose {
    let mut p = Pose {
        pelvis_y: 15.0,
        mid_y: 11.8,
        chest_y: 10.4,
        body: v3(-2.4, 0.0, wiggle * 1.5),
        body_roll: wiggle * 0.06,
        head: v3(1.0, -2.6, 0.0),
        head_pitch: 0.1,
        ear_flat: 0.5,
        tail_pitch: 0.95,
        tail_yaw: wiggle * 0.3,
        tail_curl_pitch: 0.1,
        shadow: [1.08, 1.0],
        ..Default::default()
    };
    place_paw(&mut p, FL, 9.8, 2.8, -4.6);
    place_paw(&mut p, FR, 9.8, 2.8, 4.6);
    place_paw(&mut p, BL, -8.4, 2.8, -4.7);
    place_paw(&mut p, BR, -8.4, 2.8, 4.7);
    p
}

/// In the air with its legs reaching for the floor.
fn leaping() -> Pose {
    let mut p = Pose {
        arch: 1.6,
        head_pitch: -0.08,
        head: v3(0.0, 0.8, 0.0),
        ear_flat: 0.3,
        tail_pitch: 1.3,
        tail_curl_pitch: 0.04,
        ..Default::default()
    };
    p.legs[FL].paw = v3(11.8, 3.4, -5.6);
    p.legs[FR].paw = v3(11.8, 3.4, 5.6);
    p.legs[BL].paw = v3(-10.6, 3.8, -5.8);
    p.legs[BR].paw = v3(-10.6, 3.8, 5.8);
    p
}

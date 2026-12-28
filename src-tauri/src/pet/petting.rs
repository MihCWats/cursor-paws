//! Petting: gentle strokes add up, and the pet stomps its feet happily, faster and with more purring the further you stroke
//! it. When you stop it looks up and asks for more before it lets go (see petting.js).

use super::math::{lerp, smoothstep, v3};
use super::skeleton::{Mood, Pose, BL, BR, FL, FR};
use std::f64::consts::{PI, TAU};

const FULL: f64 = 620.0; // how far you stroke it (in pixels at size 1) until it purrs its best
const HOLDS: f64 = 0.6; // seconds without a stroke before it starts to calm down
const STILL: f64 = 0.18; // seconds without a move that end a stroke
const TURNS: usize = 4; // times it turns back before it counts as petting
const LONGEST: f64 = 1.3; // seconds one stroke may take

/// Where it was, and when.
type Point = (f64, f64, f64);

#[derive(Default)]
struct Axis {
    way: f64,
    far: Option<Point>, // the furthest point in that direction
    turns: Vec<Point>,
}

/// Watches the pointer for petting: a steady rhythm back and forth (or round) over the same spot. Ordinary mouse work turns
/// back all the time too, but not to where it came from, at the same pace, again and again.
pub struct Strokes {
    at: f64,
    turned_at: f64,
    x: Axis,
    y: Axis,
}

impl Default for Strokes {
    fn default() -> Self {
        Self { at: 0.0, turned_at: f64::NEG_INFINITY, x: Axis::default(), y: Axis::default() }
    }
}

impl Strokes {
    /// The pointer is at x, y (in pixels at size 1). Once it is clearly petting, returns the middle of the strokes.
    pub fn feel(&mut self, x: f64, y: f64, now: f64) -> Option<(f64, f64)> {
        if now - self.at > STILL {
            *self = Self::default();
        }
        self.at = now;
        let across = self.x.feel(|p| p.0, (x, y, now));
        let along = self.y.feel(|p| p.1, (x, y, now));
        if across || along {
            self.turned_at = now;
        }
        for (_, axis) in [(across, &self.x), (along, &self.y)].iter().filter(|(turned, _)| *turned) {
            if axis.is_steady() {
                let (a, b) = (axis.turns[axis.turns.len() - 2], axis.turns[axis.turns.len() - 1]);
                return Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
            }
        }
        None
    }

    /// Still going back and forth, and not just moving about.
    pub fn is_stroking(&self, now: f64) -> bool {
        now - self.turned_at < 0.9
    }
}

impl Axis {
    fn feel(&mut self, key: fn(&Point) -> f64, point: Point) -> bool {
        let far = *self.far.get_or_insert(point);
        let moved = key(&point) - key(&far);
        if moved * self.way >= 0.0 {
            if moved != 0.0 {
                self.way = moved.signum();
                self.far = Some(point);
            }
            return false;
        }
        if moved.abs() < 4.0 {
            return false;
        }
        if let Some(last) = self.turns.last() {
            let length = (key(&far) - key(last)).abs();
            if !(11.0..=170.0).contains(&length) || far.2 - last.2 > LONGEST {
                self.turns.clear();
            }
        }
        self.turns.push(far);
        if self.turns.len() > TURNS {
            self.turns.remove(0);
        }
        self.way = moved.signum();
        self.far = Some(point);
        self.turns.len() > 1
    }

    fn is_steady(&self) -> bool {
        if self.turns.len() < TURNS {
            return false;
        }
        let apart = |a: &Point, b: &Point| (b.0 - a.0).hypot(b.1 - a.1);
        let range = |values: Vec<f64>| values.iter().fold((f64::MAX, f64::MIN), |r, v| (r.0.min(*v), r.1.max(*v)));
        let (quickest, slowest) = range(self.turns.windows(2).map(|w| w[1].2 - w[0].2).collect());
        let (shortest, longest) = range(self.turns.windows(2).map(|w| apart(&w[0], &w[1])).collect());
        longest <= shortest * 1.9
            && slowest <= quickest * 1.9
            && self.turns.windows(3).all(|w| apart(&w[0], &w[2]) < longest * 0.45)
    }
}

pub struct Petting {
    pub active: bool,
    pub over: bool, // it lets go
    pub show: f64,  // how much of it is visible, eases in and out
    pub since: f64, // seconds since the last stroke
    pub side: f64,  // the pointer is to its right (1) or left (-1)
    love: f64,      // how happy it is, 0 to 1
    best: f64,      // how happy it was at the last stroke
    asking: f64,    // looks up for more
    x: f64,         // where its head is pushed to on the screen (right and up, -1 to 1), springs after the pointer
    y: f64,
    vx: f64,
    vy: f64,
    beat: f64, // stomping, one turn is a left and a right
}

impl Default for Petting {
    fn default() -> Self {
        Self {
            active: false,
            over: false,
            show: 0.0,
            since: 9.0,
            side: 1.0,
            love: 0.0,
            best: 0.0,
            asking: 0.0,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            beat: 0.0,
        }
    }
}

impl Petting {
    /// The strokes are to the right (`side` 1) or left (-1) of the pet.
    pub fn begin(&mut self, side: f64) {
        if !self.active {
            *self = Self { active: true, side, ..Default::default() };
        }
        self.over = false;
        self.love = self.love.max(0.1);
        self.best = self.love;
        self.since = 0.0;
    }

    pub fn stroke(&mut self, length: f64) {
        if self.active && !self.over {
            self.love = (self.love + length / FULL).min(1.0);
            self.best = self.love;
            self.since = 0.0;
        }
    }

    /// `touch` is the pointer seen from its head, right and up in rig units. As soon as it is not `free` any more (you
    /// left, clicked or scrolled) it lets go.
    pub fn step(&mut self, dt: f64, touch: (f64, f64), free: bool) {
        self.since += dt;
        self.over |= !free;
        if self.over {
            self.love -= 2.5 * dt;
        } else if self.since > HOLDS {
            self.love -= if self.since > 2.0 { 0.9 } else { 0.16 } * dt;
        }
        self.love = self.love.max(0.0);

        let ease = |v: &mut f64, on: bool, up: f64, down: f64| {
            let (to, rate) = if on { (1.0, up) } else { (0.0, down) };
            *v += (to - *v) * (1.0 - (-rate * dt).exp());
        };
        let shown = !self.over && self.love > 0.0;
        ease(&mut self.show, shown, 6.0, 5.0);
        ease(&mut self.asking, shown && self.best > 0.3 && self.since > HOLDS && self.since < 2.1, 9.0, 12.0);
        self.beat += dt * TAU * lerp(1.5, 3.0, self.love);

        let reach = touch.0.hypot(touch.1);
        let reach = if reach == 0.0 { 1.0 } else { reach };
        let pull = (reach / 15.0).tanh() / reach;
        let steps = (dt / 0.01).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as usize {
            self.vx += (150.0 * (touch.0 * pull - self.x) - 15.0 * self.vx) * h;
            self.vy += (150.0 * (touch.1 * pull - self.y) - 15.0 * self.vy) * h;
            self.x += self.vx * h;
            self.y += self.vy * h;
        }
        if self.show < 0.01 && self.love <= 0.0 {
            *self = Self::default();
        }
    }

    /// How strongly it purrs right now, 0 to 1.
    pub fn purring(&self) -> f64 {
        self.show * smoothstep(0.16, 0.85, self.love) * (1.0 - 0.7 * self.asking)
    }

    /// Lies over the pose of whatever it does. `yaw` is the way it faces.
    pub fn pose(&self, base: &Pose, yaw: f64) -> Pose {
        let mut pose = base.clone();
        let w = self.show;
        let calm = 1.0 - self.asking;
        let bliss = w * smoothstep(0.6, 1.0, self.love) * calm;
        let happy = w * calm * lerp(0.6, 1.0, self.love);
        let (left, right) = (stomp(self.beat), stomp(self.beat + PI));
        let sway = (self.beat - 0.5).sin(); // its weight is on the paws that are down

        for (leg, height) in [(FL, 9.0 * left), (BR, 4.0 * left), (FR, 9.0 * right), (BL, 4.0 * right)] {
            pose.legs[leg].paw.y += height * happy;
        }
        let bounce = left.max(right);
        pose.chest_y += (2.6 * bounce - 1.3) * happy;
        pose.mid_y += (2.0 * bounce - 1.0) * happy;
        pose.pelvis_y += (1.5 * bounce - 0.8) * happy + bliss;
        pose.body_roll += 0.07 * sway * happy;

        // Nuzzles a little towards the pointer, nodding along
        let to = v3(self.x, 0.0, -self.y * 0.35).rot_y(-yaw); // seen from the pet
        pose.head.x += to.x * w;
        pose.head.z += to.z * 1.4 * w;
        pose.head.y += (0.8 * bounce - 0.3) * happy;
        pose.head_yaw = lerp(pose.head_yaw, 0.0, w);
        pose.head_roll = lerp(pose.head_roll, 0.1 * self.x * -yaw.sin() - 0.05 * sway * happy, w);
        pose.head_pitch += 0.05 * w + 0.12 * bliss;

        // Tail up and swishing
        pose.tail_pitch = lerp(pose.tail_pitch, 1.08, w);
        pose.tail_curl_pitch = lerp(pose.tail_curl_pitch, 0.22, w);
        pose.tail_wave = lerp(pose.tail_wave, 0.3, w);
        pose.tail_phase = lerp(pose.tail_phase, self.beat * 0.5, w);

        // Eyes shut with joy. Asking for more, it opens them and tilts its head
        let shut = w * smoothstep(0.04, 0.16, self.love) * calm;
        pose.eyes = pose.eyes.map(|open| lerp(open, 0.0, shut));
        if pose.eyes[0] < 0.25 {
            pose.mood = Mood::Happy;
        }
        pose.head_roll += 0.24 * self.side * -yaw.sin() * self.asking * w;
        pose.head_pitch += 0.1 * self.asking * w;
        pose.ear_flat = (pose.ear_flat + 0.2 * bliss - 0.1 * self.asking).clamp(0.0, 1.0);
        pose.purr = self.purring();
        pose
    }
}

/// How far a paw is off the ground, 0 to 1: up for half a turn, and down faster than up.
fn stomp(beat: f64) -> f64 {
    let u = (beat / TAU).rem_euclid(1.0);
    if u < 0.5 { (PI * (u * 2.0).powf(1.5)).sin() } else { 0.0 }
}

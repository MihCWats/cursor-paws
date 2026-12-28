//! What the body does over time (see animations.js).

use super::math::{ease_in_out_cubic, ease_out_back, ease_out_cubic, lerp, smoothstep, v3};
use super::skeleton::{Mood, Pose, BL, BR, FL, FR};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clip {
    Idle,
    Walk,
    Run,
    Sit,
    LieDown,
    Sleep,
    LeftPaw,
    RightPaw,
    BothPaws,
    SpinAndFall,
    Meow,
    Roll,
    Drag,
}

impl Clip {
    /// How long it takes, in seconds.
    pub fn duration(self) -> f64 {
        match self {
            Clip::Idle | Clip::Sit => 4.0,
            Clip::Walk => 0.72,
            Clip::Run => 0.44,
            Clip::LieDown => 2.1,
            Clip::Sleep => 3.6,
            Clip::LeftPaw | Clip::RightPaw => 0.42,
            Clip::BothPaws => 0.52,
            Clip::SpinAndFall => 3.6,
            Clip::Meow => 1.1,
            Clip::Roll => 0.64,
            Clip::Drag => 0.6,
        }
    }
    pub fn is_paw(self) -> bool {
        matches!(self, Clip::LeftPaw | Clip::RightPaw | Clip::BothPaws)
    }
    pub fn is_gait(self) -> bool {
        matches!(self, Clip::Walk | Clip::Run)
    }
}

#[derive(Clone, Copy)]
pub struct Options {
    /// How lively a gait is, from 0 to 1, and what its steps are scaled by
    pub energy: f64,
    pub stride: f64,
    /// How far ahead a paw lands or grips
    pub reach: f64,
    /// How high the grip of a drag is, how much it bends into a turn (-1 to 1), and which way its hind paws step
    pub grip_y: f64,
    pub turn: f64,
    pub step: (f64, f64),
}

impl Default for Options {
    fn default() -> Self {
        Self { energy: 0.7, stride: 1.0, reach: 25.0, grip_y: 0.0, turn: 0.0, step: (1.0, 0.0) }
    }
}

const PAW_Y: f64 = 2.8; // the middle of a paw that rests on the floor

fn smooth(t: f64) -> f64 {
    smoothstep(0.0, 1.0, t)
}
fn pounce(t: f64) -> f64 {
    t * t // accelerates all the way into the floor
}

type Ease = fn(f64) -> f64;

/// Goes from stop to stop: (when, value, how it gets there).
fn track(u: f64, stops: &[(f64, f64, Ease)]) -> f64 {
    if u <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let ((u0, v0, _), (u1, v1, ease)) = (pair[0], pair[1]);
        if u <= u1 {
            return lerp(v0, v1, ease((u - u0) / (u1 - u0)));
        }
    }
    stops[stops.len() - 1].1
}

/// Keeps a paw on a spot of the floor however the body leans, by undoing what `skeleton::build` does to it.
pub fn place_paw(p: &mut Pose, leg: usize, x: f64, y: f64, z: f64) {
    let v = v3(x, y, z).rot_y(-p.body_yaw) - p.body - v3(0.0, 15.5, 0.0);
    let v = v.rot_z(-p.body_pitch).rot_x(-p.body_roll);
    p.legs[leg].paw = v3(v.x / p.stretch, (v.y + 15.5) / p.squash, v.z / (1.0 + (1.0 - p.squash) * 0.32));
}

struct Gait {
    stride: f64,
    duty: f64, // the share of a cycle a paw spends on the floor
    lift: f64,
}

fn gait(clip: Clip, energy: f64) -> Gait {
    if clip == Clip::Drag {
        // Hind paws only: steps shrink to nothing as the pet comes to rest
        let moving = (energy * 5.0).clamp(0.0, 1.0);
        Gait { stride: 7.6 * moving + 5.4 * energy + 0.01, duty: lerp(0.60, 0.42, energy), lift: 3.4 * moving + 2.6 * energy }
    } else if clip == Clip::Run {
        Gait { stride: lerp(12.4, 15.2, energy), duty: 0.34, lift: lerp(5.0, 6.6, energy) }
    } else {
        Gait { stride: lerp(6.4, 9.8, energy), duty: lerp(0.62, 0.54, energy), lift: lerp(3.6, 5.6, energy) }
    }
}

/// The floor one full cycle covers. It sets the pace, so paws never skate.
pub fn cycle_length(clip: Clip, energy: f64) -> f64 {
    let g = gait(clip, energy);
    2.0 * g.stride / g.duty
}

/// Where a paw is in its cycle: ahead, up, and how much it swings.
fn footfall(phase: f64, g: &Gait) -> (f64, f64, f64) {
    let f = phase.rem_euclid(1.0);
    if f < g.duty {
        return (g.stride * (1.0 - 2.0 * f / g.duty), 0.0, 0.0);
    }
    let t = (f - g.duty) / (1.0 - g.duty);
    let arc = (PI * t.powf(0.82)).sin(); // peels off quickly, sets down gently
    (g.stride * (2.0 * smooth(t) - 1.0), arc * g.lift, arc)
}

fn blink(u: f64, center: f64, width: f64) -> f64 {
    let d = (u - center).abs();
    if d > width { 1.0 } else { smoothstep(0.0, width, d) }
}

/// Moves a value part of the way to another.
fn ease(v: &mut f64, to: f64, w: f64) {
    *v = lerp(*v, to, w);
}

fn sit(p: &mut Pose, w: f64, d: f64) {
    ease(&mut p.pelvis_y, 6.8, w);
    ease(&mut p.mid_y, 12.2, w);
    ease(&mut p.chest_y, 18.6, w);
    ease(&mut p.body_pitch, 0.24, w);
    ease(&mut p.head.x, -2.5, w);
    ease(&mut p.head.y, 1.8, w);
    ease(&mut p.head_pitch, -0.18, w);
    for (leg, side) in [(BL, -1.0), (BR, 1.0)] {
        let leg = &mut p.legs[leg];
        leg.paw = leg.paw.lerp(v3(-4.5, 3.0, 6.2 * side), w);
        ease(&mut leg.knee.x, 3.4, w);
        ease(&mut leg.knee.y, 2.5, w);
    }
    for (leg, side) in [(FL, -1.0), (FR, 1.0)] {
        ease(&mut p.legs[leg].paw.x, 7.6, w);
        ease(&mut p.legs[leg].paw.z, 3.4 * side, w);
    }
    ease(&mut p.tail_pitch, 0.14, w);
    ease(&mut p.tail_yaw, 0.55 * d, w);
    ease(&mut p.tail_curl_pitch, 0.12, w);
    ease(&mut p.tail_curl_yaw, 0.22 * d, w);
    ease(&mut p.shadow[0], 0.88, w);
    ease(&mut p.shadow[1], 1.08, w);
}

/// Curls up. A sitting pet melts straight down into this without turning.
fn curl_up(p: &mut Pose, w: f64, breath_phase: f64, d: f64) {
    let breath = breath_phase.sin() * 0.65 * w;
    ease(&mut p.pelvis_y, 6.5, w);
    ease(&mut p.mid_y, 6.8 + breath, w);
    ease(&mut p.chest_y, 7.2 + breath * 0.8, w);
    ease(&mut p.curl, 0.90 * d, w);
    ease(&mut p.body_roll, 0.18 * d, w);
    p.head = p.head.lerp(v3(-3.6, -7.8 + breath * 0.5, 1.6 * d), w);
    ease(&mut p.head_yaw, 0.18 * d, w);
    ease(&mut p.head_pitch, -0.22, w);
    ease(&mut p.head_roll, 0.12 * d, w);
    ease(&mut p.ear_flat, 0.22, w);
    let [f_out, f_in, b_out, b_in] = if d > 0.0 { [FL, FR, BL, BR] } else { [FR, FL, BR, BL] };
    for (leg, x, z) in [(f_out, 6.5, -2.0), (f_in, 4.8, 4.2), (b_out, -6.5, -2.5), (b_in, -5.5, 4.8)] {
        p.legs[leg].paw = p.legs[leg].paw.lerp(v3(x, 2.8, z * d), w);
    }
    ease(&mut p.tail_pitch, -0.05, w);
    ease(&mut p.tail_yaw, 0.85 * d, w);
    ease(&mut p.tail_curl_pitch, 0.01, w);
    ease(&mut p.tail_curl_yaw, 0.42 * d, w);
    ease(&mut p.tail_wave, 0.04, w);
    ease(&mut p.shadow[0], 1.06, w);
    ease(&mut p.shadow[1], 1.24, w);
}

/// The pose `u` (0 to 1) of the way through a clip. `time` runs on, and `d` (1 or -1) is the side it curls up to.
pub fn evaluate(clip: Clip, u: f64, time: f64, d: f64, opts: Options) -> Pose {
    let mut p = Pose { time: if time != 0.0 { time } else { u * clip.duration() }, ..Default::default() };
    let energy = opts.energy.clamp(0.0, 1.0);
    let a = u * TAU;

    match clip {
        Clip::Idle => {
            let breath = (a * 2.0).sin();
            p.mid_y += breath * 0.45;
            p.chest_y += breath * 0.55;
            p.head.y += breath * 0.45;
            p.head_yaw = a.sin() * 0.14;
            p.head_roll = (a * 2.0 + 0.5).sin() * 0.05;
            // A wink, and a blink later on
            p.eyes = [blink(u, 0.72, 0.045), blink(u, 0.20, 0.055).min(blink(u, 0.72, 0.045))];
            p.ear_twitch[0] = if u > 0.55 && u < 0.62 { ((u - 0.55) * 40.0).sin().max(0.0) * 0.65 } else { 0.0 };
            p.tail_pitch = 0.74 + a.sin() * 0.08;
            p.tail_wave = 0.24;
            p.tail_phase = a * 2.0;
        }

        Clip::Walk => {
            let mut g = gait(clip, energy);
            g.stride *= opts.stride;
            // Hips lead and shoulders follow: a relaxed stroll that tightens into a trot as it speeds up
            let lag = lerp(0.32, 0.45, energy);
            let bounce = (a * 2.0 - 0.9).cos();
            let side = (a + 0.35).sin();
            p.body = v3((a * 2.0).sin() * 0.35, lerp(0.35, 0.95, energy) * bounce, side * lerp(0.9, 0.5, energy));
            p.body_roll = side * lerp(0.075, 0.055, energy);
            p.body_pitch = (a * 2.0 + 0.4).sin() * 0.028;
            p.pelvis_y += (a * 2.0 + 0.6).sin() * 0.5;
            p.chest_y -= (a * 2.0 + 0.6).sin() * 0.45;
            // The head stays steadier than the body
            p.head = v3(lerp(0.0, 0.9, energy), -p.body.y * 0.55 + (a * 2.0 - 1.5).sin() * 0.35, -p.body.z * 0.5);
            p.head_roll = -p.body_roll * 0.7;
            p.head_yaw = (a - 0.4).sin() * 0.05;
            p.tail_pitch = lerp(0.92, 0.74, energy) + (a * 2.0 - 0.8).sin() * 0.06;
            p.tail_wave = 0.24;
            p.tail_phase = a;
            for (leg, phase, x, z) in [(FL, u + lag, 8.6, -4.0), (FR, u + lag + 0.5, 8.6, 4.0), (BL, u, -9.2, -4.3), (BR, u + 0.5, -9.2, 4.3)] {
                let (ahead, up, swing) = footfall(phase, &g);
                place_paw(&mut p, leg, x + ahead, PAW_Y + up, z);
                p.legs[leg].knee.x = if x > 0.0 { 0.8 } else { -1.4 } + swing * 1.8;
            }
        }

        Clip::Run => {
            let g = gait(clip, energy);
            // A gallop: hind paws push off, a long leap, front paws catch, then it gathers
            let reach = (a - TAU * 0.45).cos();
            let airborne = 0.5 + 0.5 * (a * 2.0 - TAU * 0.9).cos();
            p.body.y = airborne * lerp(2.6, 4.4, energy) - 0.8;
            p.body_pitch = (a - TAU * 0.36).cos() * lerp(0.10, 0.15, energy);
            p.arch = -reach * 2.0;
            p.stretch = 1.04 + reach * lerp(0.06, 0.10, energy);
            p.squash = 0.97 - reach * 0.045;
            p.head = v3(1.6 + reach * 0.8, -p.body.y * 0.3, 0.0);
            p.head_pitch = -p.body_pitch * 0.8;
            p.ear_flat = lerp(0.24, 0.46, energy);
            p.tail_pitch = lerp(0.34, 0.16, energy) - (a - TAU * 0.5).cos() * 0.14;
            p.tail_curl_pitch = 0.03;
            p.tail_wave = 0.12;
            p.tail_phase = a;
            for (leg, phase, x, z) in [(FL, u + 0.48, 9.0, -3.8), (FR, u + 0.57, 9.0, 3.8), (BL, u, -8.6, -4.0), (BR, u + 0.07, -8.6, 4.0)] {
                let (ahead, up, _) = footfall(phase, &g);
                place_paw(&mut p, leg, x + ahead, PAW_Y + up, z);
            }
        }

        Clip::Sit => {
            sit(&mut p, 1.0, d);
            let breath = (a * 2.0).sin();
            p.chest_y += breath * 0.45;
            p.head.y += breath * 0.35;
            p.head_yaw = a.sin() * 0.16;
            p.head_roll = a.sin() * 0.07;
            p.eyes = [blink(u, 0.38, 0.045); 2];
            p.tail_wave = 0.18;
            p.tail_phase = a * 2.0;
        }

        Clip::LieDown => {
            let w = ease_in_out_cubic(smoothstep(0.04, 0.94, u));
            sit(&mut p, 1.0 - w, d);
            curl_up(&mut p, w, a, d);
            let closed = smoothstep(0.5, 0.88, u);
            p.eyes = [1.0 - closed; 2];
            if closed > 0.65 {
                p.mood = Mood::Sleep;
            }
            p.zzz = smoothstep(0.72, 1.0, u);
        }

        Clip::Sleep => {
            curl_up(&mut p, 1.0, a * 2.0, d);
            p.eyes = [0.0; 2];
            p.mood = Mood::Sleep;
            p.tail_phase = a;
            p.zzz = 1.0;
        }

        Clip::LeftPaw | Clip::RightPaw => {
            // Rears back with the paw by its cheek, pounces onto it, holds the lean and springs upright
            let (paw, other, sgn) = if clip == Clip::LeftPaw { (FL, FR, -1.0) } else { (FR, FL, 1.0) };
            let reach = opts.reach;
            let beat = |wind: f64, hit: f64, hold: f64| {
                track(u, &[(0.0, 0.0, smooth), (0.24, wind, ease_out_cubic), (0.30, wind * 1.08, smooth), (0.43, hit, pounce), (0.61, hold, smooth), (0.96, 0.0, ease_out_back)])
            };
            p.body_pitch = beat(0.32, -0.21, -0.17);
            p.body_roll = beat(-0.11, 0.13, 0.10) * sgn;
            p.body = v3(beat(-2.8, 5.6, 5.0), beat(0.8, -1.8, -1.4), 0.0);
            p.chest_y += beat(0.8, -2.8, -2.2);
            p.squash = 1.0 + beat(0.03, -0.07, -0.03);
            p.stretch = 1.0 + beat(-0.03, 0.07, 0.04);
            p.head.x = beat(-0.6, 1.8, 1.4);
            p.head_pitch = beat(-0.16, 0.10, 0.10);
            p.head_roll = beat(0.10, -0.12, -0.10) * sgn;
            p.ear_flat = track(u, &[(0.0, 0.0, smooth), (0.30, 0.0, smooth), (0.43, 0.42, pounce), (0.85, 0.0, smooth)]);
            p.mood = if u > 0.08 && u < 0.62 { Mood::Wide } else { Mood::Normal };
            p.tail_pitch = 0.80 + beat(-0.22, 0.30, 0.24);
            p.tail_wave = 0.22;
            p.tail_phase = a * 1.2;
            place_paw(&mut p, BL, -9.4, PAW_Y, -4.7);
            place_paw(&mut p, BR, -9.4, PAW_Y, 4.7);
            place_paw(&mut p, other, 8.6, PAW_Y, -4.4 * sgn);
            let x = track(u, &[(0.0, 8.6, smooth), (0.24, 12.5, ease_out_cubic), (0.30, 12.0, smooth), (0.43, reach, pounce), (0.61, reach - 0.6, smooth), (0.88, 8.6, smooth)]);
            let y = track(u, &[(0.0, PAW_Y, smooth), (0.24, 20.0, ease_out_cubic), (0.30, 21.0, smooth), (0.43, PAW_Y, pounce), (0.61, PAW_Y, smooth), (0.74, 4.6, smooth), (0.88, PAW_Y, smooth)]);
            let z = track(u, &[(0.0, 4.4, smooth), (0.24, 6.4, ease_out_cubic), (0.30, 6.4, smooth), (0.43, 1.8, pounce), (0.61, 1.8, smooth), (0.88, 4.4, smooth)]);
            place_paw(&mut p, paw, x, y, sgn * z);
            p.legs[paw].knee = v3(beat(2.6, 0.4, 0.4), beat(-2.2, 0.8, 0.6), 0.3 * sgn);
            p.swat[paw] = track(u, &[(0.0, 0.0, smooth), (0.40, 0.0, smooth), (0.44, 1.0, smooth), (0.54, 0.85, smooth), (0.73, 0.0, smooth)]);
        }

        Clip::BothPaws => {
            // Rears right up with its arms wide, then flops onto both front paws
            let reach = opts.reach;
            let beat = |wind: f64, hit: f64, hold: f64| {
                track(u, &[(0.0, 0.0, smooth), (0.28, wind, ease_out_cubic), (0.35, wind * 1.06, smooth), (0.48, hit, pounce), (0.65, hold, smooth), (0.97, 0.0, ease_out_back)])
            };
            p.body_pitch = beat(0.62, -0.25, -0.20);
            p.body = v3(beat(-3.4, 6.2, 5.4), beat(3.4, -2.2, -1.7), 0.0);
            p.chest_y += beat(1.4, -3.4, -2.6);
            p.squash = 1.0 + beat(0.05, -0.11, -0.05);
            p.stretch = 1.0 + beat(-0.03, 0.09, 0.05);
            p.head.x = beat(-0.8, 1.8, 1.4);
            p.head_pitch = beat(-0.34, 0.14, 0.13);
            p.ear_flat = track(u, &[(0.0, 0.0, smooth), (0.35, 0.0, smooth), (0.48, 0.5, pounce), (0.88, 0.0, smooth)]);
            p.mood = if u > 0.08 && u < 0.66 { Mood::Wide } else { Mood::Normal };
            p.tail_pitch = 0.80 + beat(-0.30, 0.36, 0.28);
            p.tail_wave = 0.24;
            p.tail_phase = a * 1.4;
            place_paw(&mut p, BL, -9.4, PAW_Y, -5.0);
            place_paw(&mut p, BR, -9.4, PAW_Y, 5.0);
            let x = track(u, &[(0.0, 8.6, smooth), (0.28, 10.5, ease_out_cubic), (0.35, 10.0, smooth), (0.48, reach, pounce), (0.65, reach - 0.6, smooth), (0.90, 8.6, smooth)]);
            let y = track(u, &[(0.0, PAW_Y, smooth), (0.28, 25.0, ease_out_cubic), (0.35, 26.5, smooth), (0.48, PAW_Y, pounce), (0.65, PAW_Y, smooth), (0.77, 4.4, smooth), (0.90, PAW_Y, smooth)]);
            let z = track(u, &[(0.0, 4.4, smooth), (0.28, 11.5, ease_out_cubic), (0.35, 12.0, smooth), (0.48, 3.6, pounce), (0.65, 3.6, smooth), (0.90, 4.4, smooth)]);
            for (leg, sgn) in [(FL, -1.0), (FR, 1.0)] {
                place_paw(&mut p, leg, x, y, sgn * z);
                p.legs[leg].knee = v3(beat(1.4, 0.4, 0.4), beat(-1.6, 0.8, 0.6), sgn * (0.3 + beat(2.0, 0.0, 0.0).max(0.0)));
            }
            p.swat = [track(u, &[(0.0, 0.0, smooth), (0.45, 0.0, smooth), (0.49, 1.0, smooth), (0.59, 0.85, smooth), (0.78, 0.0, smooth)]); 2];
        }

        Clip::SpinAndFall => spin_and_fall(&mut p, u),

        Clip::Meow => {
            let open = (smoothstep(0.12, 0.82, u) * PI).sin();
            let puff = (smoothstep(0.05, 0.9, u) * PI).sin();
            p.chest_y += puff * 1.6;
            p.body_pitch = puff * 0.14;
            p.head_pitch = open * 0.28;
            p.head.y = puff * 1.4;
            p.mouth = (open * 1.15).clamp(0.0, 1.0);
            p.mood = if open > 0.35 { Mood::Happy } else { Mood::Normal };
            p.eyes = [1.0 - open * 0.55; 2];
            p.ear_twitch = [puff * 0.25; 2];
            p.tail_pitch = 0.85 + puff * 0.26;
            p.tail_wave = 0.32;
            p.tail_phase = a * 2.5;
            p.meow = (open * 1.35).clamp(0.0, 1.0);
        }

        Clip::Roll => {
            // Curled up into a ball around the pivot, chin on the chest. roll.rs turns it
            p.stretch = 0.7;
            p.pelvis_y = 12.8;
            p.mid_y = 16.6;
            p.chest_y = 14.2;
            p.arch = 2.6;
            p.head = v3(-5.4, -8.6, 0.0);
            p.head_pitch = -0.55;
            p.ear_flat = 0.55;
            p.mood = Mood::Happy;
            p.eyes = [0.0; 2];
            // Front paws under the chin, hind paws tucked in below them
            p.legs[FL].paw = v3(12.0, 5.8, -4.4);
            p.legs[FR].paw = v3(12.0, 5.8, 4.4);
            p.legs[BL].paw = v3(0.5, 4.4, -5.0);
            p.legs[BR].paw = v3(0.5, 4.4, 5.0);
            p.tail_tuck = 1.0;
            p.tail_wave = 0.0;
            p.shadow = [0.78, 0.84];
        }

        Clip::Drag => {
            // Both front paws hooked over the prize at arm's length while the hind legs trot along behind
            let t = p.time;
            let g = gait(clip, energy);
            let moving = (energy * 5.0).clamp(0.0, 1.0);
            let still = 1.0 - moving;
            let turn = opts.turn.clamp(-1.0, 1.0);
            let tug = ((opts.reach - 27.0) / 6.0).clamp(-0.6, 1.0); // arms pulled long as the prize gets away
            let grip_y = opts.grip_y.clamp(PAW_Y + 0.9, 24.0);
            let rear = (grip_y - PAW_Y - 0.9) / 20.0; // rears up to reach a prize held high

            // Alternating steps close up into a two-footed bunny hop at speed
            let hop = smoothstep(0.35, 0.85, energy);
            let (lx, ly, l_swing) = footfall(u, &g);
            let (rx, ry, r_swing) = footfall(u + lerp(0.5, 0.12, hop), &g);
            let push = (ly + ry) * 0.5;
            let sway = (a + 0.4).sin() * moving * (1.0 - hop);
            let breath = (t * 2.6).sin() * still;
            let wiggle = (t * 5.2).sin() * (t * 0.9).sin().max(0.0) * still; // a playful rump shimmy when held still

            p.pelvis_y = 17.0 + push * 0.55 + breath * 0.2;
            p.mid_y = 15.8 + push * 0.2 + breath * 0.35;
            p.chest_y = 15.4 - tug * 0.9 + breath * 0.3;
            p.body = v3(1.2 + tug * 2.4, 0.0, sway * 0.6 + wiggle * 0.8);
            p.body_pitch = -0.07 - tug * 0.06 - push * 0.012 + rear * 0.34;
            p.body_roll = turn * 0.15 + sway * 0.06 + wiggle * 0.05;
            p.curl = turn * 0.5;
            p.stretch = 1.03 + tug * 0.05 + hop * a.sin() * 0.035;
            p.squash = 0.98 - tug * 0.02;

            // Chin up and eyes on the prize
            p.head = v3(-0.6 + tug * 1.2, 1.6 - push * 0.25, 0.0);
            p.head_pitch = 0.08 + push * 0.01 - rear * 0.12;
            p.head_yaw = turn * 0.12;
            p.head_roll = -p.body_roll * 0.6 + (t * 1.3).sin() * 0.07 * still;
            p.ear_flat = 0.30 * energy;
            p.mood = Mood::Wide;

            p.tail_pitch = lerp(1.05, 0.72, energy) + push * 0.02;
            p.tail_yaw = -turn * 0.35;
            p.tail_wave = lerp(0.26, 0.16, energy);
            p.tail_phase = t * lerp(3.2, 7.0, energy);

            let pat = (a * 2.0).sin().max(0.0) * 0.7 * moving;
            place_paw(&mut p, FL, opts.reach, grip_y + pat, -2.7);
            place_paw(&mut p, FR, opts.reach, grip_y + 0.7 * moving - pat, 2.7);
            let (step_x, step_z) = (opts.step.0, opts.step.1 * 0.8); // shorter sideways so the legs don't cross
            place_paw(&mut p, BL, -9.0 + lx * step_x, PAW_Y + ly, -4.6 + lx * step_z);
            place_paw(&mut p, BR, -9.0 + rx * step_x, PAW_Y + ry, 4.6 + rx * step_z);
            p.legs[BL].knee.x = -1.4 + l_swing * 1.8;
            p.legs[BR].knee.x = -1.4 + r_swing * 1.8;
            p.legs[FL].knee.y = -0.8;
            p.legs[FR].knee.y = -0.8;
            p.shadow[0] = 1.12;
        }
    }
    p
}

/// Spins round once, drops on its back with its legs up and stars overhead, then shakes it off.
fn spin_and_fall(p: &mut Pose, u: f64) {
    if u < 0.38 {
        let t = u / 0.38;
        p.body_yaw = ease_in_out_cubic(t) * TAU;
        p.body.y = (t * PI).sin() * 4.8;
        p.body_pitch = -smoothstep(0.72, 1.0, t) * 0.14;
        p.body_roll = smoothstep(0.78, 1.0, t) * 0.38;
        p.pelvis_y = 16.4;
        p.chest_y = 18.0;
        p.ear_flat = 0.25;
        p.mood = if t > 0.28 { Mood::Dizzy } else { Mood::Wide };
        p.legs.iter_mut().for_each(|leg| leg.paw.y += (t * TAU).sin() * 2.0);
        p.tail_pitch = 0.72;
        p.tail_wave = 0.32;
        p.tail_phase = t * TAU * 3.0;
        p.dizzy = smoothstep(0.55, 1.0, t);
    } else if u < 0.80 {
        let t = (u - 0.38) / 0.42;
        // Not quite half a turn, so that blending never takes it the other way round
        let tip = ease_out_back((t * 2.5).clamp(0.0, 1.0));
        p.body_roll = lerp(0.38, 3.05, tip);
        p.body_pitch = lerp(-0.14, -0.25, tip);
        p.body.y = lerp(2.0, 11.2, (t * 2.4).clamp(0.0, 1.0)) + (t * TAU * 2.0).sin() * 0.45;
        p.arch = 1.6;
        p.head = v3(-0.6, -0.5, 0.0);
        let there = (t * 2.6).clamp(0.0, 1.0);
        p.head_yaw = lerp(0.0, -0.40, there);
        p.head_pitch = lerp(0.0, -0.28, there);
        p.head_roll = (t * TAU * 2.0).sin() * 0.08;
        p.ear_flat = 0.28;
        p.mood = Mood::Dizzy;
        let (w1, w2) = (t * TAU * 3.0).sin_cos();
        p.legs[FL].paw = v3(10.6 + w1 * 1.4, 2.0 + w2 * 1.5, -4.0);
        p.legs[FR].paw = v3(10.2 - w1 * 1.4, 2.4 - w2 * 1.5, 4.0);
        p.legs[BL].paw = v3(-9.6 - w1 * 1.4, 1.8 + w2 * 1.5, -4.2);
        p.legs[BR].paw = v3(-9.2 + w1 * 1.4, 2.2 - w2 * 1.5, 4.2);
        p.tail_pitch = -0.18;
        p.tail_curl_pitch = 0.0;
        p.tail_wave = 0.04;
        p.tail_phase = t * TAU * 2.0;
        p.shadow = [1.18, 1.06];
        p.dizzy = 1.0;
    } else {
        let t = (u - 0.80) / 0.20;
        let right = ease_in_out_cubic(t);
        p.body_roll = lerp(3.05, 0.0, right);
        p.body_pitch = lerp(-0.25, 0.0, right);
        p.body.y = lerp(11.2, 0.0, right) + (t * PI).sin() * 5.0;
        p.head_yaw = lerp(-0.40, 0.0, right);
        p.head_pitch = lerp(-0.28, 0.0, right);
        p.head_roll = (t * TAU * 3.0).sin() * 0.22 * (1.0 - t * 0.4);
        p.mood = if t < 0.38 { Mood::Dizzy } else { Mood::Normal };
        p.dizzy = 1.0 - right;
    }
}

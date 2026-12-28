//! The pose and the joints it puts on screen (see skeleton.js).

use super::math::{lerp, lerp_angle, project, project_dir, v3, P, V3};
use super::skins::{Skin, Species};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Normal,
    Happy,
    Sleep,
    Dizzy,
    Wide,
}

#[derive(Clone, Copy)]
pub struct Leg {
    pub paw: V3,
    pub knee: V3, // how far the knee sticks out from the straight line
}

// The order of the legs: front left, front right, back left, back right
pub const FL: usize = 0;
pub const FR: usize = 1;
pub const BL: usize = 2;
pub const BR: usize = 3;

#[derive(Clone)]
pub struct Pose {
    pub body: V3,
    pub body_pitch: f64,
    pub body_roll: f64,
    pub body_yaw: f64,
    pub squash: f64,
    pub stretch: f64,
    pub press: f64, // squashes the whole picture towards the floor, below 0 stretches it up
    pub pelvis_y: f64,
    pub mid_y: f64,
    pub chest_y: f64,
    pub curl: f64,
    pub arch: f64,
    pub head: V3,
    pub head_yaw: f64,
    pub head_pitch: f64,
    pub head_roll: f64,
    pub ear_flat: f64,
    pub ear_twitch: [f64; 2],
    pub legs: [Leg; 4],
    pub tail_pitch: f64,
    pub tail_yaw: f64,
    pub tail_curl_pitch: f64,
    pub tail_curl_yaw: f64,
    pub tail_wave: f64,
    pub tail_phase: f64,
    pub tail_tuck: f64, // 1 = curled up against the rump (somersault)
    pub eyes: [f64; 2],
    pub mood: Mood,
    pub mouth: f64, // how open it is
    pub shadow: [f64; 2], // how wide and deep the shadow on the floor is
    // How strong each effect is
    pub zzz: f64,
    pub meow: f64,
    pub dizzy: f64,
    pub purr: f64,
    pub swat: [f64; 2],
    pub roll: f64, // the speed of a somersault, below 0 when it rolls backward
    pub time: f64,
}

impl Default for Pose {
    /// Standing.
    fn default() -> Self {
        Self {
            body: V3::default(),
            body_pitch: 0.0,
            body_roll: 0.0,
            body_yaw: 0.0,
            squash: 1.0,
            stretch: 1.0,
            press: 0.0,
            pelvis_y: 16.8,
            mid_y: 16.6,
            chest_y: 18.6,
            curl: 0.0,
            arch: 0.0,
            head: V3::default(),
            head_yaw: 0.0,
            head_pitch: 0.0,
            head_roll: 0.0,
            ear_flat: 0.0,
            ear_twitch: [0.0; 2],
            legs: [
                Leg { paw: v3(8.6, 2.8, -4.4), knee: v3(0.6, 0.0, -0.3) },
                Leg { paw: v3(8.6, 2.8, 4.4), knee: v3(0.6, 0.0, 0.3) },
                Leg { paw: v3(-9.4, 2.8, -4.7), knee: v3(-1.3, 0.0, -0.4) },
                Leg { paw: v3(-9.4, 2.8, 4.7), knee: v3(-1.3, 0.0, 0.4) },
            ],
            tail_pitch: 0.78,
            tail_yaw: 0.0,
            tail_curl_pitch: 0.14,
            tail_curl_yaw: 0.0,
            tail_wave: 0.16,
            tail_phase: 0.0,
            tail_tuck: 0.0,
            eyes: [1.0; 2],
            mood: Mood::Normal,
            mouth: 0.0,
            shadow: [1.0; 2],
            zzz: 0.0,
            meow: 0.0,
            dizzy: 0.0,
            purr: 0.0,
            swat: [0.0; 2],
            roll: 0.0,
            time: 0.0,
        }
    }
}

impl Pose {
    pub fn lerp(&self, b: &Pose, t: f64) -> Pose {
        let a = self;
        let two = |a: [f64; 2], b: [f64; 2]| [lerp(a[0], b[0], t), lerp(a[1], b[1], t)];
        Pose {
            body: a.body.lerp(b.body, t),
            body_pitch: lerp_angle(a.body_pitch, b.body_pitch, t),
            body_roll: lerp_angle(a.body_roll, b.body_roll, t),
            body_yaw: lerp_angle(a.body_yaw, b.body_yaw, t),
            squash: lerp(a.squash, b.squash, t),
            stretch: lerp(a.stretch, b.stretch, t),
            press: lerp(a.press, b.press, t),
            pelvis_y: lerp(a.pelvis_y, b.pelvis_y, t),
            mid_y: lerp(a.mid_y, b.mid_y, t),
            chest_y: lerp(a.chest_y, b.chest_y, t),
            curl: lerp(a.curl, b.curl, t),
            arch: lerp(a.arch, b.arch, t),
            head: a.head.lerp(b.head, t),
            head_yaw: lerp(a.head_yaw, b.head_yaw, t),
            head_pitch: lerp(a.head_pitch, b.head_pitch, t),
            head_roll: lerp(a.head_roll, b.head_roll, t),
            ear_flat: lerp(a.ear_flat, b.ear_flat, t),
            ear_twitch: two(a.ear_twitch, b.ear_twitch),
            legs: std::array::from_fn(|i| Leg {
                paw: a.legs[i].paw.lerp(b.legs[i].paw, t),
                knee: a.legs[i].knee.lerp(b.legs[i].knee, t),
            }),
            tail_pitch: lerp(a.tail_pitch, b.tail_pitch, t),
            tail_yaw: lerp(a.tail_yaw, b.tail_yaw, t),
            tail_curl_pitch: lerp(a.tail_curl_pitch, b.tail_curl_pitch, t),
            tail_curl_yaw: lerp(a.tail_curl_yaw, b.tail_curl_yaw, t),
            tail_wave: lerp(a.tail_wave, b.tail_wave, t),
            tail_phase: lerp(a.tail_phase, b.tail_phase, t),
            tail_tuck: lerp(a.tail_tuck, b.tail_tuck, t),
            eyes: two(a.eyes, b.eyes),
            mood: b.mood,
            mouth: lerp(a.mouth, b.mouth, t),
            shadow: two(a.shadow, b.shadow),
            zzz: lerp(a.zzz, b.zzz, t),
            meow: lerp(a.meow, b.meow, t),
            dizzy: lerp(a.dizzy, b.dizzy, t),
            purr: lerp(a.purr, b.purr, t),
            swat: two(a.swat, b.swat),
            roll: lerp(a.roll, b.roll, t),
            time: b.time,
        }
    }
}

pub struct Ear {
    pub b1: P,
    pub b2: P,
    pub tip: P,
    pub bend: P, // where a floppy one folds over
    pub face: P, // which way the inside of a round one points
}

pub struct LegS {
    pub hip: P,
    pub knee: P,
    pub paw: P,
}

/// Where everything is: names in capitals are places in the world, the others on screen.
#[allow(non_snake_case)]
pub struct Skeleton {
    pub pelvisW: V3,
    pub midW: V3,
    pub chestW: V3,
    pub neckW: V3,
    pub headW: V3,
    pub backW: V3, // straight up from the middle of the spine
    pub pelvis: P,
    pub mid: P,
    pub chest: P,
    pub neck: P,
    pub head: P,
    pub crown: P,
    pub ears: [Ear; 2],
    pub legs: [LegS; 4],
    pub pawW: [V3; 4],
    pub tail: Vec<P>,
    pub tail_tipW: V3,
    /// Which way the head points: out of the face, out of the crown, out of the right ear
    pub front: V3,
    pub up: V3,
    pub side: V3,
    /// The same for the face, but shorter the more it is squashed
    pub ahead: V3,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub yaw: f64,
}

const PIVOT: V3 = v3(0.0, 15.5, 0.0);

pub fn build(pose: &Pose, yaw: f64, x: f64, y: f64, scale: f64, skin: &Skin) -> Skeleton {
    let yaw = yaw + pose.body_yaw;
    let bulk = if skin.is_bear() { v3(0.94, 1.04, 1.12) } else { v3(1.0, 1.0, 1.0) };
    let wide = 1.0 + (1.0 - pose.squash) * 0.32;
    let world = |p: V3| {
        let v = v3(p.x * pose.stretch * bulk.x, p.y * pose.squash * bulk.y, p.z * wide * bulk.z) - PIVOT;
        (v.rot_x(pose.body_roll).rot_z(pose.body_pitch) + PIVOT + pose.body).rot_y(yaw)
    };
    let screen = |p: V3| project(p, x, y, scale);

    let curl = pose.curl;
    let pelvis = v3(-9.4, pose.pelvis_y, curl * 3.8);
    let mid = v3(-0.6, pose.mid_y + pose.arch, -curl * 1.4);
    let chest = v3(7.6, pose.chest_y + pose.arch * 0.45, curl * 1.6);
    let neck = v3(10.6, pose.chest_y + 4.8 + pose.arch * 0.2, curl * 3.2);
    let head = v3(12.4 + pose.head.x, pose.chest_y + 10.6 + pose.head.y, curl * 4.8 + pose.head.z);
    let on_head = |p: V3| head + p.rot_x(pose.head_roll).rot_z(pose.head_pitch).rot_y(pose.head_yaw + curl * 0.55);

    let head_w = world(head);
    let axis = |v: V3| world(on_head(v)) - head_w;
    let ahead = axis(v3(10.0, 0.0, 0.0));
    let front = ahead.unit();
    let side = axis(v3(0.0, 0.0, 10.0)).unit();

    // How high, how far out and how far back the tip of an ear is, and how wide its base
    let (mut high, mut out, back, base) = match skin.species {
        Species::Cat => (18.2, 7.4, -1.5, 3.8),
        Species::Fox => (21.0, 8.0, -1.8, 4.0),
        Species::Bunny => (27.5, 5.6, -2.2, 2.8),
        Species::Bear => (12.2, 8.4, -0.4, 3.0),
        Species::Dog => (-4.6, 12.2, -1.2, 2.6),
    };
    let floppy = skin.species == Species::Dog;
    if skin.has_hat() {
        // Under a hat the ears sit further out, either side of it
        out += 3.4;
        high -= 1.6;
    }
    let (low, top) = match () {
        _ if floppy => ((6.8, 7.8), (6.8, 7.8)),
        _ if skin.has_hat() => ((2.6, 10.6), (7.4, 6.4)),
        _ => ((4.2, 9.2), (7.0, 1.8)),
    };
    let flat = pose.ear_flat;
    let ear = |i: usize| {
        let way = if i == 0 { -1.0 } else { 1.0 };
        let twitch = pose.ear_twitch[i];
        let fold = if floppy { 1.5 } else { 5.8 };
        let tip = v3(back - flat * 5.2, high - flat * fold - twitch * 2.2, way * (out + flat * 2.0 + twitch * 1.4));
        let mut tip = world(on_head(tip));
        tip.y = tip.y.max(1.0); // folds on the floor instead of going through it
        Ear {
            b1: screen(world(on_head(v3(-base, low.0, way * low.1)))),
            b2: screen(world(on_head(v3(base, top.0, way * top.1)))),
            tip: screen(tip),
            bend: screen(world(on_head(v3(-0.6, 5.2 + twitch * 1.2, way * (13.4 + flat * 1.2 + twitch * 1.6))))),
            face: project_dir((front + side * (0.55 * way)).unit()),
        }
    };

    let hips = [
        v3(chest.x + 0.4, chest.y - 3.4, chest.z - 4.2),
        v3(chest.x + 0.4, chest.y - 3.4, chest.z + 4.2),
        v3(pelvis.x + 0.5, pelvis.y - 2.6, pelvis.z - 4.5),
        v3(pelvis.x + 0.5, pelvis.y - 2.6, pelvis.z + 4.5),
    ];
    let paw_w = [0, 1, 2, 3].map(|i| world(pose.legs[i].paw));
    let legs = std::array::from_fn(|i| {
        let leg = &pose.legs[i];
        let knee = hips[i].lerp(leg.paw, 0.5) + leg.knee;
        LegS { hip: screen(world(hips[i])), knee: screen(world(knee)), paw: screen(paw_w[i]) }
    });

    let (segments, length) = match skin.species {
        Species::Bunny => (2, 3.0),
        Species::Bear => (2, 2.2),
        Species::Fox => (6, 5.6),
        Species::Dog => (6, 4.6),
        Species::Cat => (6, 5.5),
    };
    let root = v3(pelvis.x - 4.2, pelvis.y + 1.5, pelvis.z);
    let mut at = root;
    let mut pitch = pose.tail_pitch;
    let mut turn = pose.tail_yaw + curl * 0.85;
    let mut tail_tip = world(at);
    let mut tail = vec![screen(tail_tip)];
    for i in 1..=segments {
        let frac = i as f64 / segments as f64;
        pitch += pose.tail_curl_pitch;
        turn += pose.tail_curl_yaw + (pose.tail_phase - frac * 2.0).sin() * pose.tail_wave * frac;
        at = at + v3(-pitch.cos() * turn.cos(), pitch.sin(), pitch.cos() * turn.sin()) * length;
        at.y = at.y.max(2.6);
        // In a somersault it curls up against the rump
        tail_tip = world(if pose.tail_tuck > 0.01 { at.lerp(root, pose.tail_tuck * 0.92) } else { at });
        tail.push(screen(tail_tip));
    }

    let [pelvis_w, mid_w, chest_w, neck_w] = [pelvis, mid, chest, neck].map(world);
    Skeleton {
        pelvisW: pelvis_w,
        midW: mid_w,
        chestW: chest_w,
        neckW: neck_w,
        headW: head_w,
        backW: world(v3(mid.x, mid.y + 10.0, mid.z)),
        pelvis: screen(pelvis_w),
        mid: screen(mid_w),
        chest: screen(chest_w),
        neck: screen(neck_w),
        head: screen(head_w),
        crown: screen(world(on_head(v3(0.4, 10.2, 0.0)))),
        ears: [ear(0), ear(1)],
        legs,
        pawW: paw_w,
        tail,
        tail_tipW: tail_tip,
        front,
        up: axis(v3(0.0, 10.0, 0.0)).unit(),
        side,
        ahead: ahead * 0.1,
        x,
        y,
        scale,
        yaw,
    }
}

impl Skeleton {
    pub fn at(&self, p: V3) -> P {
        project(p, self.x, self.y, self.scale)
    }
    /// How far the face is turned towards the viewer.
    pub fn facing(&self) -> f64 {
        self.ahead.y * 0.425 + self.ahead.z * 0.905
    }
}

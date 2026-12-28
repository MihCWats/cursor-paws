//! Makes every sound sample by sample (see voices.js). Each function returns the samples of one take. Takes differ a little
//! in pitch, length and shape, so a sound that repeats doesn't sound like a machine.

use super::math::lerp;
use super::skins::{Skin, Species};
use std::f64::consts::{PI, TAU};

/// Chance, always the same after the same seed.
pub struct Dice(pub u32);

impl Dice {
    /// From 0 to 1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
    pub fn between(&mut self, a: f64, b: f64) -> f64 {
        lerp(a, b, self.roll())
    }
    fn noise(&mut self) -> f64 {
        self.roll() * 2.0 - 1.0
    }
}

type Samples = Vec<f32>;
type Points = Vec<(f64, f64)>;

fn silence(rate: f64, seconds: f64) -> Samples {
    vec![0.0; (rate * seconds).round() as usize]
}

/// A smooth line through (time, value) points, with times from 0 to 1.
struct Line(Points);

fn line(points: &[(f64, f64)]) -> Line {
    Line(points.to_vec())
}

/// The same with the times spread evenly.
fn even(values: &[f64]) -> Points {
    values.iter().enumerate().map(|(i, v)| (i as f64 / (values.len() - 1) as f64, *v)).collect()
}

impl Line {
    fn at(&self, t: f64) -> f64 {
        let points = &self.0;
        let last = points.len() - 1;
        let slope = |i: usize| {
            let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
            (b.1 - a.1) / if b.0 == a.0 { 1.0 } else { b.0 - a.0 }
        };
        let mut i = 0;
        while i + 1 < last && t > points[i + 1].0 {
            i += 1;
        }
        let ((t0, a), (t1, b)) = (points[i], points[i + 1]);
        let gap = t1 - t0;
        let u = ((t - t0) / gap).clamp(0.0, 1.0);
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * a
            + (u3 - 2.0 * u2 + u) * gap * slope(i)
            + (3.0 * u2 - 2.0 * u3) * b
            + (u3 - u2) * gap * slope(i + 1)
    }
}

/// A band of noise whose middle can move.
struct Band {
    rate: f64,
    q: f64,
    low: f64,
    mid: f64,
}

fn band(rate: f64, q: f64) -> Band {
    Band { rate, q, low: 0.0, mid: 0.0 }
}

impl Band {
    fn next(&mut self, x: f64, frequency: f64) -> f64 {
        let f = 2.0 * (PI * frequency.min(self.rate / 7.0) / self.rate).sin();
        self.low += f * self.mid;
        self.mid += f * (x - self.low - self.mid / self.q);
        self.mid / self.q
    }
}

/// Noise without the hiss: fur, cushions and air. Little of it is above `cut`.
struct SoftNoise {
    keep: f64,
    boost: f64,
    a: f64,
    b: f64,
    c: f64,
}

fn soft_noise(rate: f64, cut: f64) -> SoftNoise {
    SoftNoise { keep: (-TAU * cut / rate).exp(), boost: 0.5 / (cut / rate).sqrt(), a: 0.0, b: 0.0, c: 0.0 }
}

impl SoftNoise {
    fn next(&mut self, dice: &mut Dice) -> f64 {
        self.a = lerp(dice.noise() * self.boost, self.a, self.keep);
        self.b = lerp(self.a, self.b, self.keep);
        self.c = lerp(self.b, self.c, self.keep);
        self.c
    }
}

/// Mixes `part` into `out`, starting at `at` seconds.
fn add(out: &mut Samples, part: &[f32], rate: f64, at: f64, gain: f64) {
    let start = (at * rate).round() as usize;
    for (o, p) in out.iter_mut().skip(start).zip(part) {
        *o = (*o as f64 + *p as f64 * gain) as f32;
    }
}

/// Brings the loudest moment to `level` (about how loud it seems, in dB) and gives it the hint of a small, soft room.
fn finish(part: &[f32], rate: f64, level: f64, room: f64) -> Samples {
    let mut out = part.to_vec();
    out.resize(part.len() + (rate * 0.09).round() as usize, 0.0);
    let echoes = [(0.013, room), (0.029, -room * 0.62), (0.047, room * 0.4), (0.071, -room * 0.22)]
        .map(|(late, gain)| ((rate * late).round() as usize, gain));
    let damp = (-TAU * 2600.0 / rate).exp();
    let mut soft = 0.0;
    for (i, x) in part.iter().enumerate() {
        soft = *x as f64 + (soft - *x as f64) * damp;
        for (late, gain) in echoes {
            out[i + late] = (out[i + late] as f64 + soft * gain) as f32;
        }
    }
    // Ears and small speakers both care little for the deep end
    let (mut deep, mut power, mut most) = (0.0, 0.0, 0.0f64);
    let cut = 1.0 - (-TAU * 280.0 / rate).exp();
    let window = 1.0 / (rate * 0.045);
    for x in &out {
        deep += (*x as f64 - deep) * cut;
        power += ((*x as f64 - deep).powi(2) - power) * window;
        most = most.max(power);
    }
    let gain = 10f64.powf(level / 20.0) / if most == 0.0 { 1.0 } else { most.sqrt() };
    out.iter_mut().for_each(|x| *x = ((*x as f64 * gain * 1.1).tanh() / 1.1) as f32);
    out
}

type Curve<'a> = &'a dyn Fn(f64) -> f64;

/// A little animal's voice. `pitch` (Hz) and `loud` are lines over the whole sound. `size` is how small its head is: above 1
/// is smaller and brighter. `rough` (0 to 1) rolls its r's, `air` is breath.
struct Voice<'a> {
    time: f64,
    pitch: Curve<'a>,
    mouth: Mouth<'a>,
    loud: Curve<'a>,
    size: f64,
    bright: f64,
    air: f64,
    rough: Curve<'a>,
    roll: f64,
}

enum Mouth<'a> {
    /// How open it is, from 0 to 1
    Open(Curve<'a>),
    /// How fast its overtones fade (0 is bright), then its resonances in Hz
    Shape(&'a dyn Fn(f64) -> [f64; 5]),
}

const MOST_TONES: usize = 28;

/// How strong each overtone of `f` is, and the two resonances that breath goes through.
fn tones(voice: &Voice, t: f64, f: f64, wanted: usize) -> ([f64; MOST_TONES], [f64; 2]) {
    let mut next = [0.0; MOST_TONES];
    let size = voice.size;
    match voice.mouth {
        Mouth::Shape(shape) => {
            // The whole mouth as one tube: each resonance lifts what is near it and dampens what is above it
            let [fading, tube @ ..] = shape(t);
            let peaks = tube.map(|at| at * size);
            for (k, tone) in next.iter_mut().enumerate().take(wanted) {
                let h = (k + 1) as f64 * f;
                *tone = ((k + 1) as f64).powf(-fading);
                for at in peaks {
                    *tone /= (1.0 - (h / at).powi(2)).hypot(h * (90.0 + at * 0.085) / at.powi(2));
                }
                *tone /= 1.0 + (h / 9000.0).powi(2);
            }
            let level = 1.0 / next.iter().map(|x| x * x).sum::<f64>().sqrt(); // so that only `loud` decides how loud it is
            next.iter_mut().for_each(|x| *x *= level);
            (next, [peaks[1], peaks[2]])
        }
        Mouth::Open(open) => {
            let mouth = open(t).clamp(0.0, 1.0);
            let peaks = [
                (lerp(430.0, 1020.0, mouth) * size, lerp(130.0, 210.0, mouth), 1.0),
                (lerp(1050.0, 1960.0, mouth) * size, 260.0, lerp(0.3, 0.8, mouth)),
                (lerp(2500.0, 3300.0, mouth) * size, 420.0, lerp(0.08, 0.42, mouth)),
            ];
            let edge = lerp(1100.0, 5600.0, mouth) * size * voice.bright;
            for (k, tone) in next.iter_mut().enumerate().take(wanted) {
                let h = (k + 1) as f64 * f;
                let lifts = peaks.map(|(at, width, height)| height / (1.0 + ((h - at) / width).powi(2)).sqrt());
                let strength = lifts.iter().fold(0.1, |sum, lift| sum + lift);
                *tone = strength / ((k + 1) as f64).powf(0.75) / (1.0 + (h / edge).powi(2));
            }
            (next, [peaks[1].0, peaks[2].0])
        }
    }
}

fn sing(rate: f64, dice: &mut Dice, voice: Voice) -> Samples {
    const STEP: usize = 48;
    let count = (voice.time * rate).ceil() as usize;
    let mut out = vec![0.0; count];
    let mut throat = band(rate, 3.5);
    let mut teeth = band(rate, 2.5);
    let drift = [dice.between(0.0, TAU), dice.between(0.0, TAU)];
    let mut now = [0.0; MOST_TONES];
    let mut phase = 0.0;
    let mut rolling = dice.between(0.0, TAU);
    for start in (0..count).step_by(STEP) {
        let t = start as f64 / count as f64;
        let seconds = start as f64 / rate;
        // Never quite steady, like a real voice
        let waver = 1.0 + 0.009 * (TAU * 5.3 * seconds + drift[0]).sin() + 0.006 * (TAU * 11.7 * seconds + drift[1]).sin();
        let f = (voice.pitch)(t) * waver * (1.0 + 0.004 * dice.noise());
        let wanted = MOST_TONES.min((10000f64.min(rate * 0.45) / f) as usize);
        let (next, peaks) = tones(&voice, t, f, wanted);
        let end = count.min(start + STEP);
        let from = (voice.loud)(t).clamp(0.0, 1.2);
        let to = (voice.loud)(((start + STEP) as f64 / count as f64).min(1.0)).clamp(0.0, 1.2);
        let grit = (voice.rough)(t).clamp(0.0, 1.0);
        for (i, sample) in out[start..end].iter_mut().enumerate() {
            let u = i as f64 / STEP as f64;
            phase += f / rate;
            rolling += TAU * voice.roll / rate;
            // All overtones from one sine: sin((k + 1)x) = 2 cos(x) sin(kx) - sin((k - 1)x)
            let (first, cos) = (TAU * phase).sin_cos();
            let (mut before, mut wave, mut x) = (0.0, first, 0.0);
            for (was, will) in now.iter().zip(&next) {
                x += wave * (was + (will - was) * u);
                let after = 2.0 * cos * wave - before;
                before = wave;
                wave = after;
            }
            let puff = 0.6 + 0.4 * first; // breath comes in puffs, with the voice
            let white = dice.noise() * puff * voice.air;
            x += throat.next(white, peaks[0]) * 5.0 + teeth.next(white, peaks[1]) * 3.0;
            let flutter = 1.0 - grit * (0.5 - 0.5 * rolling.sin()).powf(1.5);
            *sample = (x * lerp(from, to, u) * flutter) as f32;
        }
        now = next;
        phase %= 1.0;
    }
    out
}

/// How a cat sounds, compared to an average one. `soft` above 0 takes brightness away.
struct Cat {
    pitch: f64,
    size: f64,
    soft: f64,
    air: f64,
    long: f64,
    raspy: f64,
}

fn cat(skin: &Skin) -> Cat {
    let average = Cat { pitch: 1.0, size: 1.0, soft: 0.0, air: 0.015, long: 1.0, raspy: 0.0 };
    match skin.id {
        "midnight" => Cat { pitch: 0.9, size: 0.95, air: 0.03, soft: 0.2, ..average },
        "tuxedo" => Cat { pitch: 1.08, size: 1.03, soft: -0.15, ..average },
        "calico" => Cat { pitch: 1.18, size: 1.1, ..average },
        "siamese" => Cat { pitch: 0.88, size: 0.98, long: 1.15, raspy: 0.2, soft: -0.25, ..average },
        "smoke" => Cat { pitch: 0.95, size: 0.99, soft: 0.1, ..average },
        "santa" => Cat { pitch: 1.04, size: 1.03, ..average },
        _ => average,
    }
}

/// A meow after measurements of a real cat. `pitch` in Hz; `f1` and `f2` are where the mouth resonates: a high `f1` is a wide
/// open mouth. `fade` is how soft it sounds. Those three are spread evenly over the sound.
struct Meow {
    time: f64,
    pitch: &'static [f64],
    f1: &'static [f64],
    f2: &'static [f64],
    fade: &'static [f64],
    loud: &'static [(f64, f64)],
}

/// These call for someone: they start at once, stay level and sink while the mouth closes. In the order they are heard:
/// please, help, forgotten, alone and longing.
const CALLS: [Meow; 5] = [
    Meow {
        time: 1.12,
        pitch: &[608.0, 598.0, 588.0, 588.0, 599.0, 602.0, 588.0, 564.0, 528.0],
        f1: &[1600.0, 1580.0, 1520.0, 1510.0, 1500.0, 1470.0, 1380.0, 1320.0, 1140.0],
        f2: &[2150.0, 2080.0, 2050.0, 2050.0, 2050.0, 2080.0, 2150.0, 2250.0, 2400.0],
        fade: &[0.25, 0.2],
        loud: &[(0.0, 0.0), (0.05, 0.6), (0.16, 1.0), (0.4, 0.82), (0.66, 0.78), (0.86, 0.42), (1.0, 0.0)],
    },
    Meow {
        time: 0.66,
        pitch: &[722.0, 712.0, 684.0, 682.0, 674.0, 645.0, 604.0],
        f1: &[1240.0, 1200.0, 1160.0, 1160.0, 1140.0, 1120.0, 1060.0],
        f2: &[2600.0, 2600.0, 2480.0, 2450.0, 2420.0, 2380.0, 2300.0],
        fade: &[0.2, 0.2],
        loud: &[(0.0, 0.0), (0.07, 0.55), (0.3, 1.0), (0.6, 0.8), (0.82, 0.4), (1.0, 0.0)],
    },
    Meow {
        time: 1.32,
        pitch: &[655.0, 624.0, 609.0, 620.0, 594.0, 575.0, 547.0, 521.0, 496.0],
        f1: &[1720.0, 1720.0, 1720.0, 1720.0, 1700.0, 1600.0, 1320.0, 1130.0, 1080.0],
        f2: &[2900.0, 2880.0, 2780.0, 2760.0, 2820.0, 2720.0, 2480.0, 2340.0, 2280.0],
        fade: &[0.8, 0.7, 0.5, 0.3, 0.2],
        loud: &[(0.0, 0.0), (0.04, 0.45), (0.2, 0.7), (0.45, 0.95), (0.62, 1.0), (0.78, 0.5), (0.9, 0.28), (1.0, 0.0)],
    },
    Meow {
        time: 0.96,
        pitch: &[564.0, 584.0, 588.0, 584.0, 579.0, 575.0, 562.0, 538.0, 508.0],
        f1: &[1660.0, 1650.0, 1640.0, 1580.0, 1520.0, 1480.0, 1300.0, 1180.0, 1120.0],
        f2: &[2050.0, 2050.0, 2050.0, 2080.0, 2150.0, 2200.0, 2350.0, 2300.0, 2280.0],
        fade: &[0.2, 0.2],
        loud: &[(0.0, 0.0), (0.06, 0.55), (0.24, 1.0), (0.48, 0.75), (0.72, 0.5), (0.88, 0.3), (1.0, 0.0)],
    },
    Meow {
        time: 1.85,
        pitch: &[530.0, 511.0, 512.0, 549.0, 565.0, 552.0, 531.0, 502.0, 464.0],
        f1: &[1390.0, 1380.0, 1360.0, 1300.0, 1240.0, 1220.0, 1160.0, 1100.0, 1070.0],
        f2: &[2300.0, 2300.0, 2280.0, 2200.0, 2380.0, 2450.0, 2500.0, 2700.0, 2800.0],
        fade: &[0.2, 0.2, 0.2, 0.4, 0.8],
        loud: &[(0.0, 0.0), (0.03, 0.45), (0.14, 0.9), (0.34, 0.9), (0.5, 1.0), (0.7, 0.72), (0.87, 0.45), (1.0, 0.0)],
    },
];

/// And these say "you're back!": shorter, higher and softer, with the mouth half closed. Hi, back, together, finally and go.
const WELCOMES: [Meow; 5] = [
    Meow {
        time: 0.64,
        pitch: &[642.0, 648.0, 671.0, 680.0, 665.0, 640.0, 606.0],
        f1: &[1030.0, 1050.0, 1080.0, 1090.0, 1080.0, 1060.0, 1010.0],
        f2: &[3350.0, 3450.0, 3900.0, 4100.0, 4100.0, 4000.0, 3800.0],
        fade: &[0.2, 0.2],
        loud: &[(0.0, 0.0), (0.06, 0.6), (0.28, 0.78), (0.52, 1.0), (0.74, 0.55), (1.0, 0.0)],
    },
    Meow {
        time: 0.74,
        pitch: &[792.0, 768.0, 714.0, 660.0, 614.0, 596.0, 582.0],
        f1: &[1040.0, 1030.0, 1020.0, 1000.0, 950.0, 900.0, 870.0],
        f2: &[2450.0, 2450.0, 2470.0, 2550.0, 2750.0, 3000.0, 3150.0],
        fade: &[0.2, 0.3],
        loud: &[(0.0, 0.0), (0.06, 0.7), (0.18, 1.0), (0.4, 0.68), (0.65, 0.36), (1.0, 0.0)],
    },
    Meow {
        time: 0.6,
        pitch: &[640.0, 648.0, 653.0, 648.0, 621.0, 578.0, 545.0],
        f1: &[890.0, 890.0, 880.0, 880.0, 880.0, 870.0, 860.0],
        f2: &[3350.0, 3400.0, 3550.0, 3650.0, 3650.0, 3650.0, 3600.0],
        fade: &[0.2, 0.2],
        loud: &[(0.0, 0.0), (0.07, 0.75), (0.25, 1.0), (0.5, 0.85), (0.75, 0.4), (1.0, 0.0)],
    },
    Meow {
        time: 0.74,
        pitch: &[604.0, 622.0, 639.0, 655.0, 650.0, 627.0, 590.0],
        f1: &[1620.0, 1700.0, 1720.0, 1720.0, 1700.0, 1600.0, 1500.0],
        f2: &[3900.0, 4100.0, 4300.0, 4350.0, 4300.0, 4200.0, 4000.0],
        fade: &[0.8, 0.8],
        loud: &[(0.0, 0.0), (0.07, 0.5), (0.3, 0.75), (0.52, 1.0), (0.74, 0.6), (1.0, 0.0)],
    },
    Meow {
        time: 0.46,
        pitch: &[700.0, 735.0, 744.0, 711.0, 662.0, 608.0, 582.0],
        f1: &[1020.0, 1030.0, 1030.0, 1000.0, 920.0, 880.0, 860.0],
        f2: &[3050.0, 3200.0, 3350.0, 3400.0, 3600.0, 3750.0, 3800.0],
        fade: &[0.2, 0.2],
        loud: &[(0.0, 0.0), (0.1, 0.6), (0.34, 1.0), (0.6, 0.78), (0.82, 0.36), (1.0, 0.0)],
    },
];

fn meow(rate: f64, dice: &mut Dice, skin: &Skin, kind: &Meow) -> Samples {
    let cat = cat(skin);
    let base = cat.pitch * dice.between(0.96, 1.04);
    let wide = cat.size * dice.between(0.96, 1.04);
    // No two are sung quite the same, which matters most when one is held
    let loose = |dice: &mut Dice, points: Points, by: f64| {
        Line(points.into_iter().map(|(t, v)| (t, v * dice.between(1.0 - by, 1.0 + by))).collect())
    };
    let pitch = loose(dice, even(kind.pitch), 0.015);
    let f1 = loose(dice, even(kind.f1), 0.03);
    let f2 = loose(dice, even(kind.f2), 0.03);
    let time = kind.time * cat.long * dice.between(0.93, 1.08);
    let loud = loose(dice, kind.loud.to_vec(), 0.06);
    let fade = Line(even(kind.fade));
    let voice = Voice {
        time,
        pitch: &|t| base * pitch.at(t),
        mouth: Mouth::Shape(&|t| [fade.at(t) + cat.soft, f1.at(t) * wide, f2.at(t) * wide, 5100.0 * wide, 7200.0 * wide]),
        loud: &|t| loud.at(t),
        size: 1.0,
        bright: 1.0,
        air: cat.air,
        rough: &|t| cat.raspy * (t * 2.0).clamp(0.0, 1.0),
        roll: 27.0,
    };
    sing(rate, dice, voice)
}

fn bark(rate: f64, dice: &mut Dice, pitch: f64, time: f64, size: f64, open: f64, air: f64) -> Samples {
    let bend = line(&[(0.0, 0.95), (0.22, 1.35), (0.6, 0.98), (1.0, 0.62)]);
    let mouth = line(&[(0.0, 0.25), (0.28, open), (0.65, 0.7 * open), (1.0, 0.12)]);
    let loud = line(&[(0.0, 0.0), (0.1, 0.9), (0.32, 1.0), (0.66, 0.55), (1.0, 0.0)]);
    let voice = Voice {
        time,
        pitch: &|t| pitch * bend.at(t),
        mouth: Mouth::Open(&|t| mouth.at(t)),
        loud: &|t| loud.at(t),
        size,
        bright: 1.1,
        air,
        rough: &|_| 0.12,
        roll: 70.0,
    };
    sing(rate, dice, voice)
}

fn squeak(rate: f64, dice: &mut Dice, pitch: f64) -> Samples {
    let bend = line(&[(0.0, 0.86), (0.45, 1.16), (1.0, 1.02)]);
    let mouth = line(&[(0.0, 0.1), (0.5, 0.5), (1.0, 0.15)]);
    let loud = line(&[(0.0, 0.0), (0.3, 1.0), (0.6, 0.75), (1.0, 0.0)]);
    let voice = Voice {
        time: dice.between(0.075, 0.1),
        pitch: &|t| pitch * bend.at(t),
        mouth: Mouth::Open(&|t| mouth.at(t)),
        loud: &|t| loud.at(t),
        size: 1.35,
        bright: 0.7,
        air: 0.05,
        rough: &|_| 0.0,
        roll: 27.0,
    };
    sing(rate, dice, voice)
}

/// A twitchy bunny nose.
fn sniff(rate: f64, dice: &mut Dice) -> Samples {
    let count = (rate * dice.between(0.045, 0.06)).round();
    let mut nose = band(rate, 1.6);
    let mut air = soft_noise(rate, 4200.0);
    let f = dice.between(2100.0, 2500.0);
    (0..count as usize).map(|i| (nose.next(air.next(dice), f) * 1.6 * (PI * i as f64 / count).sin().powf(1.5)) as f32).collect()
}

fn grumble(rate: f64, dice: &mut Dice, asking: bool) -> Samples {
    let base = dice.between(150.0, 168.0);
    let (pitch, mouth, time) = if asking {
        (line(&[(0.0, 0.86), (0.5, 0.95), (1.0, 1.4)]), line(&[(0.0, 0.05), (0.6, 0.3), (1.0, 0.2)]), dice.between(0.3, 0.36))
    } else {
        (line(&[(0.0, 0.92), (0.35, 1.22), (1.0, 0.72)]), line(&[(0.0, 0.08), (0.4, 0.85), (1.0, 0.15)]), dice.between(0.46, 0.56))
    };
    let loud = line(&[(0.0, 0.0), (0.12, 0.7), (0.45, 1.0), (0.75, 0.72), (1.0, 0.0)]);
    let voice = Voice {
        time,
        pitch: &|t| base * pitch.at(t),
        mouth: Mouth::Open(&|t| mouth.at(t)),
        loud: &|t| loud.at(t),
        size: 0.74,
        bright: 0.95,
        air: 0.1,
        rough: &|_| 0.42,
        roll: 24.0,
    };
    sing(rate, dice, voice)
}

fn bells(rate: f64, dice: &mut Dice) -> Samples {
    let mut out = silence(rate, 0.75);
    for at in [0.0, 0.09, 0.17, 0.3] {
        let start = ((at + dice.between(0.0, 0.02)) * rate).round() as usize;
        for tone in [3950.0, 5230.0, 6710.0] {
            let f = tone * dice.between(0.985, 1.015);
            let gain = dice.between(0.5, 1.0) * (3950.0 / tone);
            for (i, x) in out.iter_mut().skip(start).enumerate().take((rate * 0.4).ceil() as usize) {
                let i = i as f64;
                *x = (*x as f64 + gain * (TAU * f * i / rate).sin() * (-i / (rate * 0.07)).exp()) as f32;
            }
        }
    }
    out
}

/// Hello from a character you just picked. `take` counts up, so that each one is another meow.
pub fn greeting(rate: f64, dice: &mut Dice, skin: &Skin, take: usize) -> Samples {
    let mut out = silence(rate, 0.5);
    match skin.species {
        Species::Fox => {
            let pitch = dice.between(610.0, 670.0);
            add(&mut out, &bark(rate, dice, pitch, 0.13, 1.12, 1.0, 0.14), rate, 0.0, 1.0);
            let second = bark(rate, dice, pitch * 1.1, 0.16, 1.12, 1.0, 0.14);
            add(&mut out, &second, rate, dice.between(0.19, 0.22), 0.9);
            finish(&out, rate, -25.0, ROOM)
        }
        Species::Dog => {
            let pitch = dice.between(325.0, 360.0);
            add(&mut out, &bark(rate, dice, pitch, 0.15, 0.9, 1.0, 0.14), rate, 0.0, 1.0);
            let second = bark(rate, dice, pitch * 1.07, 0.17, 0.9, 1.0, 0.14);
            add(&mut out, &second, rate, dice.between(0.22, 0.26), 0.95);
            finish(&out, rate, -25.0, ROOM)
        }
        Species::Bunny => {
            for at in [0.0, 0.075] {
                add(&mut out, &sniff(rate, dice), rate, at, 0.25);
            }
            let pitch = dice.between(1010.0, 1090.0);
            add(&mut out, &squeak(rate, dice, pitch), rate, 0.17, 1.0);
            let second = squeak(rate, dice, pitch * 1.14);
            add(&mut out, &second, rate, dice.between(0.27, 0.3), 0.9);
            finish(&out, rate, -28.0, ROOM)
        }
        Species::Bear => finish(&grumble(rate, dice, false), rate, -25.0, ROOM),
        Species::Cat => {
            let voiced = finish(&meow(rate, dice, skin, &CALLS[take % CALLS.len()]), rate, -25.0, 0.08);
            if !skin.has_hat() {
                return voiced;
            }
            let mut out = voiced;
            let least = (rate * 0.85).round() as usize;
            out.resize(out.len().max(least), 0.0);
            let bells = finish(&bells(rate, dice), rate, -38.0, ROOM);
            add(&mut out, &bells, rate, 0.05, 1.0);
            out
        }
    }
}

/// A shorter, softer one when it peeks back in: happy to see you again.
pub fn hello(rate: f64, dice: &mut Dice, skin: &Skin, take: usize) -> Samples {
    match skin.species {
        Species::Fox => {
            let pitch = dice.between(640.0, 700.0);
            finish(&bark(rate, dice, pitch, 0.14, 1.14, 0.6, 0.14), rate, -29.0, ROOM)
        }
        Species::Dog => {
            let pitch = dice.between(330.0, 370.0);
            finish(&bark(rate, dice, pitch, 0.13, 0.9, 0.45, 0.2), rate, -29.0, ROOM)
        }
        Species::Bear => finish(&grumble(rate, dice, true), rate, -28.0, ROOM),
        Species::Bunny => {
            let mut out = silence(rate, 0.32);
            for at in [0.0, 0.07, 0.14] {
                add(&mut out, &sniff(rate, dice), rate, at, 0.4);
            }
            let pitch = dice.between(1040.0, 1120.0);
            add(&mut out, &squeak(rate, dice, pitch), rate, 0.21, 0.8);
            finish(&out, rate, -31.0, ROOM)
        }
        Species::Cat => finish(&meow(rate, dice, skin, &WELCOMES[take % WELCOMES.len()]), rate, -27.0, 0.08),
    }
}

const ROOM: f64 = 0.16;

/// One soft paw on a soft floor.
fn paw(rate: f64, dice: &mut Dice, weight: f64) -> Samples {
    let f = dice.between(175.0, 200.0) / weight;
    let mut fur = band(rate, 0.9);
    let mut soft = soft_noise(rate, 1700.0);
    let mut phase = 0.0;
    let count = (rate * 0.11).round() as usize;
    (0..count)
        .map(|i| {
            let t = i as f64 / rate;
            phase += f * (0.62 + 0.75 * (-t / 0.012).exp()) / rate;
            let press = 1.0 - (-t / 0.0016).exp();
            let thud = (TAU * phase).sin() * (-t / (0.024 * weight)).exp();
            (press * (thud + fur.next(soft.next(dice), 700.0 / weight) * 4.0 * (-t / 0.012).exp())) as f32
        })
        .collect()
}

pub fn tap(rate: f64, dice: &mut Dice, both: bool) -> Samples {
    let mut out = silence(rate, 0.18);
    let weight = dice.between(0.9, 1.05);
    add(&mut out, &paw(rate, dice, weight), rate, 0.0, 1.0);
    if both {
        let second = paw(rate, dice, 1.12);
        add(&mut out, &second, rate, dice.between(0.045, 0.06), 0.9);
    }
    finish(&out, rate, if both { -38.0 } else { -41.0 }, 0.08)
}

/// Feet that land after a hop.
pub fn landing(rate: f64, dice: &mut Dice) -> Samples {
    let mut out = silence(rate, 0.2);
    add(&mut out, &paw(rate, dice, 1.3), rate, 0.0, 1.0);
    let second = paw(rate, dice, 1.15);
    add(&mut out, &second, rate, dice.between(0.03, 0.045), 0.7);
    finish(&out, rate, -38.0, 0.1)
}

/// Swells until `peak` (0 to 1) and fades again.
fn swell(t: f64, peak: f64) -> f64 {
    (PI * if t < peak { 0.5 * t / peak } else { 0.5 + 0.5 * (t - peak) / (1.0 - peak) }).sin()
}

/// Cloth or fur that gets rubbed: it swells and fades, with the odd catch in it.
fn rustle(rate: f64, dice: &mut Dice, time: f64, from: f64, to: f64, peak: f64) -> Samples {
    let count = (time * rate).round() as usize;
    let mut cloth = soft_noise(rate, 2600.0);
    let mut near = band(rate, 0.9);
    let sweep = line(&[(0.0, from), (peak, to), (1.0, from * 0.85)]);
    let (mut catches, mut target) = (0.5, 0.5);
    let often = (rate * 0.011).round() as usize;
    (0..count)
        .map(|i| {
            let t = i as f64 / count as f64;
            if i % often == 0 {
                target = dice.roll();
            }
            catches += (target - catches) * (90.0 / rate) * 4.0;
            (near.next(cloth.next(dice), sweep.at(t)) * swell(t, peak).powf(1.4) * (0.45 + 1.1 * catches)) as f32
        })
        .collect()
}

/// Both paws get hold of something: a soft clasp and a rub.
pub fn grab(rate: f64, dice: &mut Dice) -> Samples {
    let mut out = silence(rate, 0.48);
    add(&mut out, &paw(rate, dice, 0.9), rate, 0.03, 0.16);
    let (time, from, to) = (dice.between(0.36, 0.43), dice.between(650.0, 780.0), dice.between(1350.0, 1600.0));
    add(&mut out, &rustle(rate, dice, time, from, to, 0.45), rate, 0.0, 1.0);
    finish(&out, rate, -35.0, 0.1)
}

/// And let go of it again: a small drop, and the paws brush off.
pub fn let_go(rate: f64, dice: &mut Dice) -> Samples {
    let mut out = silence(rate, 0.32);
    let weight = dice.between(1.05, 1.2);
    add(&mut out, &paw(rate, dice, weight), rate, 0.0, 0.6);
    let time = dice.between(0.17, 0.22);
    add(&mut out, &rustle(rate, dice, time, 1000.0, 720.0, 0.2), rate, 0.012, 0.75);
    finish(&out, rate, -38.0, 0.12)
}

/// Fur over a soft floor while it rolls, `speed` 0 to 1.
pub fn tumble(rate: f64, dice: &mut Dice, speed: f64) -> Samples {
    let count = (rate * lerp(0.3, 0.2, speed)).round() as usize;
    let mut fur = band(rate, 0.8);
    let mut soft = soft_noise(rate, lerp(1000.0, 1700.0, speed));
    let mut ruffle = 0.0;
    let out: Samples = (0..count)
        .map(|i| {
            let hump = (PI * i as f64 / count as f64).sin();
            ruffle += (dice.noise() - ruffle) * 0.012;
            let rub = fur.next(soft.next(dice), lerp(420.0, 900.0, speed) * (0.8 + 0.5 * hump));
            (rub * hump.powi(2) * (0.75 + 3.0 * ruffle)) as f32
        })
        .collect();
    finish(&out, rate, lerp(-43.0, -37.0, speed), 0.0)
}

/// Off it goes: quick little feet and a "fwip".
pub fn dash(rate: f64, dice: &mut Dice) -> Samples {
    let mut out = silence(rate, 0.42);
    let mut at = 0.0;
    for i in 0..5 {
        let u = i as f64 / 4.0;
        add(&mut out, &paw(rate, dice, 0.85), rate, at, lerp(0.8, 0.3, u));
        at += lerp(0.055, 0.038, u);
    }
    let mut wind = band(rate, 1.1);
    let mut soft = soft_noise(rate, 2300.0);
    let sweep = line(&[(0.0, 480.0), (0.45, 1700.0), (1.0, 900.0)]);
    let count = (rate * 0.3).round() as usize;
    for (i, x) in out.iter_mut().skip((rate * 0.04).round() as usize).enumerate().take(count) {
        let t = i as f64 / count as f64;
        *x = (*x as f64 + wind.next(soft.next(dice), sweep.at(t)) * 2.0 * (PI * t.powf(0.7)).sin().powi(2)) as f32;
    }
    finish(&out, rate, -34.0, 0.05)
}

/// Round and round, `fall` seconds until it drops on its back and sees stars.
pub fn dizzy(rate: f64, dice: &mut Dice, skin: &Skin, fall: f64) -> Samples {
    const TURNS: f64 = 4.5;
    let (pitch, size) = match skin.species {
        Species::Cat => (545.0 * cat(skin).pitch, 1.02),
        Species::Fox => (560.0, 1.1),
        Species::Bunny => (900.0, 1.3),
        Species::Dog => (370.0, 0.92),
        Species::Bear => (210.0, 0.78),
    };
    let round = line(&[(0.0, 0.8), (0.3, 1.18), (1.0, 0.62)]);
    let loud = line(&[(0.0, 0.0), (0.12, 0.7), (0.5, 0.85), (0.85, 0.6), (1.0, 0.0)]);
    let mouth = |t: f64| 0.32 + 0.26 * (TAU * TURNS * t).sin();
    let shape = |t: f64| [0.4, lerp(700.0, 1500.0, mouth(t)), lerp(2500.0, 3100.0, mouth(t)), 5100.0, 7200.0];
    let voice = Voice {
        time: fall * 0.86,
        pitch: &|t| pitch * round.at(t) * (1.0 + 0.09 * (TAU * TURNS * t).sin()),
        mouth: if skin.species == Species::Cat { Mouth::Shape(&shape) } else { Mouth::Open(&mouth) },
        loud: &|t| loud.at(t),
        size,
        bright: 1.0,
        air: 0.06,
        rough: &|_| 0.0,
        roll: 27.0,
    };
    let mut out = silence(rate, fall + 1.1);
    add(&mut out, &sing(rate, dice, voice), rate, 0.08, 0.5);
    let mut sung = finish(&out, rate, -30.0, ROOM);

    let mut thud = silence(rate, 0.25);
    add(&mut thud, &paw(rate, dice, 1.6), rate, 0.0, 1.0);
    add(&mut sung, &finish(&thud, rate, -38.0, 0.12), rate, fall, 1.0);

    let mut stars = silence(rate, 0.8);
    for (k, f) in [1560.0, 1975.0, 1760.0, 2350.0].into_iter().enumerate() {
        let start = (rate * k as f64 * 0.13).round() as usize;
        for (i, x) in stars.iter_mut().skip(start).enumerate() {
            let i = i as f64;
            let ding = (TAU * f * i / rate).sin() * (i / (rate * 0.004)).min(1.0) * (-i / (rate * 0.09)).exp();
            *x = (*x as f64 + ding * (1.0 - k as f64 * 0.15)) as f32;
        }
    }
    add(&mut sung, &finish(&stars, rate, -41.0, 0.3), rate, fall + 0.16, 1.0);
    sung
}

/// How each of them purrs: beats a second, how deep (below 1 is higher), how loud.
fn purrs(species: Species) -> [f64; 3] {
    match species {
        Species::Cat => [26.0, 1.0, 0.0],
        Species::Fox => [28.0, 0.86, -2.0],
        Species::Bunny => [33.0, 0.7, -4.0],
        Species::Dog => [22.0, 1.1, -2.0],
        Species::Bear => [18.0, 1.35, 0.0],
    }
}

/// Adds purring to `out`: `breaths` are (seconds, how loud, how high). Out-breaths are deeper and louder than in-breaths.
fn purr_into(out: &mut Samples, rate: f64, dice: &mut Dice, species: Species, breaths: &[(f64, f64, f64)]) {
    // Each beat makes the chest ring for a moment. The upper tones are what small speakers can play
    const RINGS: [(f64, f64, f64); 5] =
        [(92.0, 0.018, 0.7), (178.0, 0.013, 1.0), (345.0, 0.0085, 0.9), (640.0, 0.0055, 0.5), (1150.0, 0.003, 0.2)];
    let [beats, depth, _] = purrs(species);
    let length = (rate * 0.075).round() as usize;
    let all = out.len() as i64;
    let mut begin = 0.0;
    for &(time, loud, lift) in breaths {
        let count = (time * beats * lift).round();
        for b in 0..count as usize {
            let b = b as f64;
            let swell = loud * (PI * (b + 0.5) / count).sin().powf(0.55) * dice.between(0.82, 1.1);
            let start = ((begin + (b + dice.between(-0.06, 0.06)) * (time / count)) * rate).round() as i64;
            let pitch = lift / depth * dice.between(0.95, 1.05);
            for (f, ring, height) in RINGS {
                // A tone that dies away, each sample from the two before it
                let step = TAU * f * pitch / rate;
                let fade = (-1.0 / (ring * rate)).exp();
                let turn = 2.0 * fade * step.cos();
                let mut before = 0.0;
                let mut wave = height * dice.between(0.8, 1.2) * swell * step.sin() * fade;
                for i in 1..length as i64 {
                    let at = (start + i).rem_euclid(all) as usize;
                    out[at] = (out[at] as f64 + wave) as f32;
                    let after = turn * wave - fade * fade * before;
                    before = wave;
                    wave = after;
                }
            }
        }
        begin += time;
    }
}

/// Two breaths of purring that go round without a seam.
pub fn purr_loop(rate: f64, dice: &mut Dice, species: Species) -> Samples {
    let breaths = [(1.15, 1.0, 1.0), (0.95, 0.62, 1.1), (1.2, 0.94, 0.98), (0.9, 0.66, 1.12)];
    let mut out = silence(rate, breaths.iter().map(|b| b.0).sum());
    purr_into(&mut out, rate, dice, species, &breaths);
    let (mut power, mut deep) = (0.0, 0.0);
    let cut = 1.0 - (-TAU * 280.0 / rate).exp();
    for x in &out {
        deep += (*x as f64 - deep) * cut;
        power += (*x as f64 - deep).powi(2);
    }
    let gain = 10f64.powf((-36.0 + purrs(species)[2]) / 20.0) / (power / out.len() as f64).sqrt();
    out.iter_mut().for_each(|x| *x = ((*x as f64 * gain * 1.2).tanh() / 1.2) as f32);
    out
}

/// Air through a small nose. `snore` (0 to 1) lets it flutter, `beats` times a second.
#[allow(clippy::too_many_arguments)]
fn breath(rate: f64, dice: &mut Dice, time: f64, from: f64, to: f64, snore: f64, beats: f64, peak: f64) -> Samples {
    let count = (time * rate).round() as usize;
    let mut air = soft_noise(rate, 1100.0);
    let mut nose = band(rate, 1.3);
    let mut deep = band(rate, 1.6);
    let mut beat = dice.roll();
    (0..count)
        .map(|i| {
            let t = i as f64 / count as f64;
            let x = air.next(dice);
            beat += beats * (1.0 + 0.12 * (TAU * 1.7 * t).sin()) / rate;
            let flap = 1.0 - snore + snore * 2.1 * (0.5 - 0.5 * (TAU * beat).cos()).powi(3);
            let f = lerp(from, to, t);
            ((nose.next(x, f) + 0.45 * deep.next(x, f * 0.45)) * swell(t, peak).powf(1.6) * flap) as f32
        })
        .collect()
}

/// Falling asleep, about 6 seconds: cats purr, the others snore a little, and both fade away. It goes with the belly, which
/// rises and falls every 1.8 seconds from the moment it sleeps, `asleep` seconds after this starts.
pub fn doze(rate: f64, dice: &mut Dice, species: Species, asleep: f64) -> Samples {
    let full = asleep + 0.45; // the first time the belly is full
    let mut out = silence(rate, full + 4.6);
    // How small the nose is, how heavy the breath
    let (small, weight) = match species {
        Species::Cat => {
            let breaths = [(full, 0.55, 1.1), (0.9, 0.85, 1.0), (0.9, 0.52, 1.1), (0.9, 0.6, 0.98), (0.9, 0.34, 1.1), (0.9, 0.26, 0.98)];
            purr_into(&mut out, rate, dice, species, &breaths);
            return finish(&out, rate, -40.0, 0.06);
        }
        Species::Fox => (1.1, 0.85),
        Species::Bunny => (1.35, 0.6),
        Species::Dog => (0.9, 1.15),
        Species::Bear => (0.75, 1.5f64),
    };
    let small: f64 = small;
    for (k, (inward, outward)) in [(0.62, 0.56), (0.5, 0.42), (0.34, 0.22)].into_iter().enumerate() {
        let at = full + 1.8 * k as f64;
        let snore = breath(rate, dice, 0.8, 950.0 * small, 1250.0 * small, 0.95, 25.0 * small.sqrt(), 0.6);
        add(&mut out, &snore, rate, at - 0.84, inward * 1.1);
        let sigh = breath(rate, dice, 0.96, 780.0 * small, 480.0 * small, 0.0, 25.0, 0.3);
        add(&mut out, &sigh, rate, at, outward);
    }
    finish(&out, rate, -42.5 + 2.5 * weight.log2(), 0.08)
}

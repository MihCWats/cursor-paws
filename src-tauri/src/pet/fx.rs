//! What floats around the pet: Zs, hearts, stars, its voice, dust and the ticks of a landing paw (see renderCatFx).

use super::canvas::{hex, Canvas, Ink, Rgba};
use super::letters;
use super::look::{Look, UP, WHITE};
use super::math::{lerp, smoothstep, v3, P};
use super::skeleton::{FL, FR};
use super::skins::Species;
use std::f64::consts::{PI, TAU};

const GOLD: Rgba = hex(0xf3c436);

pub fn draw(c: &mut Canvas, look: &Look) {
    let (pose, s) = (look.pose, look.s);
    if pose.zzz > 0.05 {
        snooze(c, look);
    }
    if pose.meow > 0.05 {
        voice(c, look);
    }
    if pose.dizzy > 0.05 {
        stars(c, look);
    }
    if pose.purr > 0.05 {
        hearts(c, look);
    }
    if pose.roll.abs() > 0.05 {
        roll_marks(c, look);
    }
    let [l, r] = pose.swat;
    if l > 0.05 || r > 0.05 {
        // One shared burst between the paws when both land together
        let (a, b, w) = (look.skel.legs[FL].paw, look.skel.legs[FR].paw, r / (l + r));
        impact_ticks(c, lerp(a.x, b.x, w), lerp(a.y, b.y, w), s, l.max(r), look.skel.yaw);
    }
}

/// Tells which spots it needs: their middle on the screen and how far they reach, in body sizes.
pub fn cover(look: &Look, cover: &mut impl FnMut(f64, f64, f64, f64)) {
    let (pose, skel, s) = (look.pose, look.skel, look.s);
    if pose.zzz > 0.05 {
        cover(skel.head.x + 18.0 * s, skel.head.y - 32.0 * s, 19.0, 26.0);
    }
    if pose.meow > 0.05 {
        cover(skel.head.x + 22.0 * s, skel.head.y - 30.0 * s, 48.0_f64.max(34.0 / s), 26.0_f64.max(28.0 / s));
    }
    if pose.dizzy > 0.05 {
        cover((skel.head.x + skel.mid.x) * 0.5, skel.head.y.min(skel.mid.y) - 22.0 * s, 26.5, 14.5);
    }
    if pose.purr > 0.05 {
        cover(skel.mid.x, skel.mid.y, 29.5, 8.0);
        cover(skel.head.x, skel.head.y - 25.0 * s, 26.0, 18.0);
    }
    if pose.roll.abs() > 0.05 {
        let middle = skel.at(roll_middle(look));
        cover(middle.x, middle.y, 21.0, 21.0);
        cover(middle.x, skel.y, 33.0, 16.0);
    }
    if pose.swat != [0.0; 2] {
        [FL, FR].iter().for_each(|i| cover(skel.legs[*i].paw.x, skel.legs[*i].paw.y, 14.0, 14.0));
    }
}

/// Three soft Zs that leave the sleeping head one after another, sway up like bubbles and fade away.
fn snooze(c: &mut Canvas, look: &Look) {
    let (head, s, outline) = (look.skel.head, look.s, look.outline);
    let blue = [(0.0, hex(0x9aace9)), (1.0, hex(0x6579c9))];
    for i in 0..3 {
        let i = i as f64;
        let age = (look.pose.time * 0.3 + i / 3.0) % 1.0;
        let sway = (age * TAU * 0.9 + i * 1.3).sin();
        let size = 5.2 * lerp(0.5, 1.0, smoothstep(0.0, 0.75, age)) * s;
        c.save();
        c.alpha(look.pose.zzz * smoothstep(0.0, 0.16, age) * (1.0 - smoothstep(0.62, 1.0, age)));
        c.translate(head.x + (9.0 + age * 19.0 + sway * 2.4) * s, head.y - (11.0 + 40.0 * age.powf(0.9)) * s);
        c.rotate(0.1 + sway * 0.2);
        let (w, h) = (size * 0.66, size * 0.74);
        c.begin();
        for (x, y) in [(-w, -h), (w, -h), (-w, h), (w, h)] {
            c.line_to(x, y);
        }
        if outline > 0.0 {
            c.stroke(&Ink::Flat(WHITE), size * 0.52 + outline);
        }
        c.stroke(&Ink::Linear([0.0, -size, 0.0, size], &blue), size * 0.52);
        c.restore();
    }
}

/// A speech bubble with what it says.
fn voice(c: &mut Canvas, look: &Look) {
    let (s, strength) = (look.s, look.pose.meow);
    let word = match look.skin.species {
        Species::Cat => "MEOW!",
        Species::Fox => "YIP!",
        Species::Bunny => "SQUEAK!",
        Species::Dog => "WOOF!",
        Species::Bear => "GRR!",
    };
    let ink = hex(0x1e1d1a);
    let pop = (strength * 1.3).min(1.0);
    c.save();
    c.translate(look.skel.head.x + 22.0 * s, look.skel.head.y - 30.0 * s);
    c.scale(pop, pop);
    c.alpha(strength.clamp(0.0, 1.0));
    let w = ((word.len() as f64 * 9.0 + 18.0) * s).max(64.0);
    let h = (24.0 * s).max(26.0);
    let line = (1.9 * s).max(1.7);
    // Two little dots lead down to its head
    for (x, y, rx, ry) in [
        (0.0, 0.0, w * 0.5, h * 0.5),
        (-11.0 * s, h * 0.5 + 4.0 * s, 2.8 * s, 2.8 * s),
        (-15.0 * s, h * 0.5 + 9.5 * s, 1.8 * s, 1.8 * s),
    ] {
        c.begin();
        c.oval(x, y, rx, ry, 0.0);
        c.fill(&Ink::Flat(WHITE));
        c.stroke(&Ink::Flat(ink), line);
    }
    letters::write(c, word, (12.0 * s).round().max(11.5), 0.5, ink);
    c.restore();
}

/// Five golden stars that circle above its head or belly.
fn stars(c: &mut Canvas, look: &Look) {
    let (skel, s) = (look.skel, look.s);
    let (cx, cy) = ((skel.head.x + skel.mid.x) * 0.5, skel.head.y.min(skel.mid.y) - 22.0 * s);
    c.save();
    c.alpha(look.pose.dizzy);
    for i in 0..5 {
        let (sin, cos) = (look.pose.time * 3.8 + i as f64 * TAU / 5.0).sin_cos();
        let (x, y, r) = (cx + cos * 20.0 * s, cy + sin * 7.5 * s, (3.6 + (i % 2) as f64 * 1.1) * s);
        c.begin();
        for k in 0..10 {
            let (sin, cos) = (k as f64 * PI / 5.0 - PI / 2.0).sin_cos();
            let r = if k % 2 == 0 { r } else { r * 0.44 };
            c.line_to(x + cos * r, y + sin * r);
        }
        c.close();
        c.stroke_flat_ends(&Ink::Flat(WHITE), 1.35 * s);
        c.fill(&Ink::Flat(GOLD));
    }
    c.restore();
}

/// Little arcs on both sides, and hearts that drift up from its head, more of them the more it purrs.
fn hearts(c: &mut Canvas, look: &Look) {
    const HEARTS: [(f64, f64, f64); 5] = [(-12.0, 4.2, 0.0), (12.0, 4.4, 0.5), (-3.0, 3.4, 0.74), (17.0, 3.2, 0.2), (-18.0, 3.6, 0.36)];
    let (skel, s, purr) = (look.skel, look.s, look.pose.purr);
    c.save();
    c.alpha(purr * 0.92);
    for side in [-1.0, 1.0] {
        for off in [17.0, 21.0] {
            let middle = if side > 0.0 { 0.0 } else { PI };
            c.begin();
            c.arc(skel.mid.x + side * off * s, skel.mid.y, 7.0 * s, middle - 0.55, middle + 0.55);
            c.stroke(&Ink::Flat(Rgba(130.0, 125.0, 115.0, 0.65)), 1.6 * s);
        }
    }
    for (i, (x, size, start)) in HEARTS.into_iter().enumerate() {
        let i = i as f64;
        let life = (look.pose.time * 0.7 + start) % 1.0;
        let seen = smoothstep(0.0, 0.2, life) * smoothstep(1.0, 0.6, life) * smoothstep(0.17 * i, 0.17 * i + 0.17, purr);
        if seen < 0.02 {
            continue;
        }
        let r = size * s;
        c.save();
        c.alpha(seen);
        c.translate(skel.head.x + (x + (life * 5.0 + i).sin() * 2.0) * s, skel.head.y - (15.0 + life * 20.0) * s);
        c.begin();
        c.move_to(0.0, r * 0.35);
        c.curve_to(-r, -r * 0.45, -r * 0.5, -r * 1.25, 0.0, -r * 0.45);
        c.curve_to(r * 0.5, -r * 1.25, r, -r * 0.45, 0.0, r * 0.35);
        c.close();
        c.fill(&Ink::Flat(GOLD));
        c.restore();
    }
    c.restore();
}

fn roll_middle(look: &Look) -> super::math::V3 {
    let skel = look.skel;
    skel.pelvisW.lerp(skel.chestW, 0.5).lerp(skel.headW, 0.4)
}

/// A fast somersault: streaks round the ball, and dust it kicks up behind it.
fn roll_marks(c: &mut Canvas, look: &Look) {
    let (skel, s, t) = (look.skel, look.s, look.pose.time);
    let (power, way) = (look.pose.roll.abs(), look.pose.roll.signum());
    let ahead = v3(skel.yaw.cos(), 0.0, skel.yaw.sin());
    let middle = roll_middle(look);
    c.save();

    // Dust on the floor
    let contact = v3(middle.x, 0.0, middle.z);
    for i in 0..4 {
        let phase = (t * 2.6 + i as f64 / 4.0) % 1.0;
        let p = skel.at(contact - ahead * (way * (9.0 + phase * 17.0)) + UP * (1.6 + phase * (3.0 + (i % 2) as f64 * 3.0)));
        c.alpha(0.5 * power * (1.0 - phase) * smoothstep(0.0, 0.15, phase));
        c.begin();
        c.circle(p.x, p.y, (1.5 + phase * 2.0) * s);
        c.fill(&Ink::Flat(hex(0xb9b1a4)));
    }
    c.alpha(1.0);

    // Streaks in the direction of the roll, only where that circle isn't seen edge-on
    let open = smoothstep(0.35, 0.8, ahead.x.abs());
    for i in 0..3 {
        if open <= 0.0 {
            break;
        }
        let start = -way * t * 7.0 + i as f64 / 3.0 * TAU;
        // Tapers and fades towards its tail
        let ring = |k: usize, r: f64| -> P {
            let (sin, cos) = (start + way * k as f64 * 0.13).sin_cos();
            skel.at(middle + ahead * (cos * r) + UP * (sin * r))
        };
        let (head, tail) = (ring(0, 18.5), ring(7, 18.5));
        let dark = Rgba(58.0, 54.0, 47.0, 1.0);
        let stops = [(0.0, dark.fade(0.5 * power * open)), (1.0, dark.fade(0.0))];
        c.begin();
        for k in 0..=7 {
            let p = ring(k, 18.5 + 0.8 * (1.0 - k as f64 / 7.0));
            c.line_to(p.x, p.y);
        }
        for k in (0..=7).rev() {
            let p = ring(k, 18.5 - 0.8 * (1.0 - k as f64 / 7.0));
            c.line_to(p.x, p.y);
        }
        c.close();
        c.fill(&Ink::Linear([head.x, head.y, tail.x, tail.y], &stops));
    }
    c.restore();
}

/// Little ticks that burst out of the floor ahead of a landing paw and drift outward as they fade.
fn impact_ticks(c: &mut Canvas, x: f64, y: f64, s: f64, alpha: f64, yaw: f64) {
    let inner = (6.2 + (1.0 - alpha) * 3.2) * s;
    let outer = inner + (1.6 + alpha * 2.8) * s;
    c.save();
    c.alpha(alpha * 0.85);
    for i in [-1.0, 0.0, 1.0] {
        let (sin, cos) = (yaw + i * 0.62).sin_cos();
        let dy = sin * 0.7; // flattened onto the floor
        c.begin();
        c.move_to(x + cos * inner, y + dy * inner);
        c.line_to(x + cos * outer, y + dy * outer);
        c.stroke(&Ink::Flat(hex(0x3a362f)), 1.6 * s);
    }
    c.restore();
}

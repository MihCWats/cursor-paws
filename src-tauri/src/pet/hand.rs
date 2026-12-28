//! The pointer that stands in for the real one: the laser dot, the paw, and the plain dot while the pet is away
//! (see pointers.js).

use super::canvas::{hex, Canvas, Ink, Rgba};
use super::math::{lerp, smoothstep};
use super::paw;
use super::skins::Skin;
use std::collections::VecDeque;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const STREAK: f64 = 0.085; // seconds of movement the streak behind the dot shows
const TAP: f64 = 0.09; // a click shows at least this long

#[derive(Clone, Copy)]
struct Look {
    core: Rgba,
    hot: Rgba,
    rim: Rgba,
    glow: Rgba,
    shine: f64,
}

const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
const LASER: Look = Look { core: Rgba(243.0, 24.0, 47.0, 1.0), hot: WHITE, rim: Rgba(255.0, 255.0, 255.0, 0.8), glow: Rgba(255.0, 32.0, 54.0, 1.0), shine: 1.0 };
/// While the pet is away.
const PLAIN: Look = Look { core: WHITE, hot: WHITE, rim: Rgba(15.0, 20.0, 28.0, 0.85), glow: Rgba(12.0, 16.0, 24.0, 1.0), shine: 0.55 };

impl Look {
    /// The laser on its way to the plain dot.
    fn mix(self, o: Look, t: f64) -> Look {
        if t <= 0.0 {
            return self;
        }
        Look {
            core: self.core.mix(o.core, t),
            hot: self.hot.mix(o.hot, t),
            rim: self.rim.mix(o.rim, t),
            glow: self.glow.mix(o.glow, t),
            shine: lerp(self.shine, o.shine, t),
        }
    }
}

/// How the pointer is drawn: `plain` (0 to 1) turns it into the plain dot of a pet that is away, and `power` dims the laser
/// while the pet dozes off.
pub struct Style<'a> {
    pub paw: bool,
    pub skin: &'a Skin,
    pub outline: bool,
    pub plain: f64,
    pub power: f64,
}

/// A value that fades in and out, from 0 to 1.
fn fade(v: &mut f64, on: bool, ease: f64) {
    let to = if on { 1.0 } else { 0.0 };
    *v += (to - *v) * ease;
    if (*v - to).abs() < 0.004 {
        *v = to;
    }
}

pub struct Hand {
    pub x: f64,
    pub y: f64,
    pub held: bool,
    pub dragging: bool,
    pub shape: String, // what Windows would show here
    tap: f64,          // seconds left of a click
    was_pressed: bool,
    press: f64, // 0 to 1, on a spring
    press_speed: f64,
    ring: f64,   // the ring that spreads out when you let go, 0 to 1
    tilt: f64,   // leans into fast moves and swings back
    tilt_speed: f64,
    scroll: f64, // pushed along by the wheel, below 0 is up
    scroll_speed: f64,
    grab: f64, // the rest fade in and out, 0 to 1
    link: f64,
    sign: f64,
    sign_kind: String,
    busy: f64,
    seen: f64,
    spin: f64,
    streak: VecDeque<(f64, f64, f64)>, // where it was and how long ago, newest first
}

impl Hand {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            held: false,
            dragging: false,
            shape: "arrow".into(),
            tap: 0.0,
            was_pressed: false,
            press: 0.0,
            press_speed: 0.0,
            ring: 1.0,
            tilt: 0.0,
            tilt_speed: 0.0,
            scroll: 0.0,
            scroll_speed: 0.0,
            grab: 0.0,
            link: 0.0,
            sign: 0.0,
            sign_kind: "text".into(),
            busy: 0.0,
            seen: 1.0,
            spin: 0.0,
            streak: VecDeque::new(),
        }
    }

    pub fn tap(&mut self) {
        self.tap = TAP;
    }
    pub fn scroll(&mut self, notches: f64) {
        self.scroll_speed = (self.scroll_speed + notches * 16.0).clamp(-30.0, 30.0);
    }
    /// Lights up once, for example when the pet wakes up.
    pub fn flash(&mut self) {
        self.ring = 0.0;
    }
    /// Moves it somewhere else without a streak.
    pub fn jump(&mut self, x: f64, y: f64) {
        (self.x, self.y) = (x, y);
        self.streak.clear();
    }

    pub fn step(&mut self, x: f64, y: f64, dt: f64) {
        let lean = ((x - self.x) / dt.max(0.004) * 0.0008).clamp(-0.55, 0.55);
        if (x - self.x).hypot(y - self.y) > 0.3 {
            self.streak.push_front((self.x, self.y, 0.0));
        }
        self.streak.iter_mut().for_each(|p| p.2 += dt);
        while self.streak.back().is_some_and(|p| p.2 > STREAK) {
            self.streak.pop_back();
        }
        (self.x, self.y) = (x, y);

        self.tap = (self.tap - dt).max(0.0);
        let pressed = self.held || self.tap > 0.0;
        if !pressed && self.was_pressed {
            self.ring = 0.0;
        }
        self.was_pressed = pressed;
        self.ring = (self.ring + dt / 0.32).min(1.0);

        let goal = if pressed { 1.0 } else { 0.0 };
        let steps = (dt / 0.005).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as usize {
            self.press_speed += (1400.0 * (goal - self.press) - 48.0 * self.press_speed) * h;
            self.press += self.press_speed * h;
            self.tilt_speed += (260.0 * (lean - self.tilt) - 15.0 * self.tilt_speed) * h;
            self.tilt += self.tilt_speed * h;
            self.scroll_speed += (-420.0 * self.scroll - 26.0 * self.scroll_speed) * h;
            self.scroll = (self.scroll + self.scroll_speed * h).clamp(-1.0, 1.0);
        }

        let shape = self.shape.as_str();
        let sign = matches!(shape, "text" | "ew" | "ns" | "nwse" | "nesw" | "move" | "no");
        if sign && self.sign_kind != shape {
            self.sign_kind = shape.to_string();
        }
        let ease = 1.0 - (-24.0 * dt).exp();
        fade(&mut self.grab, self.dragging, ease);
        fade(&mut self.link, shape == "link", ease);
        fade(&mut self.sign, sign, ease);
        fade(&mut self.busy, shape == "busy", ease);
        fade(&mut self.seen, shape != "own" && shape != "none", ease); // the app shows its own pointer here, or none
        self.spin = (self.spin + dt * 5.5) % TAU;
    }

    /// Still springing, fading or turning, so it needs smooth frames even though the mouse is still.
    pub fn is_busy(&self) -> bool {
        let goal = if self.held { 1.0 } else { 0.0 };
        !self.streak.is_empty()
            || self.ring < 1.0
            || self.tap > 0.0
            || self.busy > 0.0
            || (self.press - goal).abs() + self.press_speed.abs() * 0.05 > 0.01
            || self.tilt.abs() + self.tilt_speed.abs() * 0.05 > 0.004
            || self.scroll.abs() + self.scroll_speed.abs() * 0.05 > 0.01
            || [self.grab, self.link, self.sign, self.seen].iter().any(|v| *v > 0.0 && *v < 1.0)
    }

    /// What it covers: left, top, right and bottom.
    pub fn area(&self) -> [f64; 4] {
        let start = [self.x - 27.0, self.y - 27.0, self.x + 27.0, self.y + 31.0];
        self.streak.iter().fold(start, |[l, t, r, b], p| [l.min(p.0 - 5.0), t.min(p.1 - 5.0), r.max(p.0 + 5.0), b.max(p.1 + 5.0)])
    }

    pub fn draw(&self, c: &mut Canvas, style: &Style) {
        if self.seen <= 0.01 {
            return;
        }
        let paw = if style.paw { 1.0 - style.plain } else { 0.0 };
        if paw < 1.0 {
            let look = if style.paw { PLAIN } else { LASER.mix(PLAIN, style.plain) };
            let power = lerp(style.power, 1.0, style.plain);
            let seen = self.seen * (1.0 - paw);
            c.save();
            c.alpha(seen);
            self.draw_streak(c, &look, power);
            c.translate(self.x, self.y);
            self.draw_dot(c, &look, power, seen);
            c.restore();
        }
        if paw > 0.0 {
            c.save();
            c.translate(self.x, self.y);
            self.draw_paw(c, style, self.seen * paw);
            c.restore();
        }
    }

    /// The paw floats over the screen: it presses down while you hold, grabs when you drag and swipes as you scroll.
    fn draw_paw(&self, c: &mut Canvas, style: &Style, seen: f64) {
        let press = self.press.clamp(-0.2, 1.2);
        let aside = self.sign; // makes room for the sign, which marks the exact spot
        c.save();
        c.alpha(seen);
        c.translate(aside * 11.0, aside * 11.0 + self.scroll * 4.0);
        let held = paw::Held {
            tilt: self.tilt,
            press: press * (1.0 - 0.5 * self.grab),
            curl: self.grab.max(0.45 * self.scroll.abs()),
            spread: (0.6 * self.link).max(press) * (1.0 - self.grab),
            lift: self.link * (1.0 - press.clamp(0.0, 1.0)),
            size: 0.85 * lerp(1.0, 0.62, aside),
            outline: style.outline,
        };
        paw::draw(c, style.skin, &held);
        c.restore();
        let ink = hex(0x1d1b1a);
        if self.busy > 0.02 {
            c.alpha(seen * self.busy);
            for (width, color) in [(4.4, WHITE.fade(0.9)), (2.2, ink)] {
                c.begin();
                c.arc(0.0, 0.0, 18.0, self.spin, self.spin + 1.9);
                c.stroke(&Ink::Flat(color), width);
            }
        }
        if aside > 0.02 {
            c.alpha(seen * aside);
            sign(c, &self.sign_kind, ink, WHITE);
        }
    }

    /// One tapering streak of light behind fast moves.
    fn draw_streak(&self, c: &mut Canvas, look: &Look, power: f64) {
        let points: Vec<(f64, f64)> = std::iter::once((self.x, self.y)).chain(self.streak.iter().map(|p| (p.0, p.1))).collect();
        let n = points.len();
        let end = points[n - 1];
        let length = (end.0 - self.x).hypot(end.1 - self.y);
        if n < 3 || length < 5.0 || power < 0.35 {
            return;
        }
        let edge = |way: f64| -> Vec<(f64, f64)> {
            (0..n)
                .map(|i| {
                    let (a, b, p) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)], points[i]);
                    let d = (b.0 - a.0).hypot(b.1 - a.1);
                    let w = 3.5 * (1.0 - i as f64 / (n - 1) as f64).powf(0.8) / if d == 0.0 { 1.0 } else { d };
                    (p.0 - way * (b.1 - a.1) * w, p.1 + way * (b.0 - a.0) * w)
                })
                .collect()
        };
        let (left, mut right) = (edge(1.0), edge(-1.0));
        right.reverse();
        c.begin();
        for side in [left, right] {
            // Curves through the middles, so a quick bend stays round
            c.line_to(side[0].0, side[0].1);
            for pair in side.windows(2).skip(1) {
                let (p, q) = (pair[0], pair[1]);
                c.quad_to(p.0, p.1, (p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
            }
            c.line_to(side[n - 1].0, side[n - 1].1);
        }
        c.close();
        let strength = smoothstep(5.0, 40.0, length) * power * look.shine;
        let light = [(0.0, look.glow.fade(0.85 * strength)), (0.45, look.glow.fade(0.42 * strength)), (1.0, look.glow.fade(0.0))];
        c.fill(&Ink::Linear([self.x, self.y, end.0, end.1], &light));
    }

    /// The dot. It fills up while you hold a button, gets a ring over links and becomes a slim bar over text.
    fn draw_dot(&self, c: &mut Canvas, look: &Look, power: f64, seen: f64) {
        let press = self.press.clamp(0.0, 1.15);
        let text = if self.sign_kind == "text" { self.sign } else { 0.0 };
        let arrows = self.sign - text;
        let p = power.clamp(0.12, 1.0);

        let r = lerp(lerp(8.0, 13.0, p), 10.5, press);
        let glow = [
            (0.0, look.glow.fade((0.55 + 0.4 * press) * p * look.shine)),
            (0.45, look.glow.fade((0.22 + 0.34 * press) * p * look.shine)),
            (1.0, look.glow.fade(0.0)),
        ];
        c.save();
        c.scale(lerp(1.0, 0.62, text), lerp(1.0, 1.25, text));
        c.begin();
        c.circle(0.0, 0.0, r);
        c.fill(&Ink::Radial([0.0, 0.0, 1.0, 0.0, 0.0, r], &glow));
        c.restore();

        let circle = |c: &mut Canvas, radius: f64, from: f64, to: f64, strength: f64| {
            c.begin();
            c.arc(0.0, 0.0, radius, from, to);
            c.stroke(&Ink::Flat(look.rim.fade(strength)), 3.3);
            c.stroke(&Ink::Flat(look.core.fade(strength)), 1.7);
        };
        let ring = self.link * (1.0 - 0.6 * press);
        if ring > 0.02 {
            circle(c, lerp(4.0, 8.4, ring), 0.0, TAU, ring * p);
        }
        if self.busy > 0.02 {
            circle(c, 9.0, self.spin, self.spin + 1.9, self.busy);
        }
        if self.ring < 1.0 {
            let left = 1.0 - self.ring;
            c.begin();
            c.circle(0.0, 0.0, lerp(6.0, 17.0, 1.0 - left * left));
            let color = if look.shine < 1.0 { look.rim } else { look.glow };
            c.stroke_flat_ends(&Ink::Flat(color.fade(0.8 * left)), 2.2 * left);
        }
        if arrows > 0.02 {
            c.save();
            c.alpha(seen * arrows);
            sign(c, &self.sign_kind, look.core, look.rim);
            c.restore();
        }

        let size = lerp(lerp(3.5, 4.6, press), 2.2, arrows) * lerp(0.75, 1.0, p) * if look.shine < 1.0 { 1.2 } else { 1.0 };
        let w = lerp(size, 1.5, text);
        let h = lerp(size, 9.0, text) + self.scroll.abs() * 2.6;
        c.translate(0.0, self.scroll * 3.0);
        let mut bar = |w: f64, h: f64, color: Rgba| {
            c.begin();
            c.pill(w, h);
            c.fill(&Ink::Flat(color));
        };
        bar(w + 1.1, h + 1.1, look.rim.fade(p));
        bar(w, h, look.core.fade(0.25 + 0.75 * p));
        let heart = lerp(0.5, 0.34, press);
        if p > 0.3 {
            bar(w * heart, h * lerp(heart, 0.75, text), look.hot.fade(p));
        }
    }
}

/// What the pointer means here: a text bar, resize arrows or "not here".
fn sign(c: &mut Canvas, kind: &str, ink: Rgba, rim: Rgba) {
    fn arrow(c: &mut Canvas, angle: f64) {
        let (sin, cos) = angle.sin_cos();
        let at = |x: f64, y: f64| (x * cos - y * sin, x * sin + y * cos);
        let mut line = |points: &[(f64, f64)]| {
            for (i, p) in points.iter().enumerate() {
                let (x, y) = at(p.0, p.1);
                if i == 0 { c.move_to(x, y) } else { c.line_to(x, y) }
            }
        };
        line(&[(-9.0, 0.0), (9.0, 0.0)]);
        for way in [-1.0, 1.0] {
            line(&[(way * 5.4, -3.6), (way * 9.0, 0.0), (way * 5.4, 3.6)]);
        }
    }
    c.begin();
    match kind {
        "text" => {
            for (from, to) in [((-2.6, -8.5), (2.6, -8.5)), ((-2.6, 8.5), (2.6, 8.5)), ((0.0, -8.5), (0.0, 8.5))] {
                c.move_to(from.0, from.1);
                c.line_to(to.0, to.1);
            }
        }
        "move" => {
            arrow(c, 0.0);
            arrow(c, FRAC_PI_2);
        }
        "no" => {
            c.circle(0.0, 0.0, 7.5);
            c.move_to(-5.3, -5.3);
            c.line_to(5.3, 5.3);
        }
        "ns" => arrow(c, FRAC_PI_2),
        "nwse" => arrow(c, FRAC_PI_4),
        "nesw" => arrow(c, -FRAC_PI_4),
        _ => arrow(c, 0.0),
    }
    c.stroke(&Ink::Flat(rim), 3.6);
    c.stroke(&Ink::Flat(ink), 1.6);
}

//! The few canvas calls the pet is drawn with, on top of tiny-skia. Red and blue are swapped, as Windows wants them.

use std::f64::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, PixmapMut, Point,
    RadialGradient, Shader, SpreadMode, Stroke, Transform,
};

/// Red, green and blue from 0 to 255, and how solid it is from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rgba(pub f64, pub f64, pub f64, pub f64);

pub const fn hex(v: u32) -> Rgba {
    Rgba((v >> 16 & 255) as f64, (v >> 8 & 255) as f64, (v & 255) as f64, 1.0)
}

impl Rgba {
    pub fn fade(self, alpha: f64) -> Rgba {
        Rgba(self.0, self.1, self.2, self.3 * alpha)
    }
    pub fn mix(self, o: Rgba, t: f64) -> Rgba {
        let at = |a: f64, b: f64| (a + (b - a) * t).round();
        Rgba(at(self.0, o.0), at(self.1, o.1), at(self.2, o.2), self.3 + (o.3 - self.3) * t)
    }
    /// How light it looks, from 0 to 1.
    pub fn light(self) -> f64 {
        (self.0 * 0.3 + self.1 * 0.59 + self.2 * 0.11) / 255.0
    }
    fn color(self, alpha: f64) -> Color {
        let at = |v: f64| (v / 255.0).clamp(0.0, 1.0) as f32;
        Color::from_rgba(at(self.2), at(self.1), at(self.0), (self.3 * alpha).clamp(0.0, 1.0) as f32).unwrap_or(Color::TRANSPARENT)
    }
}

pub type Stops = [(f64, Rgba)];

pub enum Ink<'a> {
    Flat(Rgba),
    /// x and y of both ends
    Linear([f64; 4], &'a Stops),
    /// x, y and radius of the inner and of the outer circle
    Radial([f64; 6], &'a Stops),
}

#[derive(Clone)]
struct State {
    /// a b c d e f, as in a canvas
    m: [f64; 6],
    alpha: f64,
    clip: Option<Rc<Mask>>,
}

pub struct Canvas<'a> {
    px: PixmapMut<'a>,
    now: State,
    saved: Vec<State>,
    path: PathBuilder,
}

impl<'a> Canvas<'a> {
    /// `zoom` is how many real pixels one unit takes, and `x`, `y` the pixel where the units start.
    pub fn new(px: PixmapMut<'a>, zoom: f64, x: f64, y: f64) -> Self {
        let now = State { m: [zoom, 0.0, 0.0, zoom, x, y], alpha: 1.0, clip: None };
        Self { px, now, saved: Vec::new(), path: PathBuilder::new() }
    }

    pub fn save(&mut self) {
        self.saved.push(self.now.clone());
    }
    pub fn restore(&mut self) {
        if let Some(state) = self.saved.pop() {
            self.now = state;
        }
    }
    pub fn alpha(&mut self, alpha: f64) {
        self.now.alpha = alpha;
    }
    pub fn translate(&mut self, x: f64, y: f64) {
        let [a, b, c, d, e, f] = self.now.m;
        self.now.m = [a, b, c, d, a * x + c * y + e, b * x + d * y + f];
    }
    pub fn rotate(&mut self, angle: f64) {
        let (s, co) = angle.sin_cos();
        let [a, b, c, d, e, f] = self.now.m;
        self.now.m = [a * co + c * s, b * co + d * s, c * co - a * s, d * co - b * s, e, f];
    }
    pub fn scale(&mut self, x: f64, y: f64) {
        let [a, b, c, d, e, f] = self.now.m;
        self.now.m = [a * x, b * x, c * y, d * y, e, f];
    }

    fn at(&self, x: f64, y: f64) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.now.m;
        ((a * x + c * y + e) as f32, (b * x + d * y + f) as f32)
    }
    fn zoom(&self) -> f64 {
        let [a, b, c, d, ..] = self.now.m;
        (a * d - b * c).abs().sqrt()
    }

    pub fn begin(&mut self) {
        self.path.clear();
    }
    pub fn move_to(&mut self, x: f64, y: f64) {
        let (x, y) = self.at(x, y);
        self.path.move_to(x, y);
    }
    pub fn line_to(&mut self, x: f64, y: f64) {
        let (x, y) = self.at(x, y);
        if self.path.is_empty() { self.path.move_to(x, y) } else { self.path.line_to(x, y) }
    }
    pub fn quad_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(x1, y1, x, y);
    }
    pub fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }
    pub fn close(&mut self) {
        self.path.close();
    }

    /// Part of an ellipse turned by `turn`, from one angle to the other. A smaller `to` goes the other way round.
    pub fn ellipse(&mut self, x: f64, y: f64, rx: f64, ry: f64, turn: f64, from: f64, to: f64) {
        let sweep = (to - from).clamp(-TAU, TAU);
        let steps = (sweep.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0);
        let h = sweep / steps;
        let k = 4.0 / 3.0 * (h / 4.0).tan();
        let (sin, cos) = turn.sin_cos();
        let at = |u: f64, v: f64| (x + u * rx * cos - v * ry * sin, y + u * rx * sin + v * ry * cos);
        let start = at(from.cos(), from.sin());
        self.line_to(start.0, start.1);
        for i in 0..steps as usize {
            let ((s0, c0), (s1, c1)) = ((from + h * i as f64).sin_cos(), (from + h * (i + 1) as f64).sin_cos());
            let (a, b, c) = (at(c0 - k * s0, s0 + k * c0), at(c1 + k * s1, s1 - k * c1), at(c1, s1));
            self.curve_to(a.0, a.1, b.0, b.1, c.0, c.1);
        }
    }
    pub fn arc(&mut self, x: f64, y: f64, r: f64, from: f64, to: f64) {
        self.ellipse(x, y, r, r, 0.0, from, to);
    }
    /// A whole ellipse of its own.
    pub fn oval(&mut self, x: f64, y: f64, rx: f64, ry: f64, turn: f64) {
        self.move_to(x + rx * turn.cos(), y + rx * turn.sin());
        self.ellipse(x, y, rx, ry, turn, 0.0, TAU);
        self.close();
    }
    pub fn circle(&mut self, x: f64, y: f64, r: f64) {
        self.oval(x, y, r, r, 0.0);
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close();
    }
    /// A bar with round ends, `w` and `h` being half its size.
    pub fn pill(&mut self, w: f64, h: f64) {
        let r = w.min(h);
        self.move_to(-w, r - h);
        for (x, y, turn) in [(r - w, r - h, 2.0), (w - r, r - h, 3.0), (w - r, h - r, 0.0), (r - w, h - r, 1.0)] {
            self.arc(x, y, r, turn * FRAC_PI_2, (turn + 1.0) * FRAC_PI_2);
        }
        self.close();
    }

    fn built(&self) -> Option<Path> {
        self.path.clone().finish()
    }

    fn paint(&self, ink: &Ink) -> Option<Paint<'static>> {
        let alpha = self.now.alpha;
        let shader = match ink {
            Ink::Flat(color) => Shader::SolidColor(color.color(alpha)),
            Ink::Linear([x0, y0, x1, y1], stops) => {
                let stops = stops.iter().map(|(at, c)| GradientStop::new(*at as f32, c.color(alpha))).collect();
                LinearGradient::new(point(*x0, *y0), point(*x1, *y1), stops, SpreadMode::Pad, self.turned())?
            }
            Ink::Radial([x0, y0, r0, x1, y1, r1], stops) => {
                // tiny-skia starts from a point, so go back to where the inner circle would have shrunk to one
                let back = r0 / (r1 - r0);
                let from = point(x0 - (x1 - x0) * back, y0 - (y1 - y0) * back);
                let at = |t: f64| ((t + back) / (1.0 + back)) as f32;
                let stops = stops.iter().map(|(t, c)| GradientStop::new(at(*t), c.color(alpha))).collect();
                RadialGradient::new(from, point(*x1, *y1), *r1 as f32, stops, SpreadMode::Pad, self.turned())?
            }
        };
        Some(Paint { shader, anti_alias: true, ..Default::default() })
    }
    fn turned(&self) -> Transform {
        let [a, b, c, d, e, f] = self.now.m.map(|v| v as f32);
        Transform::from_row(a, b, c, d, e, f)
    }

    pub fn fill(&mut self, ink: &Ink) {
        if let (Some(path), Some(paint)) = (self.built(), self.paint(ink)) {
            self.px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), self.now.clip.as_deref());
        }
    }
    pub fn stroke(&mut self, ink: &Ink, width: f64) {
        let (cap, join) = (LineCap::Round, LineJoin::Round);
        self.stroke_with(ink, Stroke { width: (width * self.zoom()) as f32, line_cap: cap, line_join: join, ..Default::default() });
    }
    pub fn stroke_flat_ends(&mut self, ink: &Ink, width: f64) {
        self.stroke_with(ink, Stroke { width: (width * self.zoom()) as f32, ..Default::default() });
    }
    fn stroke_with(&mut self, ink: &Ink, stroke: Stroke) {
        if let (Some(path), Some(paint)) = (self.built(), self.paint(ink)) {
            self.px.stroke_path(&path, &paint, &stroke, Transform::identity(), self.now.clip.as_deref());
        }
    }

    pub fn clip(&mut self) {
        self.clip_by(FillRule::Winding);
    }
    /// Keeps what lies in an odd number of the shapes, so a shape inside another cuts a hole.
    pub fn clip_with_holes(&mut self) {
        self.clip_by(FillRule::EvenOdd);
    }
    fn clip_by(&mut self, rule: FillRule) {
        let Some(mut mask) = self.now.clip.as_ref().map(|m| (**m).clone()).or_else(|| Mask::new(self.px.width(), self.px.height())) else {
            return;
        };
        match (self.built(), self.now.clip.is_some()) {
            (Some(path), true) => mask.intersect_path(&path, rule, true, Transform::identity()),
            (Some(path), false) => mask.fill_path(&path, rule, true, Transform::identity()),
            (None, _) => mask.clear(), // nothing gets through
        }
        self.now.clip = Some(Rc::new(mask));
    }
}

fn point(x: f64, y: f64) -> Point {
    Point::from_xy(x as f32, y as f32)
}

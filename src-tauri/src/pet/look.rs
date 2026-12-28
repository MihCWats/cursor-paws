//! Draws the pet, whichever of the eleven it is (see renderer.js).

use super::canvas::{hex, Canvas, Ink, Rgba};
use super::fx;
use super::hat::SantaHat;
use super::math::{lerp, project_dir, smoothstep, v3, wrap_angle, P, V3};
use super::skeleton::{Ear, LegS, Mood, Pose, Skeleton, BL, BR, FL, FR};
use super::skins::{Accessory, Pattern, Skin, Species};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub const WHITE: Rgba = hex(0xffffff);

type Pt = (f64, f64);

fn mix(a: Pt, b: Pt, t: f64) -> Pt {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}

/// Everything there is to know for one picture.
pub struct Look<'a> {
    pub skin: &'a Skin,
    pub skel: &'a Skeleton,
    pub pose: &'a Pose,
    pub s: f64,
    pub outline: f64, // how wide the white line around it is, 0 without one
}

/// Half the width of the torso, and what else is a bit bigger on a bear.
fn torso_r(skin: &Skin) -> f64 {
    if skin.is_bear() { 9.5 } else { 8.4 }
}

fn capsule(c: &mut Canvas, a: P, ra: f64, b: P, rb: f64, ink: &Ink) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    c.begin();
    if dx.hypot(dy) < 0.5 {
        c.circle(a.x, a.y, ra.max(rb));
    } else {
        let angle = dy.atan2(dx);
        c.arc(b.x, b.y, rb, angle + FRAC_PI_2, angle - FRAC_PI_2);
        c.arc(a.x, a.y, ra, angle - FRAC_PI_2, angle - 3.0 * FRAC_PI_2);
        c.close();
    }
    c.fill(ink);
}

/// Soft rings on a tail: how far along it and how wide each is.
struct Rings<'a> {
    color: Rgba,
    marks: &'a [(f64, f64)],
}

/// One smooth ribbon along the points, for tails and floppy ears. `tip` is a colour for its end and where that starts.
fn ribbon(c: &mut Canvas, pts: &[Pt], radii: &[f64], ink: &Ink, tip: Option<(Rgba, f64)>, rings: Option<Rings>, fill_folds: bool) {
    let end = pts.len() - 1;
    let mut line: Vec<(f64, f64, f64)> = Vec::with_capacity(end * 4 + 1); // x, y and radius
    for i in 0..end {
        let p0 = if i == 0 { pts[0] } else { mix(pts[i - 1], pts[i], 0.5) };
        let p2 = if i == end - 1 { pts[end] } else { mix(pts[i], pts[i + 1], 0.5) };
        for step in 0..4 {
            let t = step as f64 / 4.0;
            let (x, y) = mix(mix(p0, pts[i], t), mix(pts[i], p2, t), t);
            line.push((x, y, lerp(radii[i], radii[i + 1], t)));
        }
    }
    line.push((pts[end].0, pts[end].1, radii[end]));

    let last = line.len() - 1;
    let sides: Vec<[Pt; 2]> = (0..=last)
        .map(|i| {
            let ((x0, y0, _), (x1, y1, _)) = (line[i.saturating_sub(1)], line[(i + 1).min(last)]);
            let (dx, dy) = (x1 - x0, y1 - y0);
            let len = dx.hypot(dy);
            let len = if len == 0.0 { 1.0 } else { len };
            let (x, y, r) = line[i];
            [(x - dy / len * r, y + dx / len * r), (x + dy / len * r, y - dx / len * r)]
        })
        .collect();
    // Pointing at the viewer, a thick ribbon folds over itself and would get holes
    let folded = fill_folds
        && (1..=last).any(|i| {
            let (dx, dy) = (line[i].0 - line[i - 1].0, line[i].1 - line[i - 1].1);
            (0..2).any(|k| (sides[i][k].0 - sides[i - 1][k].0) * dx + (sides[i][k].1 - sides[i - 1][k].1) * dy < 0.0)
        });
    let trace = |c: &mut Canvas| {
        c.begin();
        if folded {
            line.iter().for_each(|&(x, y, r)| c.circle(x, y, r));
            return;
        }
        sides.iter().for_each(|side| c.line_to(side[0].0, side[0].1));
        let heading = |a: usize, b: usize| (line[b].1 - line[a].1).atan2(line[b].0 - line[a].0);
        let (tip, base) = (heading(last - 1, last), heading(0, 1));
        c.arc(line[last].0, line[last].1, line[last].2, tip + FRAC_PI_2, tip - FRAC_PI_2);
        sides[..last].iter().rev().for_each(|side| c.line_to(side[1].0, side[1].1));
        c.arc(line[0].0, line[0].1, line[0].2, base - FRAC_PI_2, base - 3.0 * FRAC_PI_2);
        c.close();
    };
    trace(c);
    c.fill(ink);
    if tip.is_none() && rings.is_none() {
        return;
    }

    // Clipped, so nothing sticks out past the fur
    c.save();
    c.clip();
    if let Some(Rings { color, marks }) = rings {
        for &(at, width) in marks {
            let i = (at * last as f64).round() as usize;
            let (x, y, r) = line[i];
            let (sin, cos) = (line[i + 1].1 - line[i - 1].1).atan2(line[i + 1].0 - line[i - 1].0).sin_cos();
            let (ux, uy) = (cos * r, sin * r);
            // Bowed towards the tip, as if it wraps around
            c.begin();
            c.move_to(x - ux * 0.55 - uy * 1.5, y - uy * 0.55 + ux * 1.5);
            c.quad_to(x + ux * 0.9, y + uy * 0.9, x - ux * 0.55 + uy * 1.5, y - uy * 0.55 - ux * 1.5);
            c.stroke_flat_ends(&Ink::Flat(color), width);
        }
    }
    if let Some((color, from)) = tip {
        let (start, end) = (line[((last + 1) as f64 * from) as usize], line[last]);
        c.begin();
        c.circle(end.0, end.1, ((end.0 - start.0).hypot(end.1 - start.1) + start.2 * 1.6) * 0.85);
        c.fill(&Ink::Flat(color));
    }
    c.restore();
}

/// A softly pear-shaped head, a little narrower across the brow and fuller at the cheeks.
fn head_path(c: &mut Canvas, rx: f64, ry: f64) {
    c.begin();
    add_head(c, rx, ry, 1.0);
}

/// `way` -1 traces it mirrored, against the direction of the others, so that it cuts a hole.
pub fn add_head(c: &mut Canvas, rx: f64, ry: f64, way: f64) {
    let rx = rx * way;
    c.move_to(0.0, -ry);
    c.curve_to(rx * 0.72, -ry, rx * 1.05, -ry * 0.36, rx * 1.02, ry * 0.16);
    c.curve_to(rx * 0.98, ry * 0.76, rx * 0.54, ry * 1.02, 0.0, ry * 1.01);
    c.curve_to(-rx * 0.54, ry * 1.02, -rx * 0.98, ry * 0.76, -rx * 1.02, ry * 0.16);
    c.curve_to(-rx * 1.05, -ry * 0.36, -rx * 0.72, -ry, 0.0, -ry);
    c.close();
}

/// The curved ear of a cat or fox, `[b1, b2, tip]`. `open` narrows it down to nothing: used for the inside of an ear that
/// turns away. `expand` makes it that much bigger all around.
fn pointed_ear(c: &mut Canvas, [b1, b2, tip]: [Pt; 3], s: f64, expand: f64, ink: &Ink, open: f64) {
    let (mx, my) = mix(b1, b2, 0.5);
    let len = (tip.0 - mx).hypot(tip.1 - my);
    let len = if len == 0.0 { 1.0 } else { len };
    let (ax, ay) = ((tip.0 - mx) / len, (tip.1 - my) / len);
    let (hx, hy) = ((b2.0 - b1.0) * 0.5, (b2.1 - b1.1) * 0.5);
    // Seen edge-on its base lines up with its tip, so it's kept at least this wide across
    let across = hy * ax - hx * ay;
    let min_half = (2.7 * s * open).max(0.01);
    let wide = if across < 0.0 { -1.0 } else { 1.0 } * across.abs().max(min_half);
    let slant = (hx * ax + hy * ay) * smoothstep(0.0, min_half, across.abs());
    let p1 = (mx - ax * slant + ay * wide, my - ay * slant - ax * wide);
    let p2 = (mx + ax * slant - ay * wide, my + ay * slant + ax * wide);
    let bend = |p: Pt| (lerp(p.0, tip.0, 0.55) + (p.0 - mx) * 0.25, lerp(p.1, tip.1, 0.55) + (p.1 - my) * 0.25);
    let (c1, c2) = (bend(p1), bend(p2));
    c.begin();
    c.move_to(p1.0, p1.1);
    c.quad_to(c1.0, c1.1, tip.0, tip.1);
    c.quad_to(c2.0, c2.1, p2.0, p2.1);
    c.close();
    c.fill(ink);
    c.stroke(ink, if expand > 0.0 { expand * 2.15 } else { 2.0 * s * open });
}

fn bunny_ear(c: &mut Canvas, [b1, b2, tip]: [Pt; 3], s: f64, expand: f64, ink: &Ink, open: f64) {
    let base = mix(b1, b2, 0.5);
    let (x, y) = mix(base, tip, 0.52);
    let len = (tip.0 - base.0).hypot(tip.1 - base.1);
    c.begin();
    c.oval(x, y, len * 0.56 + expand, 3.6 * s * open + expand, (tip.1 - base.1).atan2(tip.0 - base.0));
    c.fill(ink);
}

/// Fills a stripe between two edges. `at(u, side)` gives the edge on either side (1 or -1), `u` running 0 to 1 along it.
fn stripe(c: &mut Canvas, color: Rgba, at: impl Fn(f64, f64) -> Pt) {
    const STEPS: usize = 16;
    c.begin();
    for i in 0..=STEPS {
        let p = at(i as f64 / STEPS as f64, 1.0);
        c.line_to(p.0, p.1);
    }
    for i in (0..=STEPS).rev() {
        let p = at(i as f64 / STEPS as f64, -1.0);
        c.line_to(p.0, p.1);
    }
    c.close();
    c.fill(&Ink::Flat(color));
}

/// Half the width of a stripe: full where it starts (0), tapering to a point (1).
fn stripe_half_width(f: f64) -> f64 {
    1.2 * (1.0 - f * f).max(0.0).powf(0.75)
}

/// Fills a round patch of fur wrapped on a ball, so it turns with the pet and slides out of sight round the edge. `middle`
/// and `across` say where the patch sits and which way it is wide, `wide` and `tall` how far it reaches, in radians.
/// `put` places a point of the unit ball, as seen from the front.
fn patch(c: &mut Canvas, ink: &Ink, middle: V3, across: V3, wide: f64, tall: f64, put: impl Fn(f64, f64) -> Pt) {
    const STEPS: usize = 48;
    let over = across.cross(middle);
    let rim: Vec<P> = (0..STEPS)
        .map(|i| {
            let (sin, cos) = (i as f64 / STEPS as f64 * TAU).sin_cos();
            let reach = 1.0 / (cos / wide).hypot(sin / tall);
            project_dir(middle * reach.cos() + across * (reach.sin() * cos) + over * (reach.sin() * sin))
        })
        .collect();
    let seen = |i: usize| rim[i % STEPS].z > 0.0;
    let first = (0..STEPS).find(|&i| seen(i) && !seen(i + STEPS - 1));
    if first.is_none() && !seen(0) {
        return; // all of it is round the far side
    }
    c.begin();
    let from = first.unwrap_or(0);
    let mut last = from;
    for i in (from..from + STEPS).take_while(|&i| seen(i)) {
        last = i % STEPS;
        let p = put(rim[last].x, rim[last].y);
        c.line_to(p.0, p.1);
    }
    if let Some(first) = first {
        // Close it along the edge of the ball, the short way round
        let start = rim[last].y.atan2(rim[last].x);
        let turn = wrap_angle(rim[first].y.atan2(rim[first].x) - start);
        for i in 0..=12 {
            let (sin, cos) = (start + turn * i as f64 / 12.0).sin_cos();
            let p = put(cos, sin);
            c.line_to(p.0, p.1);
        }
    }
    c.close();
    c.fill(ink);
}

/// Up the neck, the way the chest faces, and across.
struct Chest {
    neck: V3,
    front: V3,
    side: V3,
}

impl Chest {
    fn new(skel: &Skeleton) -> Self {
        let neck = (skel.neckW - skel.chestW).unit();
        let ahead = skel.chestW - skel.pelvisW;
        let front = (ahead - neck * ahead.dot(neck)).unit();
        Self { neck, front, side: front.cross(neck) }
    }
}

/// `z` is towards the viewer.
#[derive(Clone, Copy)]
pub struct Ball {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
}

/// The head, or another round thing that a ball can stand out from.
#[derive(Clone, Copy)]
pub struct Skull {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rx: f64,
    pub ry: f64,
    pub angle: f64,
}

/// Adds the outline of the part of a ball that is nearer to the viewer than the head, both taken as solid. It grows and
/// shrinks smoothly as the pet turns, so the body never jumps from behind the head to the front. False if there is none.
pub fn ball_over_head(c: &mut Canvas, ball: Ball, head: &Skull) -> bool {
    let gap = (ball.x - head.x).hypot(ball.y - head.y);
    if gap > ball.r + head.rx || ball.z + ball.r < head.z {
        return false;
    }
    let (sin, cos) = head.angle.sin_cos();
    let lead = |x: f64, y: f64| {
        let (dx, dy) = (x - head.x, y - head.y);
        let m = ((dx * cos + dy * sin) / head.rx).powi(2) + ((dy * cos - dx * sin) / head.ry).powi(2);
        let skull = if m < 1.0 { (1.0 - m).sqrt() } else { 3.0 - 3.0 * m.sqrt() };
        ball.z + (ball.r.powi(2) - (x - ball.x).powi(2) - (y - ball.y).powi(2)).max(0.0).sqrt() - head.z - head.ry * skull
    };
    // Start from the point where the ball stands out most, then feel outwards for the edge
    let (ux, uy) = if gap > 0.01 { ((ball.x - head.x) / gap, (ball.y - head.y) / gap) } else { (0.0, 1.0) };
    let mut best = 0.0;
    let mut found = None;
    for i in -6..=6 {
        let t = i as f64 / 6.2 * ball.r;
        if (gap + t).abs() > head.rx * 1.05 {
            continue;
        }
        let value = lead(ball.x + ux * t, ball.y + uy * t);
        if value > best {
            best = value;
            found = Some(t);
        }
    }
    let Some(at) = found else { return false };
    let (x, y) = (ball.x + ux * at, ball.y + uy * at);
    for i in 0..32 {
        let (dy, dx) = (i as f64 / 32.0 * TAU).sin_cos();
        let b = (x - ball.x) * dx + (y - ball.y) * dy;
        let rim = -b + (b * b + ball.r.powi(2) - at * at).max(0.0).sqrt();
        let (mut near, mut far) = (0.0, rim);
        for k in 1..=5 {
            let t = rim * k as f64 / 5.0;
            if lead(x + dx * t, y + dy * t) < 0.0 {
                far = t;
                break;
            }
            near = t;
        }
        for _ in 0..5 {
            if far <= near {
                break;
            }
            let t = (near + far) / 2.0;
            if lead(x + dx * t, y + dy * t) < 0.0 { far = t } else { near = t }
        }
        let p = (x + dx * near, y + dy * near);
        if i == 0 { c.move_to(p.0, p.1) } else { c.line_to(p.0, p.1) }
    }
    c.close();
    true
}

/// Places things on the face. They keep their distances while it is towards the viewer, then slide round the cheek and out
/// of sight as the head turns. Points are relative to the head, before its own tilt.
struct Face<'a> {
    skel: &'a Skeleton,
    rx: f64,
    ry: f64,
    sin: f64,
    cos: f64,
}

#[derive(Clone, Copy)]
struct Spot {
    x: f64,
    y: f64,
    facing: f64, // 1 when it points at the viewer, below 0 once it is out of sight
}

const FLAT: f64 = 0.78; // how close together the features stay, against a true ball

impl Face<'_> {
    /// The direction out of the head for a spot this far right and up on the face, seen from the front.
    fn toward(&self, right: f64, above: f64) -> V3 {
        let s = self.skel.scale;
        let r = right * s / (self.rx * FLAT);
        let u = above * s / (self.ry * FLAT);
        let f = (1.0 - r * r - u * u).max(0.0).sqrt();
        (self.skel.front * f + self.skel.up * u + self.skel.side * r).unit()
    }
    fn on_head(&self, x: f64, y: f64, k: f64) -> Pt {
        ((x * self.cos + y * self.sin) * self.rx * k, (y * self.cos - x * self.sin) * self.ry * k)
    }
    /// Puts a point of the unit ball on the canvas.
    fn put(&self, x: f64, y: f64) -> Pt {
        let far = x.hypot(y);
        self.on_head(x, y, if far > 0.999 { 1.2 } else { FLAT + (1.0 - FLAT) * far.powi(16) }) // past the edge the clip trims it
    }
    fn at(&self, right: f64, above: f64) -> Spot {
        let p = project_dir(self.toward(right, above));
        let len = p.x.hypot(p.y);
        let rim = 0.998 / if len == 0.0 { 1.0 } else { len }; // a spot never goes past the edge, only patches do
        let k = if p.z < 0.0 { rim } else { rim.min(1.0) };
        let (x, y) = self.put(p.x * k, p.y * k);
        Spot { x, y, facing: p.z }
    }
    /// `which` is -1 for the left one and 1 for the right. The eye nearest the viewer stays back as the head turns side on,
    /// so there is always room between it and the nose, and slides to the edge after that.
    fn eye(&self, which: f64, right: f64, above: f64) -> Spot {
        let spot = self.at(which * right, above);
        let ahead = project_dir(self.skel.front);
        let near = smoothstep(0.3, 0.8, which * self.skel.side.depth());
        let back = 2.9 * self.skel.scale * near * (1.0 - smoothstep(-0.05, 0.7, ahead.z)) * smoothstep(-0.5, -0.2, ahead.z);
        Spot {
            x: spot.x - (ahead.x * self.cos + ahead.y * self.sin) * back,
            y: spot.y - (ahead.y * self.cos - ahead.x * self.sin) * back,
            facing: spot.facing,
        }
    }
    /// The nose and mouth stand out from the face: they keep ahead of the eyes and end up at its tip from the side.
    fn snout(&self, right: f64, above: f64) -> Spot {
        let p = project_dir(self.toward(right, above));
        let (x, y) = self.on_head(p.x, p.y, 0.8 + 0.19 * if p.z < 0.0 { 1.0 } else { p.x.hypot(p.y).powi(4) });
        Spot { x, y, facing: p.z }
    }
    /// Fills a patch of fur wrapped on the face.
    fn patch(&self, c: &mut Canvas, ink: &Ink, right: f64, above: f64, wide: f64, tall: f64) {
        let middle = self.toward(right, above);
        let s = self.skel.scale;
        let across = middle.cross(self.skel.up).unit();
        patch(c, ink, middle, across, wide * s / (self.rx * FLAT), tall * s / (self.ry * FLAT), |x, y| self.put(x, y));
    }
    /// Fills a mark running down the face, only the stretch the viewer can see. `spot(u, edge)` says where it is.
    fn mark(&self, c: &mut Canvas, color: Rgba, spot: impl Fn(f64, f64) -> Pt) {
        const STEPS: usize = 12;
        let at = |u: f64, edge: f64| {
            let (right, above) = spot(u, edge);
            self.at(right, above)
        };
        let mut seen: Option<Pt> = None;
        let mut before = at(0.0, 0.0).facing;
        if before > 0.0 {
            seen = Some((0.0, 0.0));
        }
        for i in 1..=STEPS {
            let u = i as f64 / STEPS as f64;
            let now = at(u, 0.0).facing;
            let edge = (i as f64 - 1.0 + before / (before - now)) / STEPS as f64; // where it goes over the edge
            if now > 0.0 {
                seen = Some((seen.map_or(edge, |s| s.0), u));
            } else if before > 0.0 {
                seen = seen.map(|s| (s.0, edge));
            }
            before = now;
        }
        if let Some((from, to)) = seen {
            stripe(c, color, |u, side| {
                let p = at(lerp(from, to, u), side);
                (p.x, p.y)
            });
        }
    }
}

/// How wide something on the face still looks, from 1 when it faces the viewer down to 0 at the edge of the head.
fn foreshorten(facing: f64) -> f64 {
    ((facing + 0.03) / 1.03).clamp(0.0, 1.0).powf(0.62)
}

fn fill_oval(c: &mut Canvas, x: f64, y: f64, rx: f64, ry: f64, color: Rgba) {
    c.begin();
    c.oval(x, y, rx, ry, 0.0);
    c.fill(&Ink::Flat(color));
}

enum Part {
    Tail,
    TailBall,
    TailBallOverRump,
    Leg(usize, f64),
    Torso,
    TorsoOverHead,
    Charm,
    /// Which one, how much of its inside shows, and how much of it the skull hides if it is drawn over the head
    Ear(usize, f64, Option<f64>),
    Head,
    Hat,
}

impl Look<'_> {
    /// Draws all of it, squashed towards the floor when it just landed.
    pub fn draw(&self, c: &mut Canvas, shadow: bool) {
        let (skel, press) = (self.skel, self.pose.press);
        c.save();
        if press != 0.0 {
            c.translate(skel.x, skel.y);
            c.scale(1.0 + press * 0.5, 1.0 - press);
            c.translate(-skel.x, -skel.y);
        }
        if shadow {
            self.shadow(c);
        }
        let hat = self.skin.has_hat().then(|| SantaHat::new(skel));
        let tail_ball = self.tail_ball();
        if self.outline > 0.0 {
            self.white_line(c, tail_ball, hat.as_ref());
        }
        self.body(c, tail_ball, hat.as_ref());
        fx::draw(c, self);
        c.restore();
    }

    fn shadow(&self, c: &mut Canvas) {
        let (s, x, y) = (self.s, self.skel.x, self.skel.y + 2.0 * self.s);
        let lift = (self.pose.body.y / 28.0).clamp(0.0, 0.55);
        let rx = 23.0 * s * self.pose.shadow[0] * (1.0 - lift * 0.28);
        let ry = 9.8 * s * self.pose.shadow[1] * (1.0 - lift * 0.28);
        let dark = hex(0x181610);
        let stops = [(0.0, dark.fade(0.18 * (1.0 - lift * 0.5))), (1.0, dark.fade(0.0))];
        c.begin();
        c.oval(x, y, rx, ry, 0.0);
        c.fill(&Ink::Radial([x, y, 2.0 * s, x, y, rx.max(4.0)], &stops));
    }

    /// How thick the tail is along its length. Curled up, a fluffy one is a tuft and a thin one disappears in the fur.
    fn tail_radii(&self) -> [f64; 7] {
        let tuck = self.pose.tail_tuck;
        let (radii, left) = match self.skin.species {
            Species::Fox => ([3.4, 5.2, 6.8, 7.2, 6.2, 4.4, 1.8], 1.0 - 0.35 * tuck),
            Species::Dog => ([3.3, 3.4, 3.5, 3.2, 2.7, 2.2, 1.7], 1.0 - smoothstep(0.45, 0.95, tuck)),
            _ => ([3.2, 3.0, 2.8, 2.7, 2.5, 2.3, 1.9], 1.0 - smoothstep(0.45, 0.95, tuck)),
        };
        radii.map(|r| r * self.s * left)
    }

    /// The bunny's cotton ball or the bear's stub. The bunny's stays at the surface of the rump, where a curled up pet would
    /// sit on it.
    fn tail_ball(&self) -> Option<Ball> {
        let (fluffy, r) = match self.skin.species {
            Species::Bunny => (true, 5.6),
            Species::Bear => (false, 4.2),
            _ => return None,
        };
        let tip = self.skel.tail_tipW - self.skel.pelvisW;
        let length = tip.dot(tip).sqrt();
        let length = if length == 0.0 { 1.0 } else { length };
        let least = if fluffy { (torso_r(self.skin) + 0.8) * (1.0 - self.pose.tail_tuck) } else { 0.0 };
        let at = self.skel.at(self.skel.pelvisW + tip * (length.max(least) / length));
        Some(Ball { x: at.x, y: at.y, z: at.z * self.s, r: r * self.s })
    }

    fn draw_tail_ball(&self, c: &mut Canvas, Ball { x, y, r, .. }: Ball) {
        let skin = self.skin;
        let fluffy = skin.species == Species::Bunny;
        let stops = if fluffy {
            [(0.0, skin.coat_light), (0.4, skin.belly), (1.0, skin.coat_dark)]
        } else {
            [(0.0, skin.coat.mix(skin.coat_light, 0.6)), (0.5, skin.coat), (1.0, skin.coat_dark)]
        };
        c.begin();
        if fluffy {
            // Seven soft tufts
            c.circle(x, y, r * 0.8);
            for i in 0..7 {
                let (sin, cos) = (i as f64 / 7.0 * TAU - 0.3).sin_cos();
                c.circle(x + cos * r * 0.5, y + sin * r * 0.5, r * 0.54);
            }
        } else {
            c.circle(x, y, r);
        }
        c.fill(&Ink::Radial([x - r * 0.3, y - r * 0.4, r * 0.1, x, y, r * 1.1], &stops));
    }

    /// `grow` and `ink` are for the white line around it.
    fn tail(&self, c: &mut Canvas, grow: f64, white: bool) {
        let skin = self.skin;
        let radii = self.tail_radii().map(|r| r + grow);
        let pts: Vec<Pt> = self.skel.tail.iter().map(|p| (p.x, p.y)).collect();
        let (color, tip) = match skin.pattern {
            _ if white => (WHITE, None),
            Pattern::Tabby => (skin.coat, Some((skin.stripe, 0.9))),
            Pattern::Siamese | Pattern::Spotted => (skin.stripe, None),
            Pattern::Fox => (skin.coat, Some((skin.belly, 0.56))),
            Pattern::Calico => (skin.stripe, Some((skin.patch, 0.78))),
            Pattern::Tuxedo => (skin.coat, Some((skin.belly, 0.78))),
            Pattern::Solid => (skin.coat, None),
        };
        if self.pose.tail_tuck > 0.7 {
            // Curled up into a tuft: too short for a ribbon, so a row of balls
            for (i, p) in pts.iter().enumerate() {
                let end = tip.filter(|(_, from)| i as f64 / (pts.len() - 1) as f64 >= *from);
                c.begin();
                c.circle(p.0, p.1, radii[i]);
                c.fill(&Ink::Flat(end.map_or(color, |(tip, _)| tip)));
            }
            return;
        }
        let marks = [(0.54, 1.4 * self.s), (0.71, 1.7 * self.s)];
        let rings = (!white && skin.pattern == Pattern::Tabby).then_some(Rings { color: skin.coat_dark, marks: &marks });
        ribbon(c, &pts, &radii, &Ink::Flat(color), tip, rings, true);
    }

    /// How thick a leg is at the hip, the knee and the paw.
    fn leg_radii(&self) -> [f64; 3] {
        if self.skin.is_bear() { [4.0, 3.5, 3.7] } else { [3.4, 2.95, 3.2] }.map(|r| r * self.s)
    }

    fn leg(&self, c: &mut Canvas, i: usize, far: f64) {
        let (leg, skin): (&LegS, _) = (&self.skel.legs[i], self.skin);
        let patched = skin.pattern == Pattern::Calico && (i == FL || i == BR);
        let ink = Ink::Flat(if patched { skin.stripe } else { skin.coat.mix(skin.coat_dark, far) }); // a far one is darker
        let [top, mid, paw] = self.leg_radii();
        capsule(c, leg.hip, top, leg.knee, mid, &ink);
        capsule(c, leg.knee, mid, leg.paw, paw, &ink);
        if skin.paw_tip != skin.coat {
            let from = P { x: lerp(leg.knee.x, leg.paw.x, 0.55), y: lerp(leg.knee.y, leg.paw.y, 0.55), z: 0.0 };
            capsule(c, from, mid * 0.96, leg.paw, paw * 0.98, &Ink::Flat(skin.paw_tip));
        }
        if far < 1.0 && skin.pattern == Pattern::Solid {
            // Soft shine on the near paws, so they stand out on a plain coat
            let P { x, y, .. } = leg.paw;
            c.begin();
            c.circle(x, y, paw);
            let stops = [(0.0, WHITE.fade(0.13 * (1.0 - far))), (1.0, WHITE.fade(0.0))];
            c.fill(&Ink::Radial([x - paw * 0.2, y - paw * 0.4, 0.0, x, y, paw], &stops));
        }
    }

    fn torso_shape(&self, c: &mut Canvas, grow: f64, ink: &Ink) {
        let (skel, s, r) = (self.skel, self.s, torso_r(self.skin));
        capsule(c, skel.pelvis, r * s + grow, skel.mid, (r + 0.8) * s + grow, ink);
        capsule(c, skel.mid, (r + 0.8) * s + grow, skel.chest, r * s + grow, ink);
        capsule(c, skel.chest, (r - 0.5) * s + grow, skel.neck, 7.6 * s + grow, ink);
    }

    fn torso(&self, c: &mut Canvas) {
        let (skel, skin, s) = (self.skel, self.skin, self.s);
        let (mid, r) = (skel.mid, torso_r(skin));
        let stops = [(0.0, skin.coat_light), (0.45, skin.coat), (1.0, skin.coat_dark)];
        self.torso_shape(c, 0.0, &Ink::Linear([mid.x, mid.y - 12.0 * s, mid.x, mid.y + 12.0 * s], &stops));

        let (middle, rump) = ((mid, (r + 0.8) * s), (skel.pelvis, r * s));
        match skin.pattern {
            Pattern::Tabby => self.back_stripes(c),
            Pattern::Tuxedo | Pattern::Fox => self.chest_patch(c, 1.5, 1.05),
            Pattern::Calico => {
                // On the hips, where they show however the pet sits, and the other colour higher up each side
                self.body_patch(c, middle, skin.patch, [0.2, 0.75, -0.6], 0.5);
                self.body_patch(c, middle, skin.stripe, [0.2, 0.75, 0.6], 0.5);
                self.body_patch(c, rump, skin.stripe, [0.1, 0.05, -1.0], 0.9);
                self.body_patch(c, rump, skin.patch, [0.1, 0.05, 1.0], 0.85);
            }
            Pattern::Spotted => {
                self.body_patch(c, rump, skin.stripe, [0.1, 0.05, -1.0], 0.9);
                self.body_patch(c, rump, skin.stripe, [0.1, 0.05, 1.0], 0.9);
            }
            _ if skin.is_bear() => {
                c.save();
                c.alpha(0.45);
                self.chest_patch(c, 0.75, 0.75);
                c.restore();
            }
            _ => {}
        }
        if let Accessory::Bowtie(color) | Accessory::Bell(color) | Accessory::Collar(color) = skin.accessory {
            self.collar(c, color);
        }
    }

    /// Stripes that wrap over the back, widest on the spine and pointed down each flank. Only what faces the viewer is drawn.
    fn back_stripes(&self, c: &mut Canvas) {
        const REACH: f64 = 1.45; // how far down the flanks they go, in radians from the spine
        let skel = self.skel;
        let rear = (skel.midW - skel.pelvisW).unit();
        let front = (skel.chestW - skel.midW).unit();
        let back = skel.backW - skel.midW;
        for t in [0.14, 0.42, 0.7] {
            let center = if t < 0.5 { skel.pelvisW.lerp(skel.midW, t * 2.0) } else { skel.midW.lerp(skel.chestW, t * 2.0 - 1.0) };
            let r = torso_r(self.skin) + 0.8 * (1.0 - (t * 2.0 - 1.0f64).abs());
            let axis = rear.lerp(front, t).unit();
            let up = (back - axis * back.dot(axis)).unit();
            let side = axis.cross(up);
            let facing = side.depth().atan2(up.depth());
            let (from, to) = ((facing - FRAC_PI_2).max(-REACH), (facing + FRAC_PI_2).min(REACH));
            if to <= from {
                continue; // belly up
            }
            stripe(c, self.skin.stripe, |u, edge| {
                let angle = lerp(from, to, u);
                let f = angle.abs() / REACH;
                let on_skin = center + up * (angle.cos() * r) + side * (angle.sin() * r);
                let p = skel.at(on_skin + axis * (edge * stripe_half_width(f) - 0.9 * (f * PI).sin()));
                (p.x, p.y)
            });
        }
    }

    fn chest_patch(&self, c: &mut Canvas, wide: f64, tall: f64) {
        let Chest { neck, front, side } = Chest::new(self.skel);
        let (at, r) = (self.skel.chest, torso_r(self.skin) * self.s);
        let ink = Ink::Flat(self.skin.belly);
        patch(c, &ink, (front + neck * 0.2).unit(), side, wide, tall, |x, y| (at.x + x * r, at.y + y * r));
    }

    /// A patch on the back or flank, placed by how far it sits forward, up and to the right.
    fn body_patch(&self, c: &mut Canvas, (at, r): (P, f64), color: Rgba, [forward, upward, right]: [f64; 3], size: f64) {
        let axis = (self.skel.midW - self.skel.pelvisW).unit();
        let back = self.skel.backW - self.skel.midW;
        let up = (back - axis * back.dot(axis)).unit();
        let middle = (axis * forward + up * upward + axis.cross(up) * right).unit();
        // Shrinks as it turns away, so no thin rim of it is left lying across the body
        let seen = size * smoothstep(0.05, 0.5, middle.depth());
        if seen >= 0.08 {
            let across = middle.cross(up).unit();
            patch(c, &Ink::Flat(color), middle, across, seen, seen * 0.85, |x, y| (at.x + x * r, at.y + y * r));
        }
    }

    /// The strap runs round the neck; only the half facing the viewer is drawn.
    fn collar(&self, c: &mut Canvas, color: Rgba) {
        let Chest { neck, front, side } = Chest::new(self.skel);
        let center = self.skel.chestW + neck * COLLAR_UP;
        let facing = side.depth().atan2(front.depth());
        stripe(c, color, |u, edge| {
            let (sin, cos) = (facing + (u - 0.5) * PI).sin_cos();
            let p = self.skel.at(center + front * (cos * COLLAR_R) + side * (sin * COLLAR_R) + neck * (edge * 1.35));
            (p.x, p.y)
        });
    }

    /// The bell or bow at the front of the collar.
    fn charm(&self, c: &mut Canvas) {
        let s = self.s;
        let Chest { neck, front, side } = Chest::new(self.skel);
        let at = self.skel.chestW + neck * COLLAR_UP + front * (COLLAR_R + 0.6);
        let place = |across: f64, up: f64| self.skel.at(at + side * across + neck * up);
        // Curled up with the head tucked down over it: leave it out, or its ends would peek out beside the cheek
        let tuck = self.skel.headW - self.skel.chestW;
        if tuck.dot(tuck).sqrt() < 7.0 {
            return;
        }
        if let Accessory::Bowtie(color) = self.skin.accessory {
            let middle = place(0.0, 0.0);
            for way in [-1.0, 1.0] {
                let (top, bottom) = (place(way * 4.5, 2.5), place(way * 4.5, -2.5));
                c.begin();
                c.move_to(middle.x, middle.y);
                c.line_to(top.x, top.y);
                c.line_to(bottom.x, bottom.y);
                c.close();
                c.fill(&Ink::Flat(color));
                c.stroke(&Ink::Flat(color), 0.8 * s);
            }
            fill_oval(c, middle.x, middle.y, 1.9 * s, 1.9 * s, hex(0xff6b6b));
        } else {
            let bell = place(0.0, -1.6);
            fill_oval(c, bell.x, bell.y, 2.7 * s, 2.7 * s, hex(0xe5e7eb));
            fill_oval(c, bell.x - 0.7 * s, bell.y - 0.7 * s, 0.9 * s, 0.9 * s, WHITE);
        }
    }

    fn ear_shape(&self, c: &mut Canvas, ear: &Ear, expand: f64, ink: &Ink) {
        let s = self.s;
        let corners = [&ear.b1, &ear.b2, &ear.tip].map(|p| (p.x, p.y));
        match self.skin.species {
            Species::Bear => {
                // A thick round disc that turns with the head, so it's slim from the side
                let P { x, y, z } = ear.face;
                let slim = (4.6 * z).hypot(3.3 * x.hypot(y)) * s;
                c.begin();
                c.oval(ear.tip.x, ear.tip.y, slim + expand, 4.6 * s + expand, y.atan2(x));
                c.fill(ink);
            }
            Species::Bunny => bunny_ear(c, corners, s, expand, ink, 1.0),
            Species::Dog => {
                // A flap that folds over at the top and hangs down: broad from the side, slim from the front
                let [b1, b2, tip] = corners;
                let (base, bend) = (mix(b1, b2, 0.5), (ear.bend.x, ear.bend.y));
                let breadth = 5.2 * s; // how far apart b1 and b2 are when seen from the side
                let (mut pts, mut radii) = (Vec::with_capacity(9), Vec::with_capacity(9));
                for i in 0..=8 {
                    let u = i as f64 / 8.0;
                    let (a, b) = (mix(base, bend, u), mix(bend, tip, u));
                    let (dx, dy) = (lerp(bend.0 - base.0, tip.0 - bend.0, u), lerp(bend.1 - base.1, tip.1 - bend.1, u));
                    let len = dx.hypot(dy);
                    let len = if len == 0.0 { 1.0 } else { len };
                    let facing = ((b2.0 - b1.0) * dy - (b2.1 - b1.1) * dx).abs() / (len * breadth);
                    let full = lerp(0.42, 1.0, smoothstep(0.0, 0.75, u));
                    pts.push(mix(a, b, u));
                    radii.push(full * (4.3 * s * facing).hypot(2.1 * s) + expand);
                }
                ribbon(c, &pts, &radii, ink, None, None, false);
            }
            _ => pointed_ear(c, corners, s, expand, ink, 1.0),
        }
    }

    fn ear(&self, c: &mut Canvas, i: usize, open: f64) {
        let (skin, s) = (self.skin, self.s);
        let ear = &self.skel.ears[i];
        let [b1, b2, tip] = [&ear.b1, &ear.b2, &ear.tip].map(|p| (p.x, p.y));
        if skin.is_bear() {
            let stops = [(0.0, skin.coat.mix(skin.coat_light, 0.6)), (0.5, skin.coat), (1.0, skin.coat_dark)];
            let ink = Ink::Radial([tip.0 - 1.2 * s, tip.1 - 1.8 * s, 0.5 * s, tip.0, tip.1, 5.0 * s], &stops);
            self.ear_shape(c, ear, 0.0, &ink);
            let P { x, y, z } = ear.face;
            if z > 0.0 {
                let lead = 1.7 * s; // it sits on the front of the disc
                c.begin();
                c.oval(tip.0 + x * lead, tip.1 + y * lead + 0.3 * s, 2.8 * s * z, 2.8 * s, y.atan2(x));
                c.fill(&Ink::Flat(skin.ear_inner));
            }
            return;
        }
        self.ear_shape(c, ear, 0.0, &Ink::Flat(match skin.pattern {
            Pattern::Siamese => skin.stripe,
            Pattern::Spotted => skin.patch,
            // Each grows out of its own patch
            Pattern::Calico => if i == 0 { skin.stripe } else { skin.patch },
            _ => skin.coat,
        }));
        if skin.species == Species::Fox {
            // Dark tips
            let end = mix(mix(b1, b2, 0.5), tip, 0.98);
            pointed_ear(c, [mix(b1, tip, 0.58), mix(b2, tip, 0.58), end], s * 0.5, 0.0, &Ink::Flat(skin.stripe), 1.0);
        }
        if open > 0.02 && skin.species != Species::Dog {
            // The soft inside narrows away as the ear turns its back
            let from = 0.5 - 0.25 * open;
            let inner = [mix(b1, b2, from), mix(b1, b2, 1.0 - from), mix(mix(b1, b2, 0.5), tip, 0.68)];
            let shape = if skin.species == Species::Bunny { bunny_ear } else { pointed_ear };
            shape(c, inner, s * 0.65, 0.0, &Ink::Flat(skin.ear_inner), open);
        }
    }

    /// The white line around everything.
    fn white_line(&self, c: &mut Canvas, tail_ball: Option<Ball>, hat: Option<&SantaHat>) {
        let (skel, grow, ink) = (self.skel, self.outline, Ink::Flat(WHITE));
        match tail_ball {
            Some(ball) => {
                c.begin();
                c.circle(ball.x, ball.y, ball.r + grow);
                c.fill(&ink);
            }
            None => self.tail(c, grow, true),
        }
        let [top, mid, paw] = self.leg_radii().map(|r| r + grow);
        for leg in &skel.legs {
            capsule(c, leg.hip, top, leg.knee, mid, &ink);
            capsule(c, leg.knee, mid, leg.paw, paw, &ink);
        }
        self.torso_shape(c, grow, &ink);
        skel.ears.iter().for_each(|ear| self.ear_shape(c, ear, grow, &ink));
        let head = self.skull(0.0);
        c.save();
        c.translate(head.x, head.y);
        c.rotate(head.angle);
        head_path(c, head.rx + grow, head.ry + grow);
        c.fill(&ink);
        c.restore();
        if let Some(hat) = hat {
            hat.draw_pieces(c, self.s, grow);
        }
    }

    /// The head, `lead` nearer to the viewer than it is.
    fn skull(&self, lead: f64) -> Skull {
        let (skel, s) = (self.skel, self.s);
        let (rx, ry) = if self.skin.is_bear() { (12.2, 11.4) } else { (12.0, 10.7) };
        let angle = (skel.crown.x - skel.head.x).atan2(skel.head.y - skel.crown.y);
        Skull { x: skel.head.x, y: skel.head.y, z: skel.head.z * s + lead, rx: rx * s, ry: ry * s, angle }
    }

    /// The torso as a row of balls, close enough together to stand in for its shape.
    fn torso_balls(&self) -> Vec<Ball> {
        let (skel, s, r) = (self.skel, self.s, torso_r(self.skin));
        // The neck is a little slimmer than it is drawn, so it doesn't poke through the head of a curled up pet
        let joints = [(skel.pelvis, r), (skel.mid, r + 0.8), (skel.chest, r), (skel.neck, 6.6)];
        let ball = |p: P, r: f64| Ball { x: p.x, y: p.y, z: p.z * s, r: r * s };
        let mut balls = vec![ball(joints[0].0, joints[0].1)];
        for pair in joints.windows(2) {
            let ((a, ra), (b, rb)) = (pair[0], pair[1]);
            for t in [1.0 / 3.0, 2.0 / 3.0, 1.0] {
                balls.push(ball(P { x: lerp(a.x, b.x, t), y: lerp(a.y, b.y, t), z: lerp(a.z, b.z, t) }, lerp(ra, rb, t)));
            }
        }
        balls
    }

    /// All parts from the furthest to the nearest.
    fn body(&self, c: &mut Canvas, tail_ball: Option<Ball>, hat: Option<&SantaHat>) {
        let (skel, skin, s) = (self.skel, self.skin, self.s);
        let tail_depth = skel.tail.iter().map(|p| p.z).sum::<f64>() / skel.tail.len() as f64;
        let torso_depth = (skel.pelvis.z + skel.mid.z + skel.chest.z) / 3.0;
        // The head always goes over the torso; what is really nearer of the torso is drawn over it again
        let head_depth = (skel.head.z + 0.5).max(torso_depth + 0.02);
        // While the face is towards the viewer the head stays in front of everything
        let face_lead = 12.0 * s * smoothstep(-0.25, 0.4, skel.facing());
        let skull = self.skull(face_lead);
        let balls = self.torso_balls();

        let mut parts = Vec::with_capacity(16);
        if tail_ball.is_some() {
            // Drawn behind the body, then again in front of it as far as it stands out from the rump
            parts.push((tail_depth.min(torso_depth - 0.01), Part::TailBall));
            parts.push((tail_depth.max(torso_depth + 0.01), Part::TailBallOverRump));
        } else {
            parts.push((tail_depth, Part::Tail));
        }
        for i in [BL, BR, FL, FR] {
            let leg = &skel.legs[i];
            let far = smoothstep(-0.4, -2.0, leg.hip.z - skel.mid.z);
            parts.push(((leg.hip.z + leg.knee.z + leg.paw.z) / 3.0, Part::Leg(i, far)));
        }
        parts.push((torso_depth, Part::Torso));
        parts.push((head_depth + 0.005, Part::TorsoOverHead));
        if matches!(skin.accessory, Accessory::Bowtie(_) | Accessory::Bell(_)) {
            // Over the body and legs but under the chin while the chest faces the viewer, behind the body once it turns away
            let nearest = parts.iter().map(|p| p.0).fold(f64::MIN, f64::max);
            let in_front = Chest::new(skel).front.depth() > 0.0;
            parts.push((if in_front { (nearest + 0.01).min(head_depth - 0.01) } else { torso_depth - 0.01 }, Part::Charm));
        }
        // Every ear is drawn behind the head, then again in front of it, minus the part the skull still hides. That part
        // shrinks smoothly as the ear turns towards the viewer, so an ear never jumps from behind the head to the front.
        let floppy = skin.species == Species::Dog;
        let (up, out) = match () {
            _ if skin.is_bear() || skin.has_hat() => (0.75, 0.66),
            _ if floppy => (0.15, 0.99),
            _ => (0.87, 0.49),
        };
        let (hidden, clear) = if floppy { (-0.35, 0.25) } else { (-0.05, 0.3) };
        for i in 0..2 {
            let side = if i == 0 { -1.0 } else { 1.0 } * skel.side.depth();
            let facing = up * skel.up.depth() + out * side;
            let open = smoothstep(0.0, 0.35, (skel.front.depth() + 0.45 * side) / 1.1);
            let behind = 1.0 - smoothstep(hidden, clear, facing);
            parts.push((head_depth - 0.005, Part::Ear(i, open, None)));
            if behind <= 0.98 {
                // The far ear is behind a hat, the near one in front
                let nudge = if skin.has_hat() { 0.003 * side } else { facing * 0.001 };
                parts.push((head_depth + 0.01 + nudge, Part::Ear(i, open, Some(behind))));
            }
        }
        if hat.is_some() {
            parts.push((head_depth + 0.01, Part::Hat));
        }
        parts.push((head_depth, Part::Head));
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, part) in &parts {
            match *part {
                Part::Tail => self.tail(c, 0.0, false),
                Part::TailBall => {
                    if let Some(ball) = tail_ball {
                        self.draw_tail_ball(c, ball);
                    }
                }
                Part::TailBallOverRump => {
                    let r = torso_r(skin) * s;
                    let rump = Skull { x: skel.pelvis.x, y: skel.pelvis.y, z: skel.pelvis.z * s, rx: r, ry: r, angle: 0.0 };
                    let Some(ball) = tail_ball else { continue };
                    c.begin();
                    if ball_over_head(c, Ball { r: ball.r * 1.08, ..ball }, &rump) {
                        c.save();
                        c.clip();
                        self.draw_tail_ball(c, ball);
                        c.restore();
                    }
                }
                Part::Leg(i, far) => self.leg(c, i, far),
                Part::Torso => self.torso(c),
                Part::TorsoOverHead => {
                    c.begin();
                    let mut any = false;
                    for ball in &balls {
                        any |= ball_over_head(c, *ball, &skull);
                    }
                    if any {
                        c.save();
                        c.clip();
                        c.save();
                        c.translate(skull.x, skull.y);
                        c.rotate(skull.angle);
                        head_path(c, skull.rx + 0.5 * s, skull.ry + 0.5 * s);
                        c.restore(); // the path stays
                        c.clip();
                        self.torso(c);
                        c.restore();
                    }
                }
                Part::Charm => self.charm(c),
                Part::Ear(i, open, over) => {
                    c.save();
                    self.hide_behind_body(c, &skel.ears[i], &balls, if floppy { face_lead + 7.0 * s } else { face_lead });
                    if let Some(behind) = over.filter(|b| *b > 0.02) {
                        c.begin();
                        c.rect(skull.x - 60.0 * s, skull.y - 60.0 * s, 120.0 * s, 120.0 * s);
                        c.oval(skull.x, skull.y, skull.rx * behind, skull.ry * behind, skull.angle);
                        c.clip_with_holes();
                    }
                    self.ear(c, i, open);
                    c.restore();
                }
                Part::Head => self.head(c, &skull),
                Part::Hat => {
                    if let Some(hat) = hat {
                        hat.draw(c, s, &self.skull(0.0));
                    }
                }
            }
        }
    }

    /// Leaves out what the body hides of an ear, which is `lead` nearer to the viewer than its corners.
    fn hide_behind_body(&self, c: &mut Canvas, ear: &Ear, balls: &[Ball], lead: f64) {
        let s = self.s;
        let z = (ear.b1.z + ear.b2.z + ear.tip.z) / 3.0 * s + lead;
        let x = (ear.b1.x + ear.b2.x + 2.0 * ear.tip.x) / 4.0;
        let y = (ear.b1.y + ear.b2.y + 2.0 * ear.tip.y) / 4.0;
        for ball in balls {
            let behind_by = (z - ball.z).max(0.0);
            if behind_by >= ball.r {
                continue;
            }
            let r = (ball.r.powi(2) - behind_by.powi(2)).sqrt();
            if (ball.x - x).hypot(ball.y - y) > r + 14.0 * s {
                continue;
            }
            c.begin();
            c.rect(x - 60.0 * s, y - 60.0 * s, 120.0 * s, 120.0 * s);
            c.circle(ball.x, ball.y, r);
            c.clip_with_holes();
        }
    }

    fn head(&self, c: &mut Canvas, skull: &Skull) {
        let (skel, skin, s) = (self.skel, self.skin, self.s);
        let (rx, ry) = (skull.rx, skull.ry);
        c.save();
        c.translate(skull.x, skull.y);
        c.rotate(skull.angle);
        head_path(c, rx, ry);
        let stops = [(0.0, skin.coat_light), (0.55, skin.coat), (1.0, skin.coat_dark)];
        c.fill(&Ink::Radial([-2.5 * s, -3.8 * s, 1.5 * s, 0.0, 0.0, rx * 1.2], &stops));

        let (sin, cos) = skull.angle.sin_cos();
        let face = Face { skel, rx, ry, sin, cos };
        c.save();
        c.clip();
        self.markings(c, &face);
        c.restore();

        if skel.facing() > -0.45 {
            c.save();
            head_path(c, rx * 0.97, ry * 0.97);
            c.clip();
            let above = if skin.species == Species::Bunny { -1.3 } else { -0.8 };
            for (which, open) in [(-1.0, self.pose.eyes[0]), (1.0, self.pose.eyes[1])] {
                self.eye(c, face.eye(which, 4.4, above), open);
            }
            let mouth = face.snout(0.0, -5.5);
            let open = self.pose.mouth;
            if open > 0.14 && mouth.facing > 0.0 {
                let narrow = foreshorten((0.1 + mouth.facing * 2.5).min(1.0));
                fill_oval(c, mouth.x, mouth.y, 2.0 * s * (0.65 + open * 0.45) * narrow, 2.5 * s * open, hex(0xe05372));
            }
            c.restore();
            if let Some(color) = skin.nose {
                self.nose(c, &face, color);
            }
        }
        c.restore();
    }

    /// What the coat looks like on the head.
    fn markings(&self, c: &mut Canvas, face: &Face) {
        let (skel, skin, s) = (self.skel, self.skin, self.s);
        // A patch on the skull, placed by how far it sits towards the face, the crown and the right ear
        let on_skull = |c: &mut Canvas, color: Rgba, [forward, upward, right]: [f64; 3], wide: f64, tall: f64| {
            let middle = (skel.front * forward + skel.up * upward + skel.side * right).unit();
            patch(c, &Ink::Flat(color), middle, middle.cross(skel.up).unit(), wide, tall, |x, y| {
                face.on_head(x, y, if x.hypot(y) > 0.999 { 1.2 } else { 1.0 }) // past the cheeks; the clip trims it
            });
        };
        let belly = Ink::Flat(skin.belly);
        match skin.pattern {
            Pattern::Tabby => {
                // Three slim marks on the forehead, pointed at both ends like the ones on the back
                for lane in [-1.0, 0.0, 1.0f64] {
                    let long = if lane == 0.0 { 2.5 } else { 1.9 };
                    face.mark(c, skin.stripe, |u, edge| {
                        let f = u * 2.0 - 1.0;
                        (lane * (2.5 - f * 0.35) + edge * 0.62 * stripe_half_width(f), 4.5 - lane.abs() * 0.3 - f * long)
                    });
                }
            }
            Pattern::Calico => {
                on_skull(c, skin.stripe, [0.02, 0.72, -0.7], 0.76, 1.12);
                on_skull(c, skin.patch, [-0.08, 0.72, 0.7], 0.72, 1.02);
            }
            Pattern::Spotted => on_skull(c, skin.stripe, [0.75, 0.22, -0.6], 0.5, 0.6),
            Pattern::Siamese => {
                // Dark round the nose, softening out towards the eyes
                let at = face.at(0.0, -3.2);
                let stops = [(0.0, skin.stripe), (0.72, skin.stripe), (1.0, skin.stripe.fade(0.0))];
                face.patch(c, &Ink::Radial([at.x, at.y, 0.0, at.x, at.y, 5.8 * s], &stops), 0.0, -3.2, 5.8, 5.4);
            }
            Pattern::Tuxedo => {
                face.patch(c, &belly, 0.0, -4.4, 5.4, 3.8);
                face.mark(c, skin.belly, |u, edge| (edge * 2.3 * u, lerp(4.2, -3.4, u)));
            }
            Pattern::Fox => {
                // White chin and cheeks, which end behind the jaw
                on_skull(c, skin.belly, [0.6, -0.8, 0.0], 1.36, 1.0);
                face.patch(c, &belly, 0.0, -4.4, 5.0, 3.6);
            }
            Pattern::Solid if skin.is_bear() => face.patch(c, &belly, 0.0, -4.4, 5.0, 3.6),
            Pattern::Solid => {}
        }
    }

    /// From the side it is a small button at the tip of the face, where it sits a little lower to stay clear of the eye.
    fn nose(&self, c: &mut Canvas, face: &Face, color: Rgba) {
        let s = self.s;
        let nose = face.snout(0.0, -4.3 + 0.6 * smoothstep(-0.05, 0.6, self.skel.facing()));
        if nose.facing <= -0.6 {
            return;
        }
        let wide = if matches!(self.skin.species, Species::Bear | Species::Dog) { 2.0 } else { 1.35 };
        c.save();
        if nose.facing < -0.16 {
            // As the face turns away the head covers it, bit by bit from the inside
            let covered = lerp(0.86 - (wide - 1.35) * 0.08, 1.1, smoothstep(-0.16, -0.66, nose.facing));
            c.begin();
            c.rect(-20.0 * s, -20.0 * s, 40.0 * s, 40.0 * s);
            c.oval(0.0, 0.0, face.rx * covered, face.ry * covered, 0.0);
            c.clip_with_holes();
        }
        fill_oval(c, nose.x, nose.y, wide * s, wide * 0.72 * s, color);
        c.restore();
    }

    fn eye(&self, c: &mut Canvas, spot: Spot, open: f64) {
        let (skin, s, mood) = (self.skin, self.s, self.pose.mood);
        // Dizzy ones stay visible even upside down
        let facing = if mood == Mood::Dizzy { spot.facing.max(0.42) } else { spot.facing };
        let narrow = foreshorten(facing);
        if narrow < 0.02 {
            return;
        }
        let er = 2.85 * s;
        let (x, y) = (spot.x, spot.y);
        let dark_coat = skin.coat.light() < 0.28;
        if mood == Mood::Dizzy {
            // Spirals that turn round and round
            let r = er * 1.18;
            let (paper, ink) = if dark_coat { (hex(0x111114), skin.iris) } else { (hex(0xfffdf7), hex(0x1c140e)) };
            fill_oval(c, x, y, r * 1.04 * narrow, r * 1.04, paper);
            c.begin();
            let end = PI * 3.6;
            for i in 0..=(end / 0.22) as usize {
                let a = i as f64 * 0.22;
                let (sin, cos) = (a + self.pose.time * 6.5).sin_cos();
                let r = a / end * r * 0.92;
                c.line_to(x + cos * r * narrow, y + sin * r);
            }
            c.stroke(&Ink::Flat(ink), (0.88 * s).max(0.85));
            return;
        }
        if open < 0.2 || mood == Mood::Sleep {
            c.save();
            c.alpha(smoothstep(0.02, 0.14, facing));
            c.begin();
            if mood == Mood::Happy {
                c.ellipse(x, y + 0.9 * s, er * 0.92 * narrow, er * 0.78, 0.0, PI * 1.12, PI * 1.88);
            } else {
                c.ellipse(x, y - 0.5 * s, er * 0.92 * narrow, er * 0.7, 0.0, PI * 0.12, PI * 0.88);
            }
            // A line that shows on the fur around it, thinner at the edge of the head
            let ink = if dark_coat { skin.coat.mix(WHITE, 0.55) } else { hex(0x241811) };
            c.stroke(&Ink::Flat(ink), 1.4 * s * lerp(0.5, 1.0, smoothstep(0.05, 0.4, facing)));
            c.restore();
            return;
        }
        let wide = mood == Mood::Wide;
        let ry = er * if wide { 1.15 } else { 1.04 } * open;
        let rx = er * if wide { 1.04 } else { 0.94 } * narrow;
        let shift = (self.skel.ahead.x * 0.65).clamp(-0.65, 0.65) * rx * 0.22;
        fill_oval(c, x, y, rx, ry, skin.iris);
        if let Some(pupil) = skin.pupil {
            let (w, h) = if skin.ring_eyes { (0.64, 0.68) } else { (0.60, 0.64) };
            fill_oval(c, x + shift, y, rx * w, ry * h, pupil);
        }
        if skin.ring_eyes {
            let r = (0.85 * s).max(0.7);
            fill_oval(c, x - rx * 0.26 + shift * 0.4, y - ry * 0.28, r, r, WHITE);
        } else {
            fill_oval(c, x - rx * 0.28 + shift * 0.35, y - ry * 0.3, (s * narrow.max(0.6)).max(0.75), s.max(0.75), WHITE);
            let sparkle = (0.46 * s).max(0.4);
            fill_oval(c, x + rx * 0.24, y + ry * 0.28, sparkle, sparkle, WHITE.fade(0.7));
        }
    }

    /// The part of the screen it covers, with its effects: left, top, right and bottom.
    pub fn area(&self, shadow: bool) -> [f64; 4] {
        let (skel, pose, s) = (self.skel, self.pose, self.s);
        let mut area = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut cover = |x: f64, y: f64, w: f64, h: f64| {
            area = [area[0].min(x - w * s), area[1].min(y - h * s), area[2].max(x + w * s), area[3].max(y + h * s)];
        };
        let mut round = |p: P, r: f64| cover(p.x, p.y, r, r);
        for (p, r) in [(skel.pelvis, 10.8), (skel.mid, 10.8), (skel.chest, 10.8), (skel.neck, 8.0), (skel.head, 13.4)] {
            round(p, r);
        }
        for ear in &skel.ears {
            [ear.b1, ear.b2, ear.tip, ear.bend].iter().for_each(|p| round(*p, 5.4));
        }
        skel.legs.iter().for_each(|leg| [leg.hip, leg.knee, leg.paw].iter().for_each(|p| round(*p, 4.4)));
        let tail = match self.skin.species {
            Species::Fox => 7.8,
            Species::Bunny | Species::Bear => 9.0,
            _ => 4.0,
        };
        skel.tail.iter().for_each(|p| round(*p, tail));
        if let Some(ball) = self.tail_ball() {
            round(P { x: ball.x, y: ball.y, z: 0.0 }, 6.5);
        }
        if self.skin.has_hat() {
            round(skel.crown, 21.0);
        }
        if shadow {
            cover(skel.x, skel.y + 2.0 * s, 23.5 * pose.shadow[0], 10.0 * pose.shadow[1]);
        }
        fx::cover(self, &mut cover);
        if self.outline > 0.0 {
            area = [area[0] - self.outline, area[1] - self.outline, area[2] + self.outline, area[3] + self.outline];
        }
        let (px, py) = (1.0 + pose.press * 0.5, 1.0 - pose.press);
        [
            skel.x + (area[0] - skel.x) * px,
            skel.y + (area[1] - skel.y) * py,
            skel.x + (area[2] - skel.x) * px,
            skel.y + (area[3] - skel.y) * py,
        ]
    }
}

const COLLAR_UP: f64 = 2.9; // how far up the neck it sits
const COLLAR_R: f64 = 7.7;

/// How wide the white line is around a pet of this size.
pub fn outline(on: bool, scale: f64) -> f64 {
    if on { (4.0 * scale).max(2.6) } else { 0.0 }
}

/// Straight up in the world.
pub const UP: V3 = v3(0.0, 1.0, 0.0);

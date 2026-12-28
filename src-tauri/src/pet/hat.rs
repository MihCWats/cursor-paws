//! The hat of Santa Paws, which sits on the head and turns with it (see renderer.js).

use super::canvas::{hex, Canvas, Ink, Rgba};
use super::look::{add_head, ball_over_head, Ball, Skull, UP, WHITE};
use super::math::{lerp, smoothstep, P, V3};
use super::skeleton::Skeleton;
use std::f64::consts::TAU;

const R: f64 = 5.7;

/// A point of the fluffy trim. `facing` is above 0 where the head doesn't hide it.
struct Tuft {
    p: P,
    facing: f64,
}

pub struct SantaHat {
    trim: Vec<Tuft>,
    cone: Vec<(P, f64)>, // with its radius
    pom: (P, f64),
    middle: f64, // how near the middle of the trim is
    from_below: bool,
}

impl SantaHat {
    pub fn new(skel: &Skeleton) -> Self {
        let s = skel.scale;
        let above_floor = |p: V3, r: f64| V3 { y: p.y.max(r * 0.8), ..p };
        // It sits a little back and to one side
        let top = (skel.up - skel.front * 0.16 + skel.side * 0.1).unit();
        let ahead = (skel.front - top * skel.front.dot(top)).unit();
        let across = ahead.cross(top);
        let base = skel.headW + top * 9.0;
        let trim = (0..28)
            .map(|i| {
                let (sin, cos) = (i as f64 / 28.0 * TAU).sin_cos();
                let out = ahead * cos + across * sin;
                Tuft { p: skel.at(base + out * R), facing: (out * 0.43 + top * 0.9).depth() }
            })
            .collect();
        // Straight up at first, then it folds over backwards and hangs down by its own weight
        let fold = base + top * 8.6 - ahead * 1.6;
        let end = fold - ahead * 6.4 + skel.side * 2.6 - UP * 2.2;
        let cone = (0..=20)
            .map(|i| {
                let u = i as f64 / 20.0;
                let v = 1.0 - u;
                let r = lerp(R + 0.2, 1.5, u.powf(0.85));
                (skel.at(above_floor(base * (v * v) + fold * (2.0 * v * u) + end * (u * u), r)), r * s)
            })
            .collect();
        let pom = (skel.at(above_floor(end - ahead * 1.4 - UP * 1.8, 2.7)), 2.7 * s);
        Self { trim, cone, pom, middle: skel.at(base).z, from_below: top.depth() < 0.0 }
    }

    /// Draws the stretches of the trim where `value` is above 0, with soft ends.
    fn draw_trim(&self, c: &mut Canvas, s: f64, grow: f64, value: impl Fn(&Tuft) -> f64) {
        let n = self.trim.len();
        let values: Vec<f64> = self.trim.iter().map(value).collect();
        let first = (0..n).find(|&i| values[i] > 0.0 && values[(i + n - 1) % n] <= 0.0);
        if first.is_none() && values[0] <= 0.0 {
            return;
        }
        let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut open = false;
        for k in 0..=n {
            let i = (first.unwrap_or(0) + k) % n;
            let h = (i + n - 1) % n;
            let (a, b) = (self.trim[h].p, self.trim[i].p);
            if k > 0 && (values[i] > 0.0) != (values[h] > 0.0) {
                let t = values[h] / (values[h] - values[i]);
                let edge = (lerp(a.x, b.x, t), lerp(a.y, b.y, t));
                open = values[i] > 0.0;
                if open {
                    runs.push(vec![edge]);
                } else if let Some(run) = runs.last_mut() {
                    run.push(edge);
                }
            }
            if values[i] > 0.0 && (k < n || first.is_none()) {
                if !open {
                    runs.push(Vec::new());
                    open = true;
                }
                if let Some(run) = runs.last_mut() {
                    run.push((b.x, b.y));
                }
            }
        }
        let stroke = |c: &mut Canvas, color: Rgba, width: f64, dx: f64, dy: f64| {
            c.begin();
            for run in &runs {
                for (i, p) in run.iter().enumerate() {
                    if i == 0 { c.move_to(p.0 + dx, p.1 + dy) } else { c.line_to(p.0 + dx, p.1 + dy) }
                }
            }
            c.stroke(&Ink::Flat(color), width);
        };
        if grow > 0.0 {
            stroke(c, WHITE, 4.0 * s + grow * 2.0, 0.0, 0.0);
        } else {
            stroke(c, hex(0xd8d4ca), 4.0 * s, 0.0, 0.0);
            stroke(c, hex(0xf8f6f1), 3.0 * s, -0.15 * s, -0.4 * s);
        }
    }

    /// `grow` is for the white line around it.
    pub fn draw_pieces(&self, c: &mut Canvas, s: f64, grow: f64) {
        self.draw_trim(c, s, grow, |t| self.middle - t.p.z);
        self.draw_top(c, s, grow);
        self.draw_trim(c, s, grow, |t| t.p.z - self.middle);
        if grow == 0.0 {
            self.draw_pom_over_trim(c, s);
        }
    }

    /// From behind the pom-pom hangs in front of the trim. It comes out from under it bit by bit.
    fn draw_pom_over_trim(&self, c: &mut Canvas, s: f64) {
        let (pom, r) = self.pom;
        let distance = |p: P| (p.x - pom.x).hypot(p.y - pom.y);
        let Some(near) = self.trim.iter().map(|t| t.p).min_by(|a, b| distance(*a).total_cmp(&distance(*b))) else { return };
        let out = smoothstep(-1.5, 2.5, pom.z - near.z);
        if out <= 0.0 {
            return;
        }
        // The side away from the trim comes first
        let d = distance(near);
        let shift = 2.0 * r * (1.0 - out) / if d == 0.0 { 1.0 } else { d };
        c.save();
        c.begin();
        c.circle(pom.x + (pom.x - near.x) * shift, pom.y + (pom.y - near.y) * shift, r + 0.3 * s);
        c.clip();
        self.draw_pom(c, s, 0.0);
        c.restore();
    }

    fn draw_pom(&self, c: &mut Canvas, s: f64, grow: f64) {
        let (P { x, y, .. }, r) = self.pom;
        c.begin();
        c.circle(x, y, r + grow);
        if grow > 0.0 {
            return c.fill(&Ink::Flat(WHITE));
        }
        let stops = [(0.0, WHITE), (0.6, hex(0xf5f2eb)), (1.0, hex(0xd8d4ca))];
        c.fill(&Ink::Radial([x - 0.8 * s, y - s, 0.3 * s, x, y, r], &stops));
    }

    fn draw_cone(&self, c: &mut Canvas, s: f64, grow: f64) {
        // A row of balls, so it holds its shape when seen end-on, too
        c.begin();
        self.cone.iter().for_each(|(p, r)| c.circle(p.x, p.y, r + grow));
        if grow > 0.0 {
            return c.fill(&Ink::Flat(WHITE));
        }
        let P { x, y, .. } = self.cone[8].0;
        let stops = [(0.0, hex(0xee4b45)), (0.5, hex(0xd92d2d)), (1.0, hex(0xad1c20))];
        c.fill(&Ink::Linear([x - 6.0 * s, y - 7.0 * s, x + 5.0 * s, y + 8.0 * s], &stops));
    }

    /// The red part and the pom-pom.
    fn draw_top(&self, c: &mut Canvas, s: f64, grow: f64) {
        self.draw_cone(c, s, grow);
        self.draw_pom(c, s, grow);
        if grow > 0.0 {
            return;
        }
        // The part of the cone that is nearer than the pom-pom goes over it again
        let (pom, r) = self.pom;
        let ball = Skull { x: pom.x, y: pom.y, z: pom.z * s, rx: r, ry: r, angle: 0.0 };
        c.begin();
        let mut any = false;
        for i in [3, 7, 11, 15] {
            let (p, r) = self.cone[i];
            any |= ball_over_head(c, Ball { x: p.x, y: p.y, z: p.z * s, r }, &ball);
        }
        if any {
            c.save();
            c.clip();
            c.begin();
            c.circle(pom.x, pom.y, r + 0.3 * s);
            c.clip();
            self.draw_cone(c, s, 0.0);
            c.restore();
        }
        if self.from_below {
            // Seen from below the trim closes the hat
            c.begin();
            self.trim.iter().for_each(|t| c.line_to(t.p.x, t.p.y));
            c.close();
            c.fill(&Ink::Flat(hex(0xf8f6f1)));
        }
    }

    /// The whole hat, with the head covering what is behind it.
    pub fn draw(&self, c: &mut Canvas, s: f64, head: &Skull) {
        self.draw_trim(c, s, 0.0, |t| t.facing.min(self.middle - t.p.z));

        // All of it shows past the edge of the head, and over the head only what is nearer than the head. The head is
        // traced against the direction of the others, so it cuts a hole that they fill again.
        c.save();
        c.begin();
        c.save();
        c.translate(head.x, head.y);
        c.rotate(head.angle);
        add_head(c, head.rx - 0.3 * s, head.ry - 0.3 * s, -1.0);
        c.restore();
        c.rect(head.x - 60.0 * s, head.y - 60.0 * s, 120.0 * s, 120.0 * s);
        for (p, r) in [self.cone[0], self.cone[4], self.cone[8], self.cone[12], self.cone[16], self.pom] {
            ball_over_head(c, Ball { x: p.x, y: p.y, z: p.z * s, r }, head);
        }
        c.clip();
        self.draw_pieces(c, s, 0.0);
        c.restore();
        self.draw_trim(c, s, 0.0, |t| t.facing.min(t.p.z - self.middle));
        self.draw_pom_over_trim(c, s);
    }
}

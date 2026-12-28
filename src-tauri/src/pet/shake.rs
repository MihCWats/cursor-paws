//! Shaking the mouse hard, twice within a few seconds, makes the pet dizzy (see recordShake in overlay.js).

use super::math::wrap_angle;
use std::collections::VecDeque;

const MEMORY: f64 = 0.78; // seconds of movement that count as one burst
const AGAIN: f64 = 20.0; // seconds until it can fall over again

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shaken {
    Once,  // it only gets a little dizzy
    Twice, // it falls over
}

pub struct Shakes {
    path: VecDeque<(f64, f64, f64)>, // places and times
    fell_at: f64,
    first_at: f64,
}

impl Default for Shakes {
    fn default() -> Self {
        Self { path: VecDeque::new(), fell_at: f64::NEG_INFINITY, first_at: f64::NEG_INFINITY }
    }
}

impl Shakes {
    pub fn forget(&mut self) {
        self.path.clear();
    }
    pub fn since_fall(&self, now: f64) -> f64 {
        now - self.fell_at
    }

    /// The pointer is at x, y on a screen this wide.
    pub fn feel(&mut self, x: f64, y: f64, now: f64, screen: f64) -> Option<Shaken> {
        self.path.push_back((x, y, now));
        while self.path.front().is_some_and(|p| now - p.2 > MEMORY) {
            self.path.pop_front();
        }
        if self.path.len() < 5 {
            return None;
        }
        let (mut turned, mut length) = (0.0, 0.0);
        let mut began = None;
        let mut before: Option<f64> = None;
        for (a, b) in self.path.iter().zip(self.path.iter().skip(1)) {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let step = dx.hypot(dy);
            if step <= 4.0 {
                continue;
            }
            began.get_or_insert(a.2);
            length += step;
            let heading = dy.atan2(dx);
            turned += before.map_or(0.0, |h| wrap_angle(heading - h).abs());
            before = Some(heading);
        }
        let far = length / screen.max(800.0);
        let fast = far / (now - began?).max(0.06);
        let hard = turned >= 8.2 && fast >= 0.68 && far >= 0.24;
        if !hard || self.since_fall(now) < AGAIN {
            return None;
        }
        let since = now - self.first_at;
        if since < 0.38 {
            return None; // still the same burst
        }
        self.path.clear();
        if since > 5.0 {
            self.first_at = now;
            return Some(Shaken::Once);
        }
        self.first_at = f64::NEG_INFINITY;
        self.fell_at = now;
        Some(Shaken::Twice)
    }
}

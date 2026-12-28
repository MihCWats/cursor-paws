//! What the pet does: it follows the pointer, answers clicks, scrolling, dragging and strokes, and rests when you do (see
//! overlay.js). Distances are in screen units (pixels at 100% display scale) from the corner of the current screen, times in
//! seconds.

use super::clips::{cycle_length, evaluate, Clip, Options};
use super::drag::{Body, Grip};
use super::hand::Hand;
use super::hiding::{Edge, Hiding, Place};
use super::math::{ease_in_out_cubic, lerp, lerp_angle, smoothstep, wrap_angle, COS_P, SIN_P};
use super::petting::{Petting, Strokes};
use super::roll::Roll;
use super::shake::{Shaken, Shakes};
use super::skeleton::{Mood, Pose};
use super::skins::{skin, Skin};
use super::wake::{How, Wake};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const REST_YAW: [f64; 2] = [PI * 0.72, PI * 0.28]; // curled up to the left and to the right
const FALL_YAW: f64 = PI * 0.32;
const WAKE_MOVE_DIST: f64 = 64.0;
const DOZE_AT: f64 = 8.3; // seconds without the mouse until it is heard dozing off: its eyes close,
const SLEEP_AT: f64 = 9.3; // and it sleeps here
const DREAMING_AT: f64 = 5.5; // on the clock of `nap`: its purring or snoring has all but gone, so it may fade
const PETTING_REACH: f64 = 105.0; // it stays for petting this close to the pointer (at size 1)
const PETTING_PACE: f64 = 1100.0; // faster than this (px/s) isn't stroking any more
const BASE_SIZE: f64 = 1.1 * 1.15;
const SMOOTH: f64 = 0.016; // seconds between frames while something moves

/// What you chose in the menu. The names are the ones the page uses.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub skin_id: String,
    pub scale: f64,
    pub follow_speed: f64,
    pub cursor_toy: String,
    pub sound: bool,
    pub volume: f64,
    pub outline: bool,
    pub shadow: bool,
    pub captures: bool,
    pub hide_edge: String,
    pub fades: Fades,
    pub compatibility: bool, // the page shows the pet instead
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Fades {
    pub typing: String,
    pub asleep: String,
}

impl Default for Fades {
    fn default() -> Self {
        Self { typing: "off".into(), asleep: "off".into() }
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            skin_id: "marmalade".into(),
            scale: 1.45,
            follow_speed: 1.0,
            cursor_toy: "laser".into(),
            sound: true,
            volume: 0.75,
            outline: false,
            shadow: false,
            captures: false,
            hide_edge: "top".into(),
            fades: Fades::default(),
            compatibility: false,
        }
    }
}

/// How much of the pet is left.
fn faded(how: &str) -> f64 {
    match how {
        "see" => 0.25,
        "hidden" => 0.0,
        _ => 1.0,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    Greeting,
    Hello,
    Tap { both: bool },
    Grab,
    LetGo,
    Landing,
    Tumble(f64), // how fast, 0 to 1
    Dash,
    Dizzy(f64), // seconds until it falls over
    Doze(f64),  // seconds until it is asleep
    StopDoze,
    Hush,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where {
    Here,
    Leaving,
    Away,
    Returning,
}

/// Touching the edge of the screen twice hides the pet or calls it back.
#[derive(Clone, Copy, PartialEq)]
enum Bump {
    No,
    Touched,
    Left, // pulled back again, so the next touch counts
}

pub struct Brain {
    pub prefs: Prefs,
    pub skin: &'static Skin,
    pub hand: Hand,
    pub sounds: Vec<Sound>, // to be played
    pub purr: f64,          // how strongly it purrs, 0 to 1
    pub place: Where,
    pub by_itself: bool, // it last left or came back by itself, for a full-screen video, and not because you asked
    pub typing: bool,
    pub solid: f64, // how much of the pet shows, from 0 to 1
    pub x: f64,
    pub y: f64,
    pub yaw: f64,
    pub flip: bool, // hangs upside down from its feet
    pub pose: Pose, // what is drawn
    pub clip: Option<Clip>, // none while it is waking up
    base: Pose, // what it is doing, before petting, waking up, a somersault or hiding is laid over it
    vx: f64,
    vy: f64,
    screen: (f64, f64),
    pointer: (f64, f64),
    pointer_at: f64,
    pointer_pace: f64,        // px/s, smoothed
    noticed: (f64, f64, f64), // the last place and time of the pointer that the pet looked at
    moved_at: f64,
    clip_time: f64,
    one_shot: Option<Clip>,
    one_shot_time: f64,
    pose_yaw: Option<f64>, // the way it turns for that
    spin_from: f64,
    spin_by: f64,
    curl: f64,                  // the side it curls up to, 1 or -1
    anchor: Option<(f64, f64)>, // where the pointer was when it lay down
    nap: f64,                   // 0 = up, below 1 = still lying down, then 1 + seconds asleep
    idle: f64,                  // seconds without anything to do
    following: bool,
    gait_phase: f64,
    gait_run: f64, // 0 = walking, 1 = running, in between while changing gait
    fade_from: Option<Pose>, // the pose it is crossfading out of
    fade_time: f64,
    blend_until: f64, // keeps frames smooth while the body eases into a new clip
    posed: Option<Clip>,
    dragging: bool,
    grip: Option<Grip>,
    roll: Roll,
    roll_next: f64, // notches scrolled during a paw press, rolled once it is done
    rolled_at: f64, // when that was last heard
    wake: Wake,
    strokes: Strokes,
    petting: Petting,
    shakes: Shakes,
    dizzy_for: f64, // seconds its eyes still spin
    hiding: Hiding,
    away_for: f64, // seconds since it set off or started to come back
    runs_to: (f64, f64),
    bump: Bump,
    bumped_at: f64,
    bump_again_at: f64,
}

impl Brain {
    pub fn new(prefs: Prefs, (x, y): (f64, f64), screen: (f64, f64)) -> Self {
        Self {
            skin: skin(&prefs.skin_id),
            prefs,
            hand: Hand::new(x, y),
            sounds: Vec::new(),
            purr: 0.0,
            place: Where::Here,
            by_itself: false,
            typing: false,
            solid: 1.0,
            x: x - 40.0,
            y,
            yaw: PI * 0.25,
            flip: false,
            pose: Pose::default(),
            clip: Some(Clip::Idle),
            base: Pose::default(),
            vx: 0.0,
            vy: 0.0,
            screen,
            pointer: (x, y),
            pointer_at: 0.0,
            pointer_pace: 0.0,
            noticed: (x, y, 0.0),
            moved_at: 0.0,
            clip_time: 0.0,
            one_shot: None,
            one_shot_time: 0.0,
            pose_yaw: None,
            spin_from: 0.0,
            spin_by: TAU,
            curl: 1.0,
            anchor: None,
            nap: 0.0,
            idle: 0.0,
            following: false,
            gait_phase: 0.0,
            gait_run: 0.0,
            fade_from: None,
            fade_time: 0.0,
            blend_until: 0.0,
            posed: Some(Clip::Idle),
            dragging: false,
            grip: None,
            roll: Roll::default(),
            roll_next: 0.0,
            rolled_at: 0.0,
            wake: Wake::default(),
            strokes: Strokes::default(),
            petting: Petting::default(),
            shakes: Shakes::default(),
            dizzy_for: 0.0,
            hiding: Hiding::default(),
            away_for: 0.0,
            runs_to: (0.0, 0.0),
            bump: Bump::No,
            bumped_at: 0.0,
            bump_again_at: 0.0,
        }
    }

    /// The size it is drawn at.
    pub fn size(&self) -> f64 {
        BASE_SIZE * self.prefs.scale
    }
    pub fn has_pointer(&self) -> bool {
        self.prefs.cursor_toy != "none"
    }
    pub fn is_away(&self) -> bool {
        self.place == Where::Away
    }
    /// Gone, or on its way out for good.
    pub fn is_hidden(&self) -> bool {
        matches!(self.place, Where::Away | Where::Leaving) && !self.hiding.called_back
    }

    // ---- What happens around it ----

    /// The pointer is now here.
    pub fn point(&mut self, x: f64, y: f64, now: f64) {
        self.feel_edge(x, y, now);
        self.moved_at = now;
        self.feel_stroke(x, y, now);
        let (nx, ny, at) = self.noticed;
        if now - at >= 0.015 && (x - nx).hypot(y - ny) > 3.0 {
            if self.place == Where::Here {
                self.notice(x, y, now);
            }
            self.noticed = (x, y, now);
        }
        let since = now - self.pointer_at;
        if since > 0.2 {
            self.pointer_pace = 0.0;
        }
        let span = since.clamp(0.004, 0.04);
        let pace = (x - self.pointer.0).hypot(y - self.pointer.1) / span;
        self.pointer_pace = lerp(pace, self.pointer_pace, (-span / 0.025).exp());
        self.pointer_at = now;
        self.pointer = (x, y);
    }

    fn notice(&mut self, x: f64, y: f64, now: f64) {
        if self.is_lying() {
            let anchor = *self.anchor.get_or_insert((self.noticed.0, self.noticed.1));
            if (x - anchor.0).hypot(y - anchor.1) >= WAKE_MOVE_DIST {
                self.idle = 0.0;
                self.clip = Some(Clip::Idle);
                self.anchor = None;
                self.hand.flash();
            }
            return;
        }
        if self.idle > 4.5 && self.prefs.cursor_toy == "laser" {
            self.hand.flash();
        }
        // Shaking only counts while it is on its feet
        if self.roll.active {
            self.shakes.forget();
        } else if !self.dragging && self.one_shot != Some(Clip::SpinAndFall) {
            match self.shakes.feel(x, y, now, self.screen.0) {
                Some(Shaken::Once) => self.dizzy_for = 0.45,
                Some(Shaken::Twice) => {
                    self.dizzy_for = 0.0;
                    self.trigger(Clip::SpinAndFall);
                    self.sounds.push(Sound::Dizzy(1.6));
                }
                None => {}
            }
        }
    }

    /// Gentle strokes back and forth next to the pet are petting.
    fn feel_stroke(&mut self, x: f64, y: f64, now: f64) {
        let scale = self.prefs.scale;
        let busy = self.place != Where::Here
            || self.nap > 0.0
            || self.is_called()
            || self.shakes.since_fall(now) < 4.0
            || self.pointer_pace > PETTING_PACE
            || (x - self.x).hypot(y - self.y) > PETTING_REACH * scale;
        if busy {
            self.strokes = Strokes::default();
            return;
        }
        if let Some((middle, _)) = self.strokes.feel(x / scale, y / scale, now) {
            if !self.wake.is_getting_up() {
                self.petting.begin(if middle * scale < self.x { -1.0 } else { 1.0 });
            }
        }
        if self.strokes.is_stroking(now) {
            self.petting.stroke((x - self.pointer.0).hypot(y - self.pointer.1) / scale);
        }
    }

    fn feel_edge(&mut self, x: f64, y: f64, now: f64) {
        if self.dragging || now < self.bump_again_at {
            return;
        }
        let (w, h) = self.screen;
        let (inside, gap) = match self.prefs.hide_edge.as_str() {
            "top" => ((0.0..=w).contains(&x), y),
            "left" => ((0.0..=h).contains(&y), x),
            "right" => ((0.0..=h).contains(&y), w - 1.0 - x),
            _ => return,
        };
        let touches = inside && (-4.0..=3.0).contains(&gap);
        let late = now - self.bumped_at > 0.9;
        match self.bump {
            Bump::Touched if !late && gap >= 26.0 => self.bump = Bump::Left,
            Bump::Left if !late && touches => {
                self.bump = Bump::No;
                self.bump_again_at = now + 0.75;
                self.toggle(false);
            }
            _ if touches && (late || self.bump == Bump::No) => {
                self.bump = Bump::Touched;
                self.bumped_at = now;
            }
            _ if late => self.bump = Bump::No,
            _ => {}
        }
    }

    /// The pointer went to another screen, and the pet with it.
    pub fn change_screen(&mut self, x: f64, y: f64, screen: (f64, f64)) {
        self.screen = screen;
        self.pointer = (x, y);
        self.hand.jump(x, y);
        self.bump = Bump::No;
        match self.place {
            Where::Here => {
                let beside = 44.0 * self.prefs.scale;
                self.x = (x - self.yaw.cos() * beside).min(screen.0 - 24.0).max(24.0);
                self.y = (y - self.yaw.sin() * beside).min(screen.1 - 24.0).max(24.0);
                self.idle = 0.0;
                self.anchor = None;
                self.grip = None; // grabs again over here
            }
            Where::Away => {}
            Where::Leaving | Where::Returning => {
                // On the way out it is gone; on the way in it starts again over here
                let comes_back = !self.is_hidden();
                self.place = Where::Away;
                self.hiding = Hiding::default();
                if comes_back {
                    self.come_back();
                }
            }
        }
    }

    pub fn click(&mut self, paw: Clip) {
        self.hand.tap(); // even while the pet is hidden
        if self.place != Where::Here {
            return;
        }
        self.anchor = None;
        self.trigger(paw);
        self.sounds.push(Sound::Tap { both: paw == Clip::BothPaws });
    }

    pub fn drag(&mut self, on: bool) {
        self.hand.dragging = on;
        self.dragging = on && self.place == Where::Here;
        if self.dragging {
            self.idle = 0.0;
            self.one_shot = None;
            self.anchor = None;
        }
    }

    /// The wheel turned: above 0 is down, and rolls the pet forward. Parts of a notch count too.
    pub fn scroll(&mut self, notches: f64, now: f64) {
        self.hand.scroll(notches);
        if self.place != Where::Here || self.dragging {
            return; // it has its paws full
        }
        if self.one_shot == Some(Clip::Meow) {
            self.one_shot = None;
            self.pose_yaw = None;
        }
        if let Some(clip) = self.one_shot {
            if clip.is_paw() {
                self.roll_next = (self.roll_next + notches).clamp(-3.0, 3.0);
            }
            return; // finishes its press or fall first
        }
        self.roll.push(notches);
        self.idle = 0.0;
        self.anchor = None;
        if now - self.rolled_at > 0.18 {
            self.sounds.push(Sound::Tumble(self.roll.spin.abs() / 20.0));
            self.rolled_at = now;
        }
    }

    pub fn change_skin(&mut self, id: &str) {
        self.skin = skin(id);
        self.prefs.skin_id = self.skin.id.into();
        if matches!(self.place, Where::Away | Where::Leaving) {
            if self.is_hidden() {
                self.toggle(false);
            }
            return;
        }
        self.trigger(Clip::Meow);
        self.sounds.push(Sound::Greeting);
    }

    /// Everything is paused.
    pub fn pause(&mut self) {
        self.grip = None;
        self.sounds.push(Sound::Hush);
    }

    fn trigger(&mut self, clip: Clip) {
        self.one_shot = Some(clip);
        self.one_shot_time = 0.0;
        self.posed = None; // crossfade from wherever the body is now, even when tapping again
        self.idle = 0.0;
        // Falling over and meowing are played towards you
        self.pose_yaw = match clip {
            Clip::Meow => Some(PI * if self.yaw.cos() >= 0.0 { 0.36 } else { 0.64 }),
            _ => None,
        };
        if clip == Clip::SpinAndFall {
            self.spin_from = wrap_angle(self.yaw);
            self.spin_by = TAU + wrap_angle(FALL_YAW - self.spin_from).rem_euclid(TAU);
        }
    }

    // ---- Leaving and coming back ----

    /// The edge it hides behind: the one you chose, or else the nearest.
    fn edge_near(&self, x: f64, y: f64) -> Edge {
        match self.prefs.hide_edge.as_str() {
            "top" => Edge::Top,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => {
                let (w, h) = self.screen;
                let gaps = [(x, Edge::Left), (w - x, Edge::Right), (y, Edge::Top), (h - y, Edge::Bottom)];
                gaps.iter().fold(gaps[0], |a, b| if b.0 < a.0 { *b } else { a }).1
            }
        }
    }

    /// Hides it, or calls it back. `by_itself` when you didn't ask for it.
    pub fn toggle(&mut self, by_itself: bool) {
        self.by_itself = by_itself;
        match self.place {
            Where::Here | Where::Returning => self.leave(),
            _ if self.hiding.called_back => self.hiding.called_back = false, // changed your mind once more
            Where::Leaving if !self.is_on_screen() => self.hiding.called_back = true, // almost gone: peeks back in once it is
            _ => self.come_back(),
        }
    }

    fn is_on_screen(&self) -> bool {
        let room = 38.0 * self.prefs.scale;
        let (w, h) = self.screen;
        !self.hiding.is_ducking() && self.x > room && self.x < w - room && self.y > room && self.y < h
    }

    fn leave(&mut self) {
        self.sounds.push(Sound::Hush);
        self.purr = 0.0;
        let asleep = self.nap > 0.55;
        let from = Place { x: self.x, y: self.y, yaw: self.yaw, flip: self.flip };
        if !self.hiding.duck(from, &self.pose) {
            let (w, h) = self.screen;
            let edge = self.edge_near(self.x, self.y);
            let pad = 84.0 * self.prefs.scale;
            let along = |v: f64, length: f64| v.min(length - 44.0).max(44.0);
            self.runs_to = match edge {
                Edge::Left => (-pad, along(self.y, h)),
                Edge::Right => (w + pad, along(self.y, h)),
                Edge::Top => (along(self.x, w), -pad),
                Edge::Bottom => (along(self.x, w), h + pad),
            };
            self.hiding.leave(asleep, smoothstep(80.0, 420.0, self.vx.hypot(self.vy) / self.prefs.scale));
        }
        self.place = Where::Leaving;
        self.away_for = 0.0;
        self.one_shot = None;
        self.dizzy_for = 0.0;
        self.roll = Roll::default();
        self.roll_next = 0.0;
        self.nap = 0.0;
        self.wake = Wake::default();
        if asleep {
            self.wake.start(&self.pose, How::Startle, 0.5);
        }
        self.petting = Petting::default();
        self.base = self.pose.clone();
        self.posed = None;
        self.dragging = false;
        self.grip = None;
        self.idle = 0.0;
    }

    fn come_back(&mut self) {
        if self.place == Where::Away {
            // Peeks in next to the pointer
            let (x, y) = self.pointer;
            let edge = self.edge_near(x, y);
            let side = if x > self.screen.0 / 2.0 { 1.0 } else { -1.0 };
            let across = matches!(edge, Edge::Top | Edge::Bottom);
            let along = if across { x - side * 46.0 * self.prefs.scale } else { y + 30.0 * self.prefs.scale };
            self.hiding.come_back(edge, along, side);
            (self.vx, self.vy) = (0.0, 0.0);
            self.base = Pose::default();
            self.wake = Wake::default();
            self.place = Where::Returning;
        } else {
            // Called back before it was gone: turns round and comes straight to you
            self.base = self.pose.clone();
            self.hiding = Hiding::default();
            self.place = Where::Here;
        }
        self.posed = None;
        self.away_for = 0.0;
        self.one_shot = None;
        self.idle = 0.0;
        self.hand.flash();
        if !self.by_itself {
            self.sounds.push(Sound::Hello);
        }
    }

    // ---- How it is ----

    /// Whether the pointer is on the move, so it needs every frame it can get.
    pub fn is_pointed(&self, now: f64) -> bool {
        now - self.moved_at < 0.08
    }
    fn distance(&self) -> f64 {
        (self.pointer.0 - self.x).hypot(self.pointer.1 - self.y)
    }
    /// How far the pointer may be before it sets off, with a little slack so jitters don't cause stutter-steps.
    fn follow_radius(&self) -> f64 {
        // Long strokes don't lure it away. Once you stop stroking it follows as usual
        if self.petting.show > 0.2 && !self.petting.over && self.petting.since < 0.6 {
            return PETTING_REACH * self.prefs.scale;
        }
        (42.0 + if self.following { 0.0 } else { 7.0 }) * self.prefs.scale
    }
    fn is_lying(&self) -> bool {
        matches!(self.clip, Some(Clip::Sleep | Clip::LieDown))
    }
    /// Only woken by a clear move, not by a small bump of the mouse.
    fn is_resting(&self) -> bool {
        self.is_lying()
            && self.anchor.is_some_and(|a| (self.pointer.0 - a.0).hypot(self.pointer.1 - a.1) < WAKE_MOVE_DIST)
            && self.distance() < self.follow_radius() + WAKE_MOVE_DIST // far away always wakes it
    }
    /// You want something from it.
    fn is_called(&self) -> bool {
        self.one_shot.is_some() || self.dragging || self.roll.active
    }
    /// How sudden the pointer's last move was, 0 to 1.
    fn suddenness(&self) -> f64 {
        smoothstep(700.0, 2300.0, self.pointer_pace)
    }
    fn is_dreaming(&self) -> bool {
        self.nap > DREAMING_AT
    }
    fn solid_goal(&self) -> f64 {
        let typing = if self.typing { faded(&self.prefs.fades.typing) } else { 1.0 };
        let asleep = if self.is_dreaming() { faded(&self.prefs.fades.asleep) } else { 1.0 };
        typing.min(asleep)
    }

    /// Seconds between frames of the pet: smooth while it moves, slower the deeper it rests. None while it is away.
    pub fn pace(&self, now: f64) -> Option<f64> {
        if self.is_away() {
            return None;
        }
        let active = self.solid != self.solid_goal()
            || self.place != Where::Here
            || self.is_called()
            || now < self.blend_until
            || matches!(self.clip, Some(Clip::Walk | Clip::Run | Clip::LieDown))
            || self.wake.active
            || self.petting.active
            || self.hiding.active
            || self.vx.hypot(self.vy) > 12.0
            || now - self.moved_at < 0.24
            || !self.is_resting() && self.distance() > self.follow_radius();
        Some(match () {
            _ if active => SMOOTH,
            _ if self.is_dreaming() && self.solid == 0.0 => 1.0,
            _ if self.is_dreaming() && self.solid < 1.0 => 0.133, // at full strength the Zs would look choppy
            _ if self.clip == Some(Clip::Sleep) => 0.066,
            _ => 0.033,
        })
    }

    /// The laser powers down right before the pet lies down to sleep.
    pub fn laser_power(&self, now: f64) -> f64 {
        if self.place != Where::Here || self.idle <= 4.5 {
            return 1.0;
        }
        let t = ((self.idle - 4.5) / 2.3).clamp(0.0, 1.0);
        let flicker = if t < 0.35 { 1.0 - (now * 30.0).sin().abs() * 0.25 * (1.0 - t / 0.35) } else { 1.0 };
        lerp(1.0, 0.16, t * t) * flicker
    }
    /// How far the pointer has turned into the plain dot, which is easy to see on any page while the pet is away.
    pub fn plain(&self) -> f64 {
        match self.place {
            Where::Here => 0.0,
            Where::Away => 1.0,
            Where::Leaving => (self.away_for / 0.3).clamp(0.0, 1.0),
            Where::Returning => 1.0 - (self.away_for / 0.24).clamp(0.0, 1.0),
        }
    }

    /// Fades out and back in: at once when you use the mouse, and slowly when you only stop typing.
    fn step_solid(&mut self, dt: f64, now: f64) {
        let goal = self.solid_goal();
        let called = now - self.moved_at < 0.4 || self.is_called();
        let seconds = match () {
            _ if goal < self.solid && self.typing => 0.45,
            _ if goal < self.solid => 2.5,
            _ if called => 0.15,
            _ => 0.9,
        };
        let step = dt / seconds;
        self.solid = if goal < self.solid { (self.solid - step).max(goal) } else { (self.solid + step).min(goal) };
    }

    // ---- What it does ----

    /// The walk or run for the current speed. Steps are paced by the floor covered, so paws stay planted.
    fn gait(&mut self, dt: f64, now: f64) -> Pose {
        let pace = self.vx.hypot(self.vy) / self.size();
        // Up and down is foreshortened by the camera, so the same pixels need more steps
        let floor_speed = self.vx.hypot(self.vy * 1.5) / self.size();
        let wants_run = pace > if self.gait_run > 0.5 { 118.0 } else { 148.0 };
        if !self.posed.is_some_and(Clip::is_gait) {
            self.gait_run = if wants_run { 1.0 } else { 0.0 };
        }
        self.gait_run = (self.gait_run + if wants_run { 8.0 } else { -8.0 } * dt).clamp(0.0, 1.0);

        let run = smoothstep(0.0, 1.0, self.gait_run);
        let walk_energy = ((pace - 24.0) / 110.0).clamp(0.0, 1.0);
        let run_energy = ((pace - 130.0) / 270.0).clamp(0.0, 1.0);
        let cycle = lerp(cycle_length(Clip::Walk, walk_energy), cycle_length(Clip::Run, run_energy), run);
        self.gait_phase = (self.gait_phase + (floor_speed / cycle).min(6.0) * dt) % 1.0;

        let pose = |clip, energy| evaluate(clip, self.gait_phase, now, self.curl, Options { energy, ..Default::default() });
        match run {
            r if r <= 0.0 => pose(Clip::Walk, walk_energy),
            r if r >= 1.0 => pose(Clip::Run, run_energy),
            r => pose(Clip::Walk, walk_energy).lerp(&pose(Clip::Run, run_energy), r),
        }
    }

    /// Moves the body into a pose. Gaits, drags and taps crossfade in briefly and are then shown exactly, since smoothing
    /// would swallow quick steps and strikes; slower clips ease in. Petting, waking up, somersaults and hiding lie over the
    /// result and blend by themselves, so whatever changes underneath them never cuts.
    fn apply(&mut self, clip: Clip, pose: Pose, dt: f64, now: f64) {
        let changed = self.posed != Some(clip);
        if changed {
            self.blend_until = now + 0.4;
        }
        if clip.is_paw() || clip.is_gait() || clip == Clip::Drag {
            if changed && !(clip.is_gait() && self.posed.is_some_and(Clip::is_gait)) {
                self.fade_from = Some(self.base.clone());
                self.fade_time = 0.0;
            }
            self.fade_time += dt;
            let w = smoothstep(0.0, if clip.is_paw() { 0.07 } else { 0.14 }, self.fade_time);
            if w >= 1.0 {
                self.fade_from = None;
            }
            self.base = match &self.fade_from {
                Some(from) => from.lerp(&pose, w),
                None => pose,
            };
        } else {
            self.fade_from = None;
            self.base = self.base.lerp(&pose, 1.0 - (-13.0 * dt).exp());
        }
        self.posed = Some(clip);
        self.base.time = now;

        self.pose = if self.petting.active { self.petting.pose(&self.base, self.yaw) } else { self.base.clone() };
        if self.wake.awake < 1.0 {
            self.pose = self.wake.pose(&self.pose);
        }
        if self.roll.active {
            self.pose = self.roll.pose(&self.pose, now);
        } else if self.wake.active {
            self.wake.after(&mut self.pose);
        }
        if self.hiding.active {
            self.pose = self.hiding.pose(&self.pose);
        }
        self.pose.time = now;
    }

    /// Wakes up as gently or as suddenly as you called it.
    fn wake_up(&mut self) {
        self.sounds.push(Sound::StopDoze);
        let paw = self.one_shot.is_some_and(Clip::is_paw);
        let sudden = match () {
            _ if paw => 0.45,
            _ if self.dragging => 0.3,
            _ => self.suddenness(),
        };
        let (how, strength) = if self.nap <= 0.55 || self.roll.active || self.one_shot.is_some() && !paw {
            (How::Uncurl, 1.0)
        } else if sudden > 0.25 {
            (How::Startle, sudden)
        } else {
            (How::Stretch, smoothstep(0.0, 6.0, self.nap)) // the longer the nap, the bigger the yawn
        };
        self.wake.start(&self.pose, how, strength);
        // Up for good, whatever woke it. Otherwise it would doze off again in the same frame
        self.nap = 0.0;
        self.idle = 0.0;
        self.anchor = None;
    }

    /// Lets time pass: `elapsed` seconds since the last step.
    pub fn step(&mut self, elapsed: f64, now: f64) {
        let dt = elapsed.min(0.08);
        if self.is_away() {
            return;
        }
        self.step_solid(dt, now);
        if self.place != Where::Here {
            return self.step_hiding(dt, now);
        }
        self.flip = false;
        self.hiding.step(dt, 0.0); // still landing

        let (scale, size) = (self.prefs.scale, self.size());
        let (dx, dy) = (self.pointer.0 - self.x, self.pointer.1 - self.y);
        let dist = dx.hypot(dy);
        if !self.dragging {
            // Lets go gently instead of sliding on past the pointer
            if let Some(grip) = self.grip.take() {
                if grip.holding {
                    self.sounds.push(Sound::LetGo);
                }
                self.vx *= 0.25;
                self.vy *= 0.25;
            }
        }
        self.step_wake(dt, now, dist / scale);
        let getting_up = self.wake.is_getting_up();
        let petted = self.petting.active && self.step_petting(dt, dist, getting_up);
        self.purr = if self.petting.active { self.petting.purring() } else { 0.0 };

        let pressing = !self.dragging && self.one_shot.is_some_and(Clip::is_paw);
        let can_move = !self.is_resting() && !getting_up && self.one_shot != Some(Clip::SpinAndFall);
        self.following = can_move && !self.dragging && dist > self.follow_radius();
        if self.dragging {
            self.tow(dt, scale, size);
            self.idle = 0.0;
        } else if self.following {
            self.chase(dt, (dx, dy, dist), pressing);
            self.idle = 0.0;
        } else {
            let damp = (-14.0 * dt).exp();
            for v in [&mut self.vx, &mut self.vy] {
                *v *= damp;
                if v.abs() < 0.5 {
                    *v = 0.0;
                }
            }
            self.x += self.vx * dt;
            self.y += self.vy * dt;
        }
        let speed = self.vx.hypot(self.vy);
        let before = self.yaw;
        self.turn(dt, (dx, dy, dist), speed, pressing, petted, getting_up);
        let turning = wrap_angle(self.yaw - before).abs() / dt.max(0.008);

        // The somersault lies over whatever the pet would do otherwise, so it tucks in and gets up without a cut
        if self.roll_next != 0.0 && self.one_shot.is_none() {
            if !self.dragging {
                self.roll.push(self.roll_next);
            }
            self.roll_next = 0.0;
        }
        let hurry = self.dragging || self.one_shot.is_some();
        self.roll.step(dt, hurry, if self.following { speed / size } else { 0.0 });
        if self.roll.active {
            self.idle = 0.0;
        }
        if std::mem::take(&mut self.roll.landed) > 6 {
            self.dizzy_for = 0.9;
        }

        let (clip, mut pose) = self.choose(elapsed, now, dist, speed, turning, pressing, getting_up);
        self.clip = match () {
            _ if self.roll.active => Some(Clip::Roll),
            _ if self.wake.awake < 1.0 => None,
            _ => Some(clip),
        };
        // Shaken once, or after a long roll: dizzy for a moment
        if self.dizzy_for > 0.0 {
            self.dizzy_for -= dt;
            if self.dizzy_for > 0.0 && self.one_shot.is_none() {
                pose.mood = Mood::Dizzy;
                pose.ear_flat = pose.ear_flat.max(0.55);
                pose.head_roll += (now * 40.0).sin() * 0.16;
            }
        }
        self.apply(clip, pose, dt, now);
    }

    fn step_wake(&mut self, dt: f64, now: f64, dist: f64) {
        if self.nap > 0.0 && (self.is_called() || !self.is_resting()) {
            self.wake_up();
            self.wake.step(dt.min(1.0 / 60.0), 0.0); // the frame before was a slow one
        } else if self.wake.active {
            let called = self.is_called();
            // A flick away in the middle of a stretch still makes it jump
            let flicked = now - self.pointer_at < 0.06 && self.suddenness() > 0.5;
            if !called && self.wake.how == How::Stretch && self.wake.awake <= 0.0 && flicked {
                self.wake.start(&self.pose, How::Startle, self.suddenness());
            }
            self.wake.step(dt, if called { 1.0 } else { 0.85 * smoothstep(100.0, 320.0, dist) });
        }
    }

    /// Whether it stays where it is because you pet it.
    fn step_petting(&mut self, dt: f64, dist: f64, getting_up: bool) -> bool {
        let reach = if self.petting.since < 0.6 { PETTING_REACH } else { 49.0 } * self.prefs.scale;
        let petted = !self.petting.over && dist < reach && !self.is_called() && !getting_up;
        let size = self.size();
        let (sin, cos) = self.yaw.sin_cos();
        let head = (self.x + cos * 12.0 * size, self.y - (27.0 * COS_P - sin * 12.0 * SIN_P) * size);
        self.petting.step(dt, ((self.pointer.0 - head.0) / size, (head.1 - self.pointer.1) / size), petted);
        self.idle = 0.0;
        petted
    }

    fn tow(&mut self, dt: f64, scale: f64, size: f64) {
        let grip = self.grip.take();
        let body = Body {
            x: &mut self.x,
            y: &mut self.y,
            vx: &mut self.vx,
            vy: &mut self.vy,
            yaw: &mut self.yaw,
            phase: &mut self.gait_phase,
        };
        let mut grip = grip.unwrap_or_else(|| Grip::new(&body, self.pointer, scale));
        if dt > 0.0 && grip.step(dt, body, self.pointer, scale, size) {
            self.sounds.push(Sound::Grab);
        }
        self.grip = Some(grip);
    }

    fn chase(&mut self, dt: f64, (dx, dy, dist): (f64, f64, f64), pressing: bool) {
        let near = 42.0 * self.prefs.scale;
        let boost = self.prefs.follow_speed.clamp(0.5, 2.4) * 1.2;
        // The low floor lets it settle into the pointer's own pace, from a slow stroll to a full sprint
        let mut wanted = ((dist - near) * 6.4 * boost).clamp(46.0 * boost, 700.0 * boost);
        if pressing {
            // Plants its feet to press when it is close, and keeps chasing if the pointer is still far away
            wanted *= ((dist - near) / (150.0 * self.prefs.scale)).clamp(0.0, 1.0);
        }
        let blend = 1.0 - (-15.0 * boost.min(1.6) * dt).exp();
        self.vx = lerp(self.vx, dx / dist * wanted, blend);
        self.vy = lerp(self.vy, dy / dist * wanted, blend);
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if !pressing {
            self.yaw = lerp_angle(self.yaw, self.vy.atan2(self.vx), 1.0 - (-17.0 * boost.min(1.6) * dt).exp());
        }
    }

    /// Turns to what it does, or to you before it rests.
    fn turn(&mut self, dt: f64, to: (f64, f64, f64), speed: f64, pressing: bool, petted: bool, getting_up: bool) {
        let (dx, dy, dist) = to;
        let far = dist > 10.0 * self.prefs.scale;
        let side = if self.yaw.cos() >= 0.0 { 1.0 } else { -1.0 };
        let rests = self.idle > 2.4 || self.is_lying() || self.clip == Some(Clip::Sit);
        let mut face = |yaw: f64, rate: f64| self.yaw = lerp_angle(self.yaw, yaw, 1.0 - (-rate * dt).exp());
        if pressing {
            // Turns to the pointer during the wind-up, so the pounce leans right into it. Straight from petting, with the
            // pointer at its head, it presses to the side instead of turning its back on you
            let dy = if self.petting.active { dy.max(0.0) } else { dy };
            if far {
                face(dy.atan2(dx), 20.0);
            }
        } else if petted {
            face(FRAC_PI_2 - self.petting.side * 0.35, 6.0 * self.petting.show); // a little towards the pointer
        } else if getting_up && self.wake.how == How::Startle && !self.dragging {
            if far {
                face(dy.atan2(dx), 16.0); // whips round to whatever woke it, in the air
            }
        } else if let (Some(_), Some(yaw)) = (self.one_shot, self.pose_yaw) {
            face(yaw, 16.0);
        } else if speed >= 18.0 {
            self.curl = side;
        } else if !self.dragging && self.one_shot.is_none() {
            if rests {
                // Turns once to the angle it sits, lies down and sleeps at
                face(REST_YAW[if self.curl >= 0.0 { 1 } else { 0 }], 5.5);
            } else {
                self.curl = side;
            }
        }
    }

    /// What it does now, and the pose for it.
    #[allow(clippy::too_many_arguments)]
    fn choose(&mut self, elapsed: f64, now: f64, dist: f64, speed: f64, turning: f64, pressing: bool, getting_up: bool) -> (Clip, Pose) {
        let dt = elapsed.min(0.08);
        let looped = |time: f64, clip: Clip| (time / clip.duration()) % 1.0;
        let mut opts = Options::default();
        let (clip, u) = if let Some(clip) = self.one_shot {
            if self.roll.tuck < 0.5 && self.wake.awake > 0.3 {
                self.one_shot_time += dt;
            }
            let u = (self.one_shot_time / clip.duration()).clamp(0.0, 1.0);
            if pressing {
                opts.reach = (dist / self.size()).clamp(21.0, 29.0); // lands on the pointer when it's in reach
            }
            if self.one_shot_time >= clip.duration() {
                self.one_shot = None;
            }
            if clip == Clip::SpinAndFall {
                // Turns once more than all the way round, until it faces you
                self.yaw = wrap_angle(self.spin_from + self.spin_by * ease_in_out_cubic((u / 0.38).min(1.0)));
                let mut pose = evaluate(clip, u, now, self.curl, opts);
                pose.body_yaw = 0.0;
                return (clip, pose);
            }
            (clip, u)
        } else if let Some(grip) = self.grip.as_ref().filter(|grip| self.dragging && !grip.chasing) {
            opts = grip.opts;
            (Clip::Drag, self.gait_phase)
        } else if speed > 24.0 {
            let pose = self.gait(dt, now);
            return (if self.gait_run > 0.5 { Clip::Run } else { Clip::Walk }, pose);
        } else {
            if !getting_up {
                self.idle += dt;
            }
            if (2.4..3.45).contains(&self.idle) && turning > 0.45 {
                // Little steps while it turns on the spot, finished before it sits down
                self.idle = self.idle.min(3.18);
                self.gait_phase = (self.gait_phase + dt * 1.6) % 1.0;
                opts = Options { energy: 0.1, stride: 0.3, ..opts };
                (Clip::Walk, self.gait_phase)
            } else if self.idle < 7.2 {
                let clip = if self.idle < 3.4 { Clip::Idle } else { Clip::Sit };
                self.clip_time += dt;
                (clip, looped(self.clip_time, clip))
            } else {
                self.anchor.get_or_insert(self.pointer);
                if self.idle < SLEEP_AT {
                    let u = (self.idle - 7.2) / 2.1;
                    self.nap = (u * 0.99).max(0.01);
                    if self.idle >= DOZE_AT && self.idle - dt < DOZE_AT && self.solid > 0.0 {
                        self.sounds.push(Sound::Doze(SLEEP_AT - DOZE_AT));
                    }
                    (Clip::LieDown, u)
                } else {
                    if self.nap < 1.0 {
                        self.clip_time = 0.0; // the first breath goes on from lying down, and with its sound
                    }
                    let slept = elapsed.min(1.2); // frames are further apart now than `dt` allows for
                    self.nap = self.nap.max(1.0) + slept;
                    self.clip_time += slept;
                    (Clip::Sleep, looped(self.clip_time, Clip::Sleep))
                }
            }
        };
        (clip, evaluate(clip, u, now, self.curl, opts))
    }

    /// Crouches and dashes off the screen, or peeks in and hops back onto it.
    fn step_hiding(&mut self, dt: f64, now: f64) {
        self.away_for += dt;
        self.wake.step(dt.min(1.0 / 60.0), 0.0);
        let far = self.distance() / self.prefs.scale;
        self.hiding.step(dt, if self.away_for > 0.05 { smoothstep(170.0, 480.0, far) } else { 0.0 });

        let gone = if self.hiding.is_leaving() {
            let (dx, dy) = (self.runs_to.0 - self.x, self.runs_to.1 - self.y);
            let dist = dx.hypot(dy).max(1e-6);
            let dashing = self.hiding.is_dashing();
            let sprint = if dashing { 1350.0 * self.prefs.follow_speed.clamp(0.85, 1.8) } else { 0.0 };
            let pick_up = 1.0 - (-if dashing { 9.0 } else { 16.0 } * dt).exp();
            self.vx = lerp(self.vx, dx / dist * sprint, pick_up);
            self.vy = lerp(self.vy, dy / dist * sprint, pick_up);
            self.x += self.vx * dt;
            self.y += self.vy * dt;
            self.yaw = lerp_angle(self.yaw, dy.atan2(dx), 1.0 - (-16.0 * dt).exp());
            self.curl = if self.yaw.cos() >= 0.0 { 1.0 } else { -1.0 };
            if dashing && !self.hiding.heard && !self.by_itself {
                self.sounds.push(Sound::Dash);
            }
            self.hiding.heard = dashing;
            dist < 26.0 + sprint * dt || self.away_for > 3.0
        } else {
            let place = self.hiding.place(self.screen.0, self.screen.1, self.size());
            (self.x, self.y, self.yaw, self.flip) = (place.x, place.y, place.yaw, place.flip);
            if self.hiding.landed {
                self.place = Where::Here;
                if !self.by_itself {
                    self.sounds.push(Sound::Landing);
                }
            }
            self.hiding.has_ducked()
        };
        if gone {
            self.place = Where::Away;
            self.flip = false;
            if std::mem::take(&mut self.hiding).called_back {
                self.come_back();
            }
            return;
        }
        let runs = self.vx.hypot(self.vy) > 24.0;
        let (clip, pose) = if runs {
            (Clip::Run, self.gait(dt, now))
        } else {
            (Clip::Idle, evaluate(Clip::Idle, 0.0, now, self.curl, Options::default()))
        };
        self.clip = Some(clip);
        self.apply(clip, pose, dt, now);
    }
}

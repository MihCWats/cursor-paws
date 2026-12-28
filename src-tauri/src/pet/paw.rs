//! The paw pointer, which matches the fur of the character (see paw_cursor.js).

use super::canvas::{hex, Canvas, Ink, Rgba};
use super::look::WHITE;
use super::skins::{Pattern, Skin, Species};

struct Toe {
    x: f64,
    y: f64,
    rx: f64,
    ry: f64,
    turn: f64,
}

const TOES: [Toe; 4] = [
    Toe { x: -8.2, y: -2.2, rx: 3.15, ry: 4.15, turn: -0.44 },
    Toe { x: -3.0, y: -6.8, rx: 3.35, ry: 4.55, turn: -0.14 },
    Toe { x: 3.0, y: -6.8, rx: 3.35, ry: 4.55, turn: 0.14 },
    Toe { x: 8.2, y: -2.2, rx: 3.15, ry: 4.15, turn: 0.44 },
];

/// It floats a little above the screen: `press` puts it down, `lift` raises it, `curl` pulls the toes in to grab and
/// `spread` fans them out (all 0 to 1).
pub struct Held {
    pub tilt: f64,
    pub press: f64,
    pub curl: f64,
    pub spread: f64,
    pub lift: f64,
    pub size: f64,
    pub outline: bool,
}

fn lighter(c: Rgba, by: f64) -> Rgba {
    let at = |v: f64| (v + by).clamp(0.0, 255.0);
    Rgba(at(c.0), at(c.1), at(c.2), c.3)
}

fn brightness(c: Rgba) -> f64 {
    (0.2126 * c.0 + 0.7152 * c.1 + 0.0722 * c.2) / 255.0
}

/// The toes, the palm and what is between them as one shape, `more` bigger all around.
fn trace(c: &mut Canvas, toes: &[Toe], more: f64) {
    let e = more;
    c.begin();
    toes.iter().for_each(|t| c.oval(t.x, t.y, t.rx + e, t.ry + e, t.turn));
    c.oval(0.0, -1.2, 8.2 + e, 5.2 + e, 0.0);
    c.move_to(0.0, -3.4 - e);
    c.curve_to(6.6 + e, -3.4 - e, 10.6 + e, 1.4, 9.4 + e, 6.2 + e * 0.6);
    c.curve_to(8.2 + e, 10.4 + e, 4.2, 11.4 + e, 0.0, 11.2 + e);
    c.curve_to(-4.2, 11.4 + e, -8.2 - e, 10.4 + e, -9.4 - e, 6.2 + e * 0.6);
    c.curve_to(-10.6 - e, 1.4, -6.6 - e, -3.4 - e, 0.0, -3.4 - e);
    c.close();
}

/// Draws it with its middle, which is what clicks, on 0, 0.
pub fn draw(c: &mut Canvas, skin: &Skin, held: &Held) {
    let Held { tilt, press, curl, spread, lift, size, outline } = *held;
    let toes = TOES.map(|t| Toe {
        x: t.x * (1.0 + 0.2 * spread - 0.12 * curl),
        y: (t.y + 1.0) * (1.0 + 0.2 * spread - 0.5 * curl) - 1.0,
        rx: t.rx * (1.0 + 0.06 * press),
        ry: t.ry * (1.0 - 0.3 * curl),
        turn: t.turn,
    });

    // Pale paws are drawn in a clean white, so they never look muddy
    let white = brightness(skin.paw_tip) > 0.80 || skin.id == "marmalade";
    let sock = skin.paw_tip != skin.coat;
    let fur = if white { hex(0xfdfcf9) } else { skin.paw_tip };
    let (light, dark) = match () {
        _ if white => (WHITE, hex(0xe8e4dc)),
        _ if sock => (lighter(fur, 20.0), lighter(fur, -22.0)),
        _ => (skin.coat_light, skin.coat_dark),
    };
    let is_dark = brightness(fur) < 0.26;

    c.save();
    c.rotate(-0.14 + tilt);
    let s = size * 1.04 * (1.0 - 0.13 * press + 0.05 * lift);
    c.scale(s * (1.0 + 0.05 * press), s * (1.0 - 0.05 * press));
    c.translate(0.0, -0.5);

    // A soft shadow on the screen below, further away the higher the paw is
    let high = 1.0 - 0.85 * press + 0.7 * lift;
    let (shade, strong, soft) = if is_dark { (hex(0), 0.42, 0.3) } else { (hex(0x12100e), 0.34, 0.22) };
    c.save();
    c.rotate(0.14 - tilt);
    c.translate(1.6 * high, 1.5 + 4.2 * high);
    c.begin();
    c.rect(-18.0, -18.0, 36.0, 36.0);
    let stops = [(0.0, shade.fade(strong)), (0.6, shade.fade(soft)), (1.0, hex(0x12100e).fade(0.0))];
    c.fill(&Ink::Radial([0.0, 0.0, 5.0, 0.0, 0.0, 14.5 + 1.5 * high], &stops));
    c.restore();

    // A light rim on dark paws and a dark one on light paws, so they show on any page
    if outline {
        trace(c, &toes, 3.0);
        c.fill(&Ink::Flat(WHITE));
    }
    let (rim, wide) = match () {
        _ if is_dark => (WHITE.fade(0.82), 1.75),
        _ if brightness(fur) > 0.78 => (hex(0x1a1614).fade(0.88), 1.55),
        _ => (hex(0x1c140e).fade(0.84), 1.55),
    };
    // The page filled its pieces one after another, so the rim is denser where they overlap: solid, but for its edge
    trace(c, &toes, wide);
    c.fill(&Ink::Flat(rim));

    trace(c, &toes, 0.0);
    let coat = [(0.0, light), (0.62, fur), (1.0, dark)];
    c.fill(&Ink::Radial([-2.8, -3.2, 1.5, 0.0, 2.2, 14.5], &coat));
    // Every toe is a round little cushion of its own
    for t in &toes {
        c.begin();
        c.oval(t.x, t.y, t.rx, t.ry, t.turn);
        let coat = [(0.0, light), (0.55, fur), (1.0, dark)];
        c.fill(&Ink::Radial([t.x - 1.0, t.y - 1.8, 0.4, t.x, t.y, t.ry * 1.25], &coat));
    }

    let spots: &[(f64, f64, f64, Rgba)] = match skin.pattern {
        Pattern::Calico => &[(-7.4, 7.6, 5.4, skin.stripe), (7.4, 7.8, 5.2, skin.patch)],
        Pattern::Spotted => &[(7.2, 7.2, 5.2, skin.stripe)],
        _ => &[],
    };
    if !spots.is_empty() {
        c.save();
        trace(c, &toes, 0.0);
        c.clip();
        for (x, y, r, color) in spots {
            c.begin();
            c.circle(*x, *y, *r);
            c.fill(&Ink::Flat(*color));
        }
        c.restore();
    }

    let oval = |c: &mut Canvas, x: f64, y: f64, rx: f64, ry: f64, turn: f64, color: Rgba| {
        c.begin();
        c.oval(x, y, rx, ry, turn);
        c.fill(&Ink::Flat(color));
    };
    let pads = match skin.species {
        Species::Bear => skin.belly,
        Species::Fox => hex(0x8e5a44),
        Species::Dog => hex(0x5e3c2a),
        _ if skin.pattern == Pattern::Siamese => hex(0x7d5b49),
        _ if is_dark => hex(0xd9849c),
        _ => hex(0xf28fa8),
    };
    for t in &toes {
        c.save();
        c.translate(t.x, t.y);
        c.rotate(t.turn);
        if skin.is_bear() {
            oval(c, 0.0, -t.ry - 0.2, 0.95, 1.45, 0.0, hex(0x2d1c10)); // a claw
        }
        c.restore();
        c.save();
        c.translate(t.x, t.y + 0.35);
        c.rotate(t.turn);
        oval(c, 0.0, 0.0, t.rx * 0.58, t.ry * 0.56, 0.0, pads);
        oval(c, -0.55, -0.8, t.rx * 0.20, t.ry * 0.18, 0.0, WHITE.fade(0.42));
        c.restore();
    }
    c.begin();
    c.move_to(0.0, -0.4);
    c.curve_to(2.4, -0.4, 3.8, 1.0, 5.2, 2.8);
    c.curve_to(6.6, 4.8, 5.2, 7.6, 2.6, 7.5);
    c.curve_to(1.2, 7.4, 0.7, 6.4, 0.0, 6.4);
    c.curve_to(-0.7, 6.4, -1.2, 7.4, -2.6, 7.5);
    c.curve_to(-5.2, 7.6, -6.6, 4.8, -5.2, 2.8);
    c.curve_to(-3.8, 1.0, -2.4, -0.4, 0.0, -0.4);
    c.close();
    c.fill(&Ink::Flat(pads));
    oval(c, -1.4, 2.3, 1.6, 1.0, -0.35, WHITE.fade(0.36));
    c.restore();
}

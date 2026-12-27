// The pointer that stands in for the real one: the laser dot, the paw and the plain dot shown while the pet is hidden.
// They share one "hand", which knows how it moves, presses, drags and scrolls, and what is under it.

import { drawPaw } from './paw_cursor.js';
import { TAU, clamp, lerp, smoothstep } from './math3d.js';

const STREAK = 0.085; // seconds of movement the streak behind the dot shows
const TAP = 0.09; // a click shows at least this long
const SIGNS = ['text', 'ew', 'ns', 'nwse', 'nesw', 'move', 'no'];
const SLANT = { ew: 0, ns: Math.PI / 2, nwse: Math.PI / 4, nesw: -Math.PI / 4 };

const LASER = { core: [243, 24, 47], hot: [255, 255, 255], rim: [255, 255, 255, 0.8], glow: [255, 32, 54], shine: 1 };
const PLAIN = { core: [255, 255, 255], hot: [255, 255, 255], rim: [15, 20, 28, 0.85], glow: [12, 16, 24], shine: 0.55 };

export function createHand(x, y) {
  return {
    x,
    y,
    held: false,
    dragging: false,
    shape: 'arrow', // what Windows would show here
    tap: 0, // seconds left of a click
    wasPressed: false,
    press: 0, // 0 to 1, on a spring
    pressSpeed: 0,
    ring: 1, // the ring that spreads out when you let go, 0 to 1
    tilt: 0, // leans into fast moves and swings back
    tiltSpeed: 0,
    scroll: 0, // pushed along by the wheel, below 0 is up
    scrollSpeed: 0,
    grab: 0, // the rest fade in and out, 0 to 1
    link: 0,
    sign: 0,
    signKind: 'text',
    busy: 0,
    seen: 1,
    spin: 0,
    streak: [], // where it was, newest first
  };
}

export function tapHand(hand) {
  hand.tap = TAP;
}

export function scrollHand(hand, notches) {
  hand.scrollSpeed = clamp(hand.scrollSpeed + notches * 16, -30, 30);
}

/** Lights up once, for example when the pet comes back. */
export function flashHand(hand) {
  hand.ring = 0;
}

/** Moves the hand to x, y. */
export function stepHand(hand, x, y, dt) {
  const speed = (x - hand.x) / Math.max(dt, 0.004);
  if (Math.hypot(x - hand.x, y - hand.y) > 0.3) hand.streak.unshift({ x: hand.x, y: hand.y, age: 0 });
  for (const point of hand.streak) point.age += dt;
  while (hand.streak.length && hand.streak[hand.streak.length - 1].age > STREAK) hand.streak.pop();
  hand.x = x;
  hand.y = y;

  hand.tap = Math.max(0, hand.tap - dt);
  const pressed = hand.held || hand.tap > 0 ? 1 : 0;
  if (!pressed && hand.wasPressed) hand.ring = 0;
  hand.wasPressed = Boolean(pressed);
  hand.ring = Math.min(1, hand.ring + dt / 0.32);

  const lean = clamp(speed * 0.0008, -0.55, 0.55);
  const steps = Math.ceil(dt / 0.005);
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    hand.pressSpeed += (1400 * (pressed - hand.press) - 48 * hand.pressSpeed) * h;
    hand.press += hand.pressSpeed * h;
    hand.tiltSpeed += (260 * (lean - hand.tilt) - 15 * hand.tiltSpeed) * h;
    hand.tilt += hand.tiltSpeed * h;
    hand.scrollSpeed += (-420 * hand.scroll - 26 * hand.scrollSpeed) * h;
    hand.scroll = clamp(hand.scroll + hand.scrollSpeed * h, -1, 1);
  }

  const sign = SIGNS.includes(hand.shape);
  if (sign) hand.signKind = hand.shape;
  const ease = 1 - Math.exp(-24 * dt);
  const fade = (key, on) => {
    hand[key] += ((on ? 1 : 0) - hand[key]) * ease;
    if (Math.abs(hand[key] - (on ? 1 : 0)) < 0.004) hand[key] = on ? 1 : 0;
  };
  fade('grab', hand.dragging);
  fade('link', hand.shape === 'link');
  fade('sign', sign);
  fade('busy', hand.shape === 'busy');
  fade('seen', hand.shape !== 'own' && hand.shape !== 'none'); // the app shows its own pointer here, or none
  hand.spin = (hand.spin + dt * 5.5) % TAU;
}

/** Still springing, fading or turning, so it needs smooth frames even though the mouse is still. */
export function isHandBusy(hand) {
  return (
    hand.streak.length > 0 ||
    hand.ring < 1 ||
    hand.tap > 0 ||
    hand.busy > 0 ||
    Math.abs(hand.press - (hand.held ? 1 : 0)) + Math.abs(hand.pressSpeed) * 0.05 > 0.01 ||
    Math.abs(hand.tilt) + Math.abs(hand.tiltSpeed) * 0.05 > 0.004 ||
    Math.abs(hand.scroll) + Math.abs(hand.scrollSpeed) * 0.05 > 0.01 ||
    ['grab', 'link', 'sign', 'seen'].some((key) => hand[key] > 0 && hand[key] < 1)
  );
}

/**
 * Draws the hand as a 'laser' or 'paw'. `plain` (0 to 1) turns it into the plain dot of a hidden pet, and `power` dims
 * the laser while the pet dozes off. Returns the area to clear.
 */
export function drawHand(ctx, hand, toy, skin, { plain = 0, power = 1, stickerOutline = false } = {}) {
  let left = hand.x - 27;
  let right = hand.x + 27;
  let top = hand.y - 27;
  let bottom = hand.y + 31;
  if (hand.seen > 0.01) {
    ctx.save();
    const paw = toy === 'paw' ? 1 - plain : 0;
    if (paw < 1) {
      ctx.globalAlpha = hand.seen * (1 - paw);
      const look = toy === 'paw' ? PLAIN : mixLook(LASER, PLAIN, plain);
      for (const { x, y } of drawStreak(ctx, hand, look, lerp(power, 1, plain))) {
        left = Math.min(left, x - 5);
        right = Math.max(right, x + 5);
        top = Math.min(top, y - 5);
        bottom = Math.max(bottom, y + 5);
      }
      drawDot(ctx, hand, look, lerp(power, 1, plain));
    }
    if (paw > 0) {
      ctx.globalAlpha = hand.seen * paw;
      drawPawHand(ctx, hand, skin, stickerOutline);
    }
    ctx.restore();
  }
  left = Math.floor(left);
  top = Math.floor(top);
  return { x: left, y: top, w: Math.ceil(right) - left, h: Math.ceil(bottom) - top };
}

const rgba = ([r, g, b, a = 1], alpha = 1) => `rgba(${r}, ${g}, ${b}, ${a * alpha})`;

function mixLook(a, b, t) {
  if (t <= 0) return a;
  if (t >= 1) return b;
  const mix = (key) => a[key].map((v, i) => (i < 3 ? Math.round(lerp(v, b[key][i], t)) : lerp(v, b[key][i], t)));
  return { core: mix('core'), hot: mix('hot'), rim: mix('rim'), glow: mix('glow'), shine: lerp(a.shine, b.shine, t) };
}

/** One tapering streak of light behind fast moves. Returns the points it covers. */
function drawStreak(ctx, hand, look, power) {
  const points = [hand, ...hand.streak];
  const end = points[points.length - 1];
  const length = Math.hypot(end.x - hand.x, end.y - hand.y);
  if (points.length < 3 || length < 5 || power < 0.35) return [];
  const sides = [[], []];
  points.forEach((p, i) => {
    const a = points[Math.max(0, i - 1)];
    const b = points[Math.min(points.length - 1, i + 1)];
    const d = Math.hypot(b.x - a.x, b.y - a.y) || 1;
    const w = (3.5 * (1 - i / (points.length - 1)) ** 0.8) / d;
    sides[0].push({ x: p.x - (b.y - a.y) * w, y: p.y + (b.x - a.x) * w });
    sides[1].unshift({ x: p.x + (b.y - a.y) * w, y: p.y - (b.x - a.x) * w });
  });
  const strength = smoothstep(5, 40, length) * power;
  const light = ctx.createLinearGradient(hand.x, hand.y, end.x, end.y);
  light.addColorStop(0, rgba(look.glow, 0.85 * strength * look.shine));
  light.addColorStop(0.45, rgba(look.glow, 0.42 * strength * look.shine));
  light.addColorStop(1, rgba(look.glow, 0));
  ctx.beginPath();
  for (const side of sides) {
    // Curves through the middles, so a quick bend stays round
    ctx.lineTo(side[0].x, side[0].y);
    for (let i = 1; i < side.length - 1; i++) {
      ctx.quadraticCurveTo(side[i].x, side[i].y, (side[i].x + side[i + 1].x) / 2, (side[i].y + side[i + 1].y) / 2);
    }
    ctx.lineTo(side[side.length - 1].x, side[side.length - 1].y);
  }
  ctx.closePath();
  ctx.fillStyle = light;
  ctx.fill();
  return points;
}

/** The dot. It fills up while you hold a button, gets a ring over links and becomes a slim bar over text. */
function drawDot(ctx, hand, look, power) {
  const press = clamp(hand.press, 0, 1.15);
  const text = hand.signKind === 'text' ? hand.sign : 0;
  const arrows = hand.sign - text;
  const p = clamp(power, 0.12, 1);
  ctx.save();
  ctx.translate(hand.x, hand.y);

  const r = lerp(lerp(8, 13, p), 10.5, press);
  const glow = ctx.createRadialGradient(0, 0, 1, 0, 0, r);
  glow.addColorStop(0, rgba(look.glow, (0.55 + 0.4 * press) * p * look.shine));
  glow.addColorStop(0.45, rgba(look.glow, (0.22 + 0.34 * press) * p * look.shine));
  glow.addColorStop(1, rgba(look.glow, 0));
  ctx.save();
  ctx.scale(lerp(1, 0.62, text), lerp(1, 1.25, text));
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, TAU);
  ctx.fillStyle = glow;
  ctx.fill();
  ctx.restore();

  const circle = (radius, from, to, strength, width = 1.7) => {
    ctx.beginPath();
    ctx.arc(0, 0, radius, from, to);
    ctx.lineCap = 'round';
    ctx.lineWidth = width + 1.6;
    ctx.strokeStyle = rgba(look.rim, strength);
    ctx.stroke();
    ctx.lineWidth = width;
    ctx.strokeStyle = rgba(look.core, strength);
    ctx.stroke();
  };
  const ring = hand.link * (1 - 0.6 * press);
  if (ring > 0.02) circle(lerp(4, 8.4, ring), 0, TAU, ring * p);
  if (hand.busy > 0.02) circle(9, hand.spin, hand.spin + 1.9, hand.busy);
  if (hand.ring < 1) {
    const spread = 1 - (1 - hand.ring) ** 2;
    ctx.beginPath();
    ctx.arc(0, 0, lerp(6, 17, spread), 0, TAU);
    ctx.lineWidth = 2.2 * (1 - hand.ring);
    ctx.strokeStyle = rgba(look.shine < 1 ? look.rim : look.glow, 0.8 * (1 - hand.ring));
    ctx.stroke();
  }
  if (arrows > 0.02) {
    ctx.save();
    ctx.globalAlpha *= arrows;
    drawSign(ctx, hand.signKind, rgba(look.core), rgba(look.rim));
    ctx.restore();
  }

  const size = lerp(lerp(3.5, 4.6, press), 2.2, arrows) * lerp(0.75, 1, p) * (look.shine < 1 ? 1.2 : 1);
  const w = lerp(size, 1.5, text);
  const h = lerp(size, 9, text) + Math.abs(hand.scroll) * 2.6;
  const bar = (grow, width, height, color) => {
    ctx.beginPath();
    ctx.roundRect(-width - grow, -height - grow, (width + grow) * 2, (height + grow) * 2, width + grow);
    ctx.fillStyle = color;
    ctx.fill();
  };
  ctx.translate(0, hand.scroll * 3);
  bar(1.1, w, h, rgba(look.rim, p));
  bar(0, w, h, rgba(look.core, 0.25 + 0.75 * p));
  const heart = lerp(0.5, 0.34, press);
  if (p > 0.3) bar(0, w * heart, h * lerp(heart, 0.75, text), rgba(look.hot, p));
  ctx.restore();
}

/** The paw floats over the screen: it presses down while you hold, grabs when you drag and swipes as you scroll. */
function drawPawHand(ctx, hand, skin, stickerOutline) {
  const press = clamp(hand.press, -0.2, 1.2);
  const aside = hand.sign; // makes room for the sign, which marks the exact spot
  drawPaw(ctx, hand.x + aside * 11, hand.y + aside * 11 + hand.scroll * 4, skin, {
    tilt: hand.tilt,
    press: press * (1 - 0.5 * hand.grab),
    curl: Math.max(hand.grab, 0.45 * Math.abs(hand.scroll)),
    spread: Math.max(0.6 * hand.link, press) * (1 - hand.grab),
    lift: hand.link * (1 - clamp(press, 0, 1)),
    size: 0.85 * lerp(1, 0.62, aside),
    stickerOutline,
  });
  ctx.save();
  ctx.translate(hand.x, hand.y);
  if (hand.busy > 0.02) {
    for (const [width, color] of [[4.4, 'rgba(255, 255, 255, 0.9)'], [2.2, '#1d1b1a']]) {
      ctx.beginPath();
      ctx.arc(0, 0, 18, hand.spin, hand.spin + 1.9);
      ctx.lineCap = 'round';
      ctx.lineWidth = width;
      ctx.strokeStyle = color;
      ctx.globalAlpha *= width > 3 ? hand.busy : 1;
      ctx.stroke();
    }
  }
  if (aside > 0.02) {
    ctx.globalAlpha *= aside;
    drawSign(ctx, hand.signKind, '#1d1b1a', '#ffffff');
  }
  ctx.restore();
}

/** What the pointer means here: a text bar, resize arrows or "not here". */
function drawSign(ctx, kind, ink, rim) {
  const lines = new Path2D();
  const arrow = (angle) => {
    const at = (x, y) => [x * Math.cos(angle) - y * Math.sin(angle), x * Math.sin(angle) + y * Math.cos(angle)];
    lines.moveTo(...at(-9, 0));
    lines.lineTo(...at(9, 0));
    for (const way of [-1, 1]) {
      lines.moveTo(...at(way * 5.4, -3.6));
      lines.lineTo(...at(way * 9, 0));
      lines.lineTo(...at(way * 5.4, 3.6));
    }
  };
  if (kind === 'text') {
    for (const end of [-8.5, 8.5]) {
      lines.moveTo(-2.6, end);
      lines.lineTo(2.6, end);
    }
    lines.moveTo(0, -8.5);
    lines.lineTo(0, 8.5);
  } else if (kind === 'move') {
    arrow(0);
    arrow(Math.PI / 2);
  } else if (kind === 'no') {
    lines.arc(0, 0, 7.5, 0, TAU);
    lines.moveTo(-5.3, -5.3);
    lines.lineTo(5.3, 5.3);
  } else {
    arrow(SLANT[kind]);
  }
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  for (const [width, color] of [[3.6, rim], [1.6, ink]]) {
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.stroke(lines);
  }
}

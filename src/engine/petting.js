// Petting. Gentle strokes add up: the pet stays on its spot and stomps its feet happily, faster and with more purring the
// further you stroke it. When you stop it looks up and asks for more before it lets go.

import { lerpPose } from './skeleton.js';
import { TAU, clamp, lerp, rotY, smoothstep } from './math3d.js';

const FULL = 620; // how far you stroke it (in pixels at size 1) until it purrs its best
const HOLDS = 0.6; // seconds without a stroke before it starts to calm down

const STILL = 180; // ms without a move that end a stroke
const TURNS = 4; // times it turns back before it counts as petting
const LONGEST = 1300; // ms one stroke may take

/**
 * Watches the pointer for petting: a steady rhythm back and forth (or round) over the same spot. Ordinary mouse work
 * turns back all the time too, but not to where it came from, at the same pace, again and again.
 */
export function createStrokes() {
  return { at: 0, turnedAt: -Infinity, x: createAxis(), y: createAxis() };
}

function createAxis() {
  return { way: 0, far: null, turns: [] }; // the direction, the furthest point in it, and where it turned back
}

/** The pointer is at x, y (in pixels at size 1). Once it is clearly petting, returns the middle of the strokes. */
export function feelStroke(strokes, x, y, now) {
  if (now - strokes.at > STILL) Object.assign(strokes, createStrokes());
  strokes.at = now;
  const point = { x, y, at: now };
  const across = feelTurn(strokes.x, 'x', point);
  const along = feelTurn(strokes.y, 'y', point);
  if (across || along) strokes.turnedAt = now;
  for (const { turns } of [across && strokes.x, along && strokes.y].filter(Boolean)) {
    const [a, b] = turns.slice(-2);
    if (isSteady(turns)) return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  }
  return null;
}

/** Still going back and forth, and not just moving about. */
export function isStroking(strokes, now) {
  return now - strokes.turnedAt < 900;
}

function feelTurn(axis, key, point) {
  if (!axis.far) axis.far = point;
  const moved = point[key] - axis.far[key];
  if (moved * axis.way >= 0 && moved !== 0) {
    axis.way = Math.sign(moved);
    axis.far = point;
  }
  if (moved * axis.way >= 0 || Math.abs(moved) < 4) return false;
  const last = axis.turns[axis.turns.length - 1];
  const length = last ? Math.abs(axis.far[key] - last[key]) : 0;
  if (last && (length < 11 || length > 170 || axis.far.at - last.at > LONGEST)) axis.turns.length = 0;
  axis.turns.push(axis.far);
  if (axis.turns.length > TURNS) axis.turns.shift();
  axis.way = Math.sign(moved);
  axis.far = point;
  return axis.turns.length > 1;
}

function isSteady(turns) {
  if (turns.length < TURNS) return false;
  const times = [];
  const lengths = [];
  for (let i = 1; i < turns.length; i++) {
    times.push(turns[i].at - turns[i - 1].at);
    lengths.push(Math.hypot(turns[i].x - turns[i - 1].x, turns[i].y - turns[i - 1].y));
  }
  const longest = Math.max(...lengths);
  if (longest > Math.min(...lengths) * 1.9 || Math.max(...times) > Math.min(...times) * 1.9) return false;
  return turns.every((turn, i) => i < 2 || Math.hypot(turn.x - turns[i - 2].x, turn.y - turns[i - 2].y) < longest * 0.45);
}

export function createPetting() {
  return {
    active: false,
    over: false, // it lets go
    love: 0, // how happy it is, 0 to 1
    show: 0, // how much of it is visible, eases in and out
    since: 9, // seconds since the last stroke
    best: 0, // how happy it was at the last stroke
    asking: 0, // looks up for more
    x: 0, // where its head is pushed to on the screen (right and up, -1 to 1), springs after the pointer
    y: 0,
    vx: 0,
    vy: 0,
    side: 1, // the pointer is to its right (1) or left (-1)
    beat: 0, // stomping, one turn is a left and a right
    time: 0,
  };
}

/** The strokes are to the right (`side` 1) or left (-1) of the pet. */
export function beginPetting(pet, side) {
  if (!pet.active) Object.assign(pet, createPetting(), { active: true, side });
  pet.over = false;
  pet.love = Math.max(pet.love, 0.1);
  pet.best = pet.love;
  pet.since = 0;
}

export function strokePetting(pet, length) {
  if (!pet.active || pet.over) return;
  pet.love = Math.min(1, pet.love + length / FULL);
  pet.best = pet.love;
  pet.since = 0;
}

/**
 * `touch` is the pointer seen from its head, right and up in rig units. As soon as it is not `free` any more (you left,
 * clicked or scrolled) it lets go.
 */
export function stepPetting(pet, dt, touch, free) {
  if (!pet.active) return;
  pet.time += dt;
  pet.since += dt;
  if (!free) pet.over = true;
  if (pet.over) pet.love -= 2.5 * dt;
  else if (pet.since > HOLDS) pet.love -= (pet.since > 2 ? 0.9 : 0.16) * dt;
  pet.love = Math.max(0, pet.love);

  const ease = (rate) => 1 - Math.exp(-rate * dt);
  const shown = !pet.over && pet.love > 0 ? 1 : 0;
  pet.show += (shown - pet.show) * ease(shown ? 6 : 5);
  const asks = shown && pet.best > 0.3 && pet.since > HOLDS && pet.since < 2.1;
  pet.asking += ((asks ? 1 : 0) - pet.asking) * ease(asks ? 9 : 12);
  pet.beat += dt * TAU * lerp(1.5, 3, pet.love);

  const reach = Math.hypot(touch.x, touch.y) || 1;
  const pull = Math.tanh(reach / 15) / reach;
  const steps = Math.max(1, Math.ceil(dt / 0.01));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    pet.vx += (150 * (touch.x * pull - pet.x) - 15 * pet.vx) * h;
    pet.vy += (150 * (touch.y * pull - pet.y) - 15 * pet.vy) * h;
    pet.x += pet.vx * h;
    pet.y += pet.vy * h;
  }
  if (pet.show < 0.01 && pet.love <= 0) Object.assign(pet, createPetting());
}

/** How strongly it purrs right now, 0 to 1. */
export function purring(pet) {
  return pet.show * smoothstep(0.16, 0.85, pet.love) * (1 - 0.7 * pet.asking);
}

/** How far a paw is off the ground, 0 to 1: up for half a turn, and down faster than up. */
function stomp(beat) {
  const u = (((beat / TAU) % 1) + 1) % 1;
  return u < 0.5 ? Math.sin(Math.PI * (u * 2) ** 1.5) : 0;
}

/** The pet's `base` pose, stomping on the spot. `yaw` is the way it faces. */
export function pettingPose(base, pet, yaw) {
  const pose = lerpPose(base, base, 0);
  const w = pet.show;
  const purr = purring(pet);
  const bliss = w * smoothstep(0.6, 1, pet.love) * (1 - pet.asking);
  const happy = w * (1 - pet.asking) * lerp(0.6, 1, pet.love);
  const left = stomp(pet.beat);
  const right = stomp(pet.beat + TAU / 2);
  const sway = Math.sin(pet.beat - 0.5); // its weight is on the paws that are down

  pose.legs.FL.paw.y += 9 * left * happy;
  pose.legs.BR.paw.y += 4 * left * happy;
  pose.legs.FR.paw.y += 9 * right * happy;
  pose.legs.BL.paw.y += 4 * right * happy;
  const bounce = Math.max(left, right);
  pose.chestY += (2.6 * bounce - 1.3) * happy;
  pose.midY += (2 * bounce - 1) * happy;
  pose.pelvisY += (1.5 * bounce - 0.8) * happy + bliss;
  pose.bodyRoll += 0.07 * sway * happy;

  // Nuzzles a little towards the pointer, nodding along
  const to = rotY({ x: pet.x, y: 0, z: -pet.y * 0.35 }, -yaw); // seen from the pet
  pose.headOffset.x += to.x * w;
  pose.headOffset.z += to.z * 1.4 * w;
  pose.headOffset.y += (0.8 * bounce - 0.3) * happy;
  pose.headYaw = lerp(pose.headYaw, 0, w);
  pose.headRoll = lerp(pose.headRoll, 0.1 * pet.x * -Math.sin(yaw) - 0.05 * sway * happy, w);
  pose.headPitch += 0.05 * w + 0.12 * bliss;

  // Tail up and swishing
  pose.tailBasePitch = lerp(pose.tailBasePitch, 1.08, w);
  pose.tailCurlPitch = lerp(pose.tailCurlPitch, 0.22, w);
  pose.tailWaveAmp = lerp(pose.tailWaveAmp, 0.3, w);
  pose.tailWavePhase = lerp(pose.tailWavePhase, pet.beat * 0.5, w);

  // Eyes shut with joy. Asking for more, it opens them and tilts its head
  const shut = w * smoothstep(0.04, 0.16, pet.love) * (1 - pet.asking);
  pose.eyeOpenL = lerp(pose.eyeOpenL, 0, shut);
  pose.eyeOpenR = lerp(pose.eyeOpenR, 0, shut);
  if (pose.eyeOpenL < 0.25) pose.eyeMood = 'happy';
  pose.headRoll += 0.24 * pet.side * -Math.sin(yaw) * pet.asking * w;
  pose.headPitch += 0.1 * pet.asking * w;
  pose.earFlatten = clamp(pose.earFlatten + 0.2 * bliss - 0.1 * pet.asking, 0, 1);
  pose.fx.purr = purr;
  return pose;
}

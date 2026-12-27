// Hiding and coming back. It crouches, wiggles and dashes off the screen. When you call it back it peeks in over the
// edge (upside down from the top one), looks around, hops in and lands on its feet.

import { placePaw } from './animations.js';
import { createBasePose, lerpPose } from './skeleton.js';
import { COS_P, TAU, clamp, lerp, smoothstep } from './math3d.js';

const CROUCH = 0.26; // seconds it gathers itself before the dash
const FRIGHT = 0.24; // before that, if it was asleep
const IN = 0.2; // seconds until its head is in,
const LOOK = 0.42; // it looks around,
const BACK = 0.12; // ducks,
const JUMP = 0.25; // and hops in
const HEAD_IN = 7; // how far its feet stay behind the top or bottom edge while it peeks in

export function createHiding() {
  return {
    active: false,
    kind: null, // 'leave', 'return', or 'duck' when it is sent away again while it peeks in
    time: 0,
    wait: 0, // seconds before it crouches
    crouch: CROUCH,
    edge: 'top',
    along: 0, // where along that edge it comes in
    side: 1, // the pointer is to its right (1) or left (-1)
    from: null, // where it was and how it looked when it ducked
    pose: null,
    calledBack: false, // comes straight back once it is gone
    heard: false, // its dash has made its sound
    landed: false,
    press: 0, // squash from landing
    pressSpeed: 0,
  };
}

/** Off it goes. `speed` is how fast it already is (0 to 1), which leaves less time to crouch. */
export function startLeaving(hiding, asleep, speed) {
  Object.assign(hiding, createHiding(), { active: true, kind: 'leave', wait: asleep ? FRIGHT : 0, crouch: lerp(CROUCH, 0.1, speed) });
}

export function startReturning(hiding, edge, along, side) {
  Object.assign(hiding, createHiding(), { active: true, kind: 'return', edge, along, side });
}

/** Back behind the edge, if it only had its head in. */
export function duck(hiding, from, pose) {
  if (hiding.kind !== 'return' || hiding.time >= IN + LOOK + BACK) return false;
  Object.assign(hiding, { kind: 'duck', time: 0, from, pose });
  return true;
}

export const isDashing = (hiding) => hiding.kind === 'leave' && hiding.time >= hiding.wait + hiding.crouch;
export const hasDucked = (hiding) => hiding.kind === 'duck' && hiding.time >= 0.15;

/** `hurry` (0 to 1) keeps the look around short, because the pointer is already far away. */
export function stepHiding(hiding, dt, hurry = 0) {
  if (!hiding.active) return;
  const looking = hiding.kind === 'return' && hiding.time < IN + LOOK;
  hiding.time += dt * (looking ? 1 + 1.6 * hurry : 1);
  const lands = IN + LOOK + BACK + JUMP;
  if (hiding.kind === 'return' && !hiding.landed && hiding.time >= lands) {
    hiding.landed = true;
    hiding.pressSpeed = hiding.edge === 'top' ? 2.6 : 1.7;
  }
  const h = dt / 3;
  for (let i = 0; i < 3; i++) {
    hiding.pressSpeed += (-420 * hiding.press - 17 * hiding.pressSpeed) * h;
    hiding.press = clamp(hiding.press + hiding.pressSpeed * h, -0.08, 0.17);
  }
  if (hiding.landed && hiding.time > lands + 0.3 && Math.abs(hiding.press) < 0.004 && Math.abs(hiding.pressSpeed) < 0.08) {
    Object.assign(hiding, createHiding());
  }
}

/** How far each part of coming in is, 0 to 1. */
function progress({ time }) {
  const part = (start, length) => clamp((time - start) / length, 0, 1);
  return { come: part(0, IN), back: part(IN + LOOK, BACK), jump: part(IN + LOOK + BACK, JUMP) };
}

// Comes out a little too far and settles
const overshoot = (t) => 1 + 2.4 * (t - 1) ** 3 + 1.4 * (t - 1) ** 2;

/** Where it is while it comes in or ducks, on a screen of w by h. `size` is pixels per rig unit. */
export function hidingPlace(hiding, w, h, size) {
  const { edge, side } = hiding;
  const { come, back, jump } = progress(hiding);
  const out = overshoot(come);
  let place;
  if (edge === 'top') {
    // Hangs down head first, then drops in feet first
    const x = clamp(hiding.along, 34 * size, w - 34 * size);
    place = jump > 0
      ? { x, y: 64 * size, yaw: Math.PI / 2 - side * 0.3, flip: false }
      : { x, y: -lerp(46, HEAD_IN, out * (1 - back)) * size, yaw: Math.PI / 2, flip: true };
  } else if (edge === 'bottom') {
    const x = clamp(hiding.along, 34 * size, w - 34 * size);
    place = { x, y: h + lerp(lerp(46, HEAD_IN, out) + 9 * back, -12, jump) * size, yaw: Math.PI / 2 - side * 0.2 * jump, flip: false };
  } else {
    const y = clamp(hiding.along, 48 * size, h - 10 * size);
    const x = lerp(lerp(-28, 0, out) - 5 * back, 44, jump) * size;
    place = edge === 'left' ? { x, y, yaw: 0.5, flip: false } : { x: w - x, y, yaw: Math.PI - 0.5, flip: false };
  }
  if (hiding.kind !== 'duck') return place;
  const gone = hidingPlace({ ...hiding, kind: 'return', time: 0 }, w, h, size);
  const t = smoothstep(0, 0.15, hiding.time);
  return { ...hiding.from, x: lerp(hiding.from.x, gone.x, t), y: lerp(hiding.from.y, gone.y, t) };
}

// Chest down, rump up and wiggling, ears back
function crouched(wiggle) {
  const p = createBasePose();
  p.pelvisY = 15;
  p.midY = 11.8;
  p.chestY = 10.4;
  p.bodyOffset.x = -2.4;
  p.bodyOffset.z = wiggle * 1.5;
  p.bodyRoll = wiggle * 0.06;
  p.headOffset.x = 1;
  p.headOffset.y = -2.6;
  p.headPitch = 0.1;
  p.earFlatten = 0.5;
  p.tailBasePitch = 0.95;
  p.tailBaseYaw = wiggle * 0.3;
  p.tailCurlPitch = 0.1;
  p.shadowScaleX = 1.08;
  placePaw(p, 'FL', 9.8, 2.8, -4.6);
  placePaw(p, 'FR', 9.8, 2.8, 4.6);
  placePaw(p, 'BL', -8.4, 2.8, -4.7);
  placePaw(p, 'BR', -8.4, 2.8, 4.7);
  return p;
}

// Head over the edge: first towards the pointer, then at you with a tilt
function peeking({ time, edge, side }) {
  const p = createBasePose();
  const t = time - IN;
  const there = smoothstep(-0.05, 0.08, t);
  const you = smoothstep(0.2, 0.32, t);
  const blink = 1 - smoothstep(0.17, 0.22, t) * smoothstep(0.31, 0.25, t);
  p.eyeMood = t < 0.22 ? 'wide' : 'normal';
  p.eyeOpenL = blink;
  p.eyeOpenR = blink;
  p.earTwitchL = Math.max(0, Math.sin((t - 0.02) * 40)) * (t > 0.02 && t < 0.1 ? 0.6 : 0);
  if (edge === 'top' || edge === 'bottom') {
    const way = edge === 'top' ? 1 : -1;
    p.headYaw = way * side * lerp(0.45 * there, 0.05, you);
    p.headRoll = side * 0.2 * you;
    // Its front paws hold on to the edge
    const height = HEAD_IN / COS_P + 3;
    placePaw(p, 'FL', 9.5, height, -9.5);
    placePaw(p, 'FR', 9.5, height, 9.5);
    p.tailTuck = 1;
  } else {
    const way = edge === 'left' ? 1 : -1;
    p.headYaw = way * lerp(-0.3 * there, 0.42, you);
    p.headRoll = way * 0.18 * you;
    p.headOffset.x = 2.2;
  }
  return p;
}

// In the air with its legs reaching for the floor
function leaping() {
  const p = createBasePose();
  p.archY = 1.6;
  p.headPitch = -0.08;
  p.headOffset.y = 0.8;
  p.earFlatten = 0.3;
  p.tailBasePitch = 1.3;
  p.tailCurlPitch = 0.04;
  p.legs.FL.paw = { x: 11.8, y: 3.4, z: -5.6 };
  p.legs.FR.paw = { x: 11.8, y: 3.4, z: 5.6 };
  p.legs.BL.paw = { x: -10.6, y: 3.8, z: -5.8 };
  p.legs.BR.paw = { x: -10.6, y: 3.8, z: 5.8 };
  return p;
}

/** The hiding pet over `base`, the pose of whatever it does next. */
export function hidingPose(base, hiding) {
  const t = hiding.time;
  if (hiding.kind === 'duck') return lerpPose(hiding.pose, crouched(0), 0.4 * smoothstep(0, 0.15, t));
  if (hiding.kind === 'leave') {
    const since = t - hiding.wait;
    const off = since - hiding.crouch;
    const low = smoothstep(0, Math.min(0.11, hiding.crouch), since) * (1 - smoothstep(0, 0.13, off));
    const pose = lerpPose(base, crouched(Math.sin(since * TAU * 7.5) * smoothstep(0.05, 0.12, since)), low);
    // Takes off in one long leap
    const leap = clamp(off / 0.24, 0, 1);
    pose.bodyOffset.y += 5 * 4 * leap * (1 - leap);
    pose.stretchX += 0.12 * Math.sin(Math.PI * leap);
    return pose;
  }

  const { back, jump } = progress(hiding);
  let pose = lerpPose(peeking(hiding), crouched(0), hiding.edge === 'top' ? 0 : back * 0.8);
  pose = lerpPose(pose, leaping(), hiding.edge === 'top' ? Math.min(1, jump * 1e3) : smoothstep(0, 0.35, jump));
  pose = lerpPose(pose, base, smoothstep(0, 0.2, t - (IN + LOOK + BACK + JUMP)));
  if (hiding.edge === 'top' && jump > 0) {
    pose.bodyOffset.y += (70 / COS_P) * (1 - jump * jump);
    pose.shadowScaleX *= lerp(0.2, 1, jump * jump);
    pose.shadowScaleZ *= lerp(0.2, 1, jump * jump);
  }
  if (hiding.edge !== 'top') pose.bodyOffset.y += 4 * jump * (1 - jump) * (hiding.edge === 'bottom' ? 26 : 13);
  pose.press += hiding.press;
  return pose;
}

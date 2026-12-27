// Waking up. Lies over whatever the pet does next, starting from the exact pose it slept in, so it never cuts:
// 'stretch' for a gentle wake (lifts its head, a long stretch with a yawn), 'startle' for a sudden one (hops up
// wide-eyed), 'uncurl' when it only has to get up.

import { placePaw } from './animations.js';
import { createBasePose, lerpPose } from './skeleton.js';
import { TAU, clamp, lerp, smoothstep } from './math3d.js';

const HEAD_UP = 0.3; // seconds until it looks up,
const REACHED = 0.72; // until it is fully stretched,
const HOLD = 0.42; // and how long a whole yawn holds it there
const CROUCH = 0.05;

export function createWake() {
  return {
    active: false,
    kind: 'uncurl',
    from: null, // the pose it slept in
    strength: 0, // how long the stretch or how high the hop is, 0 to 1
    time: 0,
    rate: 1, // above 1 while it is in a hurry
    awake: 1, // how much of the body already does what comes next
    landed: false,
    press: 0, // squash from landing
    pressSpeed: 0,
  };
}

export function startWake(wake, from, kind, strength = 1) {
  Object.assign(wake, createWake(), { active: true, from, kind, strength: clamp(strength, 0, 1), awake: 0 });
}

const airTime = (wake) => 0.13 + 0.12 * wake.strength;

/** `hurry` (0 to 1) cuts a stretch short, because there is a click to answer or a pointer to catch up with. */
export function stepWake(wake, dt, hurry = 0) {
  if (!wake.active) return;
  let calm = true;
  if (wake.kind === 'startle') {
    wake.time += dt;
    const lands = CROUCH + airTime(wake);
    wake.awake = smoothstep(lands - 0.11, lands + 0.05, wake.time);
    if (!wake.landed && wake.time >= lands) {
      wake.landed = true;
      wake.pressSpeed += 1.1 + 1.5 * wake.strength;
    }
    // The wide eyes stay a moment longer
    calm = wake.time > lands + 0.25 + 0.45 * wake.strength;
  } else if (wake.kind === 'stretch') {
    wake.rate += (1 + 3.2 * hurry - wake.rate) * (1 - Math.exp(-14 * dt));
    if (wake.time < REACHED) wake.strength = Math.min(wake.strength, Math.max(1 - hurry, wake.time / REACHED));
    wake.time += dt * wake.rate;
    const end = REACHED + HOLD * wake.strength;
    wake.awake = smoothstep(end, end + 0.34, wake.time);
  } else {
    wake.time += dt * (1 + hurry);
    wake.awake = smoothstep(0, 0.26, wake.time);
  }

  const h = dt / 3;
  for (let i = 0; i < 3; i++) {
    wake.pressSpeed += (-420 * wake.press - 17 * wake.pressSpeed) * h;
    wake.press = clamp(wake.press + wake.pressSpeed * h, -0.08, 0.16);
  }
  if (wake.awake >= 1 && calm && Math.abs(wake.press) < 0.004 && Math.abs(wake.pressSpeed) < 0.08) {
    Object.assign(wake, createWake());
  }
}

// Still lying down, but with its head up and blinking
function headUp(from) {
  const p = lerpPose(from, createBasePose(), 0.12);
  p.headOffset.x = -2;
  p.headOffset.y = -0.5;
  p.headPitch = 0.05;
  p.headRoll = -0.06 * Math.sign(from.headRoll);
  p.earFlatten = 0;
  p.eyeOpenL = 0.55;
  p.eyeOpenR = 0.55;
  p.eyeMood = 'normal';
  p.fx.zzz = 0;
  return p;
}

// Front paws far out, chest on the floor, rump and tail up
function stretched(yawn, shiver) {
  const p = createBasePose();
  p.pelvisY = 18.2;
  p.midY = 14.6;
  p.chestY = 9.6;
  p.archY = -1.2;
  p.bodyOffset.x = -2.6;
  p.bodyOffset.y = shiver * 0.18;
  p.headOffset.x = 1.4;
  p.headOffset.y = -4.6 + yawn * 1.6;
  p.headPitch = 0.06 + yawn * 0.34;
  p.headRoll = shiver * 0.03;
  p.earFlatten = 0.2 + yawn * 0.35;
  p.eyeMood = 'happy';
  p.eyeOpenL = 0;
  p.eyeOpenR = 0;
  p.mouthOpen = yawn;
  p.tailBasePitch = 1.22;
  p.tailCurlPitch = 0.2;
  p.tailWaveAmp = 0.12;
  p.shadowScaleX = 1.12;
  placePaw(p, 'FL', 18.6 + shiver * 0.15, 2.8, -4.8);
  placePaw(p, 'FR', 18.6 - shiver * 0.15, 2.8, 4.8);
  placePaw(p, 'BL', -9.6, 2.8, -4.7);
  placePaw(p, 'BR', -9.6, 2.8, 4.7);
  return p;
}

// Up in the air with its legs out, back arched and tail like a bottle brush
function startled() {
  const p = createBasePose();
  p.archY = 3.4;
  p.pelvisY = 17.4;
  p.chestY = 18.2;
  p.headOffset.x = -1.6;
  p.headOffset.y = 1.2;
  p.headPitch = 0.12;
  p.eyeMood = 'wide';
  p.earTwitchL = 0.15;
  p.earTwitchR = 0.15;
  p.tailBasePitch = 1.38;
  p.tailCurlPitch = 0.02;
  p.tailWaveAmp = 0.05;
  p.legs.FL.paw = { x: 11.6, y: 3.2, z: -6.8 };
  p.legs.FR.paw = { x: 11.6, y: 3.2, z: 6.8 };
  p.legs.BL.paw = { x: -12.2, y: 3.2, z: -7.0 };
  p.legs.BR.paw = { x: -12.2, y: 3.2, z: 7.0 };
  return p;
}

/** The waking pet over `base`, the pose of whatever it does next. */
export function wakePose(base, wake) {
  const t = wake.time;
  if (wake.kind === 'startle') {
    const air = airTime(wake);
    const f = clamp((t - CROUCH) / air, 0, 1);
    let pose = lerpPose(wake.from, startled(), smoothstep(0, CROUCH + 0.06, t));
    pose = lerpPose(pose, base, wake.awake);
    pose.bodyOffset.y += 4 * f * (1 - f) * (4 + 8 * wake.strength);
    pose.fx.zzz *= 1 - smoothstep(0, 0.05, t);
    return pose;
  }
  if (wake.kind !== 'stretch') return lerpPose(wake.from, base, wake.awake);

  const end = REACHED + HOLD * wake.strength;
  const yawn = wake.strength * smoothstep(REACHED - 0.2, REACHED + 0.06, t) * smoothstep(end + 0.12, end - 0.06, t);
  let pose = lerpPose(wake.from, headUp(wake.from), smoothstep(0, HEAD_UP, t));
  pose = lerpPose(pose, stretched(yawn, Math.sin(t * 46) * yawn), smoothstep(HEAD_UP - 0.06, REACHED, t) * lerp(0.55, 1, wake.strength));
  pose = lerpPose(pose, base, wake.awake);
  // Shakes the sleep off as it stands up
  const shake = wake.strength * smoothstep(end + 0.1, end + 0.2, t) * smoothstep(end + 0.62, end + 0.3, t);
  pose.headRoll += Math.sin((t - end) * TAU * 6) * 0.16 * shake;
  return pose;
}

/** The wide eyes and the squash of the landing stay a moment, on top of what it already does again. */
export function afterWake(pose, wake) {
  const startled = wake.kind === 'startle' && pose.eyeMood === 'normal';
  return { ...pose, press: wake.press, eyeMood: startled ? 'wide' : pose.eyeMood };
}

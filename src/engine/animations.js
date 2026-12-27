// Procedural skeletal animation clips with exact durations and pose evaluators

import { createBasePose } from './skeleton.js';
import {
  TAU, clamp, lerp, smoothstep, easeInOutCubic, easeOutBack, easeOutCubic, rotX, rotY, rotZ,
} from './math3d.js';

// Piecewise-eased track. `stops` = [[u, value, ease = smoothstep], ...] sorted by u, where `ease`
// shapes the segment that ends at that stop (anticipation, snap, hold and settle each get their own).
const smooth = (t) => smoothstep(0, 1, t);
const pounce = (t) => t * t; // accelerates all the way into the floor
function track(u, stops) {
  if (u <= stops[0][0]) return stops[0][1];
  for (let i = 1; i < stops.length; i++) {
    const [u1, v1, ease = smooth] = stops[i];
    if (u <= u1) {
      const [u0, v0] = stops[i - 1];
      return lerp(v0, v1, ease((u - u0) / (u1 - u0)));
    }
  }
  return stops[stops.length - 1][1];
}

const PAW_Y = 2.8; // paw centre height when resting on the floor
const BODY_PIVOT_Y = 15.5; // must match the pivot in buildSkeleton()

// Pins a paw to a floor-space target no matter how the body bobs, leans or squashes, by undoing the
// body transform buildSkeleton() applies. Call it after the pose's body values are final.
function placePaw(p, key, x, y, z) {
  let v = rotY({ x, y, z }, -p.bodyYawOffset);
  v = { x: v.x - p.bodyOffset.x, y: v.y - p.bodyOffset.y - BODY_PIVOT_Y, z: v.z - p.bodyOffset.z };
  v = rotX(rotZ(v, -p.bodyPitch), -p.bodyRoll);
  p.legs[key].paw = {
    x: v.x / p.stretchX,
    y: (v.y + BODY_PIVOT_Y) / p.squashY,
    z: v.z / (1 + (1 - p.squashY) * 0.32),
  };
}

// Stride geometry per gait. `duty` is the share of the cycle a paw spends on the floor.
function gaitShape(clipId, intensity) {
  if (clipId === 'drag') {
    // Hind paws only: steps shrink to nothing as the pet comes to rest
    const moving = clamp(intensity * 5, 0, 1);
    return { stride: 7.6 * moving + 5.4 * intensity + 0.01, duty: lerp(0.60, 0.42, intensity), lift: 3.4 * moving + 2.6 * intensity };
  }
  return clipId === 'run'
    ? { stride: lerp(12.4, 15.2, intensity), duty: 0.34, lift: lerp(5.0, 6.6, intensity) }
    : { stride: lerp(6.4, 9.8, intensity), duty: lerp(0.62, 0.54, intensity), lift: lerp(3.6, 5.6, intensity) };
}

/** Floor distance (in rig units) covered by one full gait cycle; drives cadence so paws never skate. */
export function gaitCycleLength(clipId, intensity) {
  const g = gaitShape(clipId, intensity);
  return (2 * g.stride) / g.duty;
}

// Paw offset at `phase`: glides straight back while planted, then swings forward in a soft arc.
function footfall(phase, g) {
  const f = ((phase % 1) + 1) % 1;
  if (f < g.duty) return { x: g.stride * (1 - (2 * f) / g.duty), y: 0, swing: 0 };
  const t = (f - g.duty) / (1 - g.duty);
  const arc = Math.sin(Math.PI * Math.pow(t, 0.82)); // peels off quickly, sets down gently
  return { x: g.stride * (2 * smoothstep(0, 1, t) - 1), y: arc * g.lift, swing: arc };
}

export const CLIPS = [
  { id: 'idle',        name: 'Idle',          frames: 32, duration: 4.0,  loop: true  },
  { id: 'walk',        name: 'Walk',          frames: 16, duration: 0.72, loop: true  },
  { id: 'run',         name: 'Run',           frames: 12, duration: 0.44, loop: true  },
  { id: 'sit',         name: 'Sit',           frames: 32, duration: 4.0,  loop: true  },
  { id: 'lieDown',     name: 'Lie down',      frames: 32, duration: 2.1,  loop: false },
  { id: 'sleep',       name: 'Sleep',         frames: 32, duration: 3.6,  loop: true  },
  { id: 'leftPaw',     name: 'Left paw',      frames: 16, duration: 0.42, loop: false },
  { id: 'rightPaw',    name: 'Right paw',     frames: 16, duration: 0.42, loop: false },
  { id: 'bothPaws',    name: 'Both paws',     frames: 20, duration: 0.52, loop: false },
  { id: 'spinAndFall', name: 'Spin and fall', frames: 48, duration: 3.6,  loop: false },
  { id: 'purrAndTurn', name: 'Purr and turn', frames: 40, duration: 2.6,  loop: false },
  { id: 'meow',        name: 'Meow',          frames: 28, duration: 1.1,  loop: false },
  { id: 'roll',        name: 'Roll',          frames: 24, duration: 0.64, loop: true  },
  { id: 'drag',        name: 'Drag',          frames: 16, duration: 0.6,  loop: true  },
];

export function getClip(id) {
  return CLIPS.find((c) => c.id === id) || CLIPS[0];
}

// Helper for a clean periodic blink window
function blinkValue(u, center, width = 0.06) {
  const d = Math.abs(u - center);
  if (d > width) return 1;
  return smoothstep(0, width, d);
}

// Apply sitting posture smoothly by weight w (0 = standing, 1 = seated)
function applySit(p, w, curlDir = 1) {
  const d = curlDir >= 0 ? 1 : -1;
  p.pelvisY = lerp(p.pelvisY, 6.8, w);
  p.midY = lerp(p.midY, 12.2, w);
  p.chestY = lerp(p.chestY, 18.6, w);
  p.bodyPitch = lerp(p.bodyPitch, 0.24, w);
  p.headOffset.x = lerp(p.headOffset.x, -2.5, w);
  p.headOffset.y = lerp(p.headOffset.y, 1.8, w);
  p.headPitch = lerp(p.headPitch, -0.18, w);

  p.legs.BL.paw.x = lerp(p.legs.BL.paw.x, -4.5, w);
  p.legs.BL.paw.y = lerp(p.legs.BL.paw.y, 3.0, w);
  p.legs.BL.paw.z = lerp(p.legs.BL.paw.z, -6.2, w);
  p.legs.BL.kneeBias.x = lerp(p.legs.BL.kneeBias.x, 3.4, w);
  p.legs.BL.kneeBias.y = lerp(p.legs.BL.kneeBias.y, 2.5, w);

  p.legs.BR.paw.x = lerp(p.legs.BR.paw.x, -4.5, w);
  p.legs.BR.paw.y = lerp(p.legs.BR.paw.y, 3.0, w);
  p.legs.BR.paw.z = lerp(p.legs.BR.paw.z, 6.2, w);
  p.legs.BR.kneeBias.x = lerp(p.legs.BR.kneeBias.x, 3.4, w);
  p.legs.BR.kneeBias.y = lerp(p.legs.BR.kneeBias.y, 2.5, w);

  p.legs.FL.paw.x = lerp(p.legs.FL.paw.x, 7.6, w);
  p.legs.FL.paw.z = lerp(p.legs.FL.paw.z, -3.4, w);
  p.legs.FR.paw.x = lerp(p.legs.FR.paw.x, 7.6, w);
  p.legs.FR.paw.z = lerp(p.legs.FR.paw.z, 3.4, w);

  p.tailBasePitch = lerp(p.tailBasePitch, 0.14, w);
  p.tailBaseYaw = lerp(p.tailBaseYaw, 0.55 * d, w);
  p.tailCurlPitch = lerp(p.tailCurlPitch, 0.12, w);
  p.tailCurlYaw = lerp(p.tailCurlYaw, 0.22 * d, w);
  p.shadowScaleX = lerp(p.shadowScaleX, 0.88, w);
  p.shadowScaleZ = lerp(p.shadowScaleZ, 1.08, w);
}

// Apply curled sleeping posture smoothly by weight w (0 = standing, 1 = curled asleep)
// Calibrated so a seated cat at 3/4 front (+0.28*PI right or +0.72*PI left) melts straight down
// into a front-facing curled sleep with ZERO extra body rotation between sit and sleep!
function applySleepCurl(p, w, breathPhase = 0, curlDir = 1) {
  const d = curlDir >= 0 ? 1 : -1;
  const breath = Math.sin(breathPhase) * 0.65 * w;
  p.pelvisY = lerp(p.pelvisY, 6.5, w);
  p.midY = lerp(p.midY, 6.8 + breath, w);
  p.chestY = lerp(p.chestY, 7.2 + breath * 0.8, w);
  p.spineCurlZ = lerp(p.spineCurlZ, 0.90 * d, w);
  p.bodyRoll = lerp(p.bodyRoll, 0.18 * d, w);

  p.headOffset.x = lerp(p.headOffset.x, -3.6, w);
  p.headOffset.y = lerp(p.headOffset.y, -7.8 + breath * 0.5, w);
  p.headOffset.z = lerp(p.headOffset.z, 1.6 * d, w);
  p.headYaw = lerp(p.headYaw, 0.18 * d, w);
  p.headPitch = lerp(p.headPitch, -0.22, w);
  p.headRoll = lerp(p.headRoll, 0.12 * d, w);
  p.earFlatten = lerp(p.earFlatten, 0.22, w);

  // Tuck legs snugly under body (mirrored cleanly when curlDir < 0)
  const fOut = d > 0 ? p.legs.FL : p.legs.FR;
  const fIn  = d > 0 ? p.legs.FR : p.legs.FL;
  const bOut = d > 0 ? p.legs.BL : p.legs.BR;
  const bIn  = d > 0 ? p.legs.BR : p.legs.BL;

  fOut.paw.x = lerp(fOut.paw.x, 6.5, w);
  fOut.paw.y = lerp(fOut.paw.y, 2.8, w);
  fOut.paw.z = lerp(fOut.paw.z, -2.0 * d, w);

  fIn.paw.x = lerp(fIn.paw.x, 4.8, w);
  fIn.paw.y = lerp(fIn.paw.y, 2.8, w);
  fIn.paw.z = lerp(fIn.paw.z, 4.2 * d, w);

  bOut.paw.x = lerp(bOut.paw.x, -6.5, w);
  bOut.paw.y = lerp(bOut.paw.y, 2.8, w);
  bOut.paw.z = lerp(bOut.paw.z, -2.5 * d, w);

  bIn.paw.x = lerp(bIn.paw.x, -5.5, w);
  bIn.paw.y = lerp(bIn.paw.y, 2.8, w);
  bIn.paw.z = lerp(bIn.paw.z, 4.8 * d, w);

  // Tail wraps smoothly around flank
  p.tailBasePitch = lerp(p.tailBasePitch, -0.05, w);
  p.tailBaseYaw = lerp(p.tailBaseYaw, 0.85 * d, w);
  p.tailCurlPitch = lerp(p.tailCurlPitch, 0.01, w);
  p.tailCurlYaw = lerp(p.tailCurlYaw, 0.42 * d, w);
  p.tailWaveAmp = lerp(p.tailWaveAmp, 0.04, w);

  p.shadowScaleX = lerp(p.shadowScaleX, 1.06, w);
  p.shadowScaleZ = lerp(p.shadowScaleZ, 1.24, w);
}

/**
 * Evaluates a clip at normalized progress `u` in [0, 1] (and optional continuous time `t`).
 * `opts.intensity` (0..1) and `opts.strideScale` shape walk/run/drag; `opts.reach` is how far ahead
 * (in rig units) a paw press or drag grip lands; `opts.gripY` is the grip's height, `opts.turn`
 * (-1..1) bends a drag into its turn, and `opts.stepX/stepZ` is the direction its hind paws step in.
 */
export function evaluateClip(clipId, u, continuousTime = 0, curlDir = 1, opts = {}) {
  const p = createBasePose();
  const c = getClip(clipId);
  const t = continuousTime || u * c.duration;
  // How energetic a gait reads (0 = slow creep, 1 = full stride)
  const intensity = clamp(opts.intensity ?? 0.7, 0, 1);
  p.fx.time = t;

  switch (clipId) {
    case 'idle': {
      const breath = Math.sin(u * TAU * 2);
      p.midY += breath * 0.45;
      p.chestY += breath * 0.55;
      p.headOffset.y += breath * 0.45;
      p.headYaw = Math.sin(u * TAU) * 0.14;
      p.headRoll = Math.sin(u * TAU * 2 + 0.5) * 0.05;
      // Playful wink around u = 0.20, gentle double blink around u = 0.72
      p.eyeOpenL = blinkValue(u, 0.72, 0.045);
      p.eyeOpenR = Math.min(blinkValue(u, 0.20, 0.055), blinkValue(u, 0.72, 0.045));
      p.earTwitchL = Math.max(0, Math.sin((u - 0.55) * 40)) * (u > 0.55 && u < 0.62 ? 0.65 : 0);
      p.tailBasePitch = 0.74 + Math.sin(u * TAU) * 0.08;
      p.tailWaveAmp = 0.24;
      p.tailWavePhase = u * TAU * 2;
      break;
    }

    case 'walk': {
      const a = u * TAU;
      const g = gaitShape('walk', intensity);
      g.stride *= opts.strideScale ?? 1;

      // Hips lead and shoulders follow: a relaxed four-beat stroll that tightens into a trot as it speeds up
      const lag = lerp(0.32, 0.45, intensity);
      const phase = { BL: u, BR: u + 0.5, FL: u + lag, FR: u + lag + 0.5 };

      // The body dips as each pair of paws lands and rises as it passes over them
      const bounce = Math.cos(a * 2 - 0.9);
      const side = Math.sin(a + 0.35);
      p.bodyOffset.x = Math.sin(a * 2) * 0.35;
      p.bodyOffset.y = lerp(0.35, 0.95, intensity) * bounce;
      p.bodyOffset.z = side * lerp(0.9, 0.5, intensity);
      p.bodyRoll = side * lerp(0.075, 0.055, intensity);
      p.bodyPitch = Math.sin(a * 2 + 0.4) * 0.028;
      p.pelvisY += Math.sin(a * 2 + 0.6) * 0.5;
      p.chestY -= Math.sin(a * 2 + 0.6) * 0.45;

      // The head stays steadier than the body, with a gentle nod a beat behind it
      p.headOffset.x = lerp(0, 0.9, intensity);
      p.headOffset.y = -p.bodyOffset.y * 0.55 + Math.sin(a * 2 - 1.5) * 0.35;
      p.headOffset.z = -p.bodyOffset.z * 0.5;
      p.headRoll = -p.bodyRoll * 0.7;
      p.headYaw = Math.sin(a - 0.4) * 0.05;

      p.tailBasePitch = lerp(0.92, 0.74, intensity) + Math.sin(a * 2 - 0.8) * 0.06;
      p.tailWaveAmp = 0.24;
      p.tailWavePhase = a;

      const rest = { FL: [8.6, -4.0], FR: [8.6, 4.0], BL: [-9.2, -4.3], BR: [-9.2, 4.3] };
      for (const k of ['FL', 'FR', 'BL', 'BR']) {
        const f = footfall(phase[k], g);
        placePaw(p, k, rest[k][0] + f.x, PAW_Y + f.y, rest[k][1]);
        p.legs[k].kneeBias.x = (rest[k][0] > 0 ? 0.8 : -1.4) + f.swing * 1.8;
      }
      break;
    }

    case 'run': {
      const a = u * TAU;
      const g = gaitShape('run', intensity);

      // Bounding gallop: hind paws push off, a long stretched leap, front paws catch, then a tight gather
      const phase = { BL: u, BR: u + 0.07, FL: u + 0.48, FR: u + 0.57 };
      const reach = Math.cos(a - TAU * 0.45); // 1 = fully stretched, -1 = fully gathered
      const airborne = 0.5 + 0.5 * Math.cos(a * 2 - TAU * 0.9);

      p.bodyOffset.y = airborne * lerp(2.6, 4.4, intensity) - 0.8;
      p.bodyPitch = Math.cos(a - TAU * 0.36) * lerp(0.10, 0.15, intensity);
      p.archY = -reach * 2.0;
      p.stretchX = 1.04 + reach * lerp(0.06, 0.10, intensity);
      p.squashY = 0.97 - reach * 0.045;

      p.headOffset.x = 1.6 + reach * 0.8;
      p.headOffset.y = -p.bodyOffset.y * 0.3;
      p.headPitch = -p.bodyPitch * 0.8;
      p.earFlatten = lerp(0.24, 0.46, intensity);
      p.tailBasePitch = lerp(0.34, 0.16, intensity) - Math.cos(a - TAU * 0.5) * 0.14;
      p.tailCurlPitch = 0.03;
      p.tailWaveAmp = 0.12;
      p.tailWavePhase = a;

      const rest = { FL: [9.0, -3.8], FR: [9.0, 3.8], BL: [-8.6, -4.0], BR: [-8.6, 4.0] };
      for (const k of ['FL', 'FR', 'BL', 'BR']) {
        const f = footfall(phase[k], g);
        placePaw(p, k, rest[k][0] + f.x, PAW_Y + f.y, rest[k][1]);
      }
      break;
    }

    case 'sit': {
      applySit(p, 1, curlDir);
      const breath = Math.sin(u * TAU * 2);
      p.chestY += breath * 0.45;
      p.headOffset.y += breath * 0.35;
      p.headYaw = Math.sin(u * TAU) * 0.16;
      p.headRoll = Math.sin(u * TAU) * 0.07;
      p.eyeOpenL = blinkValue(u, 0.38, 0.045);
      p.eyeOpenR = blinkValue(u, 0.38, 0.045);
      p.tailWaveAmp = 0.18;
      p.tailWavePhase = u * TAU * 2;
      break;
    }

    case 'lieDown': {
      // Melt directly from seated posture into curled sleep (never stands back up!)
      const w = easeInOutCubic(smoothstep(0.04, 0.94, u));
      applySit(p, 1 - w, curlDir);
      applySleepCurl(p, w, u * TAU, curlDir);
      const eyeClose = smoothstep(0.5, 0.88, u);
      p.eyeOpenL = 1 - eyeClose;
      p.eyeOpenR = 1 - eyeClose;
      if (eyeClose > 0.65) p.eyeMood = 'sleep';
      p.fx.zzz = smoothstep(0.72, 1.0, u);
      break;
    }

    case 'sleep': {
      applySleepCurl(p, 1, u * TAU * 2, curlDir);
      p.eyeOpenL = 0;
      p.eyeOpenR = 0;
      p.eyeMood = 'sleep';
      p.tailWavePhase = u * TAU;
      p.fx.zzz = 1;
      break;
    }

    case 'leftPaw':
    case 'rightPaw': {
      // Rear back with the paw cocked by the cheek, pounce forward onto it, hold the lean, spring upright
      const left = clipId === 'leftPaw';
      const sgn = left ? -1 : 1;
      const paw = left ? 'FL' : 'FR';
      const other = left ? 'FR' : 'FL';
      const reach = opts.reach ?? 25;
      const beat = (wind, hit, hold) => track(u, [
        [0, 0], [0.24, wind, easeOutCubic], [0.30, wind * 1.08], [0.43, hit, pounce], [0.61, hold], [0.96, 0, easeOutBack],
      ]);

      p.bodyPitch = beat(0.32, -0.21, -0.17);
      p.bodyRoll = beat(-0.11, 0.13, 0.10) * sgn;
      p.bodyOffset.x = beat(-2.8, 5.6, 5.0);
      p.bodyOffset.y = beat(0.8, -1.8, -1.4);
      p.chestY += beat(0.8, -2.8, -2.2);
      p.squashY = 1 + beat(0.03, -0.07, -0.03);
      p.stretchX = 1 + beat(-0.03, 0.07, 0.04);

      p.headOffset.x = beat(-0.6, 1.8, 1.4);
      p.headPitch = beat(-0.16, 0.10, 0.10);
      p.headRoll = beat(0.10, -0.12, -0.10) * sgn;
      p.earFlatten = track(u, [[0, 0], [0.30, 0], [0.43, 0.42, pounce], [0.85, 0]]);
      p.eyeMood = u > 0.08 && u < 0.62 ? 'wide' : 'normal';
      p.tailBasePitch = 0.80 + beat(-0.22, 0.30, 0.24);
      p.tailWaveAmp = 0.22;
      p.tailWavePhase = u * TAU * 1.2;

      placePaw(p, 'BL', -9.4, PAW_Y, -4.7);
      placePaw(p, 'BR', -9.4, PAW_Y, 4.7);
      placePaw(p, other, 8.6, PAW_Y, -4.4 * sgn);
      placePaw(p, paw,
        track(u, [[0, 8.6], [0.24, 12.5, easeOutCubic], [0.30, 12.0], [0.43, reach, pounce], [0.61, reach - 0.6], [0.88, 8.6]]),
        track(u, [[0, PAW_Y], [0.24, 20.0, easeOutCubic], [0.30, 21.0], [0.43, PAW_Y, pounce], [0.61, PAW_Y], [0.74, 4.6], [0.88, PAW_Y]]),
        sgn * track(u, [[0, 4.4], [0.24, 6.4, easeOutCubic], [0.30, 6.4], [0.43, 1.8, pounce], [0.61, 1.8], [0.88, 4.4]]));
      p.legs[paw].kneeBias = { x: beat(2.6, 0.4, 0.4), y: beat(-2.2, 0.8, 0.6), z: 0.3 * sgn };

      p.fx[left ? 'swatL' : 'swatR'] = track(u, [[0, 0], [0.40, 0], [0.44, 1], [0.54, 0.85], [0.73, 0]]);
      break;
    }

    case 'bothPaws': {
      // Rear right up on the haunches with arms flung wide, then flop onto both front paws
      const reach = opts.reach ?? 25;
      const beat = (wind, hit, hold) => track(u, [
        [0, 0], [0.28, wind, easeOutCubic], [0.35, wind * 1.06], [0.48, hit, pounce], [0.65, hold], [0.97, 0, easeOutBack],
      ]);

      p.bodyPitch = beat(0.62, -0.25, -0.20);
      p.bodyOffset.x = beat(-3.4, 6.2, 5.4);
      p.bodyOffset.y = beat(3.4, -2.2, -1.7);
      p.chestY += beat(1.4, -3.4, -2.6);
      p.squashY = 1 + beat(0.05, -0.11, -0.05);
      p.stretchX = 1 + beat(-0.03, 0.09, 0.05);

      p.headOffset.x = beat(-0.8, 1.8, 1.4);
      p.headPitch = beat(-0.34, 0.14, 0.13);
      p.earFlatten = track(u, [[0, 0], [0.35, 0], [0.48, 0.5, pounce], [0.88, 0]]);
      p.eyeMood = u > 0.08 && u < 0.66 ? 'wide' : 'normal';
      p.tailBasePitch = 0.80 + beat(-0.30, 0.36, 0.28);
      p.tailWaveAmp = 0.24;
      p.tailWavePhase = u * TAU * 1.4;

      placePaw(p, 'BL', -9.4, PAW_Y, -5.0);
      placePaw(p, 'BR', -9.4, PAW_Y, 5.0);
      for (const [k, sgn] of [['FL', -1], ['FR', 1]]) {
        placePaw(p, k,
          track(u, [[0, 8.6], [0.28, 10.5, easeOutCubic], [0.35, 10.0], [0.48, reach, pounce], [0.65, reach - 0.6], [0.90, 8.6]]),
          track(u, [[0, PAW_Y], [0.28, 25.0, easeOutCubic], [0.35, 26.5], [0.48, PAW_Y, pounce], [0.65, PAW_Y], [0.77, 4.4], [0.90, PAW_Y]]),
          sgn * track(u, [[0, 4.4], [0.28, 11.5, easeOutCubic], [0.35, 12.0], [0.48, 3.6, pounce], [0.65, 3.6], [0.90, 4.4]]));
        p.legs[k].kneeBias = { x: beat(1.4, 0.4, 0.4), y: beat(-1.6, 0.8, 0.6), z: sgn * (0.3 + Math.max(0, beat(2.0, 0, 0))) };
      }

      const thump = track(u, [[0, 0], [0.45, 0], [0.49, 1], [0.59, 0.85], [0.78, 0]]);
      p.fx.swatL = thump;
      p.fx.swatR = thump;
      break;
    }

    case 'spinAndFall': {
      // Matches cat-cursor-xi.vercel.app cleanly:
      // 0..0.38: smooth dizzy spin upright into the canonical facing angle (1 full turn in #sheet;
      //   overlay/play drive cat.yaw smoothly through 1 full turn + delta to CANONICAL_FALL_YAW!)
      // 0.38..0.80: rolls cleanly onto its back (bodyRoll = +3.05 rad, bodyPitch = -0.25 rad)
      //   -> crown/ears rest on floor, head stays IN FRONT of torso (never occluded!),
      //   -> BOTH animated vertigo spiral eyes face DIRECTLY toward the viewer,
      //   -> all 4 legs stick cleanly UP in the air (never toward you!), stiff tail sticks UP-LEFT,
      //   -> 5 golden stars orbit above!
      // 0.80..1.0: smooth upright recovery + quick head shake!
      if (u < 0.38) {
        const sub = u / 0.38;
        p.bodyYawOffset = easeInOutCubic(sub) * TAU;
        p.bodyOffset.y = Math.sin(sub * Math.PI) * 4.8;
        p.bodyPitch = -smoothstep(0.72, 1, sub) * 0.14;
        p.bodyRoll = smoothstep(0.78, 1, sub) * 0.38;
        p.pelvisY = 16.4;
        p.chestY = 18.0;
        p.earFlatten = 0.25;
        p.eyeMood = sub > 0.28 ? 'dizzy' : 'wide';
        for (const k of ['FL', 'FR', 'BL', 'BR']) {
          p.legs[k].paw.y += Math.sin(sub * Math.PI * 2) * 2.0;
        }
        p.tailBasePitch = 0.72;
        p.tailWaveAmp = 0.32;
        p.tailWavePhase = sub * TAU * 3;
        p.fx.dizzy = smoothstep(0.55, 1, sub);
      } else if (u < 0.80) {
        const sub = (u - 0.38) / 0.42;
        const tip = easeOutBack(clamp(sub * 2.5, 0, 1));
        // Roll cleanly onto back (< PI so lerpAngle NEVER wraps backward!) with slight pitch tilt:
        // head stays bottom-front (headD > torsoD), crown/ears touch floor shadow,
        // both spiral vertigo eyes face straight at the viewer, all 4 legs stick UP!
        p.bodyRoll = lerp(0.38, 3.05, tip);
        p.bodyPitch = lerp(-0.14, -0.25, tip);
        p.bodyOffset.y = lerp(2.0, 11.2, clamp(sub * 2.4, 0, 1)) + Math.sin(sub * TAU * 2) * 0.45;
        p.archY = 1.6;
        p.headOffset.x = -0.6;
        p.headOffset.y = -0.5;
        p.headYaw = lerp(0, -0.40, clamp(sub * 2.6, 0, 1));
        p.headPitch = lerp(0, -0.28, clamp(sub * 2.6, 0, 1));
        p.headRoll = Math.sin(sub * TAU * 2) * 0.08;
        p.earFlatten = 0.28;
        p.eyeMood = 'dizzy';

        // All 4 legs sticking playfully UP in the air (with gentle dizzy twitching)
        const w1 = Math.sin(sub * TAU * 3);
        const w2 = Math.cos(sub * TAU * 3);
        p.legs.FL.paw = { x: 10.6 + w1 * 1.4, y: 2.0 + w2 * 1.5, z: -4.0 };
        p.legs.FR.paw = { x: 10.2 - w1 * 1.4, y: 2.4 - w2 * 1.5, z: 4.0 };
        p.legs.BL.paw = { x: -9.6 - w1 * 1.4, y: 1.8 + w2 * 1.5, z: -4.2 };
        p.legs.BR.paw = { x: -9.2 + w1 * 1.4, y: 2.2 - w2 * 1.5, z: 4.2 };

        // Stiff straight tail pointing cleanly UP-LEFT behind the upturned rump
        p.tailBasePitch = -0.18;
        p.tailCurlPitch = 0.0;
        p.tailWaveAmp = 0.04;
        p.tailWavePhase = sub * TAU * 2;
        p.shadowScaleX = 1.18;
        p.shadowScaleZ = 1.06;
        p.fx.dizzy = 1;
      } else {
        const sub = (u - 0.80) / 0.20;
        const right = easeInOutCubic(sub);
        p.bodyRoll = lerp(3.05, 0, right);
        p.bodyPitch = lerp(-0.25, 0, right);
        p.bodyOffset.y = lerp(11.2, 0, right) + Math.sin(sub * Math.PI) * 5.0;
        p.headYaw = lerp(-0.40, 0, right);
        p.headPitch = lerp(-0.28, 0, right);
        p.headRoll = Math.sin(sub * TAU * 3) * 0.22 * (1 - sub * 0.4);
        p.eyeMood = sub < 0.38 ? 'dizzy' : 'normal';
        p.fx.dizzy = 1 - right;
      }
      break;
    }

    case 'purrAndTurn': {
      // Faces straight toward the viewer (steered to yaw = PI/2), sways/shivers lovingly with happy ^ ^ eyes & golden hearts!
      const a = u * TAU;
      const turnIn = smoothstep(0, 0.16, u);
      const vib = Math.sin(u * TAU * 12) * 0.55 * turnIn;
      // Subtle happy sway facing viewer (never turns its back to you!)
      p.bodyYawOffset = Math.sin(a * 2) * 0.14 * turnIn;
      p.bodyOffset.y = Math.abs(Math.sin(u * TAU * 3)) * 1.0 * turnIn;
      p.bodyRoll = Math.sin(a * 2) * 0.10 + vib * 0.035;
      p.headRoll = Math.sin(a * 2) * 0.22 + vib * 0.05;
      p.headPitch = 0.10 * turnIn;
      p.eyeMood = 'happy';
      p.eyeOpenL = 0;
      p.eyeOpenR = 0;
      // Cozy gentle kneading paws while purring
      for (const [k, ph] of [['FL', 0], ['FR', Math.PI]]) {
        p.legs[k].paw.y = 2.8 + Math.max(0, Math.sin(u * TAU * 3 + ph)) * 2.2 * turnIn;
      }
      p.tailBasePitch = 1.02;
      p.tailCurlPitch = 0.20;
      p.tailWaveAmp = 0.30;
      p.tailWavePhase = u * TAU * 3;
      p.fx.purr = Math.sin(u * Math.PI);
      break;
    }

    case 'meow': {
      const open = Math.sin(smoothstep(0.12, 0.82, u) * Math.PI);
      const puff = Math.sin(smoothstep(0.05, 0.9, u) * Math.PI);
      p.chestY += puff * 1.6;
      p.bodyPitch = puff * 0.14;
      p.headPitch = open * 0.28;
      p.headOffset.y = puff * 1.4;
      p.mouthOpen = clamp(open * 1.15, 0, 1);
      p.eyeMood = open > 0.35 ? 'happy' : 'normal';
      p.eyeOpenL = 1 - open * 0.55;
      p.eyeOpenR = 1 - open * 0.55;
      p.earTwitchL = puff * 0.25;
      p.earTwitchR = puff * 0.25;
      p.tailBasePitch = 0.85 + puff * 0.26;
      p.tailWaveAmp = 0.32;
      p.tailWavePhase = u * TAU * 2.5;
      p.fx.meow = clamp(open * 1.35, 0, 1);
      break;
    }

    case 'roll': {
      // Tight, seamless head-over-heels somersault ball with tail tucked 100% INSIDE the body loop!
      const a = u * TAU;
      p.bodyPitch = -a;
      p.bodyOffset.y = 3.8 + Math.abs(Math.sin(a * 2)) * 1.0;
      p.squashY = 0.96 + Math.cos(a * 2) * 0.04;
      p.stretchX = 0.90 - Math.cos(a * 2) * 0.04;

      // Arch back tightly into a round bean/ball centered on pivot (y = 15.5)
      p.pelvisY = 13.8;
      p.midY = 17.6;
      p.chestY = 14.0;
      p.archY = 2.6;

      // Head ducks snugly into the chest with ears folded flush along the ball contour
      p.headOffset.x = -8.6;
      p.headOffset.y = -9.6;
      p.headPitch = -0.72;
      p.earFlatten = 0.92;
      p.eyeMood = 'happy';
      p.eyeOpenL = 0;
      p.eyeOpenR = 0;

      // Pack all 4 paws tightly into the core of the rolling ball
      p.legs.FL.paw = { x: 3.4, y: 11.8, z: -3.2 };
      p.legs.FR.paw = { x: 3.4, y: 11.8, z: 3.2 };
      p.legs.BL.paw = { x: -3.8, y: 11.8, z: -3.2 };
      p.legs.BR.paw = { x: -3.8, y: 11.8, z: 3.2 };

      // Curl tail completely INSIDE the underside of the ball (never sticks out!)
      p.tailTuck = 1.0;
      p.tailWaveAmp = 0.0;
      p.shadowScaleX = 0.78;
      p.shadowScaleZ = 0.84;
      p.fx.rollSpin = 1;
      break;
    }

    case 'drag': {
      // Both front paws hooked over the prize at arm's length while the hind legs trot along behind
      const a = u * TAU;
      const g = gaitShape('drag', intensity);
      const moving = clamp(intensity * 5, 0, 1);
      const still = 1 - moving;
      const turn = clamp(opts.turn ?? 0, -1, 1);
      const reach = opts.reach ?? 27;
      const tug = clamp((reach - 27) / 6, -0.6, 1); // arms pulled long as the prize gets away
      const gripY = clamp(opts.gripY ?? 0, PAW_Y + 0.9, 24);
      const rear = (gripY - PAW_Y - 0.9) / 20; // rears up to reach a prize held high

      // Alternating steps close up into a two-footed bunny hop at speed
      const hop = smoothstep(0.35, 0.85, intensity);
      const hindL = footfall(u, g);
      const hindR = footfall(u + lerp(0.5, 0.12, hop), g);
      const push = (hindL.y + hindR.y) * 0.5;
      const sway = Math.sin(a + 0.4) * moving * (1 - hop);
      const breath = Math.sin(t * 2.6) * still;
      const wiggle = Math.sin(t * 5.2) * Math.max(0, Math.sin(t * 0.9)) * still; // playful rump shimmy when held still

      p.pelvisY = 17.0 + push * 0.55 + breath * 0.2;
      p.midY = 15.8 + push * 0.2 + breath * 0.35;
      p.chestY = 15.4 - tug * 0.9 + breath * 0.3;
      p.bodyOffset.x = 1.2 + tug * 2.4;
      p.bodyOffset.z = sway * 0.6 + wiggle * 0.8;
      p.bodyPitch = -0.07 - tug * 0.06 - push * 0.012 + rear * 0.34;
      p.bodyRoll = turn * 0.15 + sway * 0.06 + wiggle * 0.05;
      p.spineCurlZ = turn * 0.5;
      p.stretchX = 1.03 + tug * 0.05 + hop * Math.sin(a) * 0.035;
      p.squashY = 0.98 - tug * 0.02;

      // Chin up and eyes on the prize
      p.headOffset.x = -0.6 + tug * 1.2;
      p.headOffset.y = 1.6 - push * 0.25;
      p.headPitch = 0.08 + push * 0.01 - rear * 0.12;
      p.headYaw = turn * 0.12;
      p.headRoll = -p.bodyRoll * 0.6 + Math.sin(t * 1.3) * 0.07 * still;
      p.earFlatten = 0.30 * intensity;
      p.eyeMood = 'wide';

      p.tailBasePitch = lerp(1.05, 0.72, intensity) + push * 0.02;
      p.tailBaseYaw = -turn * 0.35;
      p.tailWaveAmp = lerp(0.26, 0.16, intensity);
      p.tailWavePhase = t * lerp(3.2, 7, intensity);

      const pat = Math.max(0, Math.sin(a * 2)) * 0.7 * moving;
      placePaw(p, 'FL', reach, gripY + pat, -2.7);
      placePaw(p, 'FR', reach, gripY + 0.7 * moving - pat, 2.7);
      const stepX = opts.stepX ?? 1;
      const stepZ = (opts.stepZ ?? 0) * 0.8; // slightly shorter sideways so the legs don't cross
      placePaw(p, 'BL', -9.0 + hindL.x * stepX, PAW_Y + hindL.y, -4.6 + hindL.x * stepZ);
      placePaw(p, 'BR', -9.0 + hindR.x * stepX, PAW_Y + hindR.y, 4.6 + hindR.x * stepZ);
      p.legs.BL.kneeBias.x = -1.4 + hindL.swing * 1.8;
      p.legs.BR.kneeBias.x = -1.4 + hindR.swing * 1.8;
      p.legs.FL.kneeBias.y = p.legs.FR.kneeBias.y = -0.8;
      p.shadowScaleX = 1.12;
      break;
    }
  }

  return p;
}

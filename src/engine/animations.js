// Procedural skeletal animation clips with exact durations and pose evaluators

import { createBasePose } from './skeleton.js';
import { TAU, clamp, lerp, smoothstep, easeInOutCubic, easeOutBack } from './math3d.js';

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
 */
export function evaluateClip(clipId, u, continuousTime = 0, curlDir = 1) {
  const p = createBasePose();
  const c = getClip(clipId);
  const t = continuousTime || u * c.duration;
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
      const stride = 8.4;
      const lift = 5.4;

      // Diagonal pairs: FL+BR in phase, FR+BL shifted by PI
      const step = (leg, baseX, baseZ, phase) => {
        const s = Math.sin(phase);
        const c2 = Math.cos(phase);
        leg.paw.x = baseX + s * stride;
        leg.paw.y = 2.8 + Math.max(0, c2) * lift;
        leg.paw.z = baseZ;
        leg.kneeBias.x = (baseX > 0 ? 1.4 : -1.6) + Math.max(0, c2) * 1.6;
      };

      step(p.legs.FL, 8.6, -4.4, a);
      step(p.legs.BR, -9.4, 4.7, a + 0.25);
      step(p.legs.FR, 8.6, 4.4, a + Math.PI);
      step(p.legs.BL, -9.4, -4.7, a + Math.PI + 0.25);

      const bob = Math.abs(Math.sin(a)) * 1.35;
      p.bodyOffset.y = bob;
      p.bodyRoll = Math.sin(a) * 0.065;
      p.bodyPitch = Math.cos(a * 2) * 0.03;
      p.headOffset.y = -bob * 0.35;
      p.headYaw = Math.sin(a) * 0.06;
      p.tailBasePitch = 0.78 + Math.sin(a * 2) * 0.07;
      p.tailWaveAmp = 0.26;
      p.tailWavePhase = a * 2;
      break;
    }

    case 'run': {
      const a = u * TAU;
      const stride = 12.6;
      const lift = 7.5;

      // Bounding gallop: front pair slightly staggered, back pair opposite
      const gall = (leg, baseX, baseZ, phase) => {
        const s = Math.sin(phase);
        const c2 = Math.cos(phase);
        leg.paw.x = baseX + s * stride;
        leg.paw.y = 2.8 + Math.max(0, c2) * lift;
        leg.paw.z = baseZ;
      };

      gall(p.legs.FL, 9.2, -4.4, a);
      gall(p.legs.FR, 9.2, 4.4, a + 0.45);
      gall(p.legs.BL, -9.8, -4.6, a + Math.PI);
      gall(p.legs.BR, -9.8, 4.6, a + Math.PI + 0.45);

      const hop = Math.max(0, Math.sin(a + 0.4)) * 4.8;
      p.bodyOffset.y = hop;
      p.bodyPitch = Math.sin(a) * 0.16;
      p.archY = -Math.sin(a) * 2.2;
      p.stretchX = 1.06 + Math.cos(a) * 0.07;
      p.squashY = 0.96 - Math.cos(a) * 0.05;
      p.headOffset.x = 1.6;
      p.headPitch = -p.bodyPitch * 0.75;
      p.earFlatten = 0.42;
      p.tailBasePitch = 0.18 + Math.sin(a) * 0.15;
      p.tailCurlPitch = 0.03;
      p.tailWaveAmp = 0.14;
      p.tailWavePhase = a * 2;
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

    case 'leftPaw': {
      // Anticipate (0..0.28), swipe forward/down (0.28..0.62), recover (0.62..1)
      const wind = smoothstep(0, 0.28, u) * (1 - smoothstep(0.28, 0.42, u));
      const strike = Math.sin(smoothstep(0.24, 0.72, u) * Math.PI);
      const recover = 1 - smoothstep(0.65, 1.0, u);
      const lift = Math.max(wind * 0.85, strike);

      p.bodyPitch = lift * 0.16;
      p.bodyYawOffset = -wind * 0.16 + strike * 0.22;
      p.headYaw = strike * 0.16;
      p.headPitch = -strike * 0.08;
      p.earFlatten = strike * 0.25;

      p.legs.FL.paw.x = 9.5 - wind * 3.2 + strike * 11.5;
      p.legs.FL.paw.y = 3.3 + wind * 10.5 + strike * 9.0;
      p.legs.FL.paw.z = -4.8 + strike * 2.6;
      p.legs.FL.kneeBias.x = 2.8 * lift;

      p.tailBasePitch = 0.85 + lift * 0.2;
      p.tailWaveAmp = 0.22;
      p.tailWavePhase = u * TAU * 1.5;
      p.fx.swatL = strike * recover;
      break;
    }

    case 'rightPaw': {
      const wind = smoothstep(0, 0.28, u) * (1 - smoothstep(0.28, 0.42, u));
      const strike = Math.sin(smoothstep(0.24, 0.72, u) * Math.PI);
      const recover = 1 - smoothstep(0.65, 1.0, u);
      const lift = Math.max(wind * 0.85, strike);

      p.bodyPitch = lift * 0.16;
      p.bodyYawOffset = wind * 0.16 - strike * 0.22;
      p.headYaw = -strike * 0.16;
      p.headPitch = -strike * 0.08;
      p.earFlatten = strike * 0.25;

      p.legs.FR.paw.x = 9.5 - wind * 3.2 + strike * 11.5;
      p.legs.FR.paw.y = 3.3 + wind * 10.5 + strike * 9.0;
      p.legs.FR.paw.z = 4.8 - strike * 2.6;
      p.legs.FR.kneeBias.x = 2.8 * lift;

      p.tailBasePitch = 0.85 + lift * 0.2;
      p.tailWaveAmp = 0.22;
      p.tailWavePhase = u * TAU * 1.5;
      p.fx.swatR = strike * recover;
      break;
    }

    case 'bothPaws': {
      // Phase 1 (0..0.46): Big wide bear-hug rear-up with both paws stretched wide open!
      // Phase 2 (0.46..0.76): Snappy inward & downward double-paw slap!
      // Phase 3 (0.76..1.0): Bouncy settle back to standing.
      const hug = smoothstep(0.0, 0.36, u) * (1 - smoothstep(0.42, 0.66, u));
      const slap = smoothstep(0.42, 0.64, u) * (1 - smoothstep(0.76, 1.0, u));
      const impact = Math.sin(smoothstep(0.56, 0.80, u) * Math.PI);

      p.pelvisY = lerp(16.8, 12.6, hug);
      p.chestY = lerp(18.6, 21.8, hug) - impact * 3.0;
      p.bodyOffset.y = hug * 3.2 - impact * 1.4;
      p.bodyPitch = hug * 0.48 - impact * 0.16;
      p.squashY = 1 + hug * 0.06 - impact * 0.14;
      p.stretchX = 1 + impact * 0.10;
      p.headPitch = -hug * 0.14 + impact * 0.12;
      p.eyeMood = hug > 0.25 || slap > 0.25 ? 'wide' : 'normal';

      for (const side of ['FL', 'FR']) {
        const sgn = side === 'FL' ? -1 : 1;
        // Wide open bear-hug reach -> sweep inward & slap down onto floor
        const wideZ = sgn * lerp(4.4, 10.2, hug);
        const slapZ = sgn * 3.4;
        p.legs[side].paw.x = lerp(8.6, 13.4, hug) + slap * 4.8;
        p.legs[side].paw.y = lerp(2.8, 18.8, hug) * (1 - slap * 0.88) + 2.8 * (slap * 0.88);
        p.legs[side].paw.z = lerp(wideZ, slapZ, slap);
        p.legs[side].kneeBias.z = sgn * hug * 2.4;
        p.legs[side].kneeBias.x = hug * 1.8 + slap * 1.4;
      }

      p.tailBasePitch = 0.94 + hug * 0.16;
      p.tailWaveAmp = 0.28;
      p.tailWavePhase = u * TAU * 2;
      p.fx.swatL = impact;
      p.fx.swatR = impact;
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
      // Energetic play-bow / active paw-paddling drag stance (low chest, high bouncy rump, upright tail!)
      const a = u * TAU;
      p.pelvisY = 18.2 + Math.abs(Math.sin(a)) * 1.1;
      p.midY = 14.4;
      p.chestY = 11.0;
      p.bodyPitch = -0.22;
      p.bodyOffset.y = Math.abs(Math.sin(a)) * 1.2;
      p.stretchX = 1.10;
      p.squashY = 0.95;

      // Alert head locked forward on what's being dragged, ears perked upright!
      p.headOffset.x = 3.2;
      p.headOffset.y = 0.4;
      p.headPitch = 0.24;
      p.earFlatten = 0.0;
      p.eyeMood = 'wide';

      // Front paws stay steady & outstretched forward gripping what's being dragged!
      p.legs.FL.paw = { x: 14.4, y: 2.8, z: -3.2 };
      p.legs.FR.paw = { x: 14.4, y: 2.8, z: 3.2 };

      // Only the back paws take quick bouncy scampering steps to push/keep up!
      const stepL = Math.sin(a);
      const stepR = Math.sin(a + Math.PI);
      p.legs.BL.paw = { x: -9.8 + stepL * 5.6, y: 2.8 + Math.max(0, Math.cos(a)) * 4.5, z: -4.6 };
      p.legs.BR.paw = { x: -9.8 + stepR * 5.6, y: 2.8 + Math.max(0, Math.cos(a + Math.PI)) * 4.5, z: 4.6 };

      // Tail popped straight up vertically with playful tip curl!
      p.tailBasePitch = 1.12;
      p.tailCurlPitch = 0.08;
      p.tailWaveAmp = 0.24;
      p.tailWavePhase = a * 2;
      p.shadowScaleX = 1.16;
      break;
    }
  }

  return p;
}

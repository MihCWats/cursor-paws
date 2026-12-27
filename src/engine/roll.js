// The scroll somersault. The pet tucks into a ball with its weight at the bottom, like a roly-poly toy: a small scroll
// rocks it, a bigger one carries it over the top, and it always comes to rest on its feet.

import { evaluateClip } from './animations.js';
import { buildSkeleton, lerpPose } from './skeleton.js';
import { TAU, clamp, lerp, smoothstep } from './math3d.js';

const WEIGHT = 30; // how strongly it is pulled back upright; going over the top takes a spin of 2 * sqrt(WEIGHT)
const NOTCH = 5.2; // spin (rad/s) that one notch of the wheel adds
const TOP_SPIN = 21;

export function createRoll() {
  return {
    active: false,
    angle: 0, // how far it has tumbled forward, 0 = upright
    spin: 0, // rad/s
    tuck: 0, // 0 = on its feet, 1 = curled into a ball
    push: 0, // how far the rolling carries it forward
    press: 0, // squash from the last notch or landing
    pressSpeed: 0,
    sinceNotch: 1,
    turns: 0, // whole turns since it last stood
    landed: 0, // how many it had done when it got back on its feet
  };
}

/** Scrolls the pet by `notches` of the wheel: above 0 rolls it forward, below 0 backward. Parts of a notch count too. */
export function pushRoll(roll, notches) {
  const n = clamp(notches, -6, 6);
  const speed = roll.spin * Math.sign(n);
  // Against the roll it brakes hard first; along with it, it gets harder to speed up the faster it goes
  if (speed < 0) roll.spin *= Math.pow(0.45, Math.min(1, Math.abs(n)));
  const room = 1 - Math.pow(clamp(speed / TOP_SPIN, 0, 1), 2);
  // Once it is tipping, the next notch carries it further, so slow steady scrolling keeps it tumbling
  const tipping = Math.max(0, Math.sin(roll.angle) * Math.sign(n));
  roll.spin = clamp(roll.spin + n * NOTCH * room * (1 + 0.55 * tipping), -TOP_SPIN, TOP_SPIN);
  roll.pressSpeed += 1.5 * Math.min(1.6, Math.abs(n)) * (0.35 + 0.65 * room);
  roll.sinceNotch = 0;
  roll.active = true;
}

/** How hard it is rolling: up to 1 it only rocks, above 1 it goes over the top. */
function energy(roll) {
  return (roll.spin * roll.spin * 0.5 + WEIGHT * (1 - Math.cos(roll.angle))) / (2 * WEIGHT);
}

/**
 * Moves the roll on by dt seconds. `hurry` brings the pet back on its feet quickly, for when it has something else to do.
 * `pace` is how fast it moves over the floor (rig units per second), so a ball that travels rolls as fast as it goes.
 */
export function stepRoll(roll, dt, hurry = false, pace = 0) {
  if (!roll.active) return;
  roll.sinceNotch += dt;
  const steps = Math.max(1, Math.ceil(dt / 0.006));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    const e = energy(roll);
    // Rolls on freely while you scroll, then loses speed and catches itself when it comes upright
    const tipped = Math.abs(roll.angle);
    const upright = e < 1 && tipped < 1.1;
    const drag = hurry ? (tipped < 1.2 ? 18 : 3) : roll.sinceNotch < 0.36 ? 1 : upright ? 9 : 2.8;
    roll.spin += (-WEIGHT * (hurry ? 3 : 1) * Math.sin(roll.angle) - drag * roll.spin) * h;
    if (pace > 40 && roll.sinceNotch < 0.5 && !hurry) roll.spin += (Math.min(TOP_SPIN, pace / 12) - roll.spin) * (1 - Math.exp(-8 * h));
    // Never hangs upside down. In a hurry it swings back if it has only just tipped, or else whips round to its feet
    const swingsBack = tipped < 1.5 && Math.abs(roll.spin) < 10;
    const least = hurry ? (swingsBack ? 0 : 16 * smoothstep(1, 1.5, tipped)) : 7.5 * smoothstep(0.2, 0.9, -Math.cos(roll.angle));
    if (Math.abs(roll.spin) < least) roll.spin = least * (roll.spin < 0 ? -1 : 1);
    roll.angle += roll.spin * h;
    if (Math.abs(roll.angle) > Math.PI) {
      roll.angle -= Math.sign(roll.angle) * TAU;
      roll.turns++;
    }

    const tuckTo = hurry ? smoothstep(0.5, 1.2, tipped) : smoothstep(0.012, 0.15, e);
    const wasTucked = roll.tuck > 0.45;
    roll.tuck += (tuckTo - roll.tuck) * (1 - Math.exp(-(tuckTo > roll.tuck ? 24 : 12) * h));
    if (wasTucked && roll.tuck <= 0.45) {
      roll.pressSpeed += 1.7; // lands on its feet
      roll.landed = roll.turns;
      roll.turns = 0;
    }

    const rocking = 1 - smoothstep(0.8, 1.3, e);
    const pushTo = (11 * Math.tanh(roll.spin / 13) + 8 * Math.sin(roll.angle) * rocking) * roll.tuck;
    roll.push += (pushTo - roll.push) * (1 - Math.exp(-13 * h));

    roll.pressSpeed += (-420 * roll.press - 15 * roll.pressSpeed) * h;
    roll.press = clamp(roll.press + roll.pressSpeed * h, -0.1, 0.17);
  }
  // Not between the tiny steps of a touchpad, so that they add up
  if (roll.sinceNotch > 0.2 && energy(roll) < 0.002 && roll.tuck < 0.02 && Math.abs(roll.press) < 0.004 && Math.abs(roll.pressSpeed) < 0.08) {
    Object.assign(roll, createRoll());
  }
}

/** Lays the roll over the pose the pet would have without it. */
export function rollPose(base, roll, time) {
  const w = roll.tuck;
  const pose = lerpPose(base, evaluateClip('roll', 0, time), w);
  const fast = smoothstep(9, 18, Math.abs(roll.spin)) * w;
  pose.bodyPitch = base.bodyPitch * (1 - w) - roll.angle;
  pose.bodyOffset.x += roll.push;
  pose.press = roll.press;
  pose.earFlatten = Math.min(1, pose.earFlatten + 0.6 * w * smoothstep(0.1, 0.8, -Math.cos(roll.angle - 0.35))); // folds against the floor
  pose.fx.roll = fast * Math.sign(roll.spin);

  // While it only rocks it keeps its head up and its eyes open; going over, it tucks in its chin and closes them
  const rocking = 1 - smoothstep(0.75, 1.1, energy(roll));
  const lookUp = w * rocking;
  pose.headPitch += lookUp * (0.35 + 0.85 * clamp(roll.angle, -0.4, 1.2));
  pose.headOffset.x += 2.6 * lookUp;
  pose.headOffset.y += 3.4 * lookUp;
  pose.tailTuck *= 1 - 0.8 * rocking * smoothstep(1.2, 0.7, Math.abs(roll.angle));
  pose.eyeOpenL = lerp(pose.eyeOpenL, base.eyeOpenL, rocking);
  pose.eyeOpenR = lerp(pose.eyeOpenR, base.eyeOpenR, rocking);
  if (w < 0.5 || pose.eyeOpenL > 0.5) pose.eyeMood = base.eyeMood;

  // Whatever part is lowest touches the floor, so its weight goes up and down as it rolls
  const k = buildSkeleton(pose, 0, 0, 0, 1);
  const lowest = Math.min(
    k.pelvisW.y - 8.4, k.midW.y - 9.2, k.chestW.y - 8.4, k.headW.y - 10.9,
    k.legs.FL.pawW.y - 3.2, k.legs.BL.pawW.y - 3.2
  );
  pose.bodyOffset.y -= (lowest + 0.4) * smoothstep(0, 0.3, w);
  // At speed it hops once a turn
  pose.bodyOffset.y += 4.2 * fast * Math.abs(Math.sin(roll.angle / 2));
  return pose;
}

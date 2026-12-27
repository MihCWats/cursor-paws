// Upgraded 3D articulated multi-species skeleton (cat, fox, bunny, bear, dog)
// Plush kawaii proportions, smooth spine/neck transitions, species-specific ear/tail geometry, and pose blending

import { lerp, lerp3, lerpAngle, rotX, rotY, rotZ, add3, project, vec3 } from './math3d.js';

/**
 * Canonical standing pose shared by all 16 animations and smooth pose blending.
 */
export function createBasePose() {
  return {
    bodyOffset: vec3(0, 0, 0),
    bodyPitch: 0,
    bodyRoll: 0,
    bodyYawOffset: 0,
    squashY: 1,
    stretchX: 1,

    // Sleek torso raised cleanly above longer graceful legs
    pelvisY: 16.8,
    midY: 16.6,
    chestY: 18.6,
    spineCurlZ: 0,
    archY: 0,

    // Head & ears
    headOffset: vec3(0, 0, 0),
    headYaw: 0,
    headPitch: 0,
    headRoll: 0,
    earFlatten: 0,
    earTwitchL: 0,
    earTwitchR: 0,

    // 4 graceful legs with clear daylight under belly
    legs: {
      FL: { paw: vec3(8.6, 2.8, -4.4), kneeBias: vec3(0.6, 0, -0.3) },
      FR: { paw: vec3(8.6, 2.8, 4.4),  kneeBias: vec3(0.6, 0, 0.3) },
      BL: { paw: vec3(-9.4, 2.8, -4.7), kneeBias: vec3(-1.3, 0, -0.4) },
      BR: { paw: vec3(-9.4, 2.8, 4.7),  kneeBias: vec3(-1.3, 0, 0.4) },
    },

    // Smooth continuous tail spline parameters
    tailBasePitch: 0.78,
    tailBaseYaw: 0,
    tailCurlPitch: 0.14,
    tailCurlYaw: 0,
    tailWaveAmp: 0.16,
    tailWavePhase: 0,
    tailTuck: 0, // 0 = normal tail, 1 = curled completely inside belly ball (Roll!)

    // Facial expression
    eyeOpenL: 1,
    eyeOpenR: 1,
    eyeMood: 'normal', // 'normal' | 'happy' | 'sleep' | 'dizzy' | 'wide'
    mouthOpen: 0,

    // Ground shadow & FX intensities
    shadowScaleX: 1,
    shadowScaleZ: 1,
    fx: {
      zzz: 0,
      meow: 0,
      dizzy: 0,
      purr: 0,
      swatL: 0,
      swatR: 0,
      rollSpin: 0,
      time: 0,
    },
  };
}

export function lerpPose(a, b, t) {
  const out = createBasePose();
  out.bodyOffset = lerp3(a.bodyOffset, b.bodyOffset, t);
  out.bodyPitch = lerpAngle(a.bodyPitch, b.bodyPitch, t);
  out.bodyRoll = lerpAngle(a.bodyRoll, b.bodyRoll, t);
  out.bodyYawOffset = lerpAngle(a.bodyYawOffset, b.bodyYawOffset, t);
  out.squashY = lerp(a.squashY, b.squashY, t);
  out.stretchX = lerp(a.stretchX, b.stretchX, t);

  out.pelvisY = lerp(a.pelvisY, b.pelvisY, t);
  out.midY = lerp(a.midY, b.midY, t);
  out.chestY = lerp(a.chestY, b.chestY, t);
  out.spineCurlZ = lerp(a.spineCurlZ, b.spineCurlZ, t);
  out.archY = lerp(a.archY, b.archY, t);

  out.headOffset = lerp3(a.headOffset, b.headOffset, t);
  out.headYaw = lerp(a.headYaw, b.headYaw, t);
  out.headPitch = lerp(a.headPitch, b.headPitch, t);
  out.headRoll = lerp(a.headRoll, b.headRoll, t);
  out.earFlatten = lerp(a.earFlatten, b.earFlatten, t);
  out.earTwitchL = lerp(a.earTwitchL, b.earTwitchL, t);
  out.earTwitchR = lerp(a.earTwitchR, b.earTwitchR, t);

  for (const k of ['FL', 'FR', 'BL', 'BR']) {
    out.legs[k].paw = lerp3(a.legs[k].paw, b.legs[k].paw, t);
    out.legs[k].kneeBias = lerp3(a.legs[k].kneeBias, b.legs[k].kneeBias, t);
  }

  out.tailBasePitch = lerp(a.tailBasePitch, b.tailBasePitch, t);
  out.tailBaseYaw = lerp(a.tailBaseYaw, b.tailBaseYaw, t);
  out.tailCurlPitch = lerp(a.tailCurlPitch, b.tailCurlPitch, t);
  out.tailCurlYaw = lerp(a.tailCurlYaw, b.tailCurlYaw, t);
  out.tailWaveAmp = lerp(a.tailWaveAmp, b.tailWaveAmp, t);
  out.tailWavePhase = lerp(a.tailWavePhase, b.tailWavePhase, t);
  out.tailTuck = lerp(a.tailTuck || 0, b.tailTuck || 0, t);

  out.eyeOpenL = lerp(a.eyeOpenL, b.eyeOpenL, t);
  out.eyeOpenR = lerp(a.eyeOpenR, b.eyeOpenR, t);
  out.eyeMood = b.eyeMood;
  out.mouthOpen = lerp(a.mouthOpen, b.mouthOpen, t);

  out.shadowScaleX = lerp(a.shadowScaleX, b.shadowScaleX, t);
  out.shadowScaleZ = lerp(a.shadowScaleZ, b.shadowScaleZ, t);

  for (const fk of Object.keys(out.fx)) {
    out.fx[fk] = lerp(a.fx[fk] || 0, b.fx[fk] || 0, t);
  }
  out.fx.time = b.fx.time;
  return out;
}

/**
 * Evaluates full 3D joint positions for any species/skin and projects to 2D screen space.
 */
export function buildSkeleton(pose, facingYaw, originX, originY, scale, skin = null) {
  const totalYaw = facingYaw + pose.bodyYawOffset;
  const pivot = vec3(0, 15.5, 0);
  const earType = skin?.earType || 'cat';
  const tailType = skin?.tailType || 'cat';
  const isBear = skin?.species === 'bear';
  const isBunny = skin?.species === 'bunny';

  function toWorld(p) {
    let v = {
      x: p.x * pose.stretchX * (isBear ? 0.94 : 1),
      y: p.y * pose.squashY * (isBear ? 1.04 : 1),
      z: p.z * (1 + (1 - pose.squashY) * 0.32) * (isBear ? 1.12 : 1),
    };
    v = { x: v.x - pivot.x, y: v.y - pivot.y, z: v.z - pivot.z };
    v = rotX(v, pose.bodyRoll);
    v = rotZ(v, pose.bodyPitch);
    v = { x: v.x + pivot.x, y: v.y + pivot.y, z: v.z + pivot.z };
    v = add3(v, pose.bodyOffset);
    return rotY(v, totalYaw);
  }

  function toScreen(worldPt) {
    return project(worldPt, originX, originY, scale);
  }

  // Spine joints — compact & plush so head tucks adorably into shoulders
  const curl = pose.spineCurlZ;
  const pelvisL = vec3(-9.4, pose.pelvisY, curl * 3.8);
  const midL    = vec3(-0.6, pose.midY + pose.archY, -curl * 1.4);
  const chestL  = vec3(7.6, pose.chestY + pose.archY * 0.45, curl * 1.6);
  const neckL   = vec3(10.6, pose.chestY + 4.8 + pose.archY * 0.2, curl * 3.2);

  // Kawaii large round-cheeked head sitting smoothly on neck
  const headBase = vec3(
    12.4 + pose.headOffset.x,
    pose.chestY + 10.6 + pose.headOffset.y,
    curl * 4.8 + pose.headOffset.z
  );

  function headLocalToCat(offset) {
    let v = rotX(offset, pose.headRoll);
    v = rotZ(v, pose.headPitch);
    v = rotY(v, pose.headYaw + curl * 0.55);
    return add3(headBase, v);
  }

  // Species-specific ear landmarks — wider sculpted bases that blend seamlessly into skull
  const flat = pose.earFlatten;
  let earH = 18.2;
  let earOut = 7.4;
  let earBack = -1.5;
  let earBaseW = 3.8;

  if (earType === 'fox') {
    earH = 21.0;
    earOut = 8.0;
    earBack = -1.8;
    earBaseW = 4.0;
  } else if (earType === 'bunny') {
    earH = 27.5;
    earOut = 5.6;
    earBack = -2.2;
    earBaseW = 2.8;
  } else if (earType === 'bear') {
    earH = 12.2;
    earOut = 8.4;
    earBack = -0.4;
    earBaseW = 3.0;
  } else if (earType === 'floppy') {
    earH = -3.8;
    earOut = 10.8;
    earBack = -1.0;
    earBaseW = 3.6;
  }

  const buildEar = (side) => {
    const twitch = side < 0 ? pose.earTwitchL : pose.earTwitchR;
    const b1 = headLocalToCat(vec3(-earBaseW, earType === 'floppy' ? 4.4 : 4.2, side * 9.2));
    const b2 = headLocalToCat(vec3(earBaseW, earType === 'floppy' ? 5.8 : 7.0, side * 1.8));
    const tip = headLocalToCat(
      vec3(
        earBack - flat * 5.2,
        earH - flat * (earType === 'floppy' ? 1.5 : 5.8) - twitch * 2.2,
        side * (earOut + flat * 2.0 + twitch * 1.4)
      )
    );
    const b1W = toWorld(b1);
    const b2W = toWorld(b2);
    const tipW = toWorld(tip);
    return {
      b1W, b2W, tipW,
      b1S: toScreen(b1W),
      b2S: toScreen(b2W),
      tipS: toScreen(tipW),
    };
  };

  const earL = buildEar(-1);
  const earR = buildEar(1);

  // Spherical surface-mounted eyes (recessed cleanly INSIDE head radius so they NEVER pop out!)
  // Head local radii approx (rx=10.6, ry=9.8, rz=11.0); place eyes snugly on front-lower curved cheeks
  const eyeY = isBunny ? -1.4 : -0.9;
  const eyeX = 8.2;
  const eyeZ = 4.4;
  const eyeLL     = headLocalToCat(vec3(eyeX, eyeY, -eyeZ));
  const eyeRL     = headLocalToCat(vec3(eyeX, eyeY, eyeZ));
  const noseL     = headLocalToCat(vec3(9.6, -3.0, 0));
  const mouthL    = headLocalToCat(vec3(9.2, -4.6, 0));
  const foreheadL = headLocalToCat(vec3(7.4, 4.4, 0));
  const crownL    = headLocalToCat(vec3(0.4, 10.2, 0));
  const collarL   = vec3(chestL.x + 2.6, chestL.y + 2.8, curl * 2.4);
  const headFwdL  = headLocalToCat(vec3(10, 0, 0));

  // Per-eye outward surface normals in local head space (for exact spherical foreshortening & backface hiding!)
  const eyeNormLL = headLocalToCat(vec3(eyeX + 8.6, eyeY - 0.5, -eyeZ - 4.6));
  const eyeNormRL = headLocalToCat(vec3(eyeX + 8.6, eyeY - 0.5, eyeZ + 4.6));

  // 4 legs attached cleanly to lower flanks
  const legAttach = {
    FL: vec3(chestL.x + 0.4, chestL.y - 3.4, chestL.z - 4.2),
    FR: vec3(chestL.x + 0.4, chestL.y - 3.4, chestL.z + 4.2),
    BL: vec3(pelvisL.x + 0.5, pelvisL.y - 2.6, pelvisL.z - 4.5),
    BR: vec3(pelvisL.x + 0.5, pelvisL.y - 2.6, pelvisL.z + 4.5),
  };

  const legs = {};
  for (const key of ['FL', 'FR', 'BL', 'BR']) {
    const hipL = legAttach[key];
    const pawL = pose.legs[key].paw;
    const mid = lerp3(hipL, pawL, 0.5);
    const kneeL = add3(mid, pose.legs[key].kneeBias);
    const hipW = toWorld(hipL);
    const kneeW = toWorld(kneeL);
    const pawW = toWorld(pawL);
    legs[key] = {
      hipW, kneeW, pawW,
      hipS: toScreen(hipW),
      kneeS: toScreen(kneeW),
      pawS: toScreen(pawW),
    };
  }

  // Species-specific smooth tail spine
  const tailPointsW = [];
  const tailPointsS = [];
  let cur = vec3(pelvisL.x - 4.2, pelvisL.y + 1.5, pelvisL.z);
  tailPointsW.push(toWorld(cur));
  tailPointsS.push(toScreen(tailPointsW[0]));

  const segCount = tailType === 'puff' || tailType === 'stub' ? 2 : 6;
  const segLen =
    tailType === 'puff'
      ? 3.0
      : tailType === 'stub'
        ? 2.2
        : tailType === 'fluffy'
          ? 5.6
          : tailType === 'dog'
            ? 4.6
            : 5.5;

  let pitch = pose.tailBasePitch;
  let yaw = pose.tailBaseYaw + curl * 0.85;
  const tuck = pose.tailTuck || 0;
  for (let i = 1; i <= segCount; i++) {
    const frac = i / segCount;
    const sway = Math.sin(pose.tailWavePhase - frac * 2.0) * pose.tailWaveAmp * frac;
    pitch += pose.tailCurlPitch;
    yaw += pose.tailCurlYaw + sway;
    const dx = -Math.cos(pitch) * Math.cos(yaw) * segLen;
    const dy = Math.sin(pitch) * segLen;
    const dz = Math.cos(pitch) * Math.sin(yaw) * segLen;
    cur = { x: cur.x + dx, y: Math.max(2.6, cur.y + dy), z: cur.z + dz };

    // When rolling (tailTuck > 0), curl the tail smoothly INSIDE the underside of the body ball!
    let ptLocal = cur;
    if (tuck > 0.01) {
      // Spiral inward from pelvis rump -> down under belly -> forward toward chest center
      const ang = -Math.PI * 0.65 + frac * Math.PI * 1.15;
      const rad = lerp(6.8, 3.2, frac);
      const tuckedPt = {
        x: pelvisL.x * (1 - frac * 0.85) + Math.cos(ang) * rad + 2.8 * frac,
        y: (pelvisL.y - 2.6) + Math.sin(ang) * rad * 0.72,
        z: pelvisL.z + Math.sin(frac * Math.PI) * 1.8,
      };
      ptLocal = lerp3(cur, tuckedPt, tuck);
    }

    const w = toWorld(ptLocal);
    tailPointsW.push(w);
    tailPointsS.push(toScreen(w));
  }

  const pelvisW = toWorld(pelvisL);
  const midW    = toWorld(midL);
  const chestW  = toWorld(chestL);
  const neckW   = toWorld(neckL);
  const headW   = toWorld(headBase);
  const collarW = toWorld(collarL);
  const crownW  = toWorld(crownL);
  const backW   = toWorld(vec3(midL.x, midL.y + 10, midL.z)); // straight up from the middle of the spine

  const eyeLW = toWorld(eyeLL);
  const eyeRW = toWorld(eyeRL);
  const eyeNormLW = toWorld(eyeNormLL);
  const eyeNormRW = toWorld(eyeNormRL);
  const noseW = toWorld(noseL);
  const mouthW = toWorld(mouthL);
  const foreheadW = toWorld(foreheadL);
  const headFwdW = toWorld(headFwdL);

  const fdx = (headFwdW.x - headW.x) / 10;
  const fdy = (headFwdW.y - headW.y) / 10;
  const fdz = (headFwdW.z - headW.z) / 10;
  const faceTowardCam = fdy * 0.425 + fdz * 0.905;

  // Per-eye dot product with camera direction (0, SIN_P=0.425, COS_P=0.905)
  const calcEyeFacing = (eyeW, normEndW) => {
    const nx = normEndW.x - eyeW.x;
    const ny = normEndW.y - eyeW.y;
    const nz = normEndW.z - eyeW.z;
    const nl = Math.hypot(nx, ny, nz) || 1;
    return (ny / nl) * 0.425 + (nz / nl) * 0.905;
  };
  const eyeLFacing = calcEyeFacing(eyeLW, eyeNormLW);
  const eyeRFacing = calcEyeFacing(eyeRW, eyeNormRW);

  return {
    pelvisW, midW, chestW, neckW, headW, collarW, crownW, backW,
    pelvisS: toScreen(pelvisW),
    midS: toScreen(midW),
    chestS: toScreen(chestW),
    neckS: toScreen(neckW),
    headS: toScreen(headW),
    collarS: toScreen(collarW),
    crownS: toScreen(crownW),
    earL, earR,
    eyeLW, eyeRW, noseW, mouthW, foreheadW,
    eyeLS: toScreen(eyeLW),
    eyeRS: toScreen(eyeRW),
    eyeLFacing,
    eyeRFacing,
    noseS: toScreen(noseW),
    mouthS: toScreen(mouthW),
    foreheadS: toScreen(foreheadW),
    headFwdDir: { x: fdx, y: fdy, z: fdz },
    faceTowardCam,
    legs,
    tailPointsW,
    tailPointsS,
    scale,
    originX,
    originY,
    totalYaw,
  };
}

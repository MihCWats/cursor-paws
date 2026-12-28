// Low-CPU transparent full-screen native desktop overlay renderer (Windows + macOS via Tauri v2)
// Supports all desktop reactions (Move, Left/Right/Middle Click, Drag, Scroll, Gentle Shake/Purr,
// Hard Shake/Spin & Fall, Idle -> Sit & Sleep, Screen-Edge Double-Bump Hide) + Laser & Paw Cursors.

import { getSkin, normalizeSkin } from './engine/skins.js';
import { createBasePose, lerpPose } from './engine/skeleton.js';
import { evaluateClip, gaitCycleLength, getClip } from './engine/animations.js';
import { renderCat } from './engine/renderer.js';
import {
  TAU, COS_P, SIN_P, clamp, lerp, lerpAngle, wrapAngle, smoothstep, easeInOutCubic,
} from './engine/math3d.js';
import {
  createHiding, duck, hasDucked, hidingPlace, hidingPose, isDashing, startLeaving, startReturning, stepHiding,
} from './engine/hiding.js';
import {
  beginPetting, createPetting, createStrokes, feelStroke, isStroking, pettingPose, purring, stepPetting, strokePetting,
} from './engine/petting.js';
import { createHand, drawHand, flashHand, isHandBusy, scrollHand, stepHand, tapHand } from './engine/pointers.js';
import { createRoll, pushRoll, rollPose, stepRoll } from './engine/roll.js';
import { afterWake, createWake, startWake, stepWake, wakePose } from './engine/wake.js';
import { CatSynth } from './audio/synth.js';

const CANONICAL_FALL_YAW = Math.PI * 0.32;
const COZY_REST_YAW_R = Math.PI * 0.28;
const COZY_REST_YAW_L = Math.PI * 0.72;
const REFRESH_SLACK = 5; // resting frames may come this much early, so each takes one screen refresh instead of two or three
const WAKE_MOVE_DIST = 64;
const DOZE_AT = 8.3; // seconds without the mouse until it is heard dozing off: its eyes close, and it sleeps at 9.3
const FADES = { off: 1, see: 0.25, hidden: 0 }; // how much of the pet is left
const DREAMING_AT = 5.5; // on the clock of cat.nap: its purring or snoring has all but gone, so it may fade
const PETTING_REACH = 105; // it stays for petting this close to the pointer (at size 1)
const PETTING_PACE = 1100; // faster than this (px/s) isn't stroking any more

const PREFS_KEY = 'cursor-paws-prefs-v1';

function loadSavedPrefs() {
  try {
    const raw = localStorage.getItem(PREFS_KEY) || localStorage.getItem('cat-cursor-prefs-v1');
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

function savePrefs(prefs) {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // ignore
  }
}

const canvas = document.getElementById('overlay-canvas');
const ctx = canvas.getContext('2d', { alpha: true });
const synth = new CatSynth();

// Restore persisted preferences immediately on launch
// Fresh installs default to: Orange Tabby, Red Laser Dot, Big (145%), Sound OFF
const saved = loadSavedPrefs();
// Up to 2.0.1 the whole character was saved, colours included. Only its id counts, so it always has its current look.
let skin = normalizeSkin(getSkin(saved?.skinId || saved?.skin?.id));
let scale = typeof saved?.scale === 'number' ? saved.scale : 1.45;
let stickerOutline = typeof saved?.outline === 'boolean' ? saved.outline : false;
let petShadow = typeof saved?.shadow === 'boolean' ? saved.shadow : false;
let inCaptures = saved?.captures === true; // seen in screenshots, recordings and shared screens
let cursorToy = saved?.cursorToy ? (saved.cursorToy === 'yarn' ? 'paw' : saved.cursorToy) : 'laser';
let hideEdge = typeof saved?.hideEdge === 'string' ? saved.hideEdge : 'top';
// It can fade while you type, so it doesn't cover the text, and while it sleeps. Both are off until you want them
const fades = { typing: saved?.fades?.typing in FADES ? saved.fades.typing : 'off', asleep: saved?.fades?.asleep in FADES ? saved.fades.asleep : 'off' };
let followSpeed = typeof saved?.followSpeed === 'number' ? saved.followSpeed : 1.0;
synth.setEnabled(typeof saved?.sound === 'boolean' ? saved.sound : true);
if (typeof saved?.volume === 'number') synth.setVolume(saved.volume);

let visible = true;
let rafId = null;
let frameTimer = null; // waits out the gap between frames while resting, instead of waking on every screen refresh
let typing = false;
let solid = 1; // how much of the pet shows, from 0 to 1 (see FADES)
let repaintDue = false; // something changed that should show right away, however deep the rest

// Cat-only hide/summon state (keeps active cursor pointer untouched!)
// 'shown' | 'scurrying_out' | 'hidden' | 'scurrying_in'
let catHideState = 'shown';
let byItself = false; // it last left or came back by itself, for a full-screen video, and not because you asked
let scurryTarget = { x: -100, y: 200 };
let scurryElapsed = 0;
let lastPointerMoveAt = performance.now();

const edgeBump = {
  phase: 0, // 0 = idle, 1 = touching edge (bump #1), 2 = pulled back (armed for bump #2)
  firstHitAt: 0,
  cooldownUntil: 0,
};

const pointer = { x: window.innerWidth * 0.5, y: window.innerHeight * 0.5 };
// The latest pointer report and the span it covers, so towing can glide between the uneven native updates
const report = { fromX: pointer.x, fromY: pointer.y, at: 0, span: 20, pace: 0, sent: 0, since: 0, apart: Infinity };
// The last report the pet looked at. It only looks now and then, since the pointer needs far more of them than it does
const noticed = { x: pointer.x, y: pointer.y, at: 0 };
const cat = {
  x: window.innerWidth * 0.5 - 40,
  y: window.innerHeight * 0.5,
  vx: 0,
  vy: 0,
  yaw: Math.PI * 0.25,
  clip: 'idle',
  clipTime: 0,
  oneShot: null,
  oneShotTime: 0,
  targetPoseYaw: null,
  spinStartYaw: 0,
  spinTotalDelta: TAU,
  sleepCurlDir: 1,
  sleepAnchor: null,
  nap: 0, // 0 = up, below 1 = still lying down, then 1 + seconds asleep
  wake: createWake(),
  petting: createPetting(),
  hiding: createHiding(),
  idleSeconds: 0,
  roll: createRoll(), // somersault from scrolling
  rollNext: 0, // notches scrolled during a paw press, rolled once it is done
  dragging: false,
  grip: null, // towing state while dragging (see updateDrag)
  primeTell: null, // { type: 'dizzy', timer: seconds }
  following: false,
  gaitPhase: 0,
  gaitRun: 0, // 0 = walking, 1 = running, in between while changing gait
  fadeFrom: null, // pose being crossfaded out of when a crisp clip starts
  fadeTime: 0,
  blendUntil: 0, // keeps frames smooth while the body eases into a new clip
  posedClip: 'idle',
  base: createBasePose(), // what it is doing, before petting, waking up, a somersault or hiding is laid over it
  pose: createBasePose(), // what is drawn
};

const PAW_CLIPS = new Set(['leftPaw', 'rightPaw', 'bothPaws']);

/**
 * Walk/run pose for the current velocity. Steps are paced by the floor distance actually covered, so
 * paws stay planted instead of skating, and stride length grows with speed before breaking into a run.
 */
function evaluateGait(dt, renderScale, now) {
  const pace = Math.hypot(cat.vx, cat.vy) / renderScale; // relative to body size, so tiny pets run sooner
  // Up/down travel is foreshortened by the camera, so the same pixels need more steps
  const floorSpeed = Math.hypot(cat.vx, cat.vy * 1.5) / renderScale;
  const wantsRun = pace > (cat.gaitRun > 0.5 ? 118 : 148);
  if (cat.posedClip !== 'walk' && cat.posedClip !== 'run') cat.gaitRun = wantsRun ? 1 : 0;
  cat.gaitRun = clamp(cat.gaitRun + (wantsRun ? dt : -dt) * 8, 0, 1);

  const runW = smoothstep(0, 1, cat.gaitRun);
  const walkI = clamp((pace - 24) / 110, 0, 1);
  const runI = clamp((pace - 130) / 270, 0, 1);
  const cycle = lerp(gaitCycleLength('walk', walkI), gaitCycleLength('run', runI), runW);
  cat.gaitPhase = (cat.gaitPhase + Math.min(6, floorSpeed / cycle) * dt) % 1;

  const pose = (clip, intensity) => evaluateClip(clip, cat.gaitPhase, now * 0.001, cat.sleepCurlDir, { intensity });
  if (runW <= 0) return pose('walk', walkI);
  if (runW >= 1) return pose('run', runI);
  return lerpPose(pose('walk', walkI), pose('run', runI), runW);
}

/**
 * Tows the pet along behind the pointer with its front paws hooked over it. The heading follows the
 * path of the drag (measured over distance, so hand jitter can't twitch it) and swings round on a
 * spring, while the body trails a little more the faster it is pulled, stretching out its arms.
 */
function updateDrag(dt, renderScale, now) {
  const hold = 34 * scale; // arm's length from the body to the paws
  const memory = 46 * scale; // how much recent travel decides the heading
  // Camera tilt flattens downward reach; when heading up, hang back so the body doesn't cover the pointer
  const flat = (yaw) => 0.87 - 0.39 * Math.sin(yaw);

  const glide = clamp((now - report.at) / report.span, 0, 1);
  const px = lerp(report.fromX, pointer.x, glide);
  const py = lerp(report.fromY, pointer.y, glide);

  if (!cat.grip) {
    cat.grip = {
      x: cat.x + Math.cos(cat.yaw) * hold,
      y: cat.y + Math.sin(cat.yaw) * hold * flat(cat.yaw),
      px,
      py,
      vx: 0,
      vy: 0,
      pathX: Math.cos(cat.yaw) * memory,
      pathY: Math.sin(cat.yaw) * memory * 0.75,
      spin: 0,
      chasing: false,
      holding: false, // got hold of it at least once
      rumpX: 0, // smoothed velocity of the hindquarters, for foot placement
      rumpY: 0,
      opts: null,
    };
  }
  const g = cat.grip;

  // Follow the pointer's smoothed velocity, plus a gentle pull back toward it
  const mx = px - g.px;
  const my = py - g.py;
  g.px = px;
  g.py = py;
  const track = 1 - Math.exp(-16 * dt);
  g.vx = lerp(g.vx, mx / dt, track);
  g.vy = lerp(g.vy, my / dt, track);
  let pull = Math.hypot(g.vx, g.vy);
  if (pull > 1600) {
    g.vx *= 1600 / pull;
    g.vy *= 1600 / pull;
    pull = 1600;
  }
  const trail = (13 * scale) / (pull + 320);
  const offX = px - g.vx * trail - g.x;
  const offY = py - g.vy * trail - g.y;
  const off = Math.hypot(offX, offY);
  const fix = off > 0.01 ? Math.min(off * track, 1250 * dt) / off : 0;
  g.x += g.vx * dt + offX * fix;
  g.y += g.vy * dt + offY * fix;
  g.chasing = off > (g.chasing ? 20 : 44) * scale; // too far to hold on: run to catch up first
  if (!g.chasing && !g.holding) {
    g.holding = true;
    synth.playGrab();
  }
  // When the pointer stops dead, stop with it rather than coasting past
  const past = !g.chasing && pull > 1 ? ((g.x - px) * g.vx + (g.y - py) * g.vy) / pull - 5 * scale : 0;
  if (past > 0) {
    g.x -= (g.vx / pull) * past;
    g.y -= (g.vy / pull) * past;
  }

  const keep = Math.exp(-Math.hypot(mx, my) / memory);
  g.pathX = g.pathX * keep + mx;
  g.pathY = g.pathY * keep + my;
  const aimX = g.chasing ? px - cat.x : g.pathX;
  const aimY = g.chasing ? py - cat.y : g.pathY;
  let diff = 0;
  if (Math.hypot(aimX, aimY) > 10 * scale) {
    diff = wrapAngle(Math.atan2(aimY / (aimY < 0 ? 0.95 : 0.55), aimX) - cat.yaw);
    // On an about-turn, swing round through the front so you see its face rather than its back
    if (Math.abs(diff) > 2.2 && wrapAngle(Math.PI / 2 - cat.yaw) * diff < 0) diff -= Math.sign(diff) * TAU;
  }
  const prevYaw = cat.yaw;
  const h = Math.min(dt, 1 / 30); // keeps the spring steady through slow frames
  g.spin = clamp(g.spin + (diff * 150 - g.spin * 20) * h, -9.5, 9.5);
  cat.yaw = wrapAngle(cat.yaw + g.spin * h);

  const cos = Math.cos(cat.yaw);
  const sin = Math.sin(cat.yaw);
  const prevX = cat.x;
  const prevY = cat.y;
  const rump = 9 * renderScale;
  const prevRumpX = prevX - Math.cos(prevYaw) * rump;
  const prevRumpY = prevY - Math.sin(prevYaw) * rump * SIN_P;
  cat.x = g.x - cos * hold;
  cat.y = g.y - sin * hold * flat(cat.yaw);
  cat.vx = lerp(cat.vx, (cat.x - prevX) / dt, 1 - Math.exp(-30 * dt));
  cat.vy = lerp(cat.vy, (cat.y - prevY) / dt, 1 - Math.exp(-30 * dt));
  const settle = 1 - Math.exp(-26 * dt);
  g.rumpX = lerp(g.rumpX, (cat.x - cos * rump - prevRumpX) / dt, settle);
  g.rumpY = lerp(g.rumpY, (cat.y - sin * rump * SIN_P - prevRumpY) / dt, settle);
  if (g.chasing) return;

  // Hind paws step whichever way the rump is really going: forward, sideways round a turn, or backward
  const floorX = g.rumpX / renderScale;
  const floorZ = (g.rumpY * 1.5) / renderScale;
  const pace = Math.hypot(floorX, floorZ);
  const intensity = clamp(pace / 300, 0, 1);
  const stepX = pace > 1 ? (floorX * cos + floorZ * sin) / pace : 1;
  const stepZ = pace > 1 ? (floorZ * cos - floorX * sin) / pace : 0;
  cat.gaitPhase = (cat.gaitPhase + Math.min(5.5, pace / gaitCycleLength('drag', intensity)) * dt) % 1;

  // Place the paws on the real pointer, raising them when it is up-screen
  const dx = (pointer.x - cat.x) / renderScale;
  const dy = (pointer.y - cat.y) / renderScale;
  const reach = clamp(dx * cos + (dy / flat(cat.yaw)) * sin, 21, 34);
  g.opts = { intensity, stepX, stepZ, turn: g.spin / 8, reach, gripY: (reach * sin * SIN_P - dy) / COS_P };
}

/**
 * Moves the pet into `evaluated`. Gaits, drags and paw presses crossfade in briefly and are then shown exactly,
 * since continuous smoothing would swallow quick steps and strikes; slower clips ease in. Petting, waking up,
 * somersaults and hiding lie over the result and blend by themselves, so whatever changes underneath them never cuts.
 */
function applyPose(clip, evaluated, dt, now) {
  const isPaw = PAW_CLIPS.has(clip);
  const isGait = clip === 'walk' || clip === 'run';
  if (clip !== cat.posedClip) cat.blendUntil = now + 400;
  if (isPaw || isGait || clip === 'drag') {
    const sameGait = isGait && (cat.posedClip === 'walk' || cat.posedClip === 'run');
    if (clip !== cat.posedClip && !sameGait) {
      cat.fadeFrom = cat.base;
      cat.fadeTime = 0;
    }
    cat.fadeTime += dt;
    const w = cat.fadeFrom ? smoothstep(0, isPaw ? 0.07 : 0.14, cat.fadeTime) : 1;
    cat.base = w < 1 ? lerpPose(cat.fadeFrom, evaluated, w) : evaluated;
    if (w >= 1) cat.fadeFrom = null;
  } else {
    cat.fadeFrom = null;
    cat.base = lerpPose(cat.base, evaluated, 1 - Math.exp(-13 * dt));
  }
  cat.posedClip = clip;
  cat.base.fx.time = now * 0.001;

  cat.pose = cat.petting.active ? pettingPose(cat.base, cat.petting, cat.yaw) : cat.base;
  if (cat.wake.awake < 1) cat.pose = wakePose(cat.pose, cat.wake);
  if (cat.roll.active) cat.pose = rollPose(cat.pose, cat.roll, now * 0.001);
  else if (cat.wake.active) cat.pose = afterWake(cat.pose, cat.wake);
  if (cat.hiding.active) cat.pose = hidingPose(cat.pose, cat.hiding);
}

// Dirty bounding rects keep transparent compositing feather-light!
let prevCatRect = null;
let prevCursorRect = null;

// The laser dot or paw that stands in for the real pointer
const hand = createHand(pointer.x, pointer.y);

const shakeHistory = [];
let lastFallTrigger = -Infinity;
let fallPrimeAt = -Infinity;
let strokes = createStrokes();
let lastRollSound = 0;

function persistCurrentPrefs() {
  savePrefs({
    skinId: skin.id,
    scale,
    sound: synth.enabled,
    volume: synth.volume,
    outline: stickerOutline,
    shadow: petShadow,
    captures: inCaptures,
    cursorToy,
    hideEdge,
    fades,
    followSpeed,
  });
}

function notifyTrayCatHidden(isHidden) {
  const emit = window.__TAURI__?.event?.emit;
  if (emit) {
    emit('overlay-cat-hidden', Boolean(isHidden)).catch(() => {});
  }
}

/** The edge it hides behind: the one you chose, or else the nearest. */
function hideEdgeNear(x, y) {
  if (hideEdge !== 'off') return hideEdge;
  const gaps = { left: x, right: window.innerWidth - x, top: y, bottom: window.innerHeight - y };
  return Object.keys(gaps).reduce((a, b) => (gaps[b] < gaps[a] ? b : a));
}

function toggleCatHidden(unasked = false) {
  byItself = unasked;
  if (catHideState === 'shown' || catHideState === 'scurrying_in') {
    leaveScreen();
  } else if (cat.hiding.calledBack) {
    cat.hiding.calledBack = false; // changed your mind once more
    notifyTrayCatHidden(true);
  } else if (catHideState === 'scurrying_out' && !isOnScreen()) {
    cat.hiding.calledBack = true; // almost gone: it peeks back in as soon as it is
    notifyTrayCatHidden(false);
  } else {
    returnToScreen();
  }
}

function isOnScreen() {
  const room = 38 * scale;
  return cat.hiding.kind !== 'duck' && cat.x > room && cat.x < window.innerWidth - room && cat.y > room && cat.y < window.innerHeight;
}

function leaveScreen() {
  synth.hush();
  const pose = cat.pose;
  const asleep = cat.nap > 0.55;
  if (!duck(cat.hiding, { x: cat.x, y: cat.y, yaw: cat.yaw, flip: cat.hiding.edge === 'top' }, pose)) {
    const edge = hideEdgeNear(cat.x, cat.y);
    const pad = 84 * scale;
    scurryTarget = {
      x: edge === 'left' ? -pad : edge === 'right' ? window.innerWidth + pad : clamp(cat.x, 44, window.innerWidth - 44),
      y: edge === 'top' ? -pad : edge === 'bottom' ? window.innerHeight + pad : clamp(cat.y, 44, window.innerHeight - 44),
    };
    startLeaving(cat.hiding, asleep, smoothstep(80, 420, Math.hypot(cat.vx, cat.vy) / scale));
  }
  catHideState = 'scurrying_out';
  scurryElapsed = 0;
  cat.oneShot = null;
  cat.primeTell = null;
  cat.roll = createRoll();
  cat.rollNext = 0;
  cat.nap = 0;
  cat.wake = createWake();
  if (asleep) startWake(cat.wake, pose, 'startle', 0.5);
  cat.petting = createPetting();
  cat.base = pose;
  cat.posedClip = null;
  cat.dragging = false;
  cat.grip = null;
  cat.idleSeconds = 0;
  notifyTrayCatHidden(true);
}

function returnToScreen() {
  if (catHideState === 'hidden') {
    // Peeks in next to your cursor
    const edge = hideEdgeNear(pointer.x, pointer.y);
    const upDown = edge === 'top' || edge === 'bottom';
    const side = pointer.x > window.innerWidth / 2 ? 1 : -1;
    startReturning(cat.hiding, edge, upDown ? pointer.x - side * 46 * scale : pointer.y + 30 * scale, side);
    cat.vx = 0;
    cat.vy = 0;
    cat.base = createBasePose();
    cat.wake = createWake();
    catHideState = 'scurrying_in';
  } else {
    // Called back before it was gone: turns round and comes straight to you
    cat.base = cat.pose;
    cat.hiding = createHiding();
    catHideState = 'shown';
  }
  cat.posedClip = null;
  scurryElapsed = 0;
  cat.oneShot = null;
  cat.idleSeconds = 0;
  flashHand(hand);
  if (!byItself) synth.playHello(skin.voice, skin.id);
  notifyTrayCatHidden(false);
}

function checkEdgeDoubleBump(lx, ly, now) {
  if (!visible || hideEdge === 'off' || cat.dragging || now < edgeBump.cooldownUntil) return;

  const w = window.innerWidth;
  const h = window.innerHeight;
  let dist = Infinity;
  let inSpan = false;

  if (hideEdge === 'top') {
    inSpan = lx >= 0 && lx <= w;
    dist = ly;
  } else if (hideEdge === 'left') {
    inSpan = ly >= 0 && ly <= h;
    dist = lx;
  } else if (hideEdge === 'right') {
    inSpan = ly >= 0 && ly <= h;
    dist = (w - 1) - lx;
  }

  const hit = inSpan && dist >= -4 && dist <= 3;
  const pulledAway = dist >= 26;

  if (edgeBump.phase === 0) {
    if (hit) {
      edgeBump.phase = 1;
      edgeBump.firstHitAt = now;
    }
  } else if (edgeBump.phase === 1) {
    if (now - edgeBump.firstHitAt > 900) {
      edgeBump.phase = hit ? 1 : 0;
      if (hit) edgeBump.firstHitAt = now;
    } else if (pulledAway) {
      edgeBump.phase = 2;
    }
  } else if (edgeBump.phase === 2) {
    if (now - edgeBump.firstHitAt > 900) {
      edgeBump.phase = hit ? 1 : 0;
      if (hit) edgeBump.firstHitAt = now;
    } else if (hit) {
      edgeBump.phase = 0;
      edgeBump.cooldownUntil = now + 750;
      toggleCatHidden();
    }
  }
}

function resize() {
  const dpr = Math.min(window.devicePixelRatio || 1, 1.25);
  canvas.width = Math.round(window.innerWidth * dpr);
  canvas.height = Math.round(window.innerHeight * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  prevCatRect = null;
  prevCursorRect = null;
}
window.addEventListener('resize', () => {
  resize();
  repaintDue = true;
  wakeLoop();
});
resize();

function triggerOneShot(clipId) {
  cat.oneShot = clipId;
  cat.oneShotTime = 0;
  cat.posedClip = null; // crossfade from wherever the body is now, even when re-triggering the same clip
  cat.idleSeconds = 0;
  // Lock theatrical poses to guaranteed camera-friendly hero angles:
  // - Meow: smoothly face the user!
  // - Spin & Fall: smoothly spin 1 full turn + forward delta directly into CANONICAL_FALL_YAW
  //   in one continuous transition before tipping over belly-up with both spiral eyes facing you!
  if (clipId === 'spinAndFall') {
    cat.targetPoseYaw = CANONICAL_FALL_YAW;
    cat.spinStartYaw = wrapAngle(cat.yaw);
    let extra = wrapAngle(CANONICAL_FALL_YAW - cat.spinStartYaw);
    if (extra < 0) extra += TAU;
    cat.spinTotalDelta = TAU + extra;
  } else if (clipId === 'meow') {
    cat.targetPoseYaw = Math.cos(cat.yaw) >= 0 ? Math.PI * 0.36 : Math.PI * 0.64;
  } else {
    cat.targetPoseYaw = null;
  }
}

function recordShake(x, y, now) {
  shakeHistory.push({ x, y, t: now });
  while (shakeHistory.length && now - shakeHistory[0].t > 780) shakeHistory.shift();
  if (shakeHistory.length < 5) return;

  const refWidth = Math.max(800, window.innerWidth);
  let accumTurn = 0;
  let burstDist = 0;
  let burstStart = null;
  let prevHeading = null;

  for (let i = 1; i < shakeHistory.length; i++) {
    const a = shakeHistory[i - 1];
    const b = shakeHistory[i];
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const seg = Math.hypot(dx, dy);
    if (seg > 4) {
      if (burstStart === null) burstStart = a.t;
      burstDist += seg;
      const heading = Math.atan2(dy, dx);
      if (prevHeading !== null) {
        accumTurn += Math.abs(wrapAngle(heading - prevHeading));
      }
      prevHeading = heading;
    }
  }

  if (burstStart === null || accumTurn < 3.0) return;

  const burstMs = Math.max(60, now - burstStart);
  const burstSpeedNorm = ((burstDist / burstMs) * 1000) / refWidth;
  const distNorm = burstDist / refWidth;

  const fallTurnReq = 8.2;
  const fallSpeedReq = 0.68;
  const fallDistReq = 0.24;

  // Hard shake / fast circles -> 2-in-5s Prime + Trigger (with 20s cooldown)
  if (accumTurn >= fallTurnReq && burstSpeedNorm >= fallSpeedReq && distNorm >= fallDistReq) {
    if (cat.oneShot !== 'spinAndFall' && now - lastFallTrigger >= 20000) {
      const sincePrime = now - fallPrimeAt;
      if (sincePrime >= 380 && sincePrime <= 5000) {
        // Burst #2 within 5s -> fire full Spin & Fall!
        fallPrimeAt = -Infinity;
        lastFallTrigger = now;
        shakeHistory.length = 0;
        cat.primeTell = null;
        triggerOneShot('spinAndFall');
        synth.playDizzy(skin.voice, skin.id, 1.6);
      } else if (sincePrime > 5000) {
        // Burst #1 -> arm 5s window + subtle dizzy eye-flash micro-tell!
        fallPrimeAt = now;
        shakeHistory.length = 0;
        cat.primeTell = { type: 'dizzy', timer: 0.45 };
      }
    }
    return;
  }
}

/** Gentle strokes back and forth next to the pet are petting. */
function recordStroke(x, y, now) {
  const busy = catHideState !== 'shown' || cat.nap > 0 || cat.roll.active || cat.dragging || cat.oneShot || now - lastFallTrigger < 4000;
  if (busy || report.pace > PETTING_PACE || Math.hypot(x - cat.x, y - cat.y) > PETTING_REACH * scale) {
    strokes = createStrokes();
    return;
  }
  const middle = feelStroke(strokes, x / scale, y / scale, now);
  if (middle && !isGettingUp()) beginPetting(cat.petting, middle.x * scale < cat.x ? -1 : 1);
  if (isStroking(strokes, now)) strokePetting(cat.petting, Math.hypot(x - pointer.x, y - pointer.y) / scale);
}

function isGettingUp() {
  return cat.wake.active && cat.wake.awake < 0.35;
}

function startLoop() {
  if (rafId !== null || frameTimer !== null) return;
  lastRenderTime = performance.now();
  rafId = requestAnimationFrame(loop);
}

function stopLoop() {
  if (rafId !== null) cancelAnimationFrame(rafId);
  if (frameTimer !== null) clearTimeout(frameTimer);
  rafId = null;
  frameTimer = null;
}

/** Runs the loop at the next screen refresh, cutting short any wait. Called whenever something happens. */
function wakeLoop() {
  if (!visible || rafId !== null) return;
  if (frameTimer !== null) clearTimeout(frameTimer);
  frameTimer = null;
  rafId = requestAnimationFrame(loop);
}

/** Asks for the next frame, sleeping first when it isn't due for a while. */
function scheduleFrame(interval) {
  const spare = interval > 16 ? interval - (performance.now() - lastRenderTime) - REFRESH_SLACK : 0;
  if (spare < 1) wakeLoop();
  else if (rafId === null && frameTimer === null) frameTimer = setTimeout(wakeLoop, spare);
}

/** Resting near the pointer and only woken by a clear move, not by a small bump of the mouse. */
function isRestingAsleep() {
  return (
    (cat.clip === 'sleep' || cat.clip === 'lieDown') &&
    cat.sleepAnchor !== null &&
    Math.hypot(pointer.x - cat.sleepAnchor.x, pointer.y - cat.sleepAnchor.y) < WAKE_MOVE_DIST &&
    Math.hypot(pointer.x - cat.x, pointer.y - cat.y) < followRadius() + WAKE_MOVE_DIST // far away always wakes it
  );
}

/** How far the pointer may be before the pet sets off, with a little slack so tiny jitters don't cause stutter-steps. */
/** How sudden the pointer's last move was, 0 to 1. */
const suddenness = () => smoothstep(700, 2300, report.pace);

/** Wakes the pet as gently or as suddenly as you called it. */
function wakeUp() {
  synth.stopDoze();
  const asleep = cat.nap > 0.55;
  const sudden = PAW_CLIPS.has(cat.oneShot) ? 0.45 : cat.dragging ? 0.3 : suddenness();
  if (!asleep || cat.roll.active || (cat.oneShot && !PAW_CLIPS.has(cat.oneShot))) startWake(cat.wake, cat.pose, 'uncurl');
  else if (sudden > 0.25) startWake(cat.wake, cat.pose, 'startle', sudden);
  else startWake(cat.wake, cat.pose, 'stretch', smoothstep(0, 6, cat.nap)); // the longer the nap, the bigger the yawn
  // Up for good, whatever woke it. Otherwise it would doze off again in the same frame
  cat.nap = 0;
  cat.idleSeconds = 0;
  cat.sleepAnchor = null;
}

function followRadius() {
  // Long strokes don't lure it away. Once you stop stroking it follows as usual
  if (cat.petting.show > 0.2 && !cat.petting.over && cat.petting.since < 0.6) return PETTING_REACH * scale;
  return (42 + (cat.following ? 0 : 7)) * scale;
}

const isDreaming = () => cat.nap > DREAMING_AT;

function solidGoal() {
  return Math.min(typing ? FADES[fades.typing] : 1, isDreaming() ? FADES[fades.asleep] : 1);
}

/** Fades the pet out and back in. It is there at once when you use the mouse, and takes its time when you only stop typing. */
function stepSolid(dt, now) {
  const goal = solidGoal();
  const called = now - lastPointerMoveAt < 400 || cat.oneShot || cat.dragging || cat.roll.active;
  const seconds = goal < solid ? (typing ? 0.45 : 2.5) : called ? 0.15 : 0.9;
  solid = goal < solid ? Math.max(goal, solid - dt / seconds) : Math.min(goal, solid + dt / seconds);
}

/** Milliseconds between frames: smooth while anything moves, slower the deeper the rest. */
function frameInterval(now) {
  const pointerMoving = now - lastPointerMoveAt < 240;
  const toyMoving = cursorToy !== 'none' && (pointerMoving || isHandBusy(hand));
  if (cursorToy !== 'none' && now - lastPointerMoveAt < 80) return POINTER_FRAME; // your pointer needs all it can get
  // Nothing changes on screen while the pet is hidden and the pointer is still
  if (catHideState === 'hidden') return toyMoving ? 16 : 1000;

  const isActive =
    toyMoving ||
    solid !== solidGoal() ||
    catHideState !== 'shown' ||
    cat.dragging ||
    cat.oneShot !== null ||
    now < cat.blendUntil ||
    cat.clip === 'walk' ||
    cat.clip === 'lieDown' ||
    cat.roll.active ||
    cat.wake.active ||
    cat.petting.active ||
    cat.hiding.active ||
    Math.hypot(cat.vx, cat.vy) > 12 ||
    (!isRestingAsleep() && (pointerMoving || Math.hypot(pointer.x - cat.x, pointer.y - cat.y) > followRadius()));
  if (isActive) return 16;
  if (isDreaming() && solid < 1) return solid === 0 ? 1000 : 133; // faded it does with fewer. At full strength the Zs would look choppy
  return cat.clip === 'sleep' ? 66 : 33;
}

async function connectTauriEvents() {
  const subscribe = window.__TAURI__?.event?.listen;
  const emit = window.__TAURI__?.event?.emit;
  if (!subscribe) return;
  const handlers = {};
  const listen = (name, handle) => {
    handlers[name] = (e) => {
      handle(e);
      if (name !== 'pet-pointer') repaintDue = true;
      wakeLoop();
    };
    return subscribe(name, handlers[name]);
  };
  // On Windows the mouse comes as plain messages: [event, payload]
  window.chrome?.webview?.addEventListener('message', (e) => {
    if (typeof e.data !== 'string') return;
    const [name, payload] = JSON.parse(e.data);
    handlers[name]?.({ payload });
  });

  // Inform Rust immediately of all restored preferences so every tray checkmark & OS cursor syncs on startup!
  if (emit) {
    emit('overlay-init-prefs', {
      skinId: skin.id,
      scale,
      followSpeed,
      cursorToy,
      hideEdge,
      fades,
      sound: synth.enabled,
      outline: stickerOutline,
      shadow: petShadow,
      captures: inCaptures,
    }).catch(() => {});
  }

  await listen('pet-monitor-changed', (e) => {
    const { x, y } = e.payload;
    const isMac = navigator.platform.toLowerCase().includes('mac');
    const dpr = isMac ? 1 : (window.devicePixelRatio || 1);
    resize();
    const lx = x / dpr;
    const ly = y / dpr;
    pointer.x = report.fromX = lx;
    pointer.y = report.fromY = ly;
    hand.streak.length = 0;
    edgeBump.phase = 0;
    if (catHideState === 'shown') {
      // Bring the pet smoothly onto the new monitor right next to where your cursor entered!
      cat.x = clamp(lx - Math.cos(cat.yaw) * 44 * scale, 24, Math.max(24, window.innerWidth - 24));
      cat.y = clamp(ly - Math.sin(cat.yaw) * 44 * scale, 24, Math.max(24, window.innerHeight - 24));
      cat.idleSeconds = 0;
      cat.sleepAnchor = null;
      cat.grip = null; // re-grab at the new position if mid-drag
      prevCatRect = null;
    } else if (catHideState !== 'hidden') {
      // On the way out it is gone; on the way in it starts again over here
      const comesBack = catHideState === 'scurrying_in' || cat.hiding.calledBack;
      catHideState = 'hidden';
      cat.hiding = createHiding();
      if (comesBack) returnToScreen();
    }
  });

  await listen('pet-pointer', (e) => {
    const { x, y, t } = e.payload;
    const isMac = navigator.platform.toLowerCase().includes('mac');
    const dpr = isMac ? 1 : (window.devicePixelRatio || 1);
    const lx = x / dpr;
    const ly = y / dpr;
    const now = performance.now();
    checkEdgeDoubleBump(lx, ly, now);
    lastPointerMoveAt = now;
    recordStroke(lx, ly, now); // the slowest strokes too
    if (now - noticed.at >= 18 && Math.hypot(lx - noticed.x, ly - noticed.y) > 3) {
      if (catHideState === 'shown') {
        const resting = cat.clip === 'sleep' || cat.clip === 'lieDown';
        if (resting) {
          if (!cat.sleepAnchor) cat.sleepAnchor = { x: noticed.x, y: noticed.y };
          const wakeDist = Math.hypot(lx - cat.sleepAnchor.x, ly - cat.sleepAnchor.y);
          if (wakeDist >= WAKE_MOVE_DIST) {
            cat.idleSeconds = 0;
            cat.clip = 'idle';
            cat.sleepAnchor = null;
            flashHand(hand);
          }
        } else {
          if (cat.idleSeconds > 4.5 && cursorToy === 'laser') {
            flashHand(hand);
          }
          // Petting and shaking only count while it is on its feet
          if (cat.roll.active) shakeHistory.length = 0;
          else if (!cat.dragging) recordShake(lx, ly, now);
        }
      }
      Object.assign(noticed, { x: lx, y: ly, at: now });
    }
    report.fromX = pointer.x;
    report.fromY = pointer.y;
    if (now - report.at > 200) report.pace = 0;
    // Events arrive unevenly, so go by when the pointer was there. The quickest one shows how far the clocks are apart
    const sent = t ?? now;
    const apart = now - sent;
    report.apart = apart > report.apart + 200 ? apart : Math.min(report.apart + 0.02, apart); // far off after a sleep
    report.span = clamp(sent - report.sent, 4, 40);
    report.sent = sent;
    report.since = sent + report.apart;
    report.pace = lerp((Math.hypot(lx - pointer.x, ly - pointer.y) / report.span) * 1000, report.pace, Math.exp(-report.span / 25));
    report.at = now;
    pointer.x = lx;
    pointer.y = ly;
  });

  await listen('pet-click', (e) => {
    if (!visible) return;
    tapHand(hand); // even while the pet is hidden

    if (catHideState !== 'shown') return;
    cat.sleepAnchor = null;
    const btn = e.payload?.button || 'left';
    if (btn === 'left') {
      triggerOneShot('leftPaw');
      synth.playTap();
    } else if (btn === 'right') {
      triggerOneShot('rightPaw');
      synth.playTap();
    } else {
      triggerOneShot('bothPaws');
      synth.playTap(true);
    }
  });

  await listen('pet-held', (e) => {
    hand.held = Boolean(e.payload);
  });

  await listen('pet-typing', (e) => {
    typing = Boolean(e.payload);
  });

  await listen('pet-shape', (e) => {
    hand.shape = String(e.payload);
  });

  await listen('pet-drag', (e) => {
    hand.dragging = Boolean(e.payload);
    if (catHideState !== 'shown') {
      cat.dragging = false;
      return;
    }
    cat.dragging = Boolean(e.payload);
    if (cat.dragging) {
      cat.idleSeconds = 0;
      cat.oneShot = null;
      cat.sleepAnchor = null;
    }
  });

  await listen('pet-scroll', (e) => {
    const notches = -(e.payload?.delta || -120) / 120;
    scrollHand(hand, notches);
    if (!visible || catHideState !== 'shown') return;
    if (cat.dragging) return; // it has its paws full
    if (cat.oneShot === 'meow') {
      cat.oneShot = null;
      cat.targetPoseYaw = null;
    }
    if (cat.oneShot) {
      if (PAW_CLIPS.has(cat.oneShot)) cat.rollNext = clamp(cat.rollNext + notches, -3, 3);
      return; // finishes its press or fall first
    }
    pushRoll(cat.roll, notches);
    cat.idleSeconds = 0;
    cat.sleepAnchor = null;
    const now = performance.now();
    if (now - lastRollSound > 180) {
      synth.playTumble(Math.abs(cat.roll.spin) / 20);
      lastRollSound = now;
    }
  });

  await listen('tray-set-speed', (e) => {
    const next = Number(e.payload);
    if (!Number.isNaN(next) && next >= 0.5 && next <= 2.5) {
      followSpeed = next;
      persistCurrentPrefs();
    }
  });

  await listen('tray-set-cursor-toy', (e) => {
    const raw = String(e.payload || 'none');
    cursorToy = raw === 'yarn' ? 'paw' : raw;
    persistCurrentPrefs();
    hand.streak.length = 0;
    if (prevCursorRect) {
      ctx.clearRect(prevCursorRect.x, prevCursorRect.y, prevCursorRect.w, prevCursorRect.h);
      prevCursorRect = null;
    }
  });

  await listen('tray-set-scale', (e) => {
    const next = Number(e.payload);
    if (!Number.isNaN(next) && next >= 0.4 && next <= 2.5) {
      scale = next;
      persistCurrentPrefs();
      // Full clear once when shrinking so no stale pixels remain outside smaller dirty rect
      ctx.clearRect(0, 0, window.innerWidth, window.innerHeight);
      prevCatRect = null;
    }
  });

  await listen('tray-toggle-hide-cat', () => {
    if (!visible) return;
    toggleCatHidden();
  });

  // A full-screen video or game hid the pointer (true) or shows it again. If you hid the pet yourself it stays hidden
  await listen('pet-away', (e) => {
    const isAway = (catHideState === 'hidden' || catHideState === 'scurrying_out') && !cat.hiding.calledBack;
    if (isAway !== Boolean(e.payload) && (!isAway || byItself)) toggleCatHidden(true);
  });

  await listen('tray-set-hide-edge', (e) => {
    const mode = String(e.payload || 'top');
    if (['top', 'left', 'right', 'off'].includes(mode)) {
      hideEdge = mode;
      edgeBump.phase = 0;
      persistCurrentPrefs();
    }
  });

  await listen('tray-set-fade', (e) => {
    const [time, how] = e.payload || [];
    if (!(time in fades) || !(how in FADES)) return;
    fades[time] = how;
    persistCurrentPrefs();
  });

  await listen('tray-select-skin', (e) => {
    skin = normalizeSkin(getSkin(e.payload));
    persistCurrentPrefs();
    if (catHideState === 'hidden' || catHideState === 'scurrying_out') {
      if (!cat.hiding.calledBack) toggleCatHidden();
      return;
    }
    triggerOneShot('meow');
    synth.playGreeting(skin.voice, skin.id);
  });

  await listen('tray-toggle-sound', (e) => {
    synth.setEnabled(Boolean(e.payload));
    persistCurrentPrefs();
  });

  await listen('tray-toggle-shadow', (e) => {
    petShadow = Boolean(e.payload);
    persistCurrentPrefs();
  });

  await listen('tray-toggle-captures', (e) => {
    inCaptures = Boolean(e.payload);
    persistCurrentPrefs();
  });

  await listen('tray-toggle-outline', (e) => {
    stickerOutline = Boolean(e.payload);
    persistCurrentPrefs();
  });

  await listen('pet-toggle', (e) => {
    visible = Boolean(e.payload);
    if (!visible) {
      stopLoop();
      synth.hush();
      cat.grip = null;
      ctx.clearRect(0, 0, window.innerWidth, window.innerHeight);
      prevCatRect = null;
      prevCursorRect = null;
    } else {
      startLoop();
    }
  });
}

connectTauriEvents();

window.addEventListener('pointermove', (e) => {
  const now = performance.now();
  checkEdgeDoubleBump(e.clientX, e.clientY, now);
  if (Math.hypot(e.clientX - pointer.x, e.clientY - pointer.y) > 2) {
    lastPointerMoveAt = now;
  }
  pointer.x = e.clientX;
  pointer.y = e.clientY;
  wakeLoop();
});

let lastRenderTime = performance.now();
let lastPointerDraw = lastRenderTime;
let lastLoopAt = 0;
const POINTER_FRAME = 6; // ms, so every refresh up to 165 Hz, and every other one on faster screens
const EVERY_OTHER = 12; // ms. On fast screens the pet keeps to about 60 frames a second, and only the pointer gets more
const petLayer = { canvas: document.createElement('canvas'), ctx: null, x: 0, y: 0, w: 0, h: 0, wanted: false, ready: false };

/**
 * Where to draw the pointer: the last report, plus the little way it has moved on since. That keeps its steps even and
 * it hardly trails behind the real one. A pointer that slows down or stops is drawn exactly where it is.
 */
function leadPointer(now) {
  const age = Math.max(0, now - report.since);
  const vx = (pointer.x - report.fromX) / report.span;
  const vy = (pointer.y - report.fromY) / report.span;
  const lead = Math.min(age, 8) * smoothstep(0.15, 0.6, Math.hypot(vx, vy)) * smoothstep(24, 13, age);
  return { x: pointer.x + vx * lead, y: pointer.y + vy * lead };
}

function renderCursorToy(now, allowSleepDim) {
  const dt = Math.min(0.08, (now - lastPointerDraw) * 0.001);
  lastPointerDraw = now;
  if (cursorToy === 'none') return;
  const at = leadPointer(now);
  stepHand(hand, at.x, at.y, dt);

  // A plain dot while the pet is away, so it stays easy to see on both light and dark apps
  let plain = 0;
  if (catHideState === 'hidden') plain = 1;
  else if (catHideState === 'scurrying_out') plain = clamp(scurryElapsed / 0.3, 0, 1);
  else if (catHideState === 'scurrying_in') plain = 1 - clamp(scurryElapsed / 0.24, 0, 1);

  // The laser powers down smoothly right before the pet lies down to sleep (4.5s -> 6.8s idle)
  let power = 1;
  if (allowSleepDim && cat.idleSeconds > 4.5) {
    const fadeT = clamp((cat.idleSeconds - 4.5) / 2.3, 0, 1);
    const flicker = fadeT < 0.35 ? 1 - Math.abs(Math.sin(now * 0.03)) * 0.25 * (1 - fadeT / 0.35) : 1;
    power = lerp(1, 0.16, fadeT * fadeT) * flicker;
  }
  prevCursorRect = drawHand(ctx, hand, cursorToy, skin, { plain, power, stickerOutline });
}

function loop(now) {
  rafId = null;
  if (!visible) return;
  try {
    const interval = frameInterval(now);
    petLayer.wanted = interval === POINTER_FRAME && now - lastLoopAt < EVERY_OTHER; // the pointer moves, on a fast screen
    lastLoopAt = now;
    if (petLayer.wanted && petLayer.ready && !repaintDue && now - lastRenderTime < EVERY_OTHER) {
      if (now - lastPointerDraw >= POINTER_FRAME) renderPointerFrame(now);
    } else if (repaintDue || now - lastRenderTime >= (interval > 16 ? interval - REFRESH_SLACK : interval)) {
      repaintDue = false;
      petLayer.ready = false;
      renderFrame(now);
    }
  } finally {
    scheduleFrame(frameInterval(now)); // keep going even if one frame fails
  }
}

/** Draws the pet and remembers the area to clear. `flip` hangs it upside down from its feet. */
function drawPet(renderScale, flip = false) {
  if (solid === 0) {
    prevCatRect = null;
    petLayer.ready = false;
    return;
  }
  const above = Math.ceil(125 * renderScale);
  const below = Math.ceil(46 * renderScale);
  const wide = Math.ceil(105 * renderScale);
  prevCatRect = { x: Math.floor(cat.x - wide), y: Math.floor(cat.y - (flip ? below : above)), w: wide * 2, h: above + below };

  const layered = petLayer.wanted || solid < 1; // a see-through pet is drawn whole first, or its parts would show through each other
  const g = layered ? openPetLayer(prevCatRect) : ctx;
  const options = { x: cat.x, y: cat.y, scale: renderScale, yaw: cat.yaw, showShadow: petShadow && !flip, showFx: true, stickerOutline };
  if (flip) {
    g.save();
    g.translate(cat.x, cat.y);
    g.rotate(Math.PI);
    renderCat(g, cat.pose, skin, { ...options, x: 0, y: 0 });
    g.restore();
  } else {
    renderCat(g, cat.pose, skin, options);
  }
  petLayer.ready = layered;
  if (layered) stampPet();
}

/** An empty layer for the pet, lined up with the screen's pixels so that stamping it changes nothing. */
function openPetLayer(rect) {
  const dpr = ctx.getTransform().a;
  const w = Math.ceil(rect.w * dpr) + 1;
  const h = Math.ceil(rect.h * dpr) + 1;
  if (w > petLayer.canvas.width || h > petLayer.canvas.height || !petLayer.ctx) {
    petLayer.canvas.width = w;
    petLayer.canvas.height = h;
    petLayer.ctx = petLayer.canvas.getContext('2d', { alpha: true });
  }
  Object.assign(petLayer, { x: Math.floor(rect.x * dpr), y: Math.floor(rect.y * dpr), w, h });
  petLayer.ctx.setTransform(1, 0, 0, 1, 0, 0);
  petLayer.ctx.clearRect(0, 0, petLayer.canvas.width, petLayer.canvas.height);
  petLayer.ctx.setTransform(dpr, 0, 0, dpr, -petLayer.x, -petLayer.y);
  return petLayer.ctx;
}

function stampPet() {
  const { x, y, w, h } = petLayer;
  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = solid;
  ctx.drawImage(petLayer.canvas, 0, 0, w, h, x, y, w, h);
  ctx.restore();
}

/** A frame in between: the pet stays as it is and only the pointer moves on. */
function renderPointerFrame(now) {
  if (prevCatRect) ctx.clearRect(prevCatRect.x, prevCatRect.y, prevCatRect.w, prevCatRect.h);
  if (prevCursorRect) ctx.clearRect(prevCursorRect.x, prevCursorRect.y, prevCursorRect.w, prevCursorRect.h);
  prevCursorRect = null;
  stampPet();
  renderCursorToy(now, catHideState === 'shown');
}

/** Crouches and dashes off the screen, or peeks in and hops back onto it. */
function renderHiding(dt, renderScale, now) {
  const hiding = cat.hiding;
  scurryElapsed += dt;
  stepWake(cat.wake, Math.min(dt, 1 / 60));
  const farAway = Math.hypot(pointer.x - cat.x, pointer.y - cat.y) / scale;
  stepHiding(hiding, dt, scurryElapsed > 0.05 ? smoothstep(170, 480, farAway) : 0);

  let flip = false;
  let gone = false;
  if (hiding.kind === 'leave') {
    const dx = scurryTarget.x - cat.x;
    const dy = scurryTarget.y - cat.y;
    const dist = Math.hypot(dx, dy) || 1;
    const dashing = isDashing(hiding);
    const sprint = dashing ? 1350 * clamp(followSpeed || 1.0, 0.85, 1.8) : 0;
    const pickUp = 1 - Math.exp(-(dashing ? 9 : 16) * dt);
    cat.vx = lerp(cat.vx, (dx / dist) * sprint, pickUp);
    cat.vy = lerp(cat.vy, (dy / dist) * sprint, pickUp);
    cat.x += cat.vx * dt;
    cat.y += cat.vy * dt;
    cat.yaw = lerpAngle(cat.yaw, Math.atan2(dy, dx), 1 - Math.exp(-16 * dt));
    cat.sleepCurlDir = Math.cos(cat.yaw) >= 0 ? 1 : -1;
    gone = dist < 26 + sprint * dt || scurryElapsed > 3;
    if (dashing && !hiding.heard && !byItself) synth.playDash();
    hiding.heard = dashing;
  } else {
    const place = hidingPlace(hiding, window.innerWidth, window.innerHeight, renderScale);
    cat.x = place.x;
    cat.y = place.y;
    cat.yaw = place.yaw;
    flip = place.flip;
    gone = hasDucked(hiding);
    if (hiding.landed) {
      catHideState = 'shown';
      if (!byItself) synth.playLanding();
    }
  }
  if (gone) {
    catHideState = 'hidden';
    cat.hiding = createHiding();
    if (hiding.calledBack) returnToScreen();
    renderCursorToy(now, false);
    return;
  }

  const runs = Math.hypot(cat.vx, cat.vy) > 24;
  cat.clip = runs ? 'run' : 'idle';
  if (runs) applyPose('run', evaluateGait(dt, renderScale, now), dt, now);
  else applyPose('idle', evaluateClip('idle', 0, now * 0.001, cat.sleepCurlDir), dt, now);
  drawPet(renderScale, flip);
  renderCursorToy(now, false); // on top, so the pointer never goes under the pet
}

function renderFrame(now) {
  const elapsedMs = now - lastRenderTime;
  const isScurrying = catHideState === 'scurrying_out' || catHideState === 'scurrying_in';

  // Ultra-low-CPU path when the cat is hidden off-screen (still keeps Laser/Paw cursor buttery smooth!)
  if (catHideState === 'hidden') {
    const dt = Math.min(0.08, elapsedMs * 0.001);
    lastRenderTime = now;

    if (prevCatRect) {
      ctx.clearRect(prevCatRect.x, prevCatRect.y, prevCatRect.w, prevCatRect.h);
      prevCatRect = null;
    }
    if (prevCursorRect) {
      ctx.clearRect(prevCursorRect.x, prevCursorRect.y, prevCursorRect.w, prevCursorRect.h);
      prevCursorRect = null;
    }

    renderCursorToy(now, false);
    return;
  }

  const dt = Math.min(0.08, elapsedMs * 0.001);
  lastRenderTime = now;
  stepSolid(dt, now);

  // Dirty-rect clearing (only clear cat & pointer regions!)
  if (prevCatRect) ctx.clearRect(prevCatRect.x, prevCatRect.y, prevCatRect.w, prevCatRect.h);
  if (prevCursorRect) {
    ctx.clearRect(prevCursorRect.x, prevCursorRect.y, prevCursorRect.w, prevCursorRect.h);
    prevCursorRect = null;
  }

  // Base visual size bumped +15% (1.265x at Normal 100%, with all size presets scaling proportionally!)
  const renderScale = 1.1 * 1.15 * scale;

  if (isScurrying) {
    renderHiding(dt, renderScale, now);
    return;
  }
  stepHiding(cat.hiding, dt); // still landing

  const goalX = pointer.x;
  const goalY = pointer.y;
  const dx = goalX - cat.x;
  const dy = goalY - cat.y;
  const dist = Math.hypot(dx, dy);
  const stopRadius = 42 * scale;
  if (!cat.dragging && cat.grip) {
    // Let go gently instead of sliding on past the pointer
    if (cat.grip.holding) synth.playLetGo();
    cat.grip = null;
    cat.vx *= 0.25;
    cat.vy *= 0.25;
  }

  if (cat.nap > 0 && (cat.oneShot || cat.dragging || cat.roll.active || !isRestingAsleep())) {
    wakeUp();
    stepWake(cat.wake, Math.min(dt, 1 / 60)); // the frame before was a slow one
  } else if (cat.wake.active) {
    const called = cat.oneShot || cat.dragging || cat.roll.active;
    // A flick away in the middle of a stretch still makes it jump
    if (!called && cat.wake.kind === 'stretch' && cat.wake.awake <= 0 && now - report.at < 60 && suddenness() > 0.5) {
      startWake(cat.wake, cat.pose, 'startle', suddenness());
    }
    stepWake(cat.wake, dt, called ? 1 : 0.85 * smoothstep(100, 320, dist / scale));
  }
  const gettingUp = isGettingUp();

  const petting = cat.petting.active && !cat.petting.over && dist < (cat.petting.since < 0.6 ? PETTING_REACH : 49) * scale && !cat.dragging && !cat.oneShot && !cat.roll.active && !gettingUp;
  if (cat.petting.active) {
    const headX = cat.x + Math.cos(cat.yaw) * 12 * renderScale;
    const headY = cat.y - (27 * COS_P - Math.sin(cat.yaw) * 12 * SIN_P) * renderScale;
    stepPetting(cat.petting, dt, { x: (pointer.x - headX) / renderScale, y: (headY - pointer.y) / renderScale }, petting);
    cat.idleSeconds = 0;
  }

  synth.purr(cat.petting.active ? purring(cat.petting) : 0, skin.voice);

  const canMove = !isRestingAsleep() && !gettingUp && cat.oneShot !== 'spinAndFall';
  const isPressing = !cat.dragging && PAW_CLIPS.has(cat.oneShot);
  cat.following = canMove && !cat.dragging && dist > followRadius();
  let speed = 0;

  if (cat.dragging) {
    updateDrag(dt, renderScale, now);
    speed = Math.hypot(cat.vx, cat.vy);
    cat.idleSeconds = 0;
  } else if (cat.following) {
    // Adjustable pursuit speed: Normal (1.0x) boosted +20% with Chill/Fast/Turbo scaling proportionally!
    const spdMult = clamp(followSpeed || 1.0, 0.5, 2.4) * 1.2;
    // Low floor so the pet settles into the pointer's own pace, from a slow stroll to a full sprint
    let desired = clamp((dist - stopRadius) * 6.4 * spdMult, 46 * spdMult, 700 * spdMult);
    // Plant the feet to press when already close; keep chasing if the pointer is still far away
    if (isPressing) desired *= clamp((dist - stopRadius) / (150 * scale), 0, 1);
    const blendV = 1 - Math.exp(-15 * Math.min(1.6, spdMult) * dt);
    cat.vx = lerp(cat.vx, (dx / dist) * desired, blendV);
    cat.vy = lerp(cat.vy, (dy / dist) * desired, blendV);
    cat.x += cat.vx * dt;
    cat.y += cat.vy * dt;
    speed = Math.hypot(cat.vx, cat.vy);
    if (!isPressing) {
      cat.yaw = lerpAngle(cat.yaw, Math.atan2(cat.vy, cat.vx), 1 - Math.exp(-17 * Math.min(1.6, spdMult) * dt));
    }
    cat.idleSeconds = 0;
  } else {
    const damp = Math.exp(-14 * dt);
    cat.vx *= damp;
    cat.vy *= damp;
    if (Math.abs(cat.vx) < 0.5) cat.vx = 0;
    if (Math.abs(cat.vy) < 0.5) cat.vy = 0;
    cat.x += cat.vx * dt;
    cat.y += cat.vy * dt;
    speed = Math.hypot(cat.vx, cat.vy);
  }

  // Smoothly align facing yaw to guaranteed camera-friendly hero angles:
  // 1) During petting / Meow -> locked hero yaw (Spin & Fall drives its own seamless full-turn spin below!)
  // 2) Before Sitting / Lying Down / Sleeping -> turn ONCE to the matching 3/4 front angle
  //    (+0.28*PI right or +0.72*PI left) so Sit melts directly into front-facing Sleep with ZERO second turn!
  const prevYaw = cat.yaw;
  if (isPressing) {
    // Turn to the pointer during the wind-up so the pounce leans right into it
    // Straight from petting, with the pointer at its head, it presses to the side instead of turning its back on you
    const aimY = cat.petting.active && dy < 0 ? 0 : dy;
    if (dist > 10 * scale) cat.yaw = lerpAngle(cat.yaw, Math.atan2(aimY, dx), 1 - Math.exp(-20 * dt));
  } else if (petting) {
    // Stays where it is and turns to you, a little towards the pointer
    cat.yaw = lerpAngle(cat.yaw, Math.PI * 0.5 - cat.petting.side * 0.35, 1 - Math.exp(-6 * cat.petting.show * dt));
  } else if (gettingUp && cat.wake.kind === 'startle' && !cat.dragging) {
    // Whips round to whatever woke it, in the air
    if (dist > 10 * scale) cat.yaw = lerpAngle(cat.yaw, Math.atan2(dy, dx), 1 - Math.exp(-16 * dt));
  } else if (cat.oneShot && cat.oneShot !== 'spinAndFall' && cat.targetPoseYaw !== null) {
    cat.yaw = lerpAngle(cat.yaw, cat.targetPoseYaw, 1 - Math.exp(-16 * dt));
  } else if (!cat.dragging && !cat.oneShot && speed < 18) {
    if (cat.clip === 'sit' || cat.clip === 'lieDown' || cat.clip === 'sleep' || cat.idleSeconds > 2.4) {
      const restYaw = cat.sleepCurlDir >= 0 ? COZY_REST_YAW_R : COZY_REST_YAW_L;
      cat.yaw = lerpAngle(cat.yaw, restYaw, 1 - Math.exp(-5.5 * dt));
    } else {
      cat.sleepCurlDir = Math.cos(cat.yaw) >= 0 ? 1 : -1;
    }
  } else if (speed >= 18) {
    cat.sleepCurlDir = Math.cos(cat.yaw) >= 0 ? 1 : -1;
  }
  const turnSpeed = Math.abs(wrapAngle(cat.yaw - prevYaw)) / Math.max(0.008, dt);

  // Choose clip
  let targetClip = 'idle';
  let targetU = 0;
  let clipOpts;
  let gaitPose = null;

  // The somersault lies over whatever the pet would do otherwise, so it tucks in and gets up without a cut
  if (cat.rollNext && !cat.oneShot) {
    if (!cat.dragging) pushRoll(cat.roll, cat.rollNext);
    cat.rollNext = 0;
  }
  stepRoll(cat.roll, dt, cat.dragging || cat.oneShot !== null, cat.following ? speed / renderScale : 0);
  if (cat.roll.active) cat.idleSeconds = 0;
  if (cat.roll.landed) {
    if (cat.roll.landed > 6) cat.primeTell = { type: 'dizzy', timer: 0.9 };
    cat.roll.landed = 0;
  }

  if (cat.oneShot) {
    const def = getClip(cat.oneShot);
    if (cat.roll.tuck < 0.5 && cat.wake.awake > 0.3) cat.oneShotTime += dt;
    targetClip = cat.oneShot;
    targetU = clamp(cat.oneShotTime / def.duration, 0, 1);
    if (cat.oneShot === 'spinAndFall') {
      const spinT = easeInOutCubic(clamp(targetU / 0.38, 0, 1));
      cat.yaw = wrapAngle(cat.spinStartYaw + cat.spinTotalDelta * spinT);
    }
    if (isPressing) clipOpts = { reach: clamp(dist / renderScale, 21, 29) }; // land on the pointer when it's in reach
    if (cat.oneShotTime >= def.duration) cat.oneShot = null;
  } else if (cat.dragging && !cat.grip.chasing) {
    targetClip = 'drag';
    targetU = cat.gaitPhase;
    clipOpts = cat.grip.opts;
  } else if (speed > 24) {
    gaitPose = evaluateGait(dt, renderScale, now);
    targetClip = cat.gaitRun > 0.5 ? 'run' : 'walk';
  } else {
    if (!gettingUp) cat.idleSeconds += dt;
    // While turning around in place to face you before sitting, take gentle little turning steps
    // instead of sliding motionless feet like a statue, and finish the turn cleanly before sitting!
    if (cat.idleSeconds >= 2.4 && cat.idleSeconds < 3.45 && turnSpeed > 0.45) {
      cat.idleSeconds = Math.min(cat.idleSeconds, 3.18);
      targetClip = 'walk';
      cat.gaitPhase = (cat.gaitPhase + dt * 1.6) % 1;
      targetU = cat.gaitPhase;
      clipOpts = { intensity: 0.1, strideScale: 0.3 };
    } else if (cat.idleSeconds < 3.4) {
      targetClip = 'idle';
      cat.clipTime += dt;
      targetU = (cat.clipTime / getClip('idle').duration) % 1;
    } else if (cat.idleSeconds < 7.2) {
      targetClip = 'sit';
      cat.clipTime += dt;
      targetU = (cat.clipTime / getClip('sit').duration) % 1;
    } else if (cat.idleSeconds < 9.3) {
      if (!cat.sleepAnchor) cat.sleepAnchor = { x: pointer.x, y: pointer.y };
      targetClip = 'lieDown';
      targetU = clamp((cat.idleSeconds - 7.2) / 2.1, 0, 1);
      cat.nap = Math.max(0.01, targetU * 0.99);
      if (cat.idleSeconds >= DOZE_AT && cat.idleSeconds - dt < DOZE_AT && solid > 0) synth.playDoze(skin.voice, 9.3 - DOZE_AT);
    } else {
      if (!cat.sleepAnchor) cat.sleepAnchor = { x: pointer.x, y: pointer.y };
      targetClip = 'sleep';
      if (cat.nap < 1) cat.clipTime = 0; // the first breath goes on from lying down, and with its sound
      const slept = Math.min(0.2, elapsedMs * 0.001); // frames are further apart now than `dt` allows for
      cat.nap = Math.max(1, cat.nap) + slept;
      cat.clipTime += slept;
      targetU = (cat.clipTime / getClip('sleep').duration) % 1;
    }
  }

  cat.clip = cat.roll.active ? 'roll' : cat.wake.awake < 1 ? 'wake' : targetClip;
  const evaluated = gaitPose || evaluateClip(targetClip, targetU, now * 0.001, cat.sleepCurlDir, clipOpts);
  if (targetClip === 'spinAndFall') {
    // cat.yaw already smoothly drives the full turn + alignment to CANONICAL_FALL_YAW!
    evaluated.bodyYawOffset = 0;
  }
  // Subtle primed micro-tell on shake burst #1 (non-intrusive visual feedback!)
  if (cat.primeTell) {
    cat.primeTell.timer -= dt;
    if (cat.primeTell.timer <= 0) {
      cat.primeTell = null;
    } else if (!cat.oneShot) {
      if (cat.primeTell.type === 'dizzy') {
        evaluated.eyeMood = 'dizzy';
        evaluated.earFlatten = Math.max(evaluated.earFlatten, 0.55);
        evaluated.headRoll += Math.sin(now * 0.04) * 0.16;
      }
    }
  }

  applyPose(targetClip, evaluated, dt, now);

  drawPet(renderScale);

  // Always draw active Cursor (Red Laser Dot / Cat Paw) ON TOP of the cat so the pointer never goes under it!
  renderCursorToy(now, true);
}

startLoop();

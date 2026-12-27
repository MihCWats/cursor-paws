// Plush Organic HTML5 2D Canvas Renderer
// - Zero hard internal seam lines (seamless clay/vinyl figurine silhouette)
// - Smooth continuous tapered spline tails (cat, fluffy fox, puff bunny, stub bear, dog)
// - Multi-species ears (curved cat, tall fox, long bunny, round bear, floppy puppy)
// - Cute accessories (bowtie, bell collar, blue collar, Santa hat)
// - Optional white die-cut sticker outline + crisp reaction FX

import { buildSkeleton } from './skeleton.js';
import { along3, clamp, cross3, dot3, lerp, lerp3, project, smoothstep, unit3, wrapAngle } from './math3d.js';

function drawCapsule(ctx, x1, y1, r1, x2, y2, r2, fillStyle) {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const dist = Math.hypot(dx, dy);

  ctx.beginPath();
  if (dist < 0.5) {
    ctx.arc(x1, y1, Math.max(r1, r2), 0, Math.PI * 2);
  } else {
    const ux = dx / dist;
    const uy = dy / dist;
    const nx = -uy;
    const ny = ux;
    const angle = Math.atan2(dy, dx);

    ctx.moveTo(x1 + nx * r1, y1 + ny * r1);
    ctx.lineTo(x2 + nx * r2, y2 + ny * r2);
    ctx.arc(x2, y2, r2, angle + Math.PI / 2, angle - Math.PI / 2, true);
    ctx.lineTo(x1 - nx * r1, y1 - ny * r1);
    ctx.arc(x1, y1, r1, angle - Math.PI / 2, angle + Math.PI / 2, true);
    ctx.closePath();
  }

  ctx.fillStyle = fillStyle;
  ctx.fill();
}

/**
 * Draws a continuous smooth variable-width ribbon along a polyline (for seamless organic tails!).
 */
function drawTaperedSpline(ctx, pts, radii, fillStyle, tipColor = null, tipStartFrac = 0.65, rings = null) {
  if (pts.length < 2) return;
  // Subdivide via quadratic midpoints for ultra-smooth curvature
  const smoothPts = [];
  const smoothR = [];
  const steps = 4;

  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = i === 0 ? pts[0] : { x: (pts[i - 1].x + pts[i].x) * 0.5, y: (pts[i - 1].y + pts[i].y) * 0.5 };
    const p1 = pts[i];
    const p2 = i === pts.length - 2 ? pts[pts.length - 1] : { x: (pts[i].x + pts[i + 1].x) * 0.5, y: (pts[i].y + pts[i + 1].y) * 0.5 };
    const r0 = radii[Math.min(i, radii.length - 1)];
    const r1 = radii[Math.min(i + 1, radii.length - 1)];

    for (let st = 0; st < steps; st++) {
      const t = st / steps;
      const omt = 1 - t;
      smoothPts.push({
        x: omt * omt * p0.x + 2 * omt * t * p1.x + t * t * p2.x,
        y: omt * omt * p0.y + 2 * omt * t * p1.y + t * t * p2.y,
      });
      smoothR.push(lerp(r0, r1, t));
    }
  }
  smoothPts.push(pts[pts.length - 1]);
  smoothR.push(radii[radii.length - 1]);

  // Build smooth closed ribbon outline
  const left = [];
  const right = [];
  for (let i = 0; i < smoothPts.length; i++) {
    const prev = smoothPts[Math.max(0, i - 1)];
    const next = smoothPts[Math.min(smoothPts.length - 1, i + 1)];
    const dx = next.x - prev.x;
    const dy = next.y - prev.y;
    const len = Math.hypot(dx, dy) || 1;
    const nx = -dy / len;
    const ny = dx / len;
    const r = smoothR[i];
    left.push({ x: smoothPts[i].x + nx * r, y: smoothPts[i].y + ny * r });
    right.push({ x: smoothPts[i].x - nx * r, y: smoothPts[i].y - ny * r });
  }

  const drawRibbonPath = () => {
    ctx.beginPath();
    ctx.moveTo(left[0].x, left[0].y);
    for (let i = 1; i < left.length; i++) ctx.lineTo(left[i].x, left[i].y);
    const last = smoothPts[smoothPts.length - 1];
    const prev = smoothPts[smoothPts.length - 2];
    const tipAng = Math.atan2(last.y - prev.y, last.x - prev.x);
    ctx.arc(last.x, last.y, smoothR[smoothR.length - 1], tipAng + Math.PI / 2, tipAng - Math.PI / 2, true);
    for (let i = right.length - 2; i >= 0; i--) ctx.lineTo(right[i].x, right[i].y);
    const first = smoothPts[0];
    const sec = smoothPts[1];
    const baseAng = Math.atan2(sec.y - first.y, sec.x - first.x);
    ctx.arc(first.x, first.y, smoothR[0], baseAng - Math.PI / 2, baseAng + Math.PI / 2, true);
    ctx.closePath();
  };

  drawRibbonPath();
  ctx.fillStyle = fillStyle;
  ctx.fill();

  // Optional soft rings, bowed towards the tip as if they wrap around. Clipped, so they never stick out past the fur.
  if (rings) {
    ctx.save();
    drawRibbonPath();
    ctx.clip();
    ctx.strokeStyle = rings.color;
    for (const { at, width } of rings.marks) {
      const i = Math.round(at * (smoothPts.length - 1));
      const { x, y } = smoothPts[i];
      const r = smoothR[i];
      const ang = Math.atan2(smoothPts[i + 1].y - smoothPts[i - 1].y, smoothPts[i + 1].x - smoothPts[i - 1].x);
      const ux = Math.cos(ang) * r;
      const uy = Math.sin(ang) * r;
      ctx.beginPath();
      ctx.moveTo(x - ux * 0.55 - uy * 1.5, y - uy * 0.55 + ux * 1.5);
      ctx.quadraticCurveTo(x + ux * 0.9, y + uy * 0.9, x - ux * 0.55 + uy * 1.5, y - uy * 0.55 - ux * 1.5);
      ctx.lineWidth = width;
      ctx.stroke();
    }
    ctx.restore();
  }

  // Optional clipped tail tip (e.g. fluffy white Fox tail tip or darker tabby tip)
  if (tipColor) {
    ctx.save();
    drawRibbonPath();
    ctx.clip();
    const startIdx = Math.floor(smoothPts.length * tipStartFrac);
    const tipStart = smoothPts[startIdx];
    const tipEnd = smoothPts[smoothPts.length - 1];
    const dist = Math.hypot(tipEnd.x - tipStart.x, tipEnd.y - tipStart.y) + smoothR[startIdx] * 1.6;
    ctx.beginPath();
    ctx.arc(tipEnd.x, tipEnd.y, dist * 0.85, 0, Math.PI * 2);
    ctx.fillStyle = tipColor;
    ctx.fill();
    ctx.restore();
  }
}

/**
 * Traces a plush, slightly pear-shaped cute animal head silhouette centered at (0,0):
 * subtly narrower across the brow, softly fuller & rounder at the cheeks!
 */
function tracePlushHeadPath(ctx, rx, ry) {
  ctx.beginPath();
  ctx.moveTo(0, -ry);
  // Top-right forehead curving smoothly out into plush right cheek
  ctx.bezierCurveTo(rx * 0.72, -ry, rx * 1.05, -ry * 0.36, rx * 1.02, ry * 0.16);
  // Right cheek curving softly under chin
  ctx.bezierCurveTo(rx * 0.98, ry * 0.76, rx * 0.54, ry * 1.02, 0, ry * 1.01);
  // Chin curving up into plush left cheek
  ctx.bezierCurveTo(-rx * 0.54, ry * 1.02, -rx * 0.98, ry * 0.76, -rx * 1.02, ry * 0.16);
  // Left cheek curving smoothly up to crown
  ctx.bezierCurveTo(-rx * 1.05, -ry * 0.36, -rx * 0.72, -ry, 0, -ry);
  ctx.closePath();
}

/**
 * Draws an organic curved ear (sculpted soft triangle / bunny oval / bear circle / floppy drop).
 */
function drawEarShape(ctx, ear, earType, s, expand, fillStyle) {
  const { b1S, b2S, tipS } = ear;
  const mx = (b1S.x + b2S.x) * 0.5;
  const my = (b1S.y + b2S.y) * 0.5;

  if (earType === 'bear') {
    const r = 4.6 * s + expand;
    ctx.beginPath();
    ctx.arc(tipS.x, tipS.y, r, 0, Math.PI * 2);
    ctx.fillStyle = fillStyle;
    ctx.fill();
    return;
  }

  if (earType === 'bunny') {
    const cx = lerp(mx, tipS.x, 0.52);
    const cy = lerp(my, tipS.y, 0.52);
    const len = Math.hypot(tipS.x - mx, tipS.y - my);
    const ang = Math.atan2(tipS.y - my, tipS.x - mx);
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(ang);
    ctx.beginPath();
    ctx.ellipse(0, 0, len * 0.56 + expand, 3.6 * s + expand, 0, 0, Math.PI * 2);
    ctx.fillStyle = fillStyle;
    ctx.fill();
    ctx.restore();
    return;
  }

  if (earType === 'floppy') {
    const cx = lerp(mx, tipS.x, 0.5);
    const cy = lerp(my, tipS.y, 0.5);
    const len = Math.hypot(tipS.x - mx, tipS.y - my);
    const ang = Math.atan2(tipS.y - my, tipS.x - mx);
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(ang);
    ctx.beginPath();
    ctx.ellipse(0, 0, Math.max(4.5 * s, len * 0.55) + expand, 4.4 * s + expand, 0, 0, Math.PI * 2);
    ctx.fillStyle = fillStyle;
    ctx.fill();
    ctx.restore();
    return;
  }

  // Sculpted curved cat / fox ear. Seen edge-on its base lines up with its tip, so it's kept at least this wide across.
  const tl = Math.hypot(tipS.x - mx, tipS.y - my) || 1;
  const ax = (tipS.x - mx) / tl;
  const ay = (tipS.y - my) / tl;
  const hx = (b2S.x - b1S.x) * 0.5;
  const hy = (b2S.y - b1S.y) * 0.5;
  const across = hy * ax - hx * ay;
  const minHalf = 2.7 * s;
  const wide = (across < 0 ? -1 : 1) * Math.max(Math.abs(across), minHalf);
  const slant = (hx * ax + hy * ay) * smoothstep(0, minHalf, Math.abs(across));
  const p1x = mx - ax * slant + ay * wide;
  const p1y = my - ay * slant - ax * wide;
  const p2x = mx + ax * slant - ay * wide;
  const p2y = my + ay * slant + ax * wide;

  const ctrl1x = lerp(p1x, tipS.x, 0.55) + (p1x - mx) * 0.25;
  const ctrl1y = lerp(p1y, tipS.y, 0.55) + (p1y - my) * 0.25;
  const ctrl2x = lerp(p2x, tipS.x, 0.55) + (p2x - mx) * 0.25;
  const ctrl2y = lerp(p2y, tipS.y, 0.55) + (p2y - my) * 0.25;

  ctx.beginPath();
  ctx.moveTo(p1x, p1y);
  ctx.quadraticCurveTo(ctrl1x, ctrl1y, tipS.x, tipS.y);
  ctx.quadraticCurveTo(ctrl2x, ctrl2y, p2x, p2y);
  ctx.closePath();
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  ctx.fillStyle = fillStyle;
  ctx.fill();
  if (expand > 0) {
    ctx.strokeStyle = fillStyle;
    ctx.lineWidth = expand * 2.15;
    ctx.stroke();
  } else {
    ctx.strokeStyle = fillStyle;
    ctx.lineWidth = 2.0 * s;
    ctx.stroke();
  }
}

/** Fills a stripe between two edges. pointAt(u, side) gives the edge on either side (1 or -1), u running 0..1 along it. */
function fillStripe(ctx, pointAt) {
  const steps = 16;
  ctx.beginPath();
  for (let i = 0; i <= steps; i++) {
    const p = pointAt(i / steps, 1);
    if (i === 0) ctx.moveTo(p.x, p.y);
    else ctx.lineTo(p.x, p.y);
  }
  for (let i = steps; i >= 0; i--) {
    const p = pointAt(i / steps, -1);
    ctx.lineTo(p.x, p.y);
  }
  ctx.closePath();
  ctx.fill();
}

/** Half the width of a tabby stripe: full where it starts (f = 0), tapering to a point (f = 1). */
const stripeHalfWidth = (f) => 1.2 * Math.pow(Math.max(0, 1 - f * f), 0.75);

/**
 * Tabby stripes that wrap over the back in 3D, widest on the spine and pointed down each flank.
 * Only the part facing the viewer is drawn, so they stay apart and in place whichever way the pet turns.
 */
function drawBackStripes(ctx, skel, bodyR, s, color) {
  const reach = 1.45; // how far down the flanks they go, in radians from the spine
  const minus = (a, b) => along3(a, b, -1);
  const rear = unit3(minus(skel.midW, skel.pelvisW));
  const front = unit3(minus(skel.chestW, skel.midW));
  const back = minus(skel.backW, skel.midW);

  ctx.fillStyle = color;
  for (const t of [0.14, 0.42, 0.7]) {
    const center = t < 0.5 ? lerp3(skel.pelvisW, skel.midW, t * 2) : lerp3(skel.midW, skel.chestW, t * 2 - 1);
    const r = bodyR + 0.8 * (1 - Math.abs(t * 2 - 1)); // the torso is a little rounder in the middle
    const axis = unit3(lerp3(rear, front, t));
    const up = unit3(along3(back, axis, -dot3(back, axis)));
    const side = cross3(axis, up);

    // The half of the ring that faces the viewer
    const facing = Math.atan2(project(side, 0, 0, 1).depth, project(up, 0, 0, 1).depth);
    const from = Math.max(-reach, facing - Math.PI / 2);
    const to = Math.min(reach, facing + Math.PI / 2);
    if (to <= from) continue; // belly up

    fillStripe(ctx, (u, edge) => {
      const angle = lerp(from, to, u);
      const f = Math.abs(angle) / reach;
      const onSkin = along3(along3(center, up, Math.cos(angle) * r), side, Math.sin(angle) * r);
      const p = along3(onSkin, axis, edge * stripeHalfWidth(f) - 0.9 * Math.sin(f * Math.PI));
      return project(p, skel.originX, skel.originY, s);
    });
  }
}

/** Which way the chest faces, up the neck, and across. */
function chestFrame(skel) {
  const neck = unit3(along3(skel.neckW, skel.chestW, -1));
  const ahead = along3(skel.chestW, skel.pelvisW, -1);
  const front = unit3(along3(ahead, neck, -dot3(ahead, neck)));
  return { neck, front, side: cross3(front, neck) };
}

/**
 * A patch of fur on the front of the chest that slides out of sight round the edge as the pet turns away.
 * across and down say how far it reaches from its middle, in radians.
 */
function drawChestPatch(ctx, skel, bodyR, s, color, across, down) {
  const { neck, front, side } = chestFrame(skel);
  const middle = unit3(along3(front, neck, 0.2));
  const over = cross3(side, middle);
  const { x, y, depth } = skel.chestS;
  const steps = 48;
  const rim = [];
  for (let i = 0; i < steps; i++) {
    const a = (i / steps) * Math.PI * 2;
    const reach = 1 / Math.hypot(Math.cos(a) / across, Math.sin(a) / down);
    let p = along3(skel.chestW, middle, bodyR * Math.cos(reach));
    p = along3(p, side, bodyR * Math.sin(reach) * Math.cos(a));
    p = along3(p, over, bodyR * Math.sin(reach) * Math.sin(a));
    rim.push(project(p, skel.originX, skel.originY, s));
  }
  const inView = (i) => rim[(i + steps) % steps].depth > depth;
  const first = rim.findIndex((_, i) => inView(i) && !inView(i - 1));
  if (first < 0 && !inView(0)) return; // all of it is round the far side

  ctx.beginPath();
  let last = first;
  for (let i = Math.max(first, 0), n = 0; n < steps && inView(i); i++, n++) {
    last = i % steps;
    ctx.lineTo(rim[last].x, rim[last].y);
  }
  if (first >= 0) {
    // Close it along the edge of the chest, the short way round
    const from = Math.atan2(rim[last].y - y, rim[last].x - x);
    const to = Math.atan2(rim[first].y - y, rim[first].x - x);
    ctx.arc(x, y, bodyR * s, from, to, wrapAngle(to - from) < 0);
  }
  ctx.closePath();
  ctx.fillStyle = color;
  ctx.fill();
}

function getTailRadii(tailType, s) {
  if (tailType === 'fluffy') {
    return [3.4, 5.2, 6.8, 7.2, 6.2, 4.4, 1.8].map((r) => r * s);
  }
  if (tailType === 'puff') {
    return [4.2, 5.4, 4.6].map((r) => r * s);
  }
  if (tailType === 'stub') {
    return [3.6, 3.8, 3.2].map((r) => r * s);
  }
  if (tailType === 'dog') {
    return [3.3, 3.4, 3.5, 3.2, 2.7, 2.2, 1.7].map((r) => r * s);
  }
  // Sleek cat tail
  return [3.2, 3.0, 2.8, 2.7, 2.5, 2.3, 1.9].map((r) => r * s);
}

/**
 * Main entry point to render any of the 11 handcrafted animal characters.
 */
export function renderCat(ctx, pose, skin, options) {
  const {
    x,
    y,
    scale = 1,
    yaw = Math.PI * 0.25,
    showShadow = true,
    showFx = true,
    stickerOutline = true,
  } = options;

  const skel = buildSkeleton(pose, yaw, x, y, scale, skin);
  const s = scale;
  const outline = stickerOutline ? Math.max(2.6, 4.0 * s) : 0;

  ctx.save();

  // ==================== GROUND SHADOW ====================
  if (showShadow) {
    const heightLift = clamp(pose.bodyOffset.y / 28, 0, 0.55);
    const shRx = 23 * s * pose.shadowScaleX * (1 - heightLift * 0.28);
    const shRy = 9.8 * s * pose.shadowScaleZ * (1 - heightLift * 0.28);
    const grad = ctx.createRadialGradient(x, y + 2 * s, 2 * s, x, y + 2 * s, Math.max(shRx, 4));
    grad.addColorStop(0, `rgba(24, 22, 16, ${0.18 * (1 - heightLift * 0.5)})`);
    grad.addColorStop(1, 'rgba(24, 22, 16, 0)');
    ctx.beginPath();
    ctx.ellipse(x, y + 2 * s, shRx, shRy, 0, 0, Math.PI * 2);
    ctx.fillStyle = grad;
    ctx.fill();
  }

  // ==================== SMOOTH ROUND ROLLING BALL MODE (Scroll / Roll) ====================
  if (pose.fx.rollSpin > 0.45) {
    renderSmoothRollBall(ctx, pose, skin, skel, x, y, s, outline, stickerOutline);
    if (showFx) renderCatFx(ctx, pose, skel, skin);
    ctx.restore();
    return skel;
  }

  // ==================== ANIMAL RIG GEOMETRY ====================
  const earType = skin.earType || 'cat';
  const tailType = skin.tailType || 'cat';
  const tailRadii = getTailRadii(tailType, s);
  const legRTop = (skin.species === 'bear' ? 4.0 : 3.4) * s;
  const legRMid = (skin.species === 'bear' ? 3.5 : 2.95) * s;
  const legRPaw = (skin.species === 'bear' ? 3.7 : 3.2) * s;

  const headRx = (skin.species === 'bear' ? 12.2 : 12.0) * s;
  const headRy = (skin.species === 'bear' ? 11.4 : 10.7) * s;
  // Exact 2D screen-space orientation of the skull from crown vector (stays 100% aligned even upside-down!)
  const headAngle = Math.atan2(
    skel.crownS.x - skel.headS.x,
    -(skel.crownS.y - skel.headS.y)
  );

  // ==================== PASS 1: UNIFIED WHITE DIE-CUT STICKER OUTLINE ====================
  if (stickerOutline) {
    const W = '#ffffff';

    // Tail spline outline
    const outTailR = tailRadii.map((r) => r + outline);
    if (tailType === 'puff' || tailType === 'stub') {
      const tip = skel.tailPointsS[skel.tailPointsS.length - 1];
      ctx.beginPath();
      ctx.arc(tip.x, tip.y, (tailType === 'puff' ? 5.6 : 4.2) * s + outline, 0, Math.PI * 2);
      ctx.fillStyle = W;
      ctx.fill();
    } else {
      drawTaperedSpline(ctx, skel.tailPointsS, outTailR, W);
    }

    // Legs outline
    for (const k of ['BL', 'BR', 'FL', 'FR']) {
      const lg = skel.legs[k];
      drawCapsule(ctx, lg.hipS.x, lg.hipS.y, legRTop + outline, lg.kneeS.x, lg.kneeS.y, legRMid + outline, W);
      drawCapsule(ctx, lg.kneeS.x, lg.kneeS.y, legRMid + outline, lg.pawS.x, lg.pawS.y, legRPaw + outline, W);
    }

    // Plush torso outline
    const tR = skin.species === 'bear' ? 9.5 : 8.4;
    drawCapsule(ctx, skel.pelvisS.x, skel.pelvisS.y, tR * s + outline, skel.midS.x, skel.midS.y, (tR + 0.8) * s + outline, W);
    drawCapsule(ctx, skel.midS.x, skel.midS.y, (tR + 0.8) * s + outline, skel.chestS.x, skel.chestS.y, tR * s + outline, W);
    drawCapsule(ctx, skel.chestS.x, skel.chestS.y, (tR - 0.5) * s + outline, skel.neckS.x, skel.neckS.y, 7.6 * s + outline, W);

    // Ears outline
    drawEarShape(ctx, skel.earL, earType, s, outline, W);
    drawEarShape(ctx, skel.earR, earType, s, outline, W);

    // Head outline (matches plush cheek silhouette!)
    ctx.save();
    ctx.translate(skel.headS.x, skel.headS.y);
    ctx.rotate(headAngle);
    tracePlushHeadPath(ctx, headRx + outline, headRy + outline);
    ctx.fillStyle = W;
    ctx.fill();
    ctx.restore();

    // Santa hat sticker outline
    if (skin.accessory === 'santa') {
      drawSantaHat(ctx, skel, s, headAngle, outline, true);
    }
  }

  // ==================== PASS 2: DEPTH-SORTED SEAMLESS PLUSH BODY ====================
  const drawList = [];

  // 1. Tail (single continuous smooth spline!)
  const tailAvgDepth =
    skel.tailPointsS.reduce((acc, p) => acc + p.depth, 0) / skel.tailPointsS.length;
  drawList.push({
    depth: tailAvgDepth,
    draw: () => {
      if (tailType === 'puff' || tailType === 'stub') {
        const tip = skel.tailPointsS[skel.tailPointsS.length - 1];
        ctx.beginPath();
        ctx.arc(tip.x, tip.y, (tailType === 'puff' ? 5.6 : 4.2) * s, 0, Math.PI * 2);
        ctx.fillStyle = tailType === 'puff' ? skin.belly : skin.coatDark;
        ctx.fill();
        return;
      }

      let baseCol = skin.coat;
      let tipCol = null;
      let tipStart = 0.78;
      let rings = null;
      if (skin.pattern === 'siamese') baseCol = skin.stripe;
      if (skin.pattern === 'fox') {
        tipCol = skin.belly;
        tipStart = 0.56;
      }
      if (skin.pattern === 'spotted') baseCol = skin.stripe;
      if (skin.pattern === 'calico') {
        baseCol = skin.stripe;
        tipCol = skin.patchDark;
      }
      if (skin.pattern === 'tuxedo') tipCol = skin.belly;

      if (skin.pattern === 'tabby' && skin.stripe) {
        tipCol = skin.stripe;
        tipStart = 0.9;
        rings = {
          color: skin.coatDark,
          marks: [
            { at: 0.54, width: 1.4 * s },
            { at: 0.71, width: 1.7 * s },
          ],
        };
      }

      drawTaperedSpline(ctx, skel.tailPointsS, tailRadii, baseCol, tipCol, tipStart, rings);
    },
  });

  // 2. Legs (soft depth shading on far legs, ZERO harsh outline seams!)
  for (const k of ['BL', 'BR', 'FL', 'FR']) {
    const lg = skel.legs[k];
    const legDepth = (lg.hipS.depth + lg.kneeS.depth + lg.pawS.depth) / 3;
    const isFar = lg.hipS.depth < skel.midS.depth - 1.2;

    drawList.push({
      depth: legDepth,
      draw: () => {
        let col = isFar ? skin.coatDark : skin.coat;
        if (skin.pattern === 'calico' && (k === 'FL' || k === 'BR')) col = skin.stripe;
        if (skin.pattern === 'fox') col = isFar ? skin.coatDark : skin.coat;

        drawCapsule(ctx, lg.hipS.x, lg.hipS.y, legRTop, lg.kneeS.x, lg.kneeS.y, legRMid, col);
        drawCapsule(ctx, lg.kneeS.x, lg.kneeS.y, legRMid, lg.pawS.x, lg.pawS.y, legRPaw, col);

        // Soft paw sock / mitten
        if (skin.pawTip && skin.pawTip !== skin.coat) {
          drawCapsule(
            ctx,
            lerp(lg.kneeS.x, lg.pawS.x, 0.55),
            lerp(lg.kneeS.y, lg.pawS.y, 0.55),
            legRMid * 0.96,
            lg.pawS.x,
            lg.pawS.y,
            legRPaw * 0.98,
            skin.pawTip
          );
        }

        // Subtle soft shadow under far paw/leg for depth clarity on solid black coats
        if (!isFar && skin.pattern === 'solid') {
          ctx.beginPath();
          ctx.arc(lg.pawS.x, lg.pawS.y - 0.8 * s, legRPaw * 0.45, 0, Math.PI * 2);
          ctx.fillStyle = 'rgba(255,255,255,0.06)';
          ctx.fill();
        }
      },
    });
  }

  // 3. Plush Torso + Coat Patterns + Collar/Bowtie
  const headDepth = skel.headS.depth + 0.5;
  const torsoDepth = (skel.pelvisS.depth + skel.midS.depth + skel.chestS.depth) / 3;
  drawList.push({
    depth: torsoDepth,
    draw: () => {
      const tR = skin.species === 'bear' ? 9.5 : 8.4;

      // Soft vertical 3D body gradient
      const bodyGrad = ctx.createLinearGradient(
        skel.midS.x,
        skel.midS.y - 12 * s,
        skel.midS.x,
        skel.midS.y + 12 * s
      );
      bodyGrad.addColorStop(0, skin.coatLight);
      bodyGrad.addColorStop(0.45, skin.coat);
      bodyGrad.addColorStop(1, skin.coatDark);

      drawCapsule(ctx, skel.pelvisS.x, skel.pelvisS.y, tR * s, skel.midS.x, skel.midS.y, (tR + 0.8) * s, bodyGrad);
      drawCapsule(ctx, skel.midS.x, skel.midS.y, (tR + 0.8) * s, skel.chestS.x, skel.chestS.y, tR * s, bodyGrad);
      drawCapsule(ctx, skel.chestS.x, skel.chestS.y, (tR - 0.5) * s, skel.neckS.x, skel.neckS.y, 7.6 * s, bodyGrad);

      // Pattern markings
      if (skin.pattern === 'tabby' && skin.stripe) {
        drawBackStripes(ctx, skel, tR, s, skin.stripe);
      } else if (skin.pattern === 'tuxedo' || skin.pattern === 'fox') {
        // Fluffy cream/white chest bib & belly
        drawChestPatch(ctx, skel, tR, s, skin.belly, 1.5, 1.05);
      } else if (skin.pattern === 'calico') {
        ctx.beginPath();
        ctx.ellipse(skel.pelvisS.x + 1.5 * s, skel.pelvisS.y - 2.4 * s, 6.2 * s, 5.0 * s, -0.3, 0, Math.PI * 2);
        ctx.fillStyle = skin.stripe;
        ctx.fill();
        ctx.beginPath();
        ctx.ellipse(skel.midS.x + 2.2 * s, skel.midS.y - 3.6 * s, 4.6 * s, 3.8 * s, 0.4, 0, Math.PI * 2);
        ctx.fillStyle = skin.patchDark || '#5a3d2b';
        ctx.fill();
      } else if (skin.pattern === 'spotted' && skin.stripe) {
        ctx.beginPath();
        ctx.ellipse(skel.pelvisS.x + 1.0 * s, skel.pelvisS.y - 2.5 * s, 6.4 * s, 5.2 * s, -0.25, 0, Math.PI * 2);
        ctx.fillStyle = skin.stripe;
        ctx.fill();
      } else if (skin.species === 'bear') {
        // Cozy teddy tummy patch
        ctx.globalAlpha = 0.45;
        drawChestPatch(ctx, skel, tR, s, skin.belly, 0.75, 0.75);
        ctx.globalAlpha = 1;
      }

      if (skin.accessory === 'bowtie' || skin.accessory === 'bell' || skin.accessory === 'collar') {
        drawCollar(ctx, skel, skin, s);
      }
    },
  });
  if (skin.accessory === 'bowtie' || skin.accessory === 'bell') {
    // Over the body and legs but under the chin while the chest faces the viewer, behind the body once the pet turns away
    const inFront = project(chestFrame(skel).front, 0, 0, 1).depth > 0;
    const nearest = Math.max(...drawList.map((part) => part.depth));
    drawList.push({
      depth: inFront ? Math.min(nearest + 0.01, headDepth - 0.01) : torsoDepth - 0.01,
      draw: () => drawCollarCharm(ctx, skel, skin, s),
    });
  }

  // 4. Ears
  const drawSingleEar = (ear, isLeft) => {
    let earCol = skin.coat;
    if (skin.pattern === 'siamese') earCol = skin.stripe;
    else if (skin.pattern === 'spotted') earCol = skin.stripe;
    else if (skin.pattern === 'calico') earCol = isLeft ? skin.stripe : skin.coat;
    else if (skin.pattern === 'fox') earCol = skin.coat;

    drawEarShape(ctx, ear, earType, s, 0, earCol);

    // Fox dark ear tips (clipped cleanly inside the ear apex)
    if (skin.pattern === 'fox' && earType === 'fox') {
      const mx = (ear.b1S.x + ear.b2S.x) * 0.5;
      const my = (ear.b1S.y + ear.b2S.y) * 0.5;
      const tipTri = {
        b1S: { x: lerp(ear.b1S.x, ear.tipS.x, 0.58), y: lerp(ear.b1S.y, ear.tipS.y, 0.58) },
        b2S: { x: lerp(ear.b2S.x, ear.tipS.x, 0.58), y: lerp(ear.b2S.y, ear.tipS.y, 0.58) },
        tipS: { x: lerp(mx, ear.tipS.x, 0.98), y: lerp(my, ear.tipS.y, 0.98) },
      };
      drawEarShape(ctx, tipTri, 'cat', s * 0.5, 0, skin.stripe);
    }

    // Soft inner ear
    if (skel.faceTowardCam > -0.15 && earType !== 'floppy') {
      if (earType === 'bear') {
        ctx.beginPath();
        ctx.arc(ear.tipS.x, ear.tipS.y + 0.5 * s, 2.5 * s, 0, Math.PI * 2);
        ctx.fillStyle = skin.earInner;
        ctx.fill();
      } else {
        const mx = (ear.b1S.x + ear.b2S.x) * 0.5;
        const my = (ear.b1S.y + ear.b2S.y) * 0.5;
        const innerEar = {
          b1S: { x: lerp(ear.b1S.x, ear.b2S.x, 0.25), y: lerp(ear.b1S.y, ear.b2S.y, 0.25) },
          b2S: { x: lerp(ear.b1S.x, ear.b2S.x, 0.75), y: lerp(ear.b1S.y, ear.b2S.y, 0.75) },
          tipS: { x: lerp(mx, ear.tipS.x, 0.68), y: lerp(my, ear.tipS.y, 0.68) },
        };
        drawEarShape(ctx, innerEar, earType, s * 0.65, 0, skin.earInner);
      }
    }
  };

  drawList.push({
    depth: (skel.earL.b1S.depth + skel.earL.tipS.depth) * 0.5 + (earType === 'floppy' ? 1.8 : -0.3),
    draw: () => drawSingleEar(skel.earL, true),
  });
  drawList.push({
    depth: (skel.earR.b1S.depth + skel.earR.tipS.depth) * 0.5 + (earType === 'floppy' ? 1.8 : -0.3),
    draw: () => drawSingleEar(skel.earR, false),
  });

  // 5. Kawaii Plush Head + Clipped Facial Markings + Perspective-Foreshortened Eyes + Accessories
  drawList.push({
    depth: headDepth,
    draw: () => {
      // Base sculpted head silhouette
      ctx.save();
      ctx.translate(skel.headS.x, skel.headS.y);
      ctx.rotate(headAngle);

      const hGrad = ctx.createRadialGradient(-2.5 * s, -3.8 * s, 1.5 * s, 0, 0, headRx * 1.2);
      hGrad.addColorStop(0, skin.coatLight);
      hGrad.addColorStop(0.55, skin.coat);
      hGrad.addColorStop(1, skin.coatDark);

      tracePlushHeadPath(ctx, headRx, headRy);
      ctx.fillStyle = hGrad;
      ctx.fill();

      // Clipped interior head coat markings (in head-local space)
      ctx.save();
      tracePlushHeadPath(ctx, headRx, headRy);
      ctx.clip();

      if (skin.pattern === 'calico') {
        ctx.beginPath();
        ctx.ellipse(-5.8 * s, -5.0 * s, 7.6 * s, 6.4 * s, 0.25, 0, Math.PI * 2);
        ctx.fillStyle = skin.stripe;
        ctx.fill();
        ctx.beginPath();
        ctx.ellipse(6.5 * s, -4.8 * s, 6.2 * s, 5.4 * s, -0.2, 0, Math.PI * 2);
        ctx.fillStyle = skin.patchDark || '#5a3d2b';
        ctx.fill();
      } else if (skin.pattern === 'spotted' && skin.stripe) {
        ctx.beginPath();
        ctx.ellipse(4.8 * s, -1.2 * s, 5.6 * s, 5.4 * s, 0.2, 0, Math.PI * 2);
        ctx.fillStyle = skin.stripe;
        ctx.fill();
      } else if (skin.pattern === 'fox') {
        ctx.beginPath();
        ctx.ellipse(0, 6.2 * s, headRx * 1.05, 6.2 * s, 0, 0, Math.PI * 2);
        ctx.fillStyle = skin.belly;
        ctx.fill();
      }
      ctx.restore();
      ctx.restore();

      // Front face features — STRICTLY CLIPPED inside the plush head contour so eyes NEVER pop outside!
      const isDizzy = pose.eyeMood === 'dizzy';
      if (skel.faceTowardCam > (isDizzy ? -0.45 : -0.28)) {
        const faceAlpha = isDizzy
          ? clamp((skel.faceTowardCam + 0.45) / 0.25, 0.75, 1)
          : clamp((skel.faceTowardCam + 0.28) / 0.34, 0, 1);
        ctx.save();
        ctx.translate(skel.headS.x, skel.headS.y);
        ctx.rotate(headAngle);
        tracePlushHeadPath(ctx, headRx * 0.96, headRy * 0.96);
        ctx.clip();
        ctx.rotate(-headAngle);
        ctx.translate(-skel.headS.x, -skel.headS.y);
        ctx.globalAlpha = faceAlpha;

        // Species face masks / muzzles
        if (skin.pattern === 'siamese') {
          ctx.beginPath();
          ctx.ellipse(skel.noseS.x, skel.noseS.y - 1.5 * s, 7.6 * s, 5.8 * s, 0, 0, Math.PI * 2);
          ctx.fillStyle = skin.stripe;
          ctx.fill();
        } else if (skin.pattern === 'tuxedo') {
          ctx.beginPath();
          ctx.ellipse(skel.noseS.x, skel.noseS.y + 0.9 * s, 5.4 * s, 3.8 * s, 0, 0, Math.PI * 2);
          ctx.fillStyle = skin.belly;
          ctx.fill();
          ctx.beginPath();
          ctx.moveTo(skel.noseS.x - 2.1 * s, skel.noseS.y - 0.4 * s);
          ctx.lineTo(skel.foreheadS.x, skel.foreheadS.y + 1.0 * s);
          ctx.lineTo(skel.noseS.x + 2.1 * s, skel.noseS.y - 0.4 * s);
          ctx.closePath();
          ctx.fillStyle = skin.belly;
          ctx.fill();
        } else if (skin.species === 'bear' || skin.pattern === 'fox') {
          ctx.beginPath();
          ctx.ellipse(skel.noseS.x, skel.noseS.y + 0.8 * s, 5.0 * s, 3.6 * s, 0, 0, Math.PI * 2);
          ctx.fillStyle = skin.belly;
          ctx.fill();
        }

        // Tabby soft forehead stripes
        if (skin.pattern === 'tabby' && skin.stripe) {
          ctx.strokeStyle = skin.stripe;
          ctx.lineWidth = 1.65 * s;
          ctx.lineCap = 'round';
          for (const offset of [-2.8, 0, 2.8]) {
            const fx = skel.foreheadS.x + offset * s * 0.85;
            const fy = skel.foreheadS.y + Math.abs(offset) * 0.16 * s;
            ctx.beginPath();
            ctx.moveTo(fx, fy - 2.0 * s);
            ctx.lineTo(fx + (skel.noseS.x - skel.foreheadS.x) * 0.18, fy + 2.0 * s);
            ctx.stroke();
          }
        }

        // Perspective-foreshortened kawaii eyes (far eye narrows smoothly & hides behind cheek!)
        const gazeX = clamp(skel.headFwdDir.x * 0.65, -0.65, 0.65);
        const spinT = pose.fx.time || 0;
        drawKawaiiEye(ctx, skel.eyeLS, pose.eyeOpenL, pose.eyeMood, skin, s, skel.eyeLFacing, gazeX, spinT);
        drawKawaiiEye(ctx, skel.eyeRS, pose.eyeOpenR, pose.eyeMood, skin, s, skel.eyeRFacing, gazeX, spinT);

        // Delicate nose (only when front face is visible, respects showNose toggle)
        if (skin.showNose !== false && skin.nose && skel.faceTowardCam > 0.02) {
          const nw = skin.species === 'bear' || skin.species === 'dog' ? 2.0 * s : 1.35 * s;
          ctx.beginPath();
          ctx.ellipse(skel.noseS.x, skel.noseS.y, nw, nw * 0.72, 0, 0, Math.PI * 2);
          ctx.fillStyle = skin.nose;
          ctx.fill();
        }

        // Open mouth when meowing / yawning!
        if (pose.mouthOpen > 0.14 && skel.faceTowardCam > -0.05) {
          ctx.beginPath();
          ctx.ellipse(
            skel.mouthS.x,
            skel.mouthS.y + 0.6 * s,
            2.0 * s * (0.65 + pose.mouthOpen * 0.45),
            2.5 * s * pose.mouthOpen,
            0,
            0,
            Math.PI * 2
          );
          ctx.fillStyle = '#e05372';
          ctx.fill();
        }

        ctx.restore();
      }

      // Santa hat
      if (skin.accessory === 'santa') {
        drawSantaHat(ctx, skel, s, headAngle, 0, false);
      }
    },
  });

  // Painter's algorithm sort
  drawList.sort((a, b) => a.depth - b.depth);
  for (const item of drawList) item.draw();

  // ==================== PASS 3: LAYERED FX ====================
  if (showFx) {
    renderCatFx(ctx, pose, skel, skin);
  }

  ctx.restore();
  return skel;
}

function drawKawaiiEye(ctx, pt, openAmount, mood, skin, s, eyeFacing = 1, gazeX = 0, timeSec = 0) {
  // For dizzy vertigo eyes, keep eyes clearly visible even when upside down!
  const effFacing = mood === 'dizzy' ? Math.max(eyeFacing, 0.42) : eyeFacing;
  if (effFacing <= 0.10) return;

  // Spherical foreshortening: eyes narrow organically as they turn toward the cheek edge
  const foreshortenX = clamp(Math.pow(effFacing, 0.62), 0.32, 1.0);
  const alphaFade = mood === 'dizzy' ? 1 : clamp((effFacing - 0.10) / 0.18, 0, 1);
  const er = 2.85 * s * (skin.eyeSize || 1.0);
  const pScale = skin.pupilSize || 1.0;

  ctx.save();
  ctx.globalAlpha *= alphaFade;

  // Animated hypnotic vertigo spiral eyes (crisp distinct loops that NEVER blob at desktop size!)
  if (mood === 'dizzy') {
    const spiralR = er * 1.18;
    const isDarkCoat = ['#18181c', '#1d1e24', '#171424', '#48349e'].includes(skin.coat);
    const bgCol = isDarkCoat ? '#111114' : '#fffdf7';
    const spiralCol = isDarkCoat ? (skin.eyeIris || '#f3c638') : '#1c140e';
    const spinOffset = timeSec * 6.5;

    // Clean contrasting circular eye disk so spiral gaps stay razor-sharp even at 1.0x desktop scale
    ctx.beginPath();
    ctx.ellipse(pt.x, pt.y, spiralR * 1.04 * foreshortenX, spiralR * 1.04, 0, 0, Math.PI * 2);
    ctx.fillStyle = bgCol;
    ctx.fill();

    ctx.strokeStyle = spiralCol;
    ctx.lineWidth = Math.max(0.85, 0.88 * s);
    ctx.lineCap = 'round';
    ctx.beginPath();
    const maxAngle = Math.PI * 3.6; // 1.8 wide, unmistakable hypnotic turns
    for (let a = 0; a <= maxAngle; a += 0.22) {
      const r = (a / maxAngle) * spiralR * 0.92;
      const px = pt.x + Math.cos(a + spinOffset) * r * foreshortenX;
      const py = pt.y + Math.sin(a + spinOffset) * r;
      if (a === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
    ctx.restore();
    return;
  }

  // Happy squinted ^ ^ or Peaceful sleepy - -
  if (openAmount < 0.2 || mood === 'sleep') {
    ctx.strokeStyle = skin.eyeStyle === 'ring' ? skin.eyeIris : '#241811';
    ctx.lineWidth = 1.8 * s;
    ctx.lineCap = 'round';
    ctx.beginPath();
    if (mood === 'happy') {
      ctx.ellipse(pt.x, pt.y + 0.9 * s, er * 0.78 * foreshortenX, er * 0.68, 0, Math.PI * 1.15, Math.PI * 1.85);
    } else {
      ctx.ellipse(pt.x, pt.y - 0.5 * s, er * 0.78 * foreshortenX, er * 0.65, 0, Math.PI * 0.15, Math.PI * 0.85);
    }
    ctx.stroke();
    ctx.restore();
    return;
  }

  const ry = er * (mood === 'wide' ? 1.15 : 1.04) * openAmount;
  const rx = er * (mood === 'wide' ? 1.04 : 0.94) * foreshortenX;
  const pupilShiftX = gazeX * rx * 0.22;

  if (skin.eyeStyle === 'ring') {
    // Sleek glowing golden/emerald ring eye (like Midnight & Smoke in ref_reactions.png!)
    ctx.beginPath();
    ctx.ellipse(pt.x, pt.y, rx, ry, 0, 0, Math.PI * 2);
    ctx.fillStyle = skin.eyeIris;
    ctx.fill();

    ctx.beginPath();
    ctx.ellipse(
      pt.x + pupilShiftX,
      pt.y,
      rx * clamp(0.64 * pScale, 0.28, 0.84),
      ry * clamp(0.68 * pScale, 0.28, 0.86),
      0,
      0,
      Math.PI * 2
    );
    ctx.fillStyle = skin.eyePupil;
    ctx.fill();

    // Crisp specular catchlight
    ctx.beginPath();
    ctx.arc(pt.x - rx * 0.26 + pupilShiftX * 0.4, pt.y - ry * 0.28, Math.max(0.7, 0.85 * s), 0, Math.PI * 2);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
  } else {
    // Soulful glossy vinyl figurine eye with soft colored iris + large expressive dark pupil + bright catchlight
    ctx.beginPath();
    ctx.ellipse(pt.x, pt.y, rx, ry, 0, 0, Math.PI * 2);
    ctx.fillStyle = skin.eyeIris;
    ctx.fill();

    const isDarkIris = ['#24160c', '#231b1c', '#1e140d', '#291a10', '#18181b'].includes(skin.eyeIris);
    if (!isDarkIris) {
      ctx.beginPath();
      ctx.ellipse(
        pt.x + pupilShiftX,
        pt.y,
        rx * clamp(0.60 * pScale, 0.28, 0.84),
        ry * clamp(0.64 * pScale, 0.28, 0.86),
        0,
        0,
        Math.PI * 2
      );
      ctx.fillStyle = skin.eyePupil;
      ctx.fill();
    }

    // Primary bright specular catchlight
    ctx.beginPath();
    ctx.ellipse(
      pt.x - rx * 0.28 + pupilShiftX * 0.35,
      pt.y - ry * 0.3,
      Math.max(0.75, 1.0 * s * Math.max(0.6, foreshortenX)),
      Math.max(0.75, 1.0 * s),
      0,
      0,
      Math.PI * 2
    );
    ctx.fillStyle = '#ffffff';
    ctx.fill();

    // Tiny lower sparkle
    ctx.beginPath();
    ctx.arc(pt.x + rx * 0.24, pt.y + ry * 0.28, Math.max(0.4, 0.46 * s), 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(255,255,255,0.7)';
    ctx.fill();
  }

  ctx.restore();
}

const COLLAR_UP = 4.2; // how far up the neck it sits
const COLLAR_R = 7.7;

/** The strap runs round the neck; only the half facing the viewer is drawn. */
function drawCollar(ctx, skel, skin, s) {
  const { neck, front, side } = chestFrame(skel);
  const center = along3(skel.chestW, neck, COLLAR_UP);
  const facing = Math.atan2(project(side, 0, 0, 1).depth, project(front, 0, 0, 1).depth);
  ctx.fillStyle = skin.accessoryColor || '#d93232';
  fillStripe(ctx, (u, edge) => {
    const a = facing + (u - 0.5) * Math.PI;
    const onNeck = along3(along3(center, front, Math.cos(a) * COLLAR_R), side, Math.sin(a) * COLLAR_R);
    return project(along3(onNeck, neck, edge * 1.35), skel.originX, skel.originY, s);
  });
}

/** The bell or bow at the front of the collar. */
function drawCollarCharm(ctx, skel, skin, s) {
  const { neck, front, side } = chestFrame(skel);
  const at = along3(along3(skel.chestW, neck, COLLAR_UP), front, COLLAR_R + 0.6);
  const place = (across, up) => project(along3(along3(at, side, across), neck, up), skel.originX, skel.originY, s);
  const middle = place(0, 0);
  // Curled up with the head tucked down over it: leave it out, or its ends would peek out beside the cheek
  const tuck = along3(skel.headW, skel.chestW, -1);
  if (Math.hypot(tuck.x, tuck.y, tuck.z) < 7) return;

  if (skin.accessory === 'bowtie') {
    ctx.fillStyle = ctx.strokeStyle = skin.accessoryColor || '#d93232';
    ctx.lineJoin = 'round';
    ctx.lineWidth = 0.8 * s;
    for (const dir of [-1, 1]) {
      const top = place(dir * 4.5, 2.5);
      const bottom = place(dir * 4.5, -2.5);
      ctx.beginPath();
      ctx.moveTo(middle.x, middle.y);
      ctx.lineTo(top.x, top.y);
      ctx.lineTo(bottom.x, bottom.y);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
    }
    ctx.beginPath();
    ctx.arc(middle.x, middle.y, 1.9 * s, 0, Math.PI * 2);
    ctx.fillStyle = '#ff6b6b';
    ctx.fill();
  } else {
    const bell = place(0, -1.6);
    ctx.beginPath();
    ctx.arc(bell.x, bell.y, 2.7 * s, 0, Math.PI * 2);
    ctx.fillStyle = '#e5e7eb';
    ctx.fill();
    ctx.beginPath();
    ctx.arc(bell.x - 0.7 * s, bell.y - 0.7 * s, 0.9 * s, 0, Math.PI * 2);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
  }
}

function drawSantaHat(ctx, skel, s, headAngle, outline, isOutlinePass) {
  ctx.save();
  ctx.translate(skel.crownS.x, skel.crownS.y + 1.5 * s);
  ctx.rotate(headAngle - 0.14);

  const red = isOutlinePass ? '#ffffff' : '#d92d2d';
  const white = '#ffffff';

  // Red cone flopping over to the right
  ctx.beginPath();
  ctx.moveTo(-8.5 * s, 1.5 * s);
  ctx.quadraticCurveTo(-2 * s, -12.5 * s, 11.5 * s, -5.0 * s);
  ctx.quadraticCurveTo(4 * s, -2.5 * s, 7.5 * s, 1.5 * s);
  ctx.closePath();
  ctx.fillStyle = red;
  ctx.fill();
  if (isOutlinePass) {
    ctx.lineJoin = 'round';
    ctx.lineWidth = outline * 2.1;
    ctx.strokeStyle = white;
    ctx.stroke();
  }

  // Fluffy brim & pom-pom (subtle warm snow tint + soft shading so it stands out inside white sticker rim)
  const trimCol = isOutlinePass ? '#ffffff' : '#f4f2ec';
  drawCapsule(ctx, -8.2 * s, 1.6 * s, 2.8 * s + outline, 7.6 * s, 1.6 * s, 2.8 * s + outline, trimCol);
  if (!isOutlinePass) {
    ctx.strokeStyle = 'rgba(0, 0, 0, 0.14)';
    ctx.lineWidth = 0.85 * s;
    ctx.stroke();
  }

  ctx.beginPath();
  ctx.arc(11.8 * s, -4.6 * s, 3.0 * s + outline, 0, Math.PI * 2);
  ctx.fillStyle = trimCol;
  ctx.fill();
  if (!isOutlinePass) {
    ctx.strokeStyle = 'rgba(0, 0, 0, 0.14)';
    ctx.lineWidth = 0.85 * s;
    ctx.stroke();
  }

  ctx.restore();
}

function renderCatFx(ctx, pose, skel, skin) {
  const s = skel.scale;
  const t = pose.fx.time || 0;

  // Floating Zz particles when sleeping
  if (pose.fx.zzz > 0.05) {
    ctx.save();
    const fontSize = Math.max(12, Math.round(13.5 * s));
    ctx.font = `800 ${fontSize}px Figtree, sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    for (let i = 0; i < 3; i++) {
      const phase = ((t * 0.42 + i / 3) % 1);
      const alpha = Math.sin(phase * Math.PI) * pose.fx.zzz;
      const zx = skel.headS.x + (10 + phase * 14 + Math.sin(phase * 6) * 3) * s;
      const zy = skel.headS.y - (11 + phase * 28) * s;
      const sc = 0.7 + phase * 0.62;
      ctx.save();
      ctx.translate(zx, zy);
      ctx.scale(sc, sc);
      ctx.globalAlpha = clamp(alpha * 1.15, 0, 1);
      ctx.lineWidth = Math.max(3, 3.2 * s);
      ctx.lineJoin = 'round';
      ctx.strokeStyle = '#ffffff';
      ctx.strokeText(i === 1 ? 'z' : 'Z', 0, 0);
      ctx.fillStyle = '#524f47';
      ctx.fillText(i === 1 ? 'z' : 'Z', 0, 0);
      ctx.restore();
    }
    ctx.restore();
  }

  // Comic voice speech bubble ("MEOW!", "YIP!", "WOOF!", "GRR!", "SQUEAK!")
  if (pose.fx.meow > 0.05) {
    const wordMap = {
      cat: 'MEOW!',
      fox: 'YIP!',
      bunny: 'SQUEAK!',
      dog: 'WOOF!',
      bear: 'GRR!',
    };
    const word = wordMap[skin.voice || 'cat'] || 'MEOW!';

    ctx.save();
    const pop = Math.min(1, pose.fx.meow * 1.3);
    const bx = skel.headS.x + 22 * s;
    const by = skel.headS.y - 30 * s;
    ctx.translate(bx, by);
    ctx.scale(pop, pop);
    ctx.globalAlpha = clamp(pose.fx.meow, 0, 1);

    const w = Math.max(64, (word.length * 9 + 18) * s);
    const h = Math.max(26, 24 * s);
    ctx.fillStyle = '#ffffff';
    ctx.strokeStyle = '#1e1d1a';
    ctx.lineWidth = Math.max(1.7, 1.9 * s);
    ctx.beginPath();
    ctx.ellipse(0, 0, w * 0.5, h * 0.5, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Cute thought dots leading down to cat
    ctx.beginPath();
    ctx.arc(-11 * s, h * 0.5 + 4 * s, 2.8 * s, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(-15 * s, h * 0.5 + 9.5 * s, 1.8 * s, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = '#1e1d1a';
    ctx.font = `800 ${Math.max(11.5, Math.round(12 * s))}px Figtree, sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(word, 0, 0.5);
    ctx.restore();
  }

  // 5 orbiting golden dizzy stars above the upturned belly/head (Spin and fall)
  if (pose.fx.dizzy > 0.05) {
    ctx.save();
    ctx.globalAlpha = pose.fx.dizzy;
    const cx = (skel.headS.x + skel.midS.x) * 0.5;
    const cy = Math.min(skel.headS.y, skel.midS.y) - 22 * s;
    for (let i = 0; i < 5; i++) {
      const ang = t * 3.8 + (i * Math.PI * 2) / 5;
      const sx = cx + Math.cos(ang) * 20 * s;
      const sy = cy + Math.sin(ang) * 7.5 * s;
      drawStar(ctx, sx, sy, (3.6 + (i % 2) * 1.1) * s, '#f3c436', '#ffffff', 1.35 * s);
    }
    ctx.restore();
  }

  // Gentle shake: floating golden hearts + warm vibration arcs!
  if (pose.fx.purr > 0.05) {
    ctx.save();
    ctx.globalAlpha = pose.fx.purr * 0.92;
    // Motion arcs on both sides
    ctx.strokeStyle = 'rgba(130, 125, 115, 0.65)';
    ctx.lineWidth = 1.6 * s;
    ctx.lineCap = 'round';
    for (const side of [-1, 1]) {
      for (const rOff of [17, 21]) {
        ctx.beginPath();
        ctx.arc(
          skel.midS.x + side * rOff * s,
          skel.midS.y,
          7 * s,
          side > 0 ? -0.55 : Math.PI - 0.55,
          side > 0 ? 0.55 : Math.PI + 0.55
        );
        ctx.stroke();
      }
    }
    // Floating hearts above head
    for (let i = 0; i < 2; i++) {
      const lift = ((t * 0.9 + i * 0.5) % 1) * 14 * s;
      const hx = skel.headS.x + (i === 0 ? -12 : 12) * s;
      const hy = skel.headS.y - 17 * s - lift;
      drawHeart(ctx, hx, hy, 4.2 * s, '#f3c436');
    }
    ctx.restore();
  }

  // Crisp radial paw tap impact ticks!
  const { swatL, swatR } = pose.fx;
  if (swatL > 0.05 || swatR > 0.05) {
    // One shared burst between the paws when both land together
    const l = skel.legs.FL.pawS;
    const r = skel.legs.FR.pawS;
    const w = swatR / (swatL + swatR);
    drawImpactTicks(ctx, { x: lerp(l.x, r.x, w), y: lerp(l.y, r.y, w) }, s, Math.max(swatL, swatR), skel.totalYaw);
  }
}

// Little motion ticks that burst out of the floor ahead of a landing paw and drift outward as they fade
function drawImpactTicks(ctx, pt, s, alpha, yaw) {
  const inner = (6.2 + (1 - alpha) * 3.2) * s;
  const outer = inner + (1.6 + alpha * 2.8) * s;
  ctx.save();
  ctx.globalAlpha = alpha * 0.85;
  ctx.strokeStyle = '#3a362f';
  ctx.lineWidth = 1.6 * s;
  ctx.lineCap = 'round';
  for (let i = -1; i <= 1; i++) {
    const dx = Math.cos(yaw + i * 0.62);
    const dy = Math.sin(yaw + i * 0.62) * 0.7; // flattened onto the floor plane
    ctx.beginPath();
    ctx.moveTo(pt.x + dx * inner, pt.y + dy * inner);
    ctx.lineTo(pt.x + dx * outer, pt.y + dy * outer);
    ctx.stroke();
  }
  ctx.restore();
}

function drawHeart(ctx, cx, cy, r, fill) {
  ctx.save();
  ctx.translate(cx, cy);
  ctx.beginPath();
  ctx.moveTo(0, r * 0.35);
  ctx.bezierCurveTo(-r, -r * 0.45, -r * 0.5, -r * 1.25, 0, -r * 0.45);
  ctx.bezierCurveTo(r * 0.5, -r * 1.25, r, -r * 0.45, 0, r * 0.35);
  ctx.closePath();
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.restore();
}

function drawStar(ctx, cx, cy, r, fill, stroke, strokeW) {
  ctx.beginPath();
  for (let i = 0; i < 10; i++) {
    const rad = i % 2 === 0 ? r : r * 0.44;
    const a = (i * Math.PI) / 5 - Math.PI / 2;
    const px = cx + Math.cos(a) * rad;
    const py = cy + Math.sin(a) * rad;
    if (i === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.closePath();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = strokeW;
  ctx.stroke();
  ctx.fillStyle = fill;
  ctx.fill();
}

/**
 * Dedicated ultra-smooth plush round fur-ball renderer for Scroll / Roll!
 * Eliminates capsule lumpiness and produces a genuinely round, silky-smooth 360° rolling ball
 * with rotating coat markings, tucked flush ears, curled inner tail, and subtle squash-bounce.
 */
function renderSmoothRollBall(ctx, pose, skin, skel, x, y, s, outline, stickerOutline) {
  const spinAngle = -pose.bodyPitch; // continuous forward/backward tumble angle
  // Flip visual spin direction cleanly when facing left so scrolling forward always rolls in facing direction
  const facingLeft = Math.cos(skel.totalYaw) < -0.15;
  const rot = facingLeft ? -spinAngle : spinAngle;

  const r = (skin.species === 'bear' ? 16.4 : 15.2) * s;
  const bounce = Math.abs(Math.sin(spinAngle * 2)) * 1.4 * s;
  const sqX = 1.03 - Math.abs(Math.sin(spinAngle * 2)) * 0.04;
  const sqY = 0.97 + Math.abs(Math.sin(spinAngle * 2)) * 0.04;
  const cx = x;
  const cy = y - r * 0.88 - bounce;

  const drawEarsOnRim = (isOutline) => {
    // Two cute tucked ears hugging the upper-front rim of the rolling ball
    const earCol = isOutline
      ? '#ffffff'
      : skin.pattern === 'siamese' || skin.pattern === 'spotted'
        ? skin.stripe
        : skin.coat;
    const pad = isOutline ? outline : 0;

    for (const offsetAng of [-0.42, -0.05]) {
      ctx.save();
      ctx.rotate(offsetAng);
      ctx.beginPath();
      if (skin.earType === 'bear') {
        ctx.arc(r * 0.88, -r * 0.12, 3.8 * s + pad, 0, Math.PI * 2);
      } else if (skin.earType === 'bunny') {
        ctx.ellipse(r * 0.72, -r * 0.56, 7.6 * s + pad, 3.0 * s + pad, -0.55, 0, Math.PI * 2);
      } else {
        // Sleek folded-back cat/fox ear smoothly merging into the ball curve
        ctx.moveTo(r * 0.62, -r * 0.62);
        ctx.quadraticCurveTo(r * 1.06 + pad * 0.5, -r * 0.58 - pad * 0.4, r * 1.08 + pad * 0.7, -r * 0.16);
        ctx.quadraticCurveTo(r * 0.92, r * 0.12, r * 0.68, -r * 0.12);
        ctx.closePath();
      }
      ctx.fillStyle = earCol;
      ctx.fill();
      if (isOutline) {
        ctx.lineJoin = 'round';
        ctx.lineWidth = outline * 2.0;
        ctx.strokeStyle = '#ffffff';
        ctx.stroke();
      }
      ctx.restore();
    }
  };

  ctx.save();
  ctx.translate(cx, cy);
  ctx.scale(sqX, sqY);

  // Pass 1: Unified white sticker silhouette (if enabled)
  if (stickerOutline) {
    ctx.save();
    ctx.rotate(rot);
    drawEarsOnRim(true);
    ctx.beginPath();
    ctx.arc(0, 0, r + outline, 0, Math.PI * 2);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
    ctx.restore();
  }

  // Pass 2: Smooth rotating plush fur ball!
  ctx.save();
  ctx.rotate(rot);

  // Ears smoothly tucked on the rim
  drawEarsOnRim(false);

  // Main round fur sphere
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, Math.PI * 2);
  ctx.fillStyle = skin.coat;
  ctx.fill();

  // Clipped interior markings & tucked swirl details (rotate cleanly WITH the ball!)
  ctx.save();
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, Math.PI * 2);
  ctx.clip();

  if (skin.pattern === 'tabby' && skin.stripe) {
    // The back stripes, curling in from the rim of the rolling ball
    ctx.fillStyle = skin.stripe;
    for (const ang of [-2.4, -1.75, -1.1, 2.35, 1.7]) {
      const [p0, p1, p2] = [[0, 1.05], [0.25, 0.55], [0.5, 0.28]].map(([turn, out]) => ({
        x: Math.cos(ang + turn) * r * out,
        y: Math.sin(ang + turn) * r * out,
      }));
      fillStripe(ctx, (u, edge) => {
        const v = 1 - u;
        const dx = v * (p1.x - p0.x) + u * (p2.x - p1.x);
        const dy = v * (p1.y - p0.y) + u * (p2.y - p1.y);
        const w = (edge * stripeHalfWidth(u) * s) / (Math.hypot(dx, dy) || 1);
        return {
          x: v * v * p0.x + 2 * v * u * p1.x + u * u * p2.x - dy * w,
          y: v * v * p0.y + 2 * v * u * p1.y + u * u * p2.y + dx * w,
        };
      });
    }
  } else if (skin.pattern === 'tuxedo' || skin.pattern === 'fox') {
    ctx.beginPath();
    ctx.arc(r * 0.22, r * 0.35, r * 0.62, 0, Math.PI * 2);
    ctx.fillStyle = skin.belly;
    ctx.fill();
  } else if (skin.pattern === 'calico') {
    ctx.beginPath();
    ctx.arc(-r * 0.45, -r * 0.3, r * 0.56, 0, Math.PI * 2);
    ctx.fillStyle = skin.stripe;
    ctx.fill();
    ctx.beginPath();
    ctx.arc(r * 0.3, -r * 0.45, r * 0.46, 0, Math.PI * 2);
    ctx.fillStyle = skin.patchDark || '#5a3d2b';
    ctx.fill();
  } else if (skin.pattern === 'siamese') {
    ctx.beginPath();
    ctx.arc(r * 0.42, r * 0.1, r * 0.46, 0, Math.PI * 2);
    ctx.fillStyle = skin.stripe;
    ctx.fill();
  } else if (skin.pattern === 'spotted' && skin.stripe) {
    ctx.beginPath();
    ctx.arc(-r * 0.35, -r * 0.25, r * 0.52, 0, Math.PI * 2);
    ctx.fillStyle = skin.stripe;
    ctx.fill();
  }

  // Subtle tucked inner tail spiral & curled paws accent (no peeking eye during scroll roll!)
  ctx.strokeStyle = skin.coat === '#18181c' || skin.coat === '#1d1e24'
    ? 'rgba(255, 255, 255, 0.12)'
    : 'rgba(0, 0, 0, 0.11)';
  ctx.lineWidth = 2.0 * s;
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.arc(0, 0, r * 0.56, 0.6, 2.75);
  ctx.stroke();

  ctx.restore();
  ctx.restore();

  // Stationary top-left 3D soft lighting sheen so the ball feels truly spherical & plush as it rotates!
  const sphereGrad = ctx.createRadialGradient(-r * 0.32, -r * 0.36, r * 0.1, 0, 0, r * 1.15);
  sphereGrad.addColorStop(0, 'rgba(255, 255, 255, 0.16)');
  sphereGrad.addColorStop(0.55, 'rgba(255, 255, 255, 0)');
  sphereGrad.addColorStop(1, 'rgba(0, 0, 0, 0.24)');
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, Math.PI * 2);
  ctx.fillStyle = sphereGrad;
  ctx.fill();

  ctx.restore();
}

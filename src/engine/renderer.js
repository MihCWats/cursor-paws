// Plush Organic HTML5 2D Canvas Renderer
// - Zero hard internal seam lines (seamless clay/vinyl figurine silhouette)
// - Smooth continuous tapered spline tails (cat, fluffy fox, puff bunny, stub bear, dog)
// - Multi-species ears (curved cat, tall fox, long bunny, round bear, floppy puppy)
// - Cute accessories (bowtie, bell collar, blue collar, Santa hat)
// - Optional white die-cut sticker outline + crisp reaction FX

import { buildSkeleton } from './skeleton.js';
import { lightenHex, mixHex } from './skins.js';
import { along3, clamp, cross3, dot3, lerp, lerp3, project, smoothstep, unit3, vec3, wrapAngle } from './math3d.js';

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
/** open narrows the shape down to nothing: used for the inside of an ear that turns away. */
function drawEarShape(ctx, ear, earType, s, expand, fillStyle, open = 1) {
  const { b1S, b2S, tipS } = ear;
  const mx = (b1S.x + b2S.x) * 0.5;
  const my = (b1S.y + b2S.y) * 0.5;

  if (earType === 'bear') {
    // A thick round disc that turns with the head, so it's slim from the side
    const { x, y, depth } = ear.faceS;
    const slim = Math.hypot(4.6 * depth, 3.3 * Math.hypot(x, y)) * s;
    ctx.beginPath();
    ctx.ellipse(tipS.x, tipS.y, slim + expand, 4.6 * s + expand, Math.atan2(y, x), 0, Math.PI * 2);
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
    ctx.ellipse(0, 0, len * 0.56 + expand, 3.6 * s * open + expand, 0, 0, Math.PI * 2);
    ctx.fillStyle = fillStyle;
    ctx.fill();
    ctx.restore();
    return;
  }

  if (earType === 'floppy') {
    // A flap that folds over at the top and hangs down: broad from the side, slim from the front
    const pts = [];
    const radii = [];
    const breadth = 5.2 * s; // how far apart b1 and b2 are when seen from the side
    for (let i = 0; i <= 8; i++) {
      const u = i / 8;
      const v = 1 - u;
      const dx = v * (ear.bendS.x - mx) + u * (tipS.x - ear.bendS.x);
      const dy = v * (ear.bendS.y - my) + u * (tipS.y - ear.bendS.y);
      const facing = Math.abs((b2S.x - b1S.x) * dy - (b2S.y - b1S.y) * dx) / ((Math.hypot(dx, dy) || 1) * breadth);
      const full = lerp(0.42, 1, smoothstep(0, 0.75, u));
      pts.push({
        x: v * v * mx + 2 * v * u * ear.bendS.x + u * u * tipS.x,
        y: v * v * my + 2 * v * u * ear.bendS.y + u * u * tipS.y,
      });
      radii.push(full * Math.hypot(4.3 * s * facing, 2.1 * s) + expand);
    }
    drawTaperedSpline(ctx, pts, radii, fillStyle);
    return;
  }

  // Sculpted curved cat / fox ear. Seen edge-on its base lines up with its tip, so it's kept at least this wide across.
  const tl = Math.hypot(tipS.x - mx, tipS.y - my) || 1;
  const ax = (tipS.x - mx) / tl;
  const ay = (tipS.y - my) / tl;
  const hx = (b2S.x - b1S.x) * 0.5;
  const hy = (b2S.y - b1S.y) * 0.5;
  const across = hy * ax - hx * ay;
  const minHalf = Math.max(0.01, 2.7 * s * open);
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
    ctx.lineWidth = 2.0 * s * open;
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
 * Fills a round patch of fur wrapped on a ball, so it turns with the pet and slides out of sight round the edge.
 * middle and across are unit vectors: where the patch sits, and which way it is wide. wide and tall say how far
 * it reaches, in radians. put(x, y) places a point of the unit ball, as seen from the front, on the canvas.
 */
function fillPatch(ctx, middle, across, wide, tall, put) {
  const over = cross3(across, middle);
  const steps = 48;
  const rim = [];
  for (let i = 0; i < steps; i++) {
    const a = (i / steps) * Math.PI * 2;
    const reach = 1 / Math.hypot(Math.cos(a) / wide, Math.sin(a) / tall);
    let p = along3(vec3(), middle, Math.cos(reach));
    p = along3(p, across, Math.sin(reach) * Math.cos(a));
    p = along3(p, over, Math.sin(reach) * Math.sin(a));
    rim.push(project(p, 0, 0, 1));
  }
  const inView = (i) => rim[(i + steps) % steps].depth > 0;
  const first = rim.findIndex((_, i) => inView(i) && !inView(i - 1));
  if (first < 0 && !inView(0)) return; // all of it is round the far side

  const lineTo = (x, y) => {
    const p = put(x, y);
    ctx.lineTo(p.x, p.y);
  };
  ctx.beginPath();
  let last = first;
  for (let i = Math.max(first, 0), n = 0; n < steps && inView(i); i++, n++) {
    last = i % steps;
    lineTo(rim[last].x, rim[last].y);
  }
  if (first >= 0) {
    // Close it along the edge of the ball, the short way round
    const from = Math.atan2(rim[last].y, rim[last].x);
    const turn = wrapAngle(Math.atan2(rim[first].y, rim[first].x) - from);
    for (let i = 0; i <= 12; i++) lineTo(Math.cos(from + (turn * i) / 12), Math.sin(from + (turn * i) / 12));
  }
  ctx.closePath();
  ctx.fill();
}

/**
 * The torso as a row of balls, close enough together to stand in for its shape. z is towards the viewer.
 * The neck is a little slimmer than it is drawn, so it doesn't poke through the head of a curled up pet.
 */
function torsoBalls(skel, tR, s) {
  const joints = [[skel.pelvisS, tR], [skel.midS, tR + 0.8], [skel.chestS, tR], [skel.neckS, 6.6]];
  const balls = [];
  joints.forEach(([to, toR], i) => {
    const [from, fromR] = joints[Math.max(0, i - 1)];
    for (const t of i ? [1 / 3, 2 / 3, 1] : [1]) {
      balls.push({
        x: lerp(from.x, to.x, t),
        y: lerp(from.y, to.y, t),
        z: lerp(from.depth, to.depth, t) * s,
        r: lerp(fromR, toR, t) * s,
      });
    }
  });
  return balls;
}

/**
 * Adds the outline of the part of a ball that is nearer to the viewer than the head, both taken as solid.
 * It grows and shrinks smoothly as the pet turns, so the body never jumps from behind the head to the front.
 * Returns whether there is such a part.
 */
function traceBallOverHead(ctx, ball, head) {
  const cos = Math.cos(head.angle);
  const sin = Math.sin(head.angle);
  const lead = (x, y) => {
    const dx = x - head.x;
    const dy = y - head.y;
    const m = ((dx * cos + dy * sin) / head.rx) ** 2 + ((dy * cos - dx * sin) / head.ry) ** 2;
    const skull = m < 1 ? Math.sqrt(1 - m) : 3 - 3 * Math.sqrt(m);
    return ball.z + Math.sqrt(Math.max(0, ball.r ** 2 - (x - ball.x) ** 2 - (y - ball.y) ** 2)) - head.z - head.ry * skull;
  };
  const gap = Math.hypot(ball.x - head.x, ball.y - head.y);
  if (gap > ball.r + head.rx || ball.z + ball.r < head.z) return false;

  // Start from the point where the ball stands out most, then feel outwards for the edge
  const ux = gap > 0.01 ? (ball.x - head.x) / gap : 0;
  const uy = gap > 0.01 ? (ball.y - head.y) / gap : 1;
  let best = 0;
  let at = null;
  for (let i = -6; i <= 6; i++) {
    const t = (i / 6.2) * ball.r;
    if (Math.abs(gap + t) > head.rx * 1.05) continue;
    const value = lead(ball.x + ux * t, ball.y + uy * t);
    if (value > best) {
      best = value;
      at = t;
    }
  }
  if (at === null) return false;
  const x = ball.x + ux * at;
  const y = ball.y + uy * at;
  for (let i = 0; i < 32; i++) {
    const a = (i / 32) * Math.PI * 2;
    const dx = Math.cos(a);
    const dy = Math.sin(a);
    const b = (x - ball.x) * dx + (y - ball.y) * dy;
    const rim = -b + Math.sqrt(Math.max(0, b * b + ball.r ** 2 - at * at));
    let near = 0;
    let far = rim;
    for (let k = 1; k <= 5; k++) {
      const t = (rim * k) / 5;
      if (lead(x + dx * t, y + dy * t) < 0) {
        far = t;
        break;
      }
      near = t;
    }
    for (let k = 0; k < 5 && far > near; k++) {
      const t = (near + far) / 2;
      if (lead(x + dx * t, y + dy * t) < 0) far = t;
      else near = t;
    }
    if (i) ctx.lineTo(x + dx * near, y + dy * near);
    else ctx.moveTo(x + dx * near, y + dy * near);
  }
  ctx.closePath();
  return true;
}

/**
 * Places things on the face. They keep their distances while the face is towards the viewer, then slide round the
 * cheek and out of sight as the head turns, so nothing has to fade out.
 */
function faceMap(skel, rx, ry, angle, s) {
  const FLAT = 0.78; // how close together the features stay, against a true ball
  const { front, up, side } = skel.headAxes;
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);

  /** The direction out of the head for a spot this far right and up on the face, seen from the front. */
  const toward = (right, above) => {
    const r = (right * s) / (rx * FLAT);
    const u = (above * s) / (ry * FLAT);
    const f = Math.sqrt(Math.max(0, 1 - r * r - u * u));
    return unit3(along3(along3(along3(vec3(), front, f), up, u), side, r));
  };
  /** Puts a point of the unit ball on the canvas, relative to the head and before the head's own tilt. */
  const put = (px, py) => {
    const rho = Math.hypot(px, py);
    const k = rho > 0.999 ? 1.2 : FLAT + (1 - FLAT) * Math.pow(rho, 16); // past the edge; the clip trims it
    return { x: (px * cos + py * sin) * rx * k, y: (py * cos - px * sin) * ry * k };
  };
  /** The same for a spot on the face. facing is 1 when it points at the viewer and below 0 once it is out of sight. */
  const at = (right, above) => {
    const p = project(toward(right, above), 0, 0, 1);
    const rim = 0.998 / (Math.hypot(p.x, p.y) || 1); // a spot never goes past the edge, only patches do
    const k = p.depth < 0 ? rim : Math.min(1, rim);
    const spot = put(p.x * k, p.y * k);
    return { x: spot.x, y: spot.y, facing: p.depth };
  };
  /**
   * The same for an eye: which is -1 for the left one and 1 for the right. The eye nearest the viewer stays back as
   * the head turns side on, so there is always room between it and the nose, and slides to the edge after that.
   */
  const eye = (which, right, above) => {
    const spot = at(which * right, above);
    const ahead = project(front, 0, 0, 1);
    const near = smoothstep(0.3, 0.8, which * project(side, 0, 0, 1).depth);
    const back = 2.9 * s * near * (1 - smoothstep(-0.05, 0.7, ahead.depth)) * smoothstep(-0.5, -0.2, ahead.depth);
    return {
      x: spot.x - (ahead.x * cos + ahead.y * sin) * back,
      y: spot.y - (ahead.y * cos - ahead.x * sin) * back,
      facing: spot.facing,
    };
  };
  /**
   * The same for the nose and mouth, which stand out from the face: they keep ahead of the eyes as the head turns and
   * end up on the edge, at the tip of the face, when it is seen from the side.
   */
  const snout = (right, above) => {
    const p = project(toward(right, above), 0, 0, 1);
    const k = 0.8 + 0.19 * (p.depth < 0 ? 1 : Math.hypot(p.x, p.y) ** 4);
    return { x: (p.x * cos + p.y * sin) * rx * k, y: (p.y * cos - p.x * sin) * ry * k, facing: p.depth };
  };
  /** Fills a patch of fur wrapped on the face; wide and tall as on the face, too. */
  const patch = (ctx, right, above, wide, tall) => {
    const middle = toward(right, above);
    fillPatch(ctx, middle, unit3(cross3(middle, up)), (wide * s) / (rx * FLAT), (tall * s) / (ry * FLAT), put);
  };
  /**
   * Fills a mark running down the face. spotAt(u, edge) says where it is, with u along it and edge 1 or -1 for its
   * sides, 0 for its middle. Only the stretch the viewer can see is drawn, up to the edge of the head.
   */
  const mark = (ctx, spotAt) => {
    const steps = 12;
    const facing = (u) => at(...spotAt(u, 0)).facing;
    let from = null;
    let to = null;
    let before = facing(0);
    if (before > 0) from = to = 0;
    for (let i = 1; i <= steps; i++) {
      const now = facing(i / steps);
      const edge = (i - 1 + before / (before - now)) / steps; // where it goes over the edge, if it does here
      if (now > 0) {
        if (from === null) from = edge;
        to = i / steps;
      } else if (before > 0) {
        to = edge;
      }
      before = now;
    }
    if (from !== null) fillStripe(ctx, (u, side) => at(...spotAt(lerp(from, to, u), side)));
  };
  return { at, eye, snout, patch, mark };
}

/** A line colour for closed eyes that shows on the fur around them. */
function closedEyeColor(skin) {
  const n = parseInt(skin.coat.slice(1, 7), 16);
  const light = (((n >> 16) & 255) * 0.3 + ((n >> 8) & 255) * 0.59 + (n & 255) * 0.11) / 255;
  return light < 0.28 ? lightenHex(skin.coat, 0.55) : '#241811';
}

/** A point on the round part of the torso around a joint. */
const onBody = (joint, r) => (x, y) => ({ x: joint.x + x * r, y: joint.y + y * r });

function drawChestPatch(ctx, skel, bodyR, s, color, wide, tall) {
  const { neck, front, side } = chestFrame(skel);
  ctx.fillStyle = color;
  fillPatch(ctx, unit3(along3(front, neck, 0.2)), side, wide, tall, onBody(skel.chestS, bodyR * s));
}

/** A coat patch on the back or flank, placed by how far it sits forward, up and to the right. */
function drawBodyPatch(ctx, skel, joint, r, color, [forward, upward, right], size) {
  const axis = unit3(along3(skel.midW, skel.pelvisW, -1));
  const back = along3(skel.backW, skel.midW, -1);
  const up = unit3(along3(back, axis, -dot3(back, axis)));
  const middle = unit3(along3(along3(along3(vec3(), axis, forward), up, upward), cross3(axis, up), right));
  // Shrinks as it turns away, so no thin rim of it is left lying across the body
  const seen = size * smoothstep(0.05, 0.5, project(middle, 0, 0, 1).depth);
  if (seen < 0.08) return;
  ctx.fillStyle = color;
  fillPatch(ctx, middle, unit3(cross3(middle, up)), seen, seen * 0.85, onBody(joint, r));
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

/** A round tail: the bunny's cotton ball or the bear's stub. */
function drawBallTail(ctx, { x, y, r }, skin, tailType) {
  const fluffy = tailType === 'puff';
  const shade = ctx.createRadialGradient(x - r * 0.3, y - r * 0.4, r * 0.1, x, y, r * 1.1);
  shade.addColorStop(0, fluffy ? skin.coatLight : mixHex(skin.coat, skin.coatLight, 0.6));
  shade.addColorStop(fluffy ? 0.4 : 0.5, fluffy ? skin.belly : skin.coat);
  shade.addColorStop(1, skin.coatDark);
  ctx.beginPath();
  if (fluffy) {
    // Seven soft tufts
    ctx.arc(x, y, r * 0.8, 0, Math.PI * 2);
    for (let i = 0; i < 7; i++) {
      const a = (i / 7) * Math.PI * 2 - 0.3;
      const cx = x + Math.cos(a) * r * 0.5;
      const cy = y + Math.sin(a) * r * 0.5;
      ctx.moveTo(cx + r * 0.54, cy);
      ctx.arc(cx, cy, r * 0.54, 0, Math.PI * 2);
    }
  } else {
    ctx.arc(x, y, r, 0, Math.PI * 2);
  }
  ctx.fillStyle = shade;
  ctx.fill();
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

  // A round tail. The bunny's stays at the surface of the rump, where a curled-up pet would sit on it
  const tR = skin.species === 'bear' ? 9.5 : 8.4;
  let tailBall = null;
  if (tailType === 'puff' || tailType === 'stub') {
    const tip = along3(skel.tailPointsW[skel.tailPointsW.length - 1], skel.pelvisW, -1);
    const length = Math.hypot(tip.x, tip.y, tip.z) || 1;
    const reach = tailType === 'puff' ? Math.max(length, (tR + 0.8) * (1 - (pose.tailTuck || 0))) : length;
    const at = project(along3(skel.pelvisW, tip, reach / length), x, y, s);
    tailBall = { x: at.x, y: at.y, z: at.depth * s, r: (tailType === 'puff' ? 5.6 : 4.2) * s };
  }

  // ==================== PASS 1: UNIFIED WHITE DIE-CUT STICKER OUTLINE ====================
  if (stickerOutline) {
    const W = '#ffffff';

    // Tail spline outline
    const outTailR = tailRadii.map((r) => r + outline);
    if (tailBall) {
      ctx.beginPath();
      ctx.arc(tailBall.x, tailBall.y, tailBall.r + outline, 0, Math.PI * 2);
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
      drawHatPieces(ctx, santaHat(skel, s), s, outline);
    }
  }

  // ==================== PASS 2: DEPTH-SORTED SEAMLESS PLUSH BODY ====================
  const drawList = [];

  // 1. Tail (single continuous smooth spline!)
  const tailAvgDepth =
    skel.tailPointsS.reduce((acc, p) => acc + p.depth, 0) / skel.tailPointsS.length;
  const torsoDepth = (skel.pelvisS.depth + skel.midS.depth + skel.chestS.depth) / 3;
  if (tailBall) {
    // Drawn behind the body, then again in front of it as far as it stands out from the rump
    const rump = { x: skel.pelvisS.x, y: skel.pelvisS.y, z: skel.pelvisS.depth * s, rx: tR * s, ry: tR * s, angle: 0 };
    drawList.push({ depth: Math.min(tailAvgDepth, torsoDepth - 0.01), draw: () => drawBallTail(ctx, tailBall, skin, tailType) });
    drawList.push({
      depth: Math.max(tailAvgDepth, torsoDepth + 0.01),
      draw: () => {
        ctx.beginPath();
        if (!traceBallOverHead(ctx, { ...tailBall, r: tailBall.r * 1.08 }, rump)) return;
        ctx.save();
        ctx.clip();
        drawBallTail(ctx, tailBall, skin, tailType);
        ctx.restore();
      },
    });
  } else {
    drawList.push({
      depth: tailAvgDepth,
      draw: () => {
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
  }

  // 2. Legs (soft depth shading on far legs, ZERO harsh outline seams!)
  for (const k of ['BL', 'BR', 'FL', 'FR']) {
    const lg = skel.legs[k];
    const legDepth = (lg.hipS.depth + lg.kneeS.depth + lg.pawS.depth) / 3;
    const far = smoothstep(-0.4, -2, lg.hipS.depth - skel.midS.depth);

    drawList.push({
      depth: legDepth,
      draw: () => {
        let col = mixHex(skin.coat, skin.coatDark, far);
        if (skin.pattern === 'calico' && (k === 'FL' || k === 'BR')) col = skin.stripe;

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

        // Soft shine on the near paws, so they stand out on a plain coat
        if (far < 1 && skin.pattern === 'solid') {
          const { x: px, y: py } = lg.pawS;
          const shine = ctx.createRadialGradient(px - legRPaw * 0.2, py - legRPaw * 0.4, 0, px, py, legRPaw);
          shine.addColorStop(0, `rgba(255, 255, 255, ${(0.13 * (1 - far)).toFixed(3)})`);
          shine.addColorStop(1, 'rgba(255, 255, 255, 0)');
          ctx.beginPath();
          ctx.arc(px, py, legRPaw, 0, Math.PI * 2);
          ctx.fillStyle = shine;
          ctx.fill();
        }
      },
    });
  }

  // 3. Plush Torso + Coat Patterns + Collar/Bowtie
  // The head always goes over the torso; the part of the torso that is really nearer is drawn over it again below
  const headDepth = Math.max(skel.headS.depth + 0.5, torsoDepth + 0.02);
  const drawTorso = () => {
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
      const dark = skin.patchDark || '#5a3d2b';
      // On the hips, where they show however the pet sits, and the other colour higher up each side
      drawBodyPatch(ctx, skel, skel.midS, (tR + 0.8) * s, dark, [0.2, 0.75, -0.6], 0.5);
      drawBodyPatch(ctx, skel, skel.midS, (tR + 0.8) * s, skin.stripe, [0.2, 0.75, 0.6], 0.5);
      drawBodyPatch(ctx, skel, skel.pelvisS, tR * s, skin.stripe, [0.1, 0.05, -1], 0.9);
      drawBodyPatch(ctx, skel, skel.pelvisS, tR * s, dark, [0.1, 0.05, 1], 0.85);
    } else if (skin.pattern === 'spotted' && skin.stripe) {
      drawBodyPatch(ctx, skel, skel.pelvisS, tR * s, skin.stripe, [0.1, 0.05, -1], 0.9);
      drawBodyPatch(ctx, skel, skel.pelvisS, tR * s, skin.stripe, [0.1, 0.05, 1], 0.9);
    } else if (skin.species === 'bear') {
      // Cozy teddy tummy patch
      ctx.globalAlpha = 0.45;
      drawChestPatch(ctx, skel, tR, s, skin.belly, 0.75, 0.75);
      ctx.globalAlpha = 1;
    }

    if (skin.accessory === 'bowtie' || skin.accessory === 'bell' || skin.accessory === 'collar') {
      drawCollar(ctx, skel, skin, s);
    }
  };
  drawList.push({ depth: torsoDepth, draw: drawTorso });

  // While the face is towards the viewer the head stays in front of everything
  const faceLead = 12 * s * smoothstep(-0.25, 0.4, skel.faceTowardCam);
  const headBall = { x: skel.headS.x, y: skel.headS.y, z: skel.headS.depth * s + faceLead, rx: headRx, ry: headRy, angle: headAngle };
  const balls = torsoBalls(skel, tR, s);
  drawList.push({
    depth: headDepth + 0.005,
    draw: () => {
      ctx.beginPath();
      const parts = balls.filter((ball) => traceBallOverHead(ctx, ball, headBall));
      if (!parts.length) return;
      ctx.save();
      ctx.clip();
      ctx.translate(headBall.x, headBall.y);
      ctx.rotate(headAngle);
      tracePlushHeadPath(ctx, headRx + 0.5 * s, headRy + 0.5 * s);
      ctx.rotate(-headAngle);
      ctx.translate(-headBall.x, -headBall.y);
      ctx.clip();
      drawTorso();
      ctx.restore();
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
  const drawSingleEar = (ear, isLeft, open) => {
    let earCol = skin.coat;
    if (skin.pattern === 'siamese') earCol = skin.stripe;
    else if (skin.pattern === 'spotted') earCol = skin.patchDark || skin.stripe;
    else if (skin.pattern === 'calico') earCol = isLeft ? skin.stripe : skin.patchDark; // each grows out of its own patch
    else if (skin.pattern === 'fox') earCol = skin.coat;

    if (earType === 'bear') {
      const { x, y } = ear.tipS;
      earCol = ctx.createRadialGradient(x - 1.2 * s, y - 1.8 * s, 0.5 * s, x, y, 5 * s);
      earCol.addColorStop(0, mixHex(skin.coat, skin.coatLight, 0.6));
      earCol.addColorStop(0.5, skin.coat);
      earCol.addColorStop(1, skin.coatDark);
    }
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

    if (earType === 'bear') {
      const { x, y, depth } = ear.faceS;
      if (depth <= 0) return;
      ctx.beginPath();
      const lead = 1.7 * s; // it sits on the front of the disc
      ctx.ellipse(ear.tipS.x + x * lead, ear.tipS.y + y * lead + 0.3 * s, 2.8 * s * depth, 2.8 * s, Math.atan2(y, x), 0, Math.PI * 2);
      ctx.fillStyle = skin.earInner;
      ctx.fill();
      return;
    }

    // Soft inner ear, narrowing away as the ear turns its back
    if (open > 0.02 && earType !== 'floppy') {
      const mx = (ear.b1S.x + ear.b2S.x) * 0.5;
      const my = (ear.b1S.y + ear.b2S.y) * 0.5;
      const from = 0.5 - 0.25 * open;
      const innerEar = {
        b1S: { x: lerp(ear.b1S.x, ear.b2S.x, from), y: lerp(ear.b1S.y, ear.b2S.y, from) },
        b2S: { x: lerp(ear.b1S.x, ear.b2S.x, 1 - from), y: lerp(ear.b1S.y, ear.b2S.y, 1 - from) },
        tipS: { x: lerp(mx, ear.tipS.x, 0.68), y: lerp(my, ear.tipS.y, 0.68) },
      };
      drawEarShape(ctx, innerEar, earType, s * 0.65, 0, skin.earInner, open);
    }
  };

  // Every ear is drawn behind the head, then again in front of it, minus the part the skull still hides. That part
  // shrinks smoothly as the ear turns towards the viewer, so an ear never jumps from behind the head to the front.
  const hasHat = skin.accessory === 'santa';
  const [earUp, earOut] =
    earType === 'bear' || hasHat ? [0.75, 0.66] : earType === 'floppy' ? [0.15, 0.99] : [0.87, 0.49];
  const [hidden, clear] = earType === 'floppy' ? [-0.35, 0.25] : [-0.05, 0.3];
  const towardsViewer = (v) => project(v, 0, 0, 1).depth;
  for (const isLeft of [true, false]) {
    const ear = isLeft ? skel.earL : skel.earR;
    const { front, up, side } = skel.headAxes;
    const out = isLeft ? -1 : 1;
    const facing = earUp * towardsViewer(up) + earOut * out * towardsViewer(side);
    const open = smoothstep(0, 0.35, (towardsViewer(front) + 0.45 * out * towardsViewer(side)) / 1.1);
    const behind = 1 - smoothstep(hidden, clear, facing);

    // Leaves out whatever the body hides
    const clipToVisible = () => {
      const z = ((ear.b1S.depth + ear.b2S.depth + ear.tipS.depth) / 3 + (earType === 'floppy' ? 7 : 0)) * s + faceLead;
      const x = (ear.b1S.x + ear.b2S.x + 2 * ear.tipS.x) / 4;
      const y = (ear.b1S.y + ear.b2S.y + 2 * ear.tipS.y) / 4;
      for (const ball of balls) {
        const behindBy = Math.max(0, z - ball.z);
        if (behindBy >= ball.r) continue;
        const r = Math.sqrt(ball.r ** 2 - behindBy ** 2);
        if (Math.hypot(ball.x - x, ball.y - y) > r + 14 * s) continue;
        ctx.beginPath();
        ctx.rect(x - 60 * s, y - 60 * s, 120 * s, 120 * s);
        ctx.arc(ball.x, ball.y, r, 0, Math.PI * 2);
        ctx.clip('evenodd');
      }
    };

    drawList.push({
      depth: headDepth - 0.005,
      draw: () => {
        ctx.save();
        clipToVisible();
        drawSingleEar(ear, isLeft, open);
        ctx.restore();
      },
    });
    if (behind > 0.98) continue;
    drawList.push({
      // The far ear is behind a hat, the near one in front
      depth: headDepth + 0.01 + (hasHat ? 0.003 * out * towardsViewer(side) : facing * 0.001),
      draw: () => {
        ctx.save();
        clipToVisible();
        if (behind > 0.02) {
          ctx.beginPath();
          ctx.rect(skel.headS.x - 60 * s, skel.headS.y - 60 * s, 120 * s, 120 * s);
          ctx.ellipse(skel.headS.x, skel.headS.y, headRx * behind, headRy * behind, headAngle, 0, Math.PI * 2);
          ctx.clip('evenodd');
        }
        drawSingleEar(ear, isLeft, open);
        ctx.restore();
      },
    });
  }

  if (hasHat) {
    const head = { ...headBall, z: skel.headS.depth * s };
    drawList.push({ depth: headDepth + 0.01, draw: () => drawSantaHat(ctx, skel, s, head) });
  }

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
      // A patch on the skull, placed by how far it sits towards the face, the crown and the right ear
      const drawHeadPatch = (color, [forward, upward, right], wide, tall) => {
        const { front, up, side } = skel.headAxes;
        const middle = unit3(along3(along3(along3(vec3(), front, forward), up, upward), side, right));
        const cos = Math.cos(headAngle);
        const sin = Math.sin(headAngle);
        ctx.fillStyle = color;
        fillPatch(ctx, middle, unit3(cross3(middle, up)), wide, tall, (px, py) => {
          const edge = Math.hypot(px, py) > 0.999 ? 1.2 : 1; // past the cheeks; the clip trims it
          return { x: (px * cos + py * sin) * headRx * edge, y: (py * cos - px * sin) * headRy * edge };
        });
      };

      if (skin.pattern === 'calico') {
        drawHeadPatch(skin.stripe, [0.02, 0.72, -0.7], 0.76, 1.12);
        drawHeadPatch(skin.patchDark || '#5a3d2b', [-0.08, 0.72, 0.7], 0.72, 1.02);
      } else if (skin.pattern === 'spotted' && skin.stripe) {
        drawHeadPatch(skin.stripe, [0.75, 0.22, -0.6], 0.5, 0.6);
      } else if (skin.pattern === 'fox') {
        // White chin and cheeks, which end behind the jaw
        drawHeadPatch(skin.belly, [0.6, -0.8, 0], 1.36, 1.0);
      }

      const face = faceMap(skel, headRx, headRy, headAngle, s);
      if (skin.pattern === 'siamese') {
        // Dark round the nose, softening out towards the eyes
        const middle = face.at(0, -3.2);
        const mask = ctx.createRadialGradient(middle.x, middle.y, 0, middle.x, middle.y, 5.8 * s);
        mask.addColorStop(0.72, skin.stripe);
        mask.addColorStop(1, `${skin.stripe}00`);
        ctx.fillStyle = mask;
        face.patch(ctx, 0, -3.2, 5.8, 5.4);
      } else if (skin.pattern === 'tuxedo') {
        ctx.fillStyle = skin.belly;
        face.patch(ctx, 0, -4.4, 5.4, 3.8);
        face.mark(ctx, (u, edge) => [edge * 2.3 * u, lerp(4.2, -3.4, u)]);
      } else if (skin.species === 'bear' || skin.pattern === 'fox') {
        ctx.fillStyle = skin.belly;
        face.patch(ctx, 0, -4.4, 5.0, 3.6);
      } else if (skin.pattern === 'tabby' && skin.stripe) {
        // Three slim marks on the forehead, pointed at both ends like the ones on the back
        ctx.fillStyle = skin.stripe;
        for (const lane of [-1, 0, 1]) {
          const long = lane ? 1.9 : 2.5;
          face.mark(ctx, (u, edge) => {
            const f = u * 2 - 1;
            return [lane * (2.5 - f * 0.35) + edge * 0.62 * stripeHalfWidth(f), 4.5 - Math.abs(lane) * 0.3 - f * long];
          });
        }
      }
      ctx.restore();

      // Eyes, nose and mouth, clipped just inside the head
      if (skel.faceTowardCam > -0.45) {
        ctx.save();
        tracePlushHeadPath(ctx, headRx * 0.97, headRy * 0.97);
        ctx.clip();

        const gazeX = clamp(skel.headFwdDir.x * 0.65, -0.65, 0.65);
        const spinT = pose.fx.time || 0;
        const eyeUp = skin.species === 'bunny' ? -1.3 : -0.8;
        drawKawaiiEye(ctx, face.eye(-1, 4.4, eyeUp), pose.eyeOpenL, pose.eyeMood, skin, s, gazeX, spinT);
        drawKawaiiEye(ctx, face.eye(1, 4.4, eyeUp), pose.eyeOpenR, pose.eyeMood, skin, s, gazeX, spinT);

        // Open mouth when meowing / yawning!
        const mouth = face.snout(0, -5.5);
        if (pose.mouthOpen > 0.14 && mouth.facing > 0) {
          ctx.beginPath();
          ctx.ellipse(
            mouth.x,
            mouth.y,
            2.0 * s * (0.65 + pose.mouthOpen * 0.45) * foreshorten(Math.min(1, 0.1 + mouth.facing * 2.5)),
            2.5 * s * pose.mouthOpen,
            0,
            0,
            Math.PI * 2
          );
          ctx.fillStyle = '#e05372';
          ctx.fill();
        }
        ctx.restore();

        // Delicate nose (respects showNose toggle). Not clipped, so from the side it is a small button at the tip of
        // the face, where it sits a little lower to stay clear of the eye
        const nose = face.snout(0, -4.3 + 0.6 * smoothstep(-0.05, 0.6, skel.faceTowardCam));
        if (skin.showNose !== false && skin.nose && nose.facing > -0.6) {
          const nw = skin.species === 'bear' || skin.species === 'dog' ? 2.0 * s : 1.35 * s;
          ctx.save();
          // As the face turns away the head covers it, bit by bit from the inside
          const covered = lerp(0.86 - (nw / s - 1.35) * 0.08, 1.1, smoothstep(-0.16, -0.66, nose.facing));
          if (nose.facing < -0.16) {
            ctx.beginPath();
            ctx.rect(-20 * s, -20 * s, 40 * s, 40 * s);
            ctx.ellipse(0, 0, headRx * covered, headRy * covered, 0, 0, Math.PI * 2);
            ctx.clip('evenodd');
          }
          ctx.beginPath();
          ctx.ellipse(nose.x, nose.y, nw, nw * 0.72, 0, 0, Math.PI * 2);
          ctx.fillStyle = skin.nose;
          ctx.fill();
          ctx.restore();
        }
      }
      ctx.restore();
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

/** How wide something on the face still looks, from 1 when it faces the viewer down to 0 at the edge of the head. */
const foreshorten = (facing) => Math.pow(clamp((facing + 0.03) / 1.03, 0, 1), 0.62);

function drawKawaiiEye(ctx, spot, openAmount, mood, skin, s, gazeX = 0, timeSec = 0) {
  // For dizzy vertigo eyes, keep eyes clearly visible even when upside down!
  const facing = mood === 'dizzy' ? Math.max(spot.facing, 0.42) : spot.facing;
  const foreshortenX = foreshorten(facing);
  if (foreshortenX < 0.02) return;
  const er = 2.85 * s * (skin.eyeSize || 1.0);
  const pScale = skin.pupilSize || 1.0;
  const pt = { x: spot.x, y: spot.y };

  ctx.save();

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
    ctx.strokeStyle = closedEyeColor(skin);
    ctx.lineWidth = 1.4 * s;
    ctx.lineCap = 'round';
    ctx.beginPath();
    if (mood === 'happy') {
      ctx.ellipse(pt.x, pt.y + 0.9 * s, er * 0.92 * foreshortenX, er * 0.78, 0, Math.PI * 1.12, Math.PI * 1.88);
    } else {
      ctx.ellipse(pt.x, pt.y - 0.5 * s, er * 0.92 * foreshortenX, er * 0.7, 0, Math.PI * 0.12, Math.PI * 0.88);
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

const COLLAR_UP = 2.9; // how far up the neck it sits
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

function santaHat(skel, s) {
  const { front, up, side } = skel.headAxes;
  const at = (p) => ({ ...project(p, skel.originX, skel.originY, s), w: p });
  // It sits a little back and to one side
  const top = unit3(along3(along3(up, front, -0.16), side, 0.1));
  const ahead = unit3(along3(front, top, -dot3(front, top)));
  const across = cross3(ahead, top);
  const base = along3(skel.headW, top, 9.0);
  const R = 5.7;

  // Fluffy trim: a ring on the crown. facing is above 0 where the head doesn't hide it
  const trim = [];
  for (let i = 0; i < 28; i++) {
    const a = (i / 28) * Math.PI * 2;
    const out = along3(along3(vec3(), ahead, Math.cos(a)), across, Math.sin(a));
    const p = at(along3(base, out, R));
    p.facing = project(along3(along3(vec3(), out, 0.43), top, 0.9), 0, 0, 1).depth;
    trim.push(p);
  }

  // Soft cone: straight up at first, then it folds over backwards and hangs down by its own weight
  const fold = along3(along3(base, top, 8.6), ahead, -1.6);
  const end = along3(along3(along3(fold, ahead, -6.4), side, 2.6), vec3(0, -1, 0), 2.2);
  const cone = [];
  for (let i = 0; i <= 20; i++) {
    const u = i / 20;
    const v = 1 - u;
    const p = at(along3(along3(along3(vec3(), base, v * v), fold, 2 * v * u), end, u * u));
    p.r = lerp(R + 0.2, 1.5, Math.pow(u, 0.85)) * s;
    cone.push(p);
  }
  const pom = at(along3(along3(end, ahead, -1.4), vec3(0, -1, 0), 1.8));
  pom.r = 2.7 * s;
  return { trim, cone, pom, middle: at(base).depth, fromBelow: project(top, 0, 0, 1).depth < 0 };
}

/** Draws the stretches of the trim where value(point) is above 0, with soft ends. */
function drawTrim(ctx, trim, s, value, expand = 0) {
  const n = trim.length;
  const runs = [];
  const values = trim.map(value);
  const first = values.findIndex((v, i) => v > 0 && values[(i + n - 1) % n] <= 0);
  if (first < 0 && values[0] <= 0) return;
  let run = null;
  for (let k = 0; k <= n; k++) {
    const i = (Math.max(first, 0) + k) % n;
    const h = (i + n - 1) % n;
    if (k && values[i] > 0 !== values[h] > 0) {
      const t = values[h] / (values[h] - values[i]);
      const edge = { x: lerp(trim[h].x, trim[i].x, t), y: lerp(trim[h].y, trim[i].y, t) };
      if (values[i] > 0) runs.push((run = [edge]));
      else {
        run.push(edge);
        run = null;
      }
    }
    if (values[i] > 0 && (k < n || first < 0)) {
      if (!run) runs.push((run = []));
      run.push(trim[i]);
    }
  }
  const stroke = (color, width, dx, dy) => {
    ctx.beginPath();
    for (const r of runs) r.forEach((p, i) => (i ? ctx.lineTo(p.x + dx, p.y + dy) : ctx.moveTo(p.x + dx, p.y + dy)));
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.stroke();
  };
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  if (expand) {
    stroke('#ffffff', 4.0 * s + expand * 2, 0, 0);
  } else {
    stroke('#d8d4ca', 4.0 * s, 0, 0);
    stroke('#f8f6f1', 3.0 * s, -0.15 * s, -0.4 * s);
  }
}

function drawHatPieces(ctx, hat, s, expand = 0) {
  const { trim, middle } = hat;
  drawTrim(ctx, trim, s, (p) => middle - p.depth, expand);
  drawHatTop(ctx, hat, s, expand);
  drawTrim(ctx, trim, s, (p) => p.depth - middle, expand);
  if (!expand) drawPomOverTrim(ctx, hat, s);
}

/** From behind the pom-pom hangs in front of the trim. It comes out from under it bit by bit. */
function drawPomOverTrim(ctx, { trim, pom }, s) {
  const distance = (p) => Math.hypot(p.x - pom.x, p.y - pom.y);
  const near = trim.reduce((a, b) => (distance(b) < distance(a) ? b : a));
  const out = smoothstep(-1.5, 2.5, pom.depth - near.depth);
  if (out <= 0) return;
  // The side away from the trim comes first
  const d = distance(near) || 1;
  const shift = 2 * pom.r * (1 - out);
  ctx.save();
  ctx.beginPath();
  ctx.arc(pom.x + ((pom.x - near.x) / d) * shift, pom.y + ((pom.y - near.y) / d) * shift, pom.r + 0.3 * s, 0, Math.PI * 2);
  ctx.clip();
  drawPom(ctx, pom, s);
  ctx.restore();
}

function drawPom(ctx, pom, s, expand = 0) {
  let fill = '#ffffff';
  if (!expand) {
    fill = ctx.createRadialGradient(pom.x - 0.8 * s, pom.y - s, 0.3 * s, pom.x, pom.y, pom.r);
    fill.addColorStop(0, '#ffffff');
    fill.addColorStop(0.6, '#f5f2eb');
    fill.addColorStop(1, '#d8d4ca');
  }
  ctx.beginPath();
  ctx.arc(pom.x, pom.y, pom.r + expand, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
}

/** The red part and the pom-pom. */
function drawHatTop(ctx, { trim, cone, pom, fromBelow }, s, expand = 0) {
  const drawCone = () => {
    let fill = '#ffffff';
    if (!expand) {
      fill = ctx.createLinearGradient(cone[8].x - 6 * s, cone[8].y - 7 * s, cone[8].x + 5 * s, cone[8].y + 8 * s);
      fill.addColorStop(0, '#ee4b45');
      fill.addColorStop(0.5, '#d92d2d');
      fill.addColorStop(1, '#ad1c20');
    }
    // A row of balls, so it holds its shape when seen end-on, too
    ctx.beginPath();
    for (const p of cone) {
      ctx.moveTo(p.x + p.r + expand, p.y);
      ctx.arc(p.x, p.y, p.r + expand, 0, Math.PI * 2);
    }
    ctx.fillStyle = fill;
    ctx.fill();
  };
  drawCone();
  drawPom(ctx, pom, s, expand);
  if (expand) return;
  // The part of the cone that is nearer than the pom-pom goes over it again
  const ball = { x: pom.x, y: pom.y, z: pom.depth * s, rx: pom.r, ry: pom.r, angle: 0 };
  ctx.beginPath();
  const over = [3, 7, 11, 15]
    .map((i) => cone[i])
    .filter((p) => traceBallOverHead(ctx, { x: p.x, y: p.y, z: p.depth * s, r: p.r }, ball));
  if (over.length) {
    ctx.save();
    ctx.clip();
    ctx.beginPath();
    ctx.arc(pom.x, pom.y, pom.r + 0.3 * s, 0, Math.PI * 2);
    ctx.clip();
    drawCone();
    ctx.restore();
  }
  if (!fromBelow) return;
  // Seen from below the trim closes the hat
  ctx.beginPath();
  trim.forEach((p, i) => (i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)));
  ctx.fillStyle = '#f8f6f1';
  ctx.fill();
}

/** The whole hat, with the head covering what is behind it. */
function drawSantaHat(ctx, skel, s, head) {
  const hat = santaHat(skel, s);
  const { trim, cone, pom, middle } = hat;
  drawTrim(ctx, trim, s, (p) => Math.min(p.facing, middle - p.depth));

  // All of it shows past the edge of the head, and over the head only what is nearer than the head. The head is traced
  // mirrored, against the direction of the others, so it cuts a hole that they fill again.
  ctx.save();
  ctx.save();
  ctx.translate(head.x, head.y);
  ctx.rotate(head.angle);
  ctx.scale(-1, 1);
  tracePlushHeadPath(ctx, head.rx - 0.3 * s, head.ry - 0.3 * s);
  ctx.restore();
  ctx.rect(head.x - 60 * s, head.y - 60 * s, 120 * s, 120 * s);
  for (const p of [cone[0], cone[4], cone[8], cone[12], cone[16], pom]) {
    traceBallOverHead(ctx, { x: p.x, y: p.y, z: p.depth * s, r: p.r }, head);
  }
  ctx.clip();
  drawHatPieces(ctx, hat, s);
  ctx.restore();
  drawTrim(ctx, trim, s, (p) => Math.min(p.facing, p.depth - middle));
  drawPomOverTrim(ctx, hat, s);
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

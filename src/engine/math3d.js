// 3D math, easing, angle interpolation, and isometric-orthographic projection helpers

export const TAU = Math.PI * 2;
export const CAM_PITCH = 0.44; // ~25.2 deg 3/4 top-down tilt
export const COS_P = Math.cos(CAM_PITCH);
export const SIN_P = Math.sin(CAM_PITCH);

export function clamp(v, min, max) {
  return v < min ? min : v > max ? max : v;
}

export function lerp(a, b, t) {
  return a + (b - a) * t;
}

export function smoothstep(edge0, edge1, x) {
  const t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
  return t * t * (3 - 2 * t);
}

export function easeInOutCubic(t) {
  const x = clamp(t, 0, 1);
  return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
}

export function easeOutCubic(t) {
  const x = clamp(t, 0, 1);
  return 1 - Math.pow(1 - x, 3);
}

export function easeOutBack(t) {
  const c1 = 1.70158;
  const c3 = c1 + 1;
  const x = clamp(t, 0, 1);
  return 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2);
}

export function wrapAngle(a) {
  let r = (a + Math.PI) % TAU;
  if (r < 0) r += TAU;
  return r - Math.PI;
}

export function lerpAngle(a, b, t) {
  return a + wrapAngle(b - a) * t;
}

export function vec3(x = 0, y = 0, z = 0) {
  return { x, y, z };
}

export function add3(a, b) {
  return { x: a.x + b.x, y: a.y + b.y, z: a.z + b.z };
}

/** a + d * k */
export function along3(a, d, k) {
  return { x: a.x + d.x * k, y: a.y + d.y * k, z: a.z + d.z * k };
}

export function dot3(a, b) {
  return a.x * b.x + a.y * b.y + a.z * b.z;
}

export function cross3(a, b) {
  return { x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x };
}

export function unit3(v) {
  const len = Math.hypot(v.x, v.y, v.z) || 1;
  return { x: v.x / len, y: v.y / len, z: v.z / len };
}

export function lerp3(a, b, t) {
  return {
    x: a.x + (b.x - a.x) * t,
    y: a.y + (b.y - a.y) * t,
    z: a.z + (b.z - a.z) * t,
  };
}

// Rotate point around X axis (body roll: positive tilts right side down)
export function rotX(v, a) {
  if (!a) return v;
  const c = Math.cos(a), s = Math.sin(a);
  return { x: v.x, y: v.y * c - v.z * s, z: v.y * s + v.z * c };
}

// Rotate point around Z axis (body pitch: positive pitches nose up)
export function rotZ(v, a) {
  if (!a) return v;
  const c = Math.cos(a), s = Math.sin(a);
  return { x: v.x * c - v.y * s, y: v.x * s + v.y * c, z: v.z };
}

// Rotate point around Y axis (yaw: local +X -> (cos a, 0, sin a), local +Z -> (-sin a, 0, cos a))
export function rotY(v, a) {
  if (!a) return v;
  const c = Math.cos(a), s = Math.sin(a);
  return {
    x: v.x * c - v.z * s,
    y: v.y,
    z: v.x * s + v.z * c,
  };
}

/**
 * Project a world-space 3D point onto 2D canvas coordinates.
 * +X = right, +Y = up, +Z = toward viewer (down-screen on floor).
 * Higher `depth` = closer to camera (drawn later in painter's algorithm).
 */
export function project(p, originX, originY, scale) {
  const sx = originX + p.x * scale;
  const sy = originY + (-p.y * COS_P + p.z * SIN_P) * scale;
  const depth = p.z * COS_P + p.y * SIN_P;
  return { x: sx, y: sy, depth };
}

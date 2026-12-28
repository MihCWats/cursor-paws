// Makes every sound sample by sample, so the app needs no sound files. Each function returns the samples of one take.
// Takes differ a little in pitch, length and shape, so a sound that repeats doesn't sound like a machine.

const TAU = Math.PI * 2;
const lerp = (a, b, t) => a + (b - a) * t;
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
const between = (a, b) => lerp(a, b, Math.random());
const noise = () => Math.random() * 2 - 1;

/** A smooth line through [time, value] points, with times from 0 to 1. */
function line(points) {
  const slope = (i) => {
    const a = points[Math.max(0, i - 1)];
    const b = points[Math.min(points.length - 1, i + 1)];
    return (b[1] - a[1]) / (b[0] - a[0] || 1);
  };
  return (t) => {
    let i = 0;
    while (i < points.length - 2 && t > points[i + 1][0]) i++;
    const [t0, a] = points[i];
    const [t1, b] = points[i + 1];
    const gap = t1 - t0;
    const u = clamp((t - t0) / gap, 0, 1);
    const u2 = u * u;
    const u3 = u2 * u;
    return (2 * u3 - 3 * u2 + 1) * a + (u3 - 2 * u2 + u) * gap * slope(i) + (3 * u2 - 2 * u3) * b + (u3 - u2) * gap * slope(i + 1);
  };
}

/** A band of noise whose middle can move: `next(sample, frequency)`. */
function band(rate, q) {
  let low = 0;
  let mid = 0;
  return (x, frequency) => {
    const f = 2 * Math.sin((Math.PI * Math.min(frequency, rate / 7)) / rate);
    low += f * mid;
    mid += f * (x - low - mid / q);
    return mid / q;
  };
}

/** Noise without the hiss: fur, cushions and air. Little of it is above `cut`. */
function softNoise(rate, cut) {
  const keep = Math.exp((-TAU * cut) / rate);
  const boost = 0.5 / Math.sqrt(cut / rate);
  let a = 0;
  let b = 0;
  let c = 0;
  return () => {
    a = lerp(noise() * boost, a, keep);
    b = lerp(a, b, keep);
    c = lerp(b, c, keep);
    return c;
  };
}

/** Mixes `part` into `out`, starting at `at` seconds. */
function add(out, part, rate, at, gain = 1) {
  const start = Math.round(at * rate);
  const end = Math.min(part.length, out.length - start);
  for (let i = 0; i < end; i++) out[start + i] += part[i] * gain;
  return out;
}

/** Brings the loudest moment to `level` (about how loud it seems, in dB) and gives it the hint of a small, soft room. */
function finish(part, rate, level, room = 0.16) {
  const out = new Float32Array(part.length + Math.round(rate * 0.09));
  out.set(part);
  let soft = 0;
  const damp = Math.exp((-TAU * 2600) / rate);
  for (let i = 0; i < part.length; i++) {
    soft = part[i] + (soft - part[i]) * damp;
    out[i + Math.round(rate * 0.013)] += soft * room;
    out[i + Math.round(rate * 0.029)] -= soft * room * 0.62;
    out[i + Math.round(rate * 0.047)] += soft * room * 0.4;
    out[i + Math.round(rate * 0.071)] -= soft * room * 0.22;
  }
  // Ears and small speakers both care little for the deep end
  let deep = 0;
  let power = 0;
  let most = 0;
  const cut = 1 - Math.exp((-TAU * 280) / rate);
  const window = 1 / (rate * 0.045);
  for (let i = 0; i < out.length; i++) {
    deep += (out[i] - deep) * cut;
    power += ((out[i] - deep) ** 2 - power) * window;
    most = Math.max(most, power);
  }
  const gain = 10 ** (level / 20) / Math.sqrt(most || 1);
  for (let i = 0; i < out.length; i++) out[i] = Math.tanh(out[i] * gain * 1.1) / 1.1;
  return out;
}

/**
 * A little animal's voice. `pitch` (Hz), `open` (how open the mouth is) and `loud` are lines over the whole sound.
 * `size` is how small its head is: above 1 is smaller and brighter. `rough` (0 to 1) rolls its r's, `air` is breath.
 * `shape` can give the mouth over time instead: how fast its overtones fade (0 is bright), then its resonances in Hz.
 */
function sing(rate, { time, pitch, open, loud, size = 1, bright = 1, air = 0.05, rough = () => 0, roll = 27, shape = null }) {
  const STEP = 48;
  const count = Math.ceil(time * rate);
  const out = new Float32Array(count);
  const throat = band(rate, 3.5);
  const teeth = band(rate, 2.5);
  const drift = [between(0, TAU), between(0, TAU)];
  let voices = [];
  let phase = 0;
  let rolling = between(0, TAU);
  for (let start = 0; start < count; start += STEP) {
    const t = start / count;
    const seconds = start / rate;
    // Never quite steady, like a real voice
    const waver = 1 + 0.009 * Math.sin(TAU * 5.3 * seconds + drift[0]) + 0.006 * Math.sin(TAU * 11.7 * seconds + drift[1]);
    const f = pitch(t) * waver * (1 + 0.004 * noise());
    const mouth = shape ? 1 : clamp(open(t), 0, 1);
    const [fading, ...tube] = shape ? shape(t) : [0];
    const peaks = shape ? tube.map((at) => [at * size, 0, 0]) : [
      [lerp(430, 1020, mouth) * size, lerp(130, 210, mouth), 1],
      [lerp(1050, 1960, mouth) * size, 260, lerp(0.3, 0.8, mouth)],
      [lerp(2500, 3300, mouth) * size, 420, lerp(0.08, 0.42, mouth)],
    ];
    const edge = lerp(1100, 5600, mouth) * size * bright;
    const wanted = Math.min(28, Math.floor(Math.min(10000, rate * 0.45) / f));
    const next = [];
    for (let k = 1; k <= Math.max(wanted, voices.length); k++) {
      const h = k * f;
      if (shape) {
        // The whole mouth as one tube: each resonance lifts what is near it and dampens what is above it
        let tone = k ** -fading;
        for (const [at] of peaks) tone /= Math.hypot(1 - (h / at) ** 2, (h * (90 + at * 0.085)) / at ** 2);
        next.push(k <= wanted ? tone / (1 + (h / 9000) ** 2) : 0);
        continue;
      }
      let strength = 0.1;
      for (const [at, width, height] of peaks) strength += height / Math.sqrt(1 + ((h - at) / width) ** 2);
      next.push(k <= wanted ? (strength / k ** 0.75) / (1 + (h / edge) ** 2) : 0);
    }
    if (shape) {
      const level = 1 / Math.hypot(...next); // so that only `loud` decides how loud it is
      for (let k = 0; k < next.length; k++) next[k] *= level;
    }
    const end = Math.min(count, start + STEP);
    const from = clamp(loud(t), 0, 1.2);
    const to = clamp(loud(Math.min(1, (start + STEP) / count)), 0, 1.2);
    const grit = clamp(rough(t), 0, 1);
    for (let i = start; i < end; i++) {
      const u = (i - start) / STEP;
      phase += f / rate;
      rolling += (TAU * roll) / rate;
      // All overtones from one sine: sin((k + 1)x) = 2 cos(x) sin(kx) - sin((k - 1)x)
      const first = Math.sin(TAU * phase);
      const twice = 2 * Math.cos(TAU * phase);
      let before = 0;
      let wave = first;
      let x = 0;
      for (let k = 0; k < next.length; k++) {
        const was = k < voices.length ? voices[k] : 0;
        x += wave * (was + (next[k] - was) * u);
        const after = twice * wave - before;
        before = wave;
        wave = after;
      }
      const puff = 0.6 + 0.4 * first; // breath comes in puffs, with the voice
      const white = noise() * puff * air;
      x += throat(white, peaks[1][0]) * 5 + teeth(white, peaks[2][0]) * 3;
      const flutter = 1 - grit * (0.5 - 0.5 * Math.sin(rolling)) ** 1.5;
      out[i] = x * lerp(from, to, u) * flutter;
    }
    voices = next;
    phase %= 1;
  }
  return out;
}

// How each cat sounds, compared to an average one. `soft` above 0 takes brightness away
const CATS = {
  marmalade: {},
  midnight: { pitch: 0.9, size: 0.95, air: 0.03, soft: 0.2 },
  tuxedo: { pitch: 1.08, size: 1.03, soft: -0.15 },
  calico: { pitch: 1.18, size: 1.1 },
  siamese: { pitch: 0.88, size: 0.98, long: 1.15, raspy: 0.2, soft: -0.25 },
  smoke: { pitch: 0.95, size: 0.99, soft: 0.1 },
  santa: { pitch: 1.04, size: 1.03, bells: true },
};

function catVoice(id) {
  return { pitch: 1, size: 1, soft: 0, air: 0.015, long: 1, raspy: 0, ...CATS[id] };
}

const even = (values) => values.map((v, i) => [i / (values.length - 1), v]);

// Meows after measurements of a real cat. `pitch` in Hz; `f1` and `f2` are where the mouth resonates: a high `f1` is a wide
// open mouth. `fade` is how soft it sounds. Values without a time are spread evenly over the sound.
// These call for someone: they start at once, stay level and sink while the mouth closes.
const CALLS = {
  help: {
    time: 0.66,
    pitch: even([722, 712, 684, 682, 674, 645, 604]),
    f1: even([1240, 1200, 1160, 1160, 1140, 1120, 1060]),
    f2: even([2600, 2600, 2480, 2450, 2420, 2380, 2300]),
    fade: even([0.2, 0.2]),
    loud: [[0, 0], [0.07, 0.55], [0.3, 1], [0.6, 0.8], [0.82, 0.4], [1, 0]],
  },
  please: {
    time: 1.12,
    pitch: even([608, 598, 588, 588, 599, 602, 588, 564, 528]),
    f1: even([1600, 1580, 1520, 1510, 1500, 1470, 1380, 1320, 1140]),
    f2: even([2150, 2080, 2050, 2050, 2050, 2080, 2150, 2250, 2400]),
    fade: even([0.25, 0.2]),
    loud: [[0, 0], [0.05, 0.6], [0.16, 1], [0.4, 0.82], [0.66, 0.78], [0.86, 0.42], [1, 0]],
  },
  alone: {
    time: 0.96,
    pitch: even([564, 584, 588, 584, 579, 575, 562, 538, 508]),
    f1: even([1660, 1650, 1640, 1580, 1520, 1480, 1300, 1180, 1120]),
    f2: even([2050, 2050, 2050, 2080, 2150, 2200, 2350, 2300, 2280]),
    fade: even([0.2, 0.2]),
    loud: [[0, 0], [0.06, 0.55], [0.24, 1], [0.48, 0.75], [0.72, 0.5], [0.88, 0.3], [1, 0]],
  },
  forgotten: {
    time: 1.32,
    pitch: even([655, 624, 609, 620, 594, 575, 547, 521, 496]),
    f1: even([1720, 1720, 1720, 1720, 1700, 1600, 1320, 1130, 1080]),
    f2: even([2900, 2880, 2780, 2760, 2820, 2720, 2480, 2340, 2280]),
    fade: even([0.8, 0.7, 0.5, 0.3, 0.2]),
    loud: [[0, 0], [0.04, 0.45], [0.2, 0.7], [0.45, 0.95], [0.62, 1], [0.78, 0.5], [0.9, 0.28], [1, 0]],
  },
  longing: {
    time: 1.85,
    pitch: even([530, 511, 512, 549, 565, 552, 531, 502, 464]),
    f1: even([1390, 1380, 1360, 1300, 1240, 1220, 1160, 1100, 1070]),
    f2: even([2300, 2300, 2280, 2200, 2380, 2450, 2500, 2700, 2800]),
    fade: even([0.2, 0.2, 0.2, 0.4, 0.8]),
    loud: [[0, 0], [0.03, 0.45], [0.14, 0.9], [0.34, 0.9], [0.5, 1], [0.7, 0.72], [0.87, 0.45], [1, 0]],
  },
};

// And these say "you're back!": shorter, higher and softer, with the mouth half closed.
const WELCOMES = {
  hi: {
    time: 0.64,
    pitch: even([642, 648, 671, 680, 665, 640, 606]),
    f1: even([1030, 1050, 1080, 1090, 1080, 1060, 1010]),
    f2: even([3350, 3450, 3900, 4100, 4100, 4000, 3800]),
    fade: even([0.2, 0.2]),
    loud: [[0, 0], [0.06, 0.6], [0.28, 0.78], [0.52, 1], [0.74, 0.55], [1, 0]],
  },
  back: {
    time: 0.74,
    pitch: even([792, 768, 714, 660, 614, 596, 582]),
    f1: even([1040, 1030, 1020, 1000, 950, 900, 870]),
    f2: even([2450, 2450, 2470, 2550, 2750, 3000, 3150]),
    fade: even([0.2, 0.3]),
    loud: [[0, 0], [0.06, 0.7], [0.18, 1], [0.4, 0.68], [0.65, 0.36], [1, 0]],
  },
  finally: {
    time: 0.74,
    pitch: even([604, 622, 639, 655, 650, 627, 590]),
    f1: even([1620, 1700, 1720, 1720, 1700, 1600, 1500]),
    f2: even([3900, 4100, 4300, 4350, 4300, 4200, 4000]),
    fade: even([0.8, 0.8]),
    loud: [[0, 0], [0.07, 0.5], [0.3, 0.75], [0.52, 1], [0.74, 0.6], [1, 0]],
  },
  go: {
    time: 0.46,
    pitch: even([700, 735, 744, 711, 662, 608, 582]),
    f1: even([1020, 1030, 1030, 1000, 920, 880, 860]),
    f2: even([3050, 3200, 3350, 3400, 3600, 3750, 3800]),
    fade: even([0.2, 0.2]),
    loud: [[0, 0], [0.1, 0.6], [0.34, 1], [0.6, 0.78], [0.82, 0.36], [1, 0]],
  },
  together: {
    time: 0.6,
    pitch: even([640, 648, 653, 648, 621, 578, 545]),
    f1: even([890, 890, 880, 880, 880, 870, 860]),
    f2: even([3350, 3400, 3550, 3650, 3650, 3650, 3600]),
    fade: even([0.2, 0.2]),
    loud: [[0, 0], [0.07, 0.75], [0.25, 1], [0.5, 0.85], [0.75, 0.4], [1, 0]],
  },
};

// In the order they are first heard
const CALL_NAMES = ['please', 'help', 'forgotten', 'alone', 'longing'];
const WELCOME_NAMES = ['hi', 'back', 'together', 'finally', 'go'];

function meow(rate, id, name) {
  const cat = catVoice(id);
  const kind = CALLS[name] ?? WELCOMES[name];
  const base = cat.pitch * between(0.96, 1.04);
  const wide = cat.size * between(0.96, 1.04);
  // No two are sung quite the same, which matters most when one is held
  const loose = (points, by) => line(points.map(([t, v]) => [t, v * between(1 - by, 1 + by)]));
  const pitch = loose(kind.pitch, 0.015);
  const f1 = loose(kind.f1, 0.03);
  const f2 = loose(kind.f2, 0.03);
  const fade = line(kind.fade);
  return sing(rate, {
    size: 1,
    air: cat.air,
    time: kind.time * cat.long * between(0.93, 1.08),
    pitch: (t) => base * pitch(t),
    shape: (t) => [fade(t) + cat.soft, f1(t) * wide, f2(t) * wide, 5100 * wide, 7200 * wide],
    loud: loose(kind.loud, 0.06),
    rough: (t) => cat.raspy * clamp(t * 2, 0, 1),
  });
}

function bark(rate, { pitch, time, size, open = 1, air = 0.14 }) {
  const bend = line([[0, 0.95], [0.22, 1.35], [0.6, 0.98], [1, 0.62]]);
  return sing(rate, {
    time,
    size,
    air,
    bright: 1.1,
    pitch: (t) => pitch * bend(t),
    open: line([[0, 0.25], [0.28, open], [0.65, 0.7 * open], [1, 0.12]]),
    loud: line([[0, 0], [0.1, 0.9], [0.32, 1], [0.66, 0.55], [1, 0]]),
    rough: () => 0.12,
    roll: 70,
  });
}

function squeak(rate, pitch) {
  const bend = line([[0, 0.86], [0.45, 1.16], [1, 1.02]]);
  return sing(rate, {
    time: between(0.075, 0.1),
    size: 1.35,
    bright: 0.7,
    air: 0.05,
    pitch: (t) => pitch * bend(t),
    open: line([[0, 0.1], [0.5, 0.5], [1, 0.15]]),
    loud: line([[0, 0], [0.3, 1], [0.6, 0.75], [1, 0]]),
  });
}

/** A twitchy bunny nose. */
function sniff(rate) {
  const count = Math.round(rate * between(0.045, 0.06));
  const out = new Float32Array(count);
  const nose = band(rate, 1.6);
  const air = softNoise(rate, 4200);
  const f = between(2100, 2500);
  for (let i = 0; i < count; i++) out[i] = nose(air(), f) * 1.6 * Math.sin((Math.PI * i) / count) ** 1.5;
  return out;
}

function grumble(rate, asking) {
  const base = between(150, 168);
  const pitch = line(asking ? [[0, 0.86], [0.5, 0.95], [1, 1.4]] : [[0, 0.92], [0.35, 1.22], [1, 0.72]]);
  return sing(rate, {
    time: asking ? between(0.3, 0.36) : between(0.46, 0.56),
    size: 0.74,
    bright: 0.95,
    air: 0.1,
    pitch: (t) => base * pitch(t),
    open: line(asking ? [[0, 0.05], [0.6, 0.3], [1, 0.2]] : [[0, 0.08], [0.4, 0.85], [1, 0.15]]),
    loud: line([[0, 0], [0.12, 0.7], [0.45, 1], [0.75, 0.72], [1, 0]]),
    rough: () => 0.42,
    roll: 24,
  });
}

function bells(rate) {
  const out = new Float32Array(Math.round(rate * 0.75));
  for (const at of [0, 0.09, 0.17, 0.3]) {
    const start = Math.round((at + between(0, 0.02)) * rate);
    for (const tone of [3950, 5230, 6710]) {
      const f = tone * between(0.985, 1.015);
      const gain = between(0.5, 1) * (3950 / tone);
      for (let i = 0; start + i < out.length && i < rate * 0.4; i++) out[start + i] += gain * Math.sin((TAU * f * i) / rate) * Math.exp(-i / (rate * 0.07));
    }
  }
  return out;
}

/** Hello from a character you just picked. `take` counts up, so that each one is another meow. */
export function greeting(rate, voice, id, take = 0) {
  if (voice === 'fox') {
    const out = new Float32Array(Math.round(rate * 0.5));
    const pitch = between(610, 670);
    add(out, bark(rate, { pitch, time: 0.13, size: 1.12 }), rate, 0);
    add(out, bark(rate, { pitch: pitch * 1.1, time: 0.16, size: 1.12 }), rate, between(0.19, 0.22), 0.9);
    return finish(out, rate, -25);
  }
  if (voice === 'dog') {
    const out = new Float32Array(Math.round(rate * 0.5));
    const pitch = between(325, 360);
    add(out, bark(rate, { pitch, time: 0.15, size: 0.9 }), rate, 0);
    add(out, bark(rate, { pitch: pitch * 1.07, time: 0.17, size: 0.9 }), rate, between(0.22, 0.26), 0.95);
    return finish(out, rate, -25);
  }
  if (voice === 'bunny') {
    const out = new Float32Array(Math.round(rate * 0.5));
    for (const at of [0, 0.075]) add(out, sniff(rate), rate, at, 0.25);
    const pitch = between(1010, 1090);
    add(out, squeak(rate, pitch), rate, 0.17);
    add(out, squeak(rate, pitch * 1.14), rate, between(0.27, 0.3), 0.9);
    return finish(out, rate, -28);
  }
  if (voice === 'bear') return finish(grumble(rate, false), rate, -25);
  const voiced = finish(meow(rate, id, CALL_NAMES[take % CALL_NAMES.length]), rate, -25, 0.08);
  if (!catVoice(id).bells) return voiced;
  const out = new Float32Array(Math.max(voiced.length, Math.round(rate * 0.85)));
  return add(add(out, voiced, rate, 0), finish(bells(rate), rate, -38), rate, 0.05);
}

/** A shorter, softer one when it peeks back in: happy to see you again. */
export function hello(rate, voice, id, take = 0) {
  if (voice === 'fox') return finish(bark(rate, { pitch: between(640, 700), time: 0.14, size: 1.14, open: 0.6 }), rate, -29);
  if (voice === 'dog') return finish(bark(rate, { pitch: between(330, 370), time: 0.13, size: 0.9, open: 0.45, air: 0.2 }), rate, -29);
  if (voice === 'bear') return finish(grumble(rate, true), rate, -28);
  if (voice === 'bunny') {
    const out = new Float32Array(Math.round(rate * 0.32));
    for (const at of [0, 0.07, 0.14]) add(out, sniff(rate), rate, at, 0.4);
    return finish(add(out, squeak(rate, between(1040, 1120)), rate, 0.21, 0.8), rate, -31);
  }
  return finish(meow(rate, id, WELCOME_NAMES[take % WELCOME_NAMES.length]), rate, -27, 0.08);
}

/** One soft paw on a soft floor. */
function paw(rate, weight = 1) {
  const count = Math.round(rate * 0.11);
  const out = new Float32Array(count);
  const f = between(175, 200) / weight;
  const fur = band(rate, 0.9);
  const soft = softNoise(rate, 1700);
  let phase = 0;
  for (let i = 0; i < count; i++) {
    const t = i / rate;
    phase += (f * (0.62 + 0.75 * Math.exp(-t / 0.012))) / rate;
    const press = 1 - Math.exp(-t / 0.0016);
    out[i] = press * (Math.sin(TAU * phase) * Math.exp(-t / (0.024 * weight)) + fur(soft(), 700 / weight) * 4 * Math.exp(-t / 0.012));
  }
  return out;
}

export function tap(rate, both) {
  const out = new Float32Array(Math.round(rate * 0.18));
  add(out, paw(rate, between(0.9, 1.05)), rate, 0);
  if (both) add(out, paw(rate, 1.12), rate, between(0.045, 0.06), 0.9);
  return finish(out, rate, both ? -38 : -41, 0.08);
}

/** Feet that land after a hop. */
export function landing(rate) {
  const out = new Float32Array(Math.round(rate * 0.2));
  add(out, paw(rate, 1.3), rate, 0);
  add(out, paw(rate, 1.15), rate, between(0.03, 0.045), 0.7);
  return finish(out, rate, -38, 0.1);
}

/** Cloth or fur that gets rubbed: it swells and fades, with the odd catch in it. */
function rustle(rate, { time, from, to, peak = 0.45 }) {
  const count = Math.round(time * rate);
  const out = new Float32Array(count);
  const cloth = softNoise(rate, 2600);
  const near = band(rate, 0.9);
  const sweep = line([[0, from], [peak, to], [1, from * 0.85]]);
  let catches = 0.5;
  let target = 0.5;
  for (let i = 0; i < count; i++) {
    const t = i / count;
    if (i % Math.round(rate * 0.011) === 0) target = Math.random();
    catches += (target - catches) * (90 / rate) * 4;
    const swell = Math.sin(Math.PI * (t < peak ? (0.5 * t) / peak : 0.5 + (0.5 * (t - peak)) / (1 - peak))) ** 1.4;
    out[i] = near(cloth(), sweep(t)) * swell * (0.45 + 1.1 * catches);
  }
  return out;
}

/** Both paws get hold of something: a soft clasp and a rub. */
export function grab(rate) {
  const out = new Float32Array(Math.round(rate * 0.48));
  add(out, paw(rate, 0.9), rate, 0.03, 0.16);
  add(out, rustle(rate, { time: between(0.36, 0.43), from: between(650, 780), to: between(1350, 1600) }), rate, 0, 1);
  return finish(out, rate, -35, 0.1);
}

/** And let go of it again: a small drop, and the paws brush off. */
export function letGo(rate) {
  const out = new Float32Array(Math.round(rate * 0.32));
  add(out, paw(rate, between(1.05, 1.2)), rate, 0, 0.6);
  add(out, rustle(rate, { time: between(0.17, 0.22), from: 1000, to: 720, peak: 0.2 }), rate, 0.012, 0.75);
  return finish(out, rate, -38, 0.12);
}

/** Fur over a soft floor while it rolls, `speed` 0 to 1. */
export function tumble(rate, speed) {
  const count = Math.round(rate * lerp(0.3, 0.2, speed));
  const out = new Float32Array(count);
  const fur = band(rate, 0.8);
  const soft = softNoise(rate, lerp(1000, 1700, speed));
  let ruffle = 0;
  for (let i = 0; i < count; i++) {
    const t = i / count;
    ruffle += (noise() - ruffle) * 0.012;
    out[i] = fur(soft(), lerp(420, 900, speed) * (0.8 + 0.5 * Math.sin(Math.PI * t))) * Math.sin(Math.PI * t) ** 2 * (0.75 + 3 * ruffle);
  }
  return finish(out, rate, lerp(-43, -37, speed), 0);
}

/** Off it goes: quick little feet and a "fwip". */
export function dash(rate) {
  const out = new Float32Array(Math.round(rate * 0.42));
  let at = 0;
  for (let i = 0; i < 5; i++) {
    add(out, paw(rate, 0.85), rate, at, lerp(0.8, 0.3, i / 4));
    at += lerp(0.055, 0.038, i / 4);
  }
  const wind = band(rate, 1.1);
  const soft = softNoise(rate, 2300);
  const count = Math.round(rate * 0.3);
  const start = Math.round(rate * 0.04);
  const sweep = line([[0, 480], [0.45, 1700], [1, 900]]);
  for (let i = 0; i < count; i++) {
    const t = i / count;
    out[start + i] += wind(soft(), sweep(t)) * 2 * Math.sin(Math.PI * t ** 0.7) ** 2;
  }
  return finish(out, rate, -34, 0.05);
}

/** Round and round, `fall` seconds until it drops on its back and sees stars. */
export function dizzy(rate, voice, id, fall) {
  const out = new Float32Array(Math.round(rate * (fall + 1.1)));
  const cat = { cat: { pitch: 545 * catVoice(id).pitch, size: 1.02 }, fox: { pitch: 560, size: 1.1 }, bunny: { pitch: 900, size: 1.3 }, dog: { pitch: 370, size: 0.92 }, bear: { pitch: 210, size: 0.78 } }[voice];
  const round = line([[0, 0.8], [0.3, 1.18], [1, 0.62]]);
  const time = fall * 0.86;
  const turns = 4.5;
  const mouth = (t) => 0.32 + 0.26 * Math.sin(TAU * turns * t);
  add(out, sing(rate, {
    size: cat.size,
    air: 0.06,
    time,
    pitch: (t) => cat.pitch * round(t) * (1 + 0.09 * Math.sin(TAU * turns * t)),
    open: mouth,
    shape: voice === 'cat' ? (t) => [0.4, lerp(700, 1500, mouth(t)), lerp(2500, 3100, mouth(t)), 5100, 7200] : null,
    loud: line([[0, 0], [0.12, 0.7], [0.5, 0.85], [0.85, 0.6], [1, 0]]),
  }), rate, 0.08, 0.5);
  const sung = finish(out, rate, -30);
  add(sung, finish(add(new Float32Array(Math.round(rate * 0.25)), paw(rate, 1.6), rate, 0), rate, -38, 0.12), rate, fall);
  const stars = new Float32Array(Math.round(rate * 0.8));
  [1560, 1975, 1760, 2350].forEach((f, k) => {
    const start = Math.round(rate * k * 0.13);
    for (let i = 0; start + i < stars.length; i++) stars[start + i] += Math.sin((TAU * f * i) / rate) * Math.min(1, i / (rate * 0.004)) * Math.exp(-i / (rate * 0.09)) * (1 - k * 0.15);
  });
  return add(sung, finish(stars, rate, -41, 0.3), rate, fall + 0.16);
}

// How each of them purrs: beats a second, how deep (below 1 is higher), how loud
const PURRS = { cat: [26, 1, 0], fox: [28, 0.86, -2], bunny: [33, 0.7, -4], dog: [22, 1.1, -2], bear: [18, 1.35, 0] };

/** Adds purring to `out`: `breaths` are [seconds, how loud, how high]. Out-breaths are deeper and louder than in-breaths. */
function purrInto(out, rate, voice, breaths, at = 0) {
  const [beats, depth] = PURRS[voice];
  // Each beat makes the chest ring for a moment. The upper tones are what small speakers can play
  const rings = [[92, 0.018, 0.7], [178, 0.013, 1], [345, 0.0085, 0.9], [640, 0.0055, 0.5], [1150, 0.003, 0.2]];
  const length = Math.round(rate * 0.075);
  let begin = at;
  for (const [time, loud, lift] of breaths) {
    const count = Math.round(time * beats * lift);
    for (let b = 0; b < count; b++) {
      const u = (b + 0.5) / count;
      const swell = loud * Math.sin(Math.PI * u) ** 0.55 * between(0.82, 1.1);
      const start = Math.round((begin + (b + between(-0.06, 0.06)) * (time / count)) * rate);
      const pitch = (lift / depth) * between(0.95, 1.05);
      for (const [f, ring, height] of rings) {
        // A tone that dies away, each sample from the two before it
        const step = (TAU * f * pitch) / rate;
        const fade = Math.exp(-1 / (ring * rate));
        const turn = 2 * fade * Math.cos(step);
        let before = 0;
        let wave = height * between(0.8, 1.2) * swell * Math.sin(step) * fade;
        for (let i = 1; i < length; i++) {
          out[(start + i + out.length) % out.length] += wave;
          const after = turn * wave - fade * fade * before;
          before = wave;
          wave = after;
        }
      }
    }
    begin += time;
  }
  return out;
}

/** Two breaths of purring that go round without a seam. */
export function purrLoop(rate, voice) {
  const breaths = [[1.15, 1, 1], [0.95, 0.62, 1.1], [1.2, 0.94, 0.98], [0.9, 0.66, 1.12]];
  const total = breaths.reduce((sum, [time]) => sum + time, 0);
  const out = purrInto(new Float32Array(Math.round(total * rate)), rate, voice, breaths);
  const level = PURRS[voice][2];
  let power = 0;
  let deep = 0;
  const cut = 1 - Math.exp((-TAU * 280) / rate);
  for (const x of out) {
    deep += (x - deep) * cut;
    power += (x - deep) ** 2;
  }
  const gain = 10 ** ((-36 + level) / 20) / Math.sqrt(power / out.length);
  return out.map((x) => Math.tanh(x * gain * 1.2) / 1.2);
}

// How the others snore: how small the nose is, how heavy the breath
const SNORERS = { fox: [1.1, 0.85], bunny: [1.35, 0.6], dog: [0.9, 1.15], bear: [0.75, 1.5] };

/** Air through a small nose. `snore` (0 to 1) lets it flutter, `beats` times a second. */
function breath(rate, { time, from, to, snore = 0, beats = 25, peak = 0.45 }) {
  const count = Math.round(time * rate);
  const out = new Float32Array(count);
  const air = softNoise(rate, 1100);
  const nose = band(rate, 1.3);
  const deep = band(rate, 1.6);
  let beat = between(0, 1);
  for (let i = 0; i < count; i++) {
    const t = i / count;
    const x = air();
    const swell = Math.sin(Math.PI * (t < peak ? (0.5 * t) / peak : 0.5 + (0.5 * (t - peak)) / (1 - peak))) ** 1.6;
    beat += (beats * (1 + 0.12 * Math.sin(TAU * 1.7 * t))) / rate;
    const flap = 1 - snore + snore * 2.1 * (0.5 - 0.5 * Math.cos(TAU * beat)) ** 3;
    out[i] = (nose(x, lerp(from, to, t)) + 0.45 * deep(x, lerp(from, to, t) * 0.45)) * swell * flap;
  }
  return out;
}

/**
 * Falling asleep, about 6 seconds: cats purr, the others snore a little, and both fade away. It goes with the belly, which
 * rises and falls every 1.8 seconds from the moment it sleeps, `asleep` seconds after this starts.
 */
export function doze(rate, voice, asleep) {
  const full = asleep + 0.45; // the first time the belly is full
  const out = new Float32Array(Math.round(rate * (full + 4.6)));
  if (voice === 'cat') {
    purrInto(out, rate, voice, [[full, 0.55, 1.1], [0.9, 0.85, 1], [0.9, 0.52, 1.1], [0.9, 0.6, 0.98], [0.9, 0.34, 1.1], [0.9, 0.26, 0.98]]);
    return finish(out, rate, -40, 0.06);
  }
  const [small, weight] = SNORERS[voice];
  [[0.62, 0.56], [0.5, 0.42], [0.34, 0.22]].forEach(([inward, outward], k) => {
    const at = full + 1.8 * k;
    add(out, breath(rate, { time: 0.8, from: 950 * small, to: 1250 * small, snore: 0.95, beats: 25 * Math.sqrt(small), peak: 0.6 }), rate, at - 0.84, inward * 1.1);
    add(out, breath(rate, { time: 0.96, from: 780 * small, to: 480 * small, peak: 0.3 }), rate, at, outward);
  });
  return finish(out, rate, -42.5 + 2.5 * Math.log2(weight), 0.08);
}

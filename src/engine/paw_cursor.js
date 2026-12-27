// Character-matched sculpted plush Paw Cursor renderer
// Adapts fur coat, stripes/patches/socks, toe-bean tones, species details, and high-contrast edge rim to every character!

function hexToRgb(hex) {
  if (!hex || typeof hex !== 'string' || !hex.startsWith('#') || hex.length < 7) return [235, 130, 36];
  return [
    parseInt(hex.slice(1, 3), 16),
    parseInt(hex.slice(3, 5), 16),
    parseInt(hex.slice(5, 7), 16),
  ];
}

function shadeHex(hex, amount) {
  const [r, g, b] = hexToRgb(hex);
  const clampByte = (v) => Math.max(0, Math.min(255, Math.round(v)));
  const nr = clampByte(r + amount);
  const ng = clampByte(g + amount);
  const nb = clampByte(b + amount);
  return `#${nr.toString(16).padStart(2, '0')}${ng.toString(16).padStart(2, '0')}${nb.toString(16).padStart(2, '0')}`;
}

function hexLuminance(hex) {
  const [r, g, b] = hexToRgb(hex);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
}

// 4 harmoniously arched plush toes + plump cushioned palm
const TOES = [
  { x: -8.2, y: -2.2, rx: 3.15, ry: 4.15, rot: -0.44 },
  { x: -3.0, y: -6.8, rx: 3.35, ry: 4.55, rot: -0.14 },
  { x:  3.0, y: -6.8, rx: 3.35, ry: 4.55, rot:  0.14 },
  { x:  8.2, y: -2.2, rx: 3.15, ry: 4.15, rot:  0.44 },
];

function fillUnifiedPawBase(ctx, expand = 0) {
  // Draw overlapping toes + palm + soft inner webbing so the silhouette is plush and gap-free
  for (const t of TOES) {
    ctx.beginPath();
    ctx.ellipse(t.x, t.y, t.rx + expand, t.ry + expand, t.rot, 0, Math.PI * 2);
    ctx.fill();
  }
  // Soft rounded bridge connecting toes cleanly into palm (zero pinched gaps!)
  ctx.beginPath();
  ctx.ellipse(0, -1.2, 8.2 + expand, 5.2 + expand, 0, 0, Math.PI * 2);
  ctx.fill();

  // Cushioned main paw palm
  ctx.beginPath();
  ctx.moveTo(0, -3.4 - expand);
  ctx.bezierCurveTo(6.6 + expand, -3.4 - expand, 10.6 + expand, 1.4, 9.4 + expand, 6.2 + expand * 0.6);
  ctx.bezierCurveTo(8.2 + expand, 10.4 + expand, 4.2, 11.4 + expand, 0, 11.2 + expand);
  ctx.bezierCurveTo(-4.2, 11.4 + expand, -8.2 - expand, 10.4 + expand, -9.4 - expand, 6.2 + expand * 0.6);
  ctx.bezierCurveTo(-10.6 - expand, 1.4, -6.6 - expand, -3.4 - expand, 0, -3.4 - expand);
  ctx.closePath();
  ctx.fill();
}

function clipUnifiedPaw(ctx) {
  // Single clean clip path matching the exact silhouette for coat markings / socks / spots
  ctx.beginPath();
  for (const t of TOES) {
    ctx.moveTo(t.x + t.rx, t.y);
    ctx.ellipse(t.x, t.y, t.rx, t.ry, t.rot, 0, Math.PI * 2);
  }
  ctx.moveTo(8.2, -1.2);
  ctx.ellipse(0, -1.2, 8.2, 5.2, 0, 0, Math.PI * 2);
  ctx.moveTo(0, -3.4);
  ctx.bezierCurveTo(6.6, -3.4, 10.6, 1.4, 9.4, 6.2);
  ctx.bezierCurveTo(8.2, 10.4, 4.2, 11.4, 0, 11.2);
  ctx.bezierCurveTo(-4.2, 11.4, -8.2, 10.4, -9.4, 6.2);
  ctx.bezierCurveTo(-10.6, 1.4, -6.6, -3.4, 0, -3.4);
  ctx.closePath();
  ctx.clip();
}

function getBeanColor(skin, isDarkCoat) {
  if (skin.species === 'bear') return skin.belly || '#cfa47c';
  if (skin.pattern === 'siamese') return '#7d5b49';
  if (skin.pattern === 'fox') return '#8e5a44';
  if (skin.species === 'dog') return '#5e3c2a';
  if (isDarkCoat) return '#d9849c'; // Iconic warm rose toe beans on black/dark cats!
  return '#f28fa8'; // Classic soft rosy pink toe beans
}

/**
 * Renders a sculpted, character-matched Cat/Animal Paw cursor.
 * Hotspot (x, y) aligns precisely with the upper-left pointing toe tip for crisp clicking!
 * Returns the exact dirty bounding rect { x, y, w, h } for low-CPU overlay clearing.
 */
export function drawCharacterPawCursor(ctx, x, y, skin, options = {}) {
  const {
    tilt = 0,
    squish = 0,
    size = 0.85,
    stickerOutline = false,
  } = options;

  const coat = skin?.coat || '#eb8224';
  // Use the character's actual foot/paw fur (`pawTip`) as the primary paw color!
  // Brighten cream/white sock paws (like Orange Tabby's white paws, Tuxedo, Bunny, Calico, Puppy)
  // to clean crisp white so they never look muddy or yellow.
  let pawFur = skin?.pawTip || coat;
  const rawLum = hexLuminance(pawFur);
  const isWhiteSock = rawLum > 0.80 || skin?.id === 'marmalade';
  if (isWhiteSock) {
    pawFur = '#fdfcf9';
  }
  const hasDistinctSock = Boolean(skin?.pawTip && skin.pawTip.toLowerCase() !== coat.toLowerCase());
  const furLight = isWhiteSock ? '#ffffff' : hasDistinctSock ? shadeHex(pawFur, 20) : (skin?.coatLight || shadeHex(pawFur, 22));
  const furDark = isWhiteSock ? '#e8e4dc' : hasDistinctSock ? shadeHex(pawFur, -22) : (skin?.coatDark || shadeHex(pawFur, -22));
  const lum = hexLuminance(pawFur);
  const isDark = lum < 0.26;
  const isVeryLight = lum > 0.78;

  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(-0.14 + tilt);
  const s = size;
  ctx.scale(s * (1 + squish * 0.14), s * (1 - squish * 0.14));
  // Center the paw directly on the (x, y) click hotspot so pressing with the center of the paw clicks right on target!
  ctx.translate(0, -0.5);

  // 1. Soft drop shadow for clear depth on any window
  ctx.save();
  ctx.translate(1.2, 2.2);
  ctx.fillStyle = isDark ? 'rgba(0, 0, 0, 0.34)' : 'rgba(18, 16, 14, 0.24)';
  fillUnifiedPawBase(ctx, 1.5);
  ctx.restore();

  // 2. High-contrast visibility rim (white/light rim on dark paws like Midnight/Fox/Siamese so they pop on dark mode,
  //    crisp dark contour on white paws like Orange Tabby/Tuxedo/Bunny so they pop on bright pages!)
  if (stickerOutline) {
    ctx.fillStyle = '#ffffff';
    fillUnifiedPawBase(ctx, 3.0);
  }
  if (isDark) {
    ctx.fillStyle = 'rgba(255, 255, 255, 0.82)';
    fillUnifiedPawBase(ctx, 1.75);
  } else {
    ctx.fillStyle = isVeryLight ? 'rgba(26, 22, 20, 0.88)' : 'rgba(28, 20, 14, 0.84)';
    fillUnifiedPawBase(ctx, 1.55);
  }

  // 3. Plush 3D-shaded paw fur fill matching the character's actual paws!
  const furGrad = ctx.createRadialGradient(-2.8, -3.2, 1.5, 0, 2.2, 14.5);
  furGrad.addColorStop(0, furLight);
  furGrad.addColorStop(0.62, pawFur);
  furGrad.addColorStop(1, furDark);
  ctx.fillStyle = furGrad;
  fillUnifiedPawBase(ctx, 0);

  // 4. Clipped character-specific coat markings (clean paws — no tacked-on bottom stripe!)
  ctx.save();
  clipUnifiedPaw(ctx);

  if (skin?.pattern === 'tabby' && skin.stripe && !hasDistinctSock) {
    ctx.strokeStyle = skin.stripe;
    ctx.lineCap = 'round';
    ctx.lineWidth = 2.0;
    for (const yOff of [5.2, 8.6]) {
      ctx.beginPath();
      ctx.moveTo(-10, yOff - 0.8);
      ctx.quadraticCurveTo(-5.5, yOff + 0.8, -2.5, yOff);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(10, yOff - 0.8);
      ctx.quadraticCurveTo(5.5, yOff + 0.8, 2.5, yOff);
      ctx.stroke();
    }
  } else if (skin?.pattern === 'calico') {
    // Calico: playful orange & chocolate patches along the edge!
    ctx.fillStyle = skin.stripe || '#e57e25';
    ctx.beginPath();
    ctx.arc(-7.4, 7.6, 5.4, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = skin.patchDark || '#5d3e2c';
    ctx.beginPath();
    ctx.arc(7.4, 7.8, 5.2, 0, Math.PI * 2);
    ctx.fill();
  } else if (skin?.pattern === 'spotted' && skin.stripe) {
    // Puppy: cute brown coat spot near the edge of the paw!
    ctx.fillStyle = skin.stripe;
    ctx.beginPath();
    ctx.arc(7.2, 7.2, 5.2, 0, Math.PI * 2);
    ctx.fill();
  }

  // Santa Paws festive red & snowy cuff at base of paw
  if (skin?.accessory === 'santa') {
    ctx.fillStyle = '#d92d2d';
    ctx.fillRect(-12, 7.6, 24, 5);
    ctx.fillStyle = '#f8f6f0';
    ctx.fillRect(-12, 6.4, 24, 2.0);
  }

  ctx.restore();

  // 5. Tiny bear claw nubs on top of toes for Bear species
  if (skin?.species === 'bear') {
    ctx.fillStyle = '#2d1c10';
    for (const t of TOES) {
      ctx.save();
      ctx.translate(t.x, t.y);
      ctx.rotate(t.rot);
      ctx.beginPath();
      ctx.ellipse(0, -t.ry - 0.2, 0.95, 1.45, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
  }

  // 6. Sculpted plush toe beans + plump heart-shaped main palm pad (with glossy highlights!)
  const beanColor = getBeanColor(skin || {}, isDark);

  for (const t of TOES) {
    ctx.save();
    ctx.translate(t.x, t.y + 0.35);
    ctx.rotate(t.rot);
    ctx.beginPath();
    ctx.ellipse(0, 0, t.rx * 0.58, t.ry * 0.56, 0, 0, Math.PI * 2);
    ctx.fillStyle = beanColor;
    ctx.fill();
    // Subtle glossy bean catchlight
    ctx.beginPath();
    ctx.ellipse(-0.55, -0.8, t.rx * 0.20, t.ry * 0.18, 0, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(255, 255, 255, 0.42)';
    ctx.fill();
    ctx.restore();
  }

  // Plump rounded heart/trilobe main pad
  ctx.beginPath();
  ctx.moveTo(0, -0.4);
  ctx.bezierCurveTo(2.4, -0.4, 3.8, 1.0, 5.2, 2.8);
  ctx.bezierCurveTo(6.6, 4.8, 5.2, 7.6, 2.6, 7.5);
  ctx.bezierCurveTo(1.2, 7.4, 0.7, 6.4, 0, 6.4);
  ctx.bezierCurveTo(-0.7, 6.4, -1.2, 7.4, -2.6, 7.5);
  ctx.bezierCurveTo(-5.2, 7.6, -6.6, 4.8, -5.2, 2.8);
  ctx.bezierCurveTo(-3.8, 1.0, -2.4, -0.4, 0, -0.4);
  ctx.closePath();
  ctx.fillStyle = beanColor;
  ctx.fill();

  // Soft glossy highlight on main pad
  ctx.beginPath();
  ctx.ellipse(-1.4, 2.3, 1.6, 1.0, -0.35, 0, Math.PI * 2);
  ctx.fillStyle = 'rgba(255, 255, 255, 0.36)';
  ctx.fill();

  ctx.restore();

  const pad = Math.ceil(26 * s);
  return {
    x: Math.floor(x - pad),
    y: Math.floor(y - pad),
    w: pad * 2,
    h: pad * 2,
  };
}

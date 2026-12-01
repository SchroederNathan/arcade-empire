export const BAYER2 = [
  [0, 2],
  [3, 1],
];

export function dithered(x, y, level) {
  return BAYER2[y & 1][x & 1] < level;
}

export function rgba(hex) {
  if (Array.isArray(hex)) return hex.length === 4 ? hex : [hex[0], hex[1], hex[2], 255];
  const digits = hex.replace('#', '');
  if (!/^([0-9a-f]{6}|[0-9a-f]{8})$/i.test(digits)) throw new Error(`rgba: ${hex}`);
  const n = (at) => parseInt(digits.slice(at, at + 2), 16);
  return [n(0), n(2), n(4), digits.length === 8 ? n(6) : 255];
}

export function toHex([r, g, b, a = 255]) {
  const ch = (v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0');
  return a === 255 ? `#${ch(r)}${ch(g)}${ch(b)}` : `#${ch(r)}${ch(g)}${ch(b)}${ch(a)}`;
}

export function withAlpha(colour, alpha) {
  const [r, g, b] = rgba(colour);
  return [r, g, b, Math.max(0, Math.min(255, Math.round(alpha)))];
}

export function shade(hex, factor) {
  const [r, g, b, a] = rgba(hex);
  const channel = (v) => Math.max(0, Math.min(255, Math.round(v * factor))).toString(16).padStart(2, '0');
  return `#${channel(r)}${channel(g)}${channel(b)}${a.toString(16).padStart(2, '0')}`;
}

export function mix(a, b, t) {
  const ca = rgba(a), cb = rgba(b);
  return [
    Math.round(ca[0] + (cb[0] - ca[0]) * t),
    Math.round(ca[1] + (cb[1] - ca[1]) * t),
    Math.round(ca[2] + (cb[2] - ca[2]) * t),
    Math.round(ca[3] + (cb[3] - ca[3]) * t),
  ];
}

function rgbToHsv(r, g, b) {
  const rn = r / 255, gn = g / 255, bn = b / 255;
  const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn), d = max - min;
  let h = 0;
  if (d > 0) {
    if (max === rn) h = 60 * (((gn - bn) / d) % 6);
    else if (max === gn) h = 60 * ((bn - rn) / d + 2);
    else h = 60 * ((rn - gn) / d + 4);
  }
  if (h < 0) h += 360;
  return [h, max === 0 ? 0 : d / max, max];
}

function hsvToRgb(h, s, v) {
  const hh = ((h % 360) + 360) % 360;
  const c = v * s, x = c * (1 - Math.abs(((hh / 60) % 2) - 1)), m = v - c;
  let r = 0, g = 0, b = 0;
  if (hh < 60) [r, g, b] = [c, x, 0];
  else if (hh < 120) [r, g, b] = [x, c, 0];
  else if (hh < 180) [r, g, b] = [0, c, x];
  else if (hh < 240) [r, g, b] = [0, x, c];
  else if (hh < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
}

function shiftHueToward(h, target, step) {
  let diff = ((target - h + 540) % 360) - 180;
  if (Math.abs(diff) <= step) return target;
  return (h + Math.sign(diff) * step + 360) % 360;
}

/** Returns `[dark2, dark1, base, light1, light2]` as hex strings with hue-shifted shading. */
export function ramp(hex) {
  const [r, g, b, a] = rgba(hex);
  const [h, s, v] = rgbToHsv(r, g, b);
  const isGrey = s < 0.08;
  const make = (steps, dark) => {
    const target = dark ? 265 : 48;
    const hue = isGrey ? target : shiftHueToward(h, target, (dark ? 14 : 10) * steps);
    const sat = isGrey
      ? (dark ? 0.12 : 0.06)
      : Math.max(0, Math.min(1, s * Math.pow(dark ? 1.1 : 0.86, steps)));
    const val = Math.max(0.04, Math.min(1, v * Math.pow(dark ? 0.78 : 1.16, steps)));
    return toHex([...hsvToRgb(hue, sat, val), a]);
  };
  return [make(2, true), make(1, true), toHex([r, g, b, a]), make(1, false), make(2, false)];
}

/** Deterministic integer hash in `[0, 1)` with no lattice alignment. */
export function hash2(x, y, seed = 0) {
  let h = (Math.imul(x | 0, 374761393) + Math.imul(y | 0, 668265263) + Math.imul(seed | 0, 2246822519)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = h ^ (h >>> 16);
  return (h >>> 0) / 4294967296;
}

export class Canvas {
  constructor(width, height) {
    this.width = width;
    this.height = height;
    this.pixels = new Uint8Array(width * height * 4);
  }

  get(x, y) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return [0, 0, 0, 0];
    const i = (y * this.width + x) * 4;
    return [this.pixels[i], this.pixels[i + 1], this.pixels[i + 2], this.pixels[i + 3]];
  }

  set(x, y, colour) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    this.pixels.set(typeof colour === 'string' ? rgba(colour) : colour, (y * this.width + x) * 4);
  }

  /** Porter-Duff straight-alpha source-over compositing. */
  blend(x, y, colour) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    const src = typeof colour === 'string' ? rgba(colour) : colour;
    const sa = src[3] / 255;
    if (sa <= 0) return;
    const i = (y * this.width + x) * 4, p = this.pixels;
    const da = p[i + 3] / 255;
    if (sa >= 1 || da <= 0) {
      p.set(src, i);
      return;
    }
    const oa = sa + da * (1 - sa);
    p[i] = Math.round((src[0] * sa + p[i] * da * (1 - sa)) / oa);
    p[i + 1] = Math.round((src[1] * sa + p[i + 1] * da * (1 - sa)) / oa);
    p[i + 2] = Math.round((src[2] * sa + p[i + 2] * da * (1 - sa)) / oa);
    p[i + 3] = Math.round(oa * 255);
  }

  plot(x, y, colour, { over = false, dither } = {}) {
    const chosen = dither && dithered(x, y, dither.level) ? dither.colour : colour;
    if (over) this.blend(x, y, chosen);
    else this.set(x, y, chosen);
  }

  alpha(x, y) {
    return x < 0 || y < 0 || x >= this.width || y >= this.height ? 0 : this.pixels[(y * this.width + x) * 4 + 3];
  }

  /** Fills a polygon. A pixel is inside when its centre is inside (even-odd rule). */
  fill(points, colour, opts = {}) {
    const value = rgba(colour);
    const dither = opts.dither ? { level: opts.dither.level, colour: rgba(opts.dither.colour) } : null;
    const over = Boolean(opts.over);
    const top = Math.max(0, Math.floor(Math.min(...points.map((p) => p[1]))));
    const bottom = Math.min(this.height - 1, Math.ceil(Math.max(...points.map((p) => p[1]))));
    for (let y = top; y <= bottom; y++) {
      const centre = y + 0.5, crossings = [];
      for (let i = 0; i < points.length; i++) {
        const [ax, ay] = points[i], [bx, by] = points[(i + 1) % points.length];
        if (ay <= centre === by <= centre) continue;
        crossings.push(ax + ((centre - ay) / (by - ay)) * (bx - ax));
      }
      crossings.sort((a, b) => a - b);
      for (let i = 0; i + 1 < crossings.length; i += 2) {
        const start = Math.max(0, Math.ceil(crossings[i] - 0.5));
        const end = Math.min(this.width - 1, Math.floor(crossings[i + 1] - 0.5));
        for (let x = start; x <= end; x++) {
          const c = dither && dithered(x, y, dither.level) ? dither.colour : value;
          if (over) this.blend(x, y, c);
          else this.set(x, y, c);
        }
      }
    }
  }

  rect(x, y, width, height, colour, opts = {}) {
    const value = rgba(colour);
    const dither = opts.dither ? { level: opts.dither.level, colour: rgba(opts.dither.colour) } : null;
    const over = Boolean(opts.over);
    const x0 = Math.round(x), y0 = Math.round(y), x1 = Math.round(x + width), y1 = Math.round(y + height);
    for (let j = y0; j < y1; j++) {
      for (let i = x0; i < x1; i++) {
        const c = dither && dithered(i, j, dither.level) ? dither.colour : value;
        if (over) this.blend(i, j, c);
        else this.set(i, j, c);
      }
    }
  }

  line(x0, y0, x1, y1, colour, { over = false } = {}) {
    const value = rgba(colour);
    let ix0 = Math.round(x0), iy0 = Math.round(y0), ix1 = Math.round(x1), iy1 = Math.round(y1);
    const dx = Math.abs(ix1 - ix0), dy = Math.abs(iy1 - iy0);
    const sx = ix0 < ix1 ? 1 : -1, sy = iy0 < iy1 ? 1 : -1;
    let err = dx - dy;
    while (true) {
      if (over) this.blend(ix0, iy0, value);
      else this.set(ix0, iy0, value);
      if (ix0 === ix1 && iy0 === iy1) break;
      const e2 = err * 2;
      if (e2 > -dy) { err -= dy; ix0 += sx; }
      if (e2 < dx) { err += dx; iy0 += sy; }
    }
  }

  circle(cx, cy, r, colour, { over = false } = {}) {
    const value = rgba(colour);
    const x0 = Math.floor(cx - r), x1 = Math.ceil(cx + r), y0 = Math.floor(cy - r), y1 = Math.ceil(cy + r);
    const r2 = r * r;
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const dx = x + 0.5 - cx, dy = y + 0.5 - cy;
        if (dx * dx + dy * dy <= r2) {
          if (over) this.blend(x, y, value);
          else this.set(x, y, value);
        }
      }
    }
  }

  stamp(bitmap, palette, x, y, { over = true, flipX = false } = {}) {
    const parsed = {};
    for (const [key, val] of Object.entries(palette)) parsed[key] = rgba(val);
    const ox = Math.round(x), oy = Math.round(y);
    for (let row = 0; row < bitmap.length; row++) {
      const line = bitmap[row];
      for (let col = 0; col < line.length; col++) {
        const ch = line[flipX ? line.length - 1 - col : col];
        if (ch === '.' || ch === ' ') continue;
        const c = parsed[ch];
        if (!c) continue;
        if (over) this.blend(ox + col, oy + row, c);
        else this.set(ox + col, oy + row, c);
      }
    }
  }

  /** Legacy destructive outline kept for transitional callers. */
  outline(colour) {
    const value = rgba(colour), edge = [];
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        if (this.alpha(x, y) && !(this.alpha(x - 1, y) && this.alpha(x + 1, y) && this.alpha(x, y - 1) && this.alpha(x, y + 1))) edge.push([x, y]);
      }
    }
    for (const [x, y] of edge) this.set(x, y, value);
  }

  /** Non-destructive outer outline: writes only into transparent pixels bordering visible pixels. */
  outerOutline(colour = '#1a1026', { selout = true, minAlpha = 32 } = {}) {
    const base = rgba(colour);
    const writes = [];
    const dirs = [
      [0, 1, true],
      [1, 0, true],
      [0, -1, false],
      [-1, 0, false],
    ];
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        if (this.alpha(x, y) > 0) continue;
        let hit = null, topLeft = false;
        for (const [dx, dy, litSide] of dirs) {
          if (this.alpha(x + dx, y + dy) >= minAlpha) {
            hit = this.get(x + dx, y + dy);
            topLeft = litSide;
            break;
          }
        }
        if (!hit) continue;
        const c = selout && topLeft ? mix(hit, base, 0.62) : base;
        writes.push([x, y, [c[0], c[1], c[2], 255]]);
      }
    }
    for (const [x, y, c] of writes) this.set(x, y, c);
  }

  crease(maskA, maskB, colour = '#1a1026', alpha = 150) {
    const c = withAlpha(colour, alpha);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const i = y * this.width + x;
        if (!maskA[i]) continue;
        if (
          (x > 0 && maskB[i - 1]) ||
          (x + 1 < this.width && maskB[i + 1]) ||
          (y > 0 && maskB[i - this.width]) ||
          (y + 1 < this.height && maskB[i + this.width])
        ) {
          this.blend(x, y, c);
        }
      }
    }
  }

  image() {
    return { width: this.width, height: this.height, pixels: this.pixels };
  }
}

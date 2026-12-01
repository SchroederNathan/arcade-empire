import { Canvas, ramp, rgba, shade, withAlpha } from './canvas.mjs';

export const TILE_WIDTH = 64;
export const TILE_HEIGHT = 32;
const HALF_W = TILE_WIDTH / 2, HALF_H = TILE_HEIGHT / 2;

export function rotatePoint([x, y], [width, depth], rotation) {
  return [[x, y], [depth - y, x], [width - x, depth - y], [y, width - x]][rotation & 3];
}

export function rotatedFootprint([width, depth], rotation) {
  return rotation & 1 ? [depth, width] : [width, depth];
}

function signedArea2(pts) {
  let s = 0;
  for (let i = 0; i < pts.length; i++) {
    const [ax, ay] = pts[i], [bx, by] = pts[(i + 1) % pts.length];
    s += (bx - ax) * (by + ay);
  }
  return s;
}

/**
 * A canvas for one sprite of a `width` by `depth` tile footprint with `tall` pixels above the
 * footprint's north corner. The footprint's south corner is on the bottom edge, `width` half tiles
 * from the left. The game anchors the sprite there.
 */
export class IsoCanvas extends Canvas {
  constructor([width, depth], tall) {
    super((width + depth) * HALF_W, (width + depth) * HALF_H + tall);
    this.origin = [depth * HALF_W, tall];
  }

  project(x, y, z = 0) {
    return [this.origin[0] + (x - y) * HALF_W, this.origin[1] + (x + y) * HALF_H - z];
  }

  line3([ax, ay, az], [bx, by, bz], colour, opts = {}) {
    const [x0, y0] = this.project(ax, ay, az), [x1, y1] = this.project(bx, by, bz);
    this.line(x0, y0, x1, y1, colour, opts);
  }

  /** Generic 3D polygon with projected signed-area back-face culling. */
  poly3(points3, colour, { cull = false, over = false, dither } = {}) {
    const pts = points3.map(([x, y, z]) => this.project(x, y, z));
    if (cull && signedArea2(pts) >= 0) return;
    this.fill(pts, colour, { over, dither });
  }

  quad([x0, y0, x1, y1], z, colour, opts = {}) {
    this.fill(
      [this.project(x0, y0, z), this.project(x1, y0, z), this.project(x1, y1, z), this.project(x0, y1, z)],
      colour,
      opts,
    );
  }

  /** Fills part of the wall that faces +y. */
  left([x0, x1], y, [z0, z1], colour, opts = {}) {
    this.fill(
      [this.project(x0, y, z1), this.project(x1, y, z1), this.project(x1, y, z0), this.project(x0, y, z0)],
      colour,
      opts,
    );
  }

  /** Fills part of the wall that faces +x. */
  right(x, [y0, y1], [z0, z1], colour, opts = {}) {
    this.fill(
      [this.project(x, y0, z1), this.project(x, y1, z1), this.project(x, y1, z0), this.project(x, y0, z0)],
      colour,
      opts,
    );
  }

  /**
   * Stamps an ASCII bitmap onto an arbitrary 3D parallelogram `origin + U * u + V * v`
   * (with `u, v in [0, 1]`) by inverse-mapping every pixel inside the projected quad.
   */
  stampFace(bitmap, palette, origin, U, V, { over = true } = {}) {
    if (!bitmap.length || !bitmap[0].length) return;
    const bh = bitmap.length, bw = bitmap[0].length;
    const parsed = {};
    for (const [k, val] of Object.entries(palette)) parsed[k] = rgba(val);
    const p00 = this.project(origin[0], origin[1], origin[2]);
    const p10 = this.project(origin[0] + U[0], origin[1] + U[1], origin[2] + U[2]);
    const p01 = this.project(origin[0] + V[0], origin[1] + V[1], origin[2] + V[2]);
    const p11 = this.project(origin[0] + U[0] + V[0], origin[1] + U[1] + V[1], origin[2] + U[2] + V[2]);
    const ux = p10[0] - p00[0], uy = p10[1] - p00[1];
    const vx = p01[0] - p00[0], vy = p01[1] - p00[1];
    const det = ux * vy - uy * vx;
    if (Math.abs(det) < 1e-6) return;
    const xs = [p00[0], p10[0], p01[0], p11[0]], ys = [p00[1], p10[1], p01[1], p11[1]];
    const minX = Math.max(0, Math.floor(Math.min(...xs)));
    const maxX = Math.min(this.width - 1, Math.ceil(Math.max(...xs)));
    const minY = Math.max(0, Math.floor(Math.min(...ys)));
    const maxY = Math.min(this.height - 1, Math.ceil(Math.max(...ys)));
    for (let py = minY; py <= maxY; py++) {
      for (let px = minX; px <= maxX; px++) {
        const dx = px + 0.5 - p00[0], dy = py + 0.5 - p00[1];
        const u = (dx * vy - dy * vx) / det;
        const v = (ux * dy - uy * dx) / det;
        if (u < 0 || u >= 1 || v < 0 || v >= 1) continue;
        const i = Math.min(bw - 1, Math.floor(u * bw));
        const j = Math.min(bh - 1, Math.floor(v * bh));
        const ch = bitmap[j][i];
        if (ch === '.' || ch === ' ') continue;
        const c = parsed[ch];
        if (!c) continue;
        if (over) this.blend(px, py, c);
        else this.set(px, py, c);
      }
    }
  }

  stampLeft(bitmap, palette, [x0, x1], y, [z0, z1], opts = {}) {
    this.stampFace(bitmap, palette, [x0, y, z1], [x1 - x0, 0, 0], [0, 0, z0 - z1], opts);
  }

  stampRight(bitmap, palette, x, [y0, y1], [z0, z1], opts = {}) {
    this.stampFace(bitmap, palette, [x, y1, z1], [0, y0 - y1, 0], [0, 0, z0 - z1], opts);
  }

  stampTop(bitmap, palette, [x0, y0, x1, y1], z, opts = {}) {
    this.stampFace(bitmap, palette, [x0, y0, z], [x1 - x0, 0, 0], [0, y1 - y0, 0], opts);
  }

  /** Paints a horizontal quad with `fn(tx, ty)` at 32 texels per tile (exact 2:1 iso alignment). */
  paintTop([x0, y0, x1, y1], z, fn, { over = false, res = 32 } = {}) {
    const p00 = this.project(x0, y0, z), p10 = this.project(x1, y0, z);
    const p01 = this.project(x0, y1, z), p11 = this.project(x1, y1, z);
    const ux = p10[0] - p00[0], uy = p10[1] - p00[1];
    const vx = p01[0] - p00[0], vy = p01[1] - p00[1];
    const det = ux * vy - uy * vx;
    if (Math.abs(det) < 1e-6) return;
    const minX = Math.max(0, Math.floor(Math.min(p00[0], p10[0], p01[0], p11[0])));
    const maxX = Math.min(this.width - 1, Math.ceil(Math.max(p00[0], p10[0], p01[0], p11[0])));
    const minY = Math.max(0, Math.floor(Math.min(p00[1], p10[1], p01[1], p11[1])));
    const maxY = Math.min(this.height - 1, Math.ceil(Math.max(p00[1], p10[1], p01[1], p11[1])));
    const tw = Math.max(1, Math.round((x1 - x0) * res));
    const th = Math.max(1, Math.round((y1 - y0) * res));
    for (let py = minY; py <= maxY; py++) {
      for (let px = minX; px <= maxX; px++) {
        const dx = px + 0.5 - p00[0], dy = py + 0.5 - p00[1];
        const u = (dx * vy - dy * vx) / det;
        const v = (ux * dy - uy * dx) / det;
        if (u < 0 || u >= 1 || v < 0 || v >= 1) continue;
        const tx = Math.min(tw - 1, Math.floor(u * tw));
        const ty = Math.min(th - 1, Math.floor(v * th));
        const col = fn(tx, ty, tw, th);
        if (!col) continue;
        if (over) this.blend(px, py, col);
        else this.set(px, py, col);
      }
    }
  }

  /** Draws an isometric box lit from the top left using HSV hue-shifted shading by default. */
  box({ x, y, z = 0, w, d, h, colour, top, right, left, over = false, dither, bevel = false }) {
    const r = typeof colour === 'string' ? ramp(colour) : null;
    const cLeft = left ?? colour;
    const cTop = top ?? (r ? r[3] : shade(colour, 1.25));
    const cRight = right ?? (r ? r[1] : shade(colour, 0.7));
    this.left([x, x + w], y + d, [z, z + h], cLeft, { over, dither });
    this.right(x + w, [y, y + d], [z, z + h], cRight, { over, dither });
    this.quad([x, y, x + w, y + d], z + h, cTop, { over, dither });
    if (bevel && r) {
      this.line3([x, y + d, z + h], [x + w, y + d, z + h], r[4], { over: true });
      this.line3([x + w, y, z + h], [x + w, y + d, z + h], r[3], { over: true });
      this.line3([x + w, y + d, z], [x + w, y + d, z + h], withAlpha(r[0], 160), { over: true });
    }
  }

  /**
   * Draws a sloped wedge rising toward `rise` (`'back'`=-y, `'front'`=+y, `'left'`=-x, `'right'`=+x).
   */
  slope({ x, y, z = 0, w, d, h, rise = 'back', colour, top, left, right, over = false, dither }) {
    const r = typeof colour === 'string' ? ramp(colour) : null;
    const cLeft = left ?? colour;
    const cTop = top ?? (r ? r[3] : shade(colour, 1.2));
    const cRight = right ?? (r ? r[1] : shade(colour, 0.72));
    const zNW = rise === 'back' || rise === 'left' ? z + h : z;
    const zNE = rise === 'back' || rise === 'right' ? z + h : z;
    const zSW = rise === 'front' || rise === 'left' ? z + h : z;
    const zSE = rise === 'front' || rise === 'right' ? z + h : z;
    const opts = { over, dither };
    if (zSW > z || zSE > z) {
      this.poly3(
        [[x, y + d, z], [x + w, y + d, z], [x + w, y + d, zSE], [x, y + d, zSW]],
        cLeft,
        opts,
      );
    }
    if (zNE > z || zSE > z) {
      this.poly3(
        [[x + w, y, z], [x + w, y + d, z], [x + w, y + d, zSE], [x + w, y, zNE]],
        cRight,
        opts,
      );
    }
    this.poly3(
      [[x, y, zNW], [x + w, y, zNE], [x + w, y + d, zSE], [x, y + d, zSW]],
      cTop,
      opts,
    );
  }

  /**
   * Transparent glass chamber: draws floor -> far interior walls -> far pillar -> interior props ->
   * alpha-blended near glass panes + diagonal white specular glare -> opaque chrome rails & pillars.
   */
  glass({
    x,
    y,
    z = 0,
    w,
    d,
    h,
    tint = '#9fe8ff',
    back = '#16233f',
    through = 0.22,
    floor = '#ffd6ec',
    props = [],
    pillars = '#c9ced6',
    streaks = 2,
    paneAlphaY = 44,
    paneAlphaX = 62,
  }) {
    const backAlpha = Math.round(255 * (1 - through));
    const backR = ramp(back);
    const tintR = ramp(tint);
    const pillR = ramp(pillars);

    this.quad([x, y, x + w, y + d], z, floor, { over: true });
    this.left([x, x + w], y, [z, z + h], withAlpha(backR[2], backAlpha), { over: true });
    this.right(x, [y, y + d], [z, z + h], withAlpha(backR[1], backAlpha), { over: true });
    this.line3([x, y, z], [x, y, z + h], withAlpha(pillR[1], 190), { over: true });

    if (typeof props === 'function') {
      props(this);
    } else if (Array.isArray(props) && props.length) {
      const ordered = [...props].sort((a, b) => (a.x + a.y) - (b.x + b.y) || (a.z ?? 0) - (b.z ?? 0));
      for (const prop of ordered) {
        if (typeof prop.draw === 'function') prop.draw(this);
        else if (prop.bitmap) {
          const [px, py] = this.project(prop.x, prop.y, prop.z ?? z);
          const bh = prop.bitmap.length, bw = prop.bitmap[0].length;
          this.stamp(prop.bitmap, prop.palette, px - bw / 2, py - bh, { over: true, flipX: prop.flipX });
        } else if (prop.w && prop.d && prop.h) {
          this.box({ ...prop, over: true });
        }
      }
    }

    this.left([x, x + w], y + d, [z, z + h], withAlpha(tint, paneAlphaY), { over: true });
    this.right(x + w, [y, y + d], [z, z + h], withAlpha(tintR[1], paneAlphaX), { over: true });

    const drawStreak = (u, widthPx, isRight) => {
      const span = 0.24;
      const u0 = Math.max(0.05, u), u1 = Math.min(0.95, u + span);
      for (let o = 0; o < widthPx; o++) {
        const shift = o * 0.035;
        if (!isRight) {
          this.line3(
            [x + (u1 + shift) * w, y + d, z + h * 0.88],
            [x + (u0 + shift) * w, y + d, z + h * 0.22],
            withAlpha('#ffffff', widthPx > 1 && o === 0 ? 155 : 115),
            { over: true },
          );
        } else {
          this.line3(
            [x + w, y + (u1 + shift) * d, z + h * 0.88],
            [x + w, y + (u0 + shift) * d, z + h * 0.22],
            withAlpha('#ffffff', widthPx > 1 && o === 0 ? 135 : 95),
            { over: true },
          );
        }
      }
    };
    if (streaks >= 1) {
      drawStreak(0.18, 2, false);
      drawStreak(0.22, 2, true);
    }
    if (streaks >= 2) {
      drawStreak(0.46, 1, false);
      drawStreak(0.52, 1, true);
    }

    this.line3([x, y + d, z + h - 1], [x + w, y + d, z + h - 1], withAlpha('#ffffff', 176), { over: true });
    this.line3([x + w, y, z + h - 1], [x + w, y + d, z + h - 1], withAlpha('#ffffff', 140), { over: true });

    const railHi = pillR[4], railMid = pillR[2], railLo = pillR[1];
    this.line3([x, y + d, z], [x + w, y + d, z], railMid, { over: true });
    this.line3([x + w, y, z], [x + w, y + d, z], railLo, { over: true });
    this.line3([x, y + d, z + h], [x + w, y + d, z + h], railHi, { over: true });
    this.line3([x + w, y, z + h], [x + w, y + d, z + h], railMid, { over: true });

    const drawPillar = (px, py, mainCol, hiCol) => {
      const [sx, sy0] = this.project(px, py, z);
      const [, sy1] = this.project(px, py, z + h);
      const ix = Math.round(sx), topY = Math.round(sy1), botY = Math.round(sy0);
      for (let pyi = topY; pyi <= botY; pyi++) {
        this.set(ix - 1, pyi, hiCol);
        this.set(ix, pyi, mainCol);
      }
    };
    drawPillar(x, y + d, railMid, railHi);
    drawPillar(x + w, y, railLo, railMid);
    drawPillar(x + w, y + d, railMid, railHi);
  }
}

/**
 * 3D topological AABB painter's sort for isometric boxes (camera at +x, +y, +z).
 * Box A must draw before Box B whenever A lies strictly behind B on at least one axis.
 */
export function sortParts(parts) {
  const n = parts.length;
  const eps = 1e-4;
  const boxes = parts.map((p, index) => ({
    part: p,
    index,
    x0: p.x,
    x1: p.x + p.w,
    y0: p.y,
    y1: p.y + p.d,
    z0: p.z ?? 0,
    z1: (p.z ?? 0) + (p.h ?? 0),
    key: (p.z ?? 0) * 0.02 + p.x + p.y + (p.w + p.d) * 0.5,
  }));
  const edges = Array.from({ length: n }, () => []);
  const indeg = new Int32Array(n);
  for (let i = 0; i < n; i++) {
    const a = boxes[i];
    for (let j = i + 1; j < n; j++) {
      const b = boxes[j];
      const aBehindB = a.x1 <= b.x0 + eps || a.y1 <= b.y0 + eps || a.z1 <= b.z0 + eps;
      const bBehindA = b.x1 <= a.x0 + eps || b.y1 <= a.y0 + eps || b.z1 <= a.z0 + eps;
      if (aBehindB && !bBehindA) {
        edges[i].push(j);
        indeg[j]++;
      } else if (bBehindA && !aBehindB) {
        edges[j].push(i);
        indeg[i]++;
      }
    }
  }
  const ready = [];
  for (let i = 0; i < n; i++) if (indeg[i] === 0) ready.push(i);
  const done = new Uint8Array(n);
  const result = [];
  while (result.length < n) {
    if (!ready.length) {
      let best = -1;
      for (let i = 0; i < n; i++) {
        if (!done[i] && (best < 0 || boxes[i].key < boxes[best].key)) best = i;
      }
      ready.push(best);
    }
    ready.sort((i, j) => boxes[i].key - boxes[j].key || boxes[i].z0 - boxes[j].z0 || i - j);
    const cur = ready.shift();
    if (done[cur]) continue;
    done[cur] = 1;
    result.push(boxes[cur].part);
    for (const next of edges[cur]) {
      indeg[next]--;
      if (indeg[next] === 0 && !done[next]) ready.push(next);
    }
  }
  return result;
}

function rotateRise(rise, rotation) {
  const ring = ['front', 'left', 'back', 'right'];
  const idx = ring.indexOf(rise);
  return idx < 0 ? rise : ring[(idx + rotation) & 3];
}

export function drawParts(canvas, footprint, rotation, parts) {
  const turned = parts.map((part) => {
    const a = rotatePoint([part.x, part.y], footprint, rotation);
    const b = rotatePoint([part.x + part.w, part.y + part.d], footprint, rotation);
    return {
      ...part,
      x: Math.min(a[0], b[0]),
      y: Math.min(a[1], b[1]),
      w: Math.abs(a[0] - b[0]),
      d: Math.abs(a[1] - b[1]),
      rise: part.rise ? rotateRise(part.rise, rotation) : part.rise,
    };
  });
  const ordered = sortParts(turned);
  const sides = ['front', 'left', 'back', 'right'];
  for (const part of ordered) {
    if (part.kind === 'slope') canvas.slope(part);
    else if (part.kind === 'glass') {
      const rotatedProps = Array.isArray(part.props)
        ? part.props.map((pr) => {
            if (pr.w && pr.d) {
              const pa = rotatePoint([pr.x, pr.y], footprint, rotation);
              const pb = rotatePoint([pr.x + pr.w, pr.y + pr.d], footprint, rotation);
              return { ...pr, x: Math.min(pa[0], pb[0]), y: Math.min(pa[1], pb[1]), w: Math.abs(pa[0] - pb[0]), d: Math.abs(pa[1] - pb[1]) };
            }
            const [rx, ry] = rotatePoint([pr.x, pr.y], footprint, rotation);
            return { ...pr, x: rx, y: ry };
          })
        : part.props;
      canvas.glass({ ...part, props: rotatedProps });
    } else {
      canvas.box(part);
    }
    for (const face of part.faces ?? []) {
      const facing = (sides.indexOf(face.side) + rotation) & 3, z = part.z ?? 0;
      const [u0, u1] = face.u, [v0, v1] = face.v, heights = [z + v0 * part.h, z + v1 * part.h];
      if (face.bitmap) {
        if (facing === 0) canvas.stampLeft(face.bitmap, face.palette, [part.x + u0 * part.w, part.x + u1 * part.w], part.y + part.d, heights, { over: true });
        if (facing === 3) canvas.stampRight(face.bitmap, face.palette, part.x + part.w, [part.y + u0 * part.d, part.y + u1 * part.d], heights, { over: true });
      } else {
        if (facing === 0) canvas.left([part.x + u0 * part.w, part.x + u1 * part.w], part.y + part.d, heights, face.colour, { over: face.over, dither: face.dither });
        if (facing === 3) canvas.right(part.x + part.w, [part.y + u0 * part.d, part.y + u1 * part.d], heights, face.colour, { over: face.over, dither: face.dither });
      }
    }
    for (const patch of part.tops ?? []) {
      const a = rotatePoint([patch.x, patch.y], footprint, rotation), b = rotatePoint([patch.x + patch.w, patch.y + patch.d], footprint, rotation);
      const rect = [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
      const topZ = (part.z ?? 0) + part.h;
      if (patch.bitmap) canvas.stampTop(patch.bitmap, patch.palette, rect, topZ, { over: true });
      else canvas.quad(rect, topZ, patch.colour, { over: patch.over, dither: patch.dither });
    }
  }
}

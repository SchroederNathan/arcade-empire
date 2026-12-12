import { Canvas, hash2, mix, ramp, rgba, withAlpha } from './canvas.mjs';
import { IsoCanvas, rotatedFootprint, sortParts } from './iso.mjs';
import * as art from './bitmaps.mjs';
import { headliners } from './headliners.mjs';

const INK = '#1a1026', NIGHT = '#0b0714', CHROME = '#c9ced6', STEEL = '#3a3f5c';

const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const mul = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** A colour at a light level: 1 is a top, 0 faces the lit wall, -1 faces the shaded wall. */
export function tone(colour, level) {
  const r = ramp(colour);
  if (level >= 0) return mix(r[2], r[3], Math.min(1, level));
  if (level >= -1) return mix(r[2], r[1], -level);
  return mix(r[1], r[0], Math.min(1, -level - 1));
}

const dimmed = (colour, by = 0.55) => mix(colour, NIGHT, by);

/**
 * A flat parallelogram of the machine, `o + U * u / uSize + V * v / vSize`. `U` runs from the
 * viewer's left to right and `V` runs down, so a patch that faces away draws nothing.
 */
class Patch {
  constructor(rig, o, U, V, { uSize, vSize, cull = true } = {}) {
    this.rig = rig;
    this.o = o;
    this.U = U;
    this.V = V;
    this.uSize = uSize ?? Math.hypot(...U);
    this.vSize = vSize ?? Math.hypot(...V);
    const { visible, level } = rig.facing(cross(U, V));
    this.visible = visible || !cull;
    this.level = level;
  }

  at(u, v, lift = 0) {
    const p = add(this.o, add(mul(this.U, u / this.uSize), mul(this.V, v / this.vSize)));
    return lift ? [p[0], p[1], p[2] + lift] : p;
  }

  t(colour) {
    return tone(colour, this.level);
  }

  poly(points, colour, opts) {
    if (this.visible) this.rig.poly(points.map(([u, v]) => this.at(u, v)), colour, opts);
    return this;
  }

  fill(u0, v0, u1, v1, colour, opts) {
    return this.poly([[u0, v0], [u1, v0], [u1, v1], [u0, v1]], colour, opts);
  }

  px(u, v, colour, opts) {
    return this.fill(u, v, u + 1, v + 1, colour, opts);
  }

  stamp(bitmap, palette, u = 0, v = 0, { w = bitmap[0].length, h = bitmap.length } = {}) {
    if (!this.visible) return this;
    const { rig } = this;
    rig.canvas.stampFace(bitmap, palette, rig.world(this.at(u, v)), rig.worldVec(mul(this.U, w / this.uSize)), rig.worldVec(mul(this.V, h / this.vSize)));
    return this;
  }

  grid(grid, u = 0, v = 0, size) {
    const { bitmap, palette } = grid.toStamp();
    this.stamp(bitmap, palette, u, v, size);
    for (const label of grid.labels) this.text(label.str, u + label.x, v + label.y, label.colour);
    return this;
  }

  /** Draws each glyph upright and steps it along the wall, which a sheared stamp cannot keep legible. */
  text(str, u, v, colour) {
    if (!this.visible) return this;
    [...String(str)].forEach((ch, i) => {
      const [x, y] = this.rig.P(this.at(u + i * 4 + 1.5, v));
      this.rig.canvas.stamp(art.glyph(ch), { X: colour }, x - 1.5, Math.floor(y));
    });
    return this;
  }
}

/**
 * Draws one machine in its own space: 32 units per tile, `+y` is the side the player stands on,
 * `z` is pixels up. The rig turns that space by the item's rotation, sorts the parts from the
 * far corner to the near one, and adds the outline.
 */
export class Rig {
  constructor(footprint, tall, rotation) {
    this.rotation = rotation & 3;
    this.size = [footprint[0] * 32, footprint[1] * 32];
    this.shape = rotatedFootprint(footprint, this.rotation);
    this.tall = tall;
    this.canvas = new IsoCanvas(this.shape, tall);
    this.parts = [];
  }

  turn([x, y]) {
    const [w, d] = this.size;
    return [[x, y], [d - y, x], [w - x, d - y], [y, w - x]][this.rotation];
  }

  turnVec([x, y]) {
    return [[x, y], [-y, x], [-x, -y], [y, -x]][this.rotation];
  }

  world(p) {
    const [x, y] = this.turn(p);
    return [x / 32, y / 32, p[2] ?? 0];
  }

  worldVec(v) {
    const [x, y] = this.turnVec(v);
    return [x / 32, y / 32, v[2] ?? 0];
  }

  P(p) {
    return this.canvas.project(...this.world(p));
  }

  depth(p) {
    const [x, y] = this.turn(p);
    return x + y + (p[2] ?? 0);
  }

  facing(normal) {
    const [x, y] = this.turnVec(normal), z = normal[2];
    const visible = x + y + z > 1e-6, sign = visible ? 1 : -1;
    return { visible, level: (sign * (z - x)) / (Math.hypot(x, y, z) || 1) };
  }

  /** Whether the machine's own `+x` side faces the viewer. */
  get showsRight() {
    return this.facing([1, 0, 0]).visible;
  }

  /** Whether the machine's own `+y` side, the player's side, faces the viewer. */
  get showsFront() {
    return this.facing([0, 1, 0]).visible;
  }

  poly(points, colour, opts = {}) {
    const c = rgba(colour);
    this.canvas.fill(points.map((p) => this.P(p)), c, { over: c[3] < 255, ...opts });
  }

  line(a, b, colour) {
    const c = rgba(colour);
    this.canvas.line(...this.P(a), ...this.P(b), c, { over: c[3] < 255 });
  }

  dot(p, colour) {
    const [x, y] = this.P(p), c = rgba(colour);
    this.canvas.plot(Math.floor(x), Math.floor(y), c, { over: c[3] < 255 });
  }

  /** A pixel column that stands on `p` and is `height` pixels tall. */
  column(p, height, colour, width = 1) {
    const [x, y] = this.P(p), c = rgba(colour);
    for (let i = 0; i < width; i++) for (let j = 1; j <= height; j++) this.canvas.plot(Math.floor(x) + i, Math.floor(y) - j, c, { over: c[3] < 255 });
  }

  sprite(bitmap, palette, p, { ax = 0.5, ay = 1, flipX = false } = {}) {
    const [x, y] = this.P(p);
    this.canvas.stamp(bitmap, palette, x - bitmap[0].length * ax, y - bitmap.length * ay, { flipX });
  }

  circle([cx, cy, z], r, steps = 32) {
    return Array.from({ length: steps }, (_, i) => [cx + r * Math.cos((i / steps) * Math.PI * 2), cy + r * Math.sin((i / steps) * Math.PI * 2), z]);
  }

  disc(centre, r, colour, opts) {
    this.poly(this.circle(centre, r), colour, opts);
  }

  ring(centre, r, colourAt) {
    const steps = Math.ceil(r * 12), seen = new Set();
    this.circle(centre, r, steps).forEach((p, i) => {
      const [x, y] = this.P(p), key = `${Math.floor(x)},${Math.floor(y)}`;
      if (seen.has(key)) return;
      seen.add(key);
      const colour = colourAt(i / steps, p);
      if (colour) this.dot(p, colour);
    });
  }

  patch(o, U, V, opts) {
    return new Patch(this, o, U, V, opts);
  }

  box({ x, y, z = 0, w, d, h, colour, top }) {
    const faces = {
      front: this.patch([x, y + d, z + h], [w, 0, 0], [0, 0, -h]),
      right: this.patch([x + w, y + d, z + h], [0, -d, 0], [0, 0, -h]),
      back: this.patch([x + w, y, z + h], [-w, 0, 0], [0, 0, -h]),
      left: this.patch([x, y, z + h], [0, d, 0], [0, 0, -h]),
      top: this.patch([x, y, z + h], [w, 0, 0], [0, d, 0]),
    };
    faces.walls = [faces.front, faces.right, faces.back, faces.left];
    for (const wall of faces.walls) wall.fill(0, 0, wall.uSize, wall.vSize, wall.t(colour));
    faces.top.fill(0, 0, w, d, tone(top ?? colour, 1));
    return faces;
  }

  /** A flat polygon `base` pushed along `E`. Hidden faces are skipped; the rest go far to near. */
  prism(base, E, colour, { cap } = {}) {
    const N = [0, 0, 0];
    base.forEach((a, i) => {
      const b = base[(i + 1) % base.length], c = cross(a, b);
      N[0] += c[0]; N[1] += c[1]; N[2] += c[2];
    });
    const faces = base.map((a, i) => {
      const b = base[(i + 1) % base.length];
      return { points: [a, b, add(b, E), add(a, E)], normal: cross(sub(b, a), N) };
    });
    const along = dot(N, E) > 0 ? 1 : -1;
    const caps = [
      { points: base.map((p) => add(p, E)), normal: mul(N, along) },
      { points: base, normal: mul(N, -along) },
    ];
    const centre = (points) => points.reduce((sum, p) => sum + this.depth(p), 0) / points.length;
    const shown = faces.filter((face) => this.facing(face.normal).visible).sort((a, b) => centre(a.points) - centre(b.points));
    for (const face of shown) this.poly(face.points, tone(colour, this.facing(face.normal).level));
    for (const face of caps) if (this.facing(face.normal).visible) this.poly(face.points, tone(cap ?? colour, this.facing(face.normal).level));
  }

  /** Runs `draw` and keeps only the pixels inside the polygon `points`. */
  clip(points, draw) {
    const main = this.canvas, mask = new Canvas(main.width, main.height), layer = new IsoCanvas(this.shape, this.tall);
    mask.fill(points.map((p) => this.P(p)), '#ffffff');
    this.canvas = layer;
    try {
      draw();
    } finally {
      this.canvas = main;
    }
    for (let y = 0; y < main.height; y++) {
      for (let x = 0; x < main.width; x++) if (mask.alpha(x, y) && layer.alpha(x, y)) main.blend(x, y, layer.get(x, y));
    }
  }

  bounds({ x, y, w, d }) {
    const a = this.turn([x, y]), b = this.turn([x + w, y + d]);
    return { x: Math.min(a[0], b[0]) / 32, y: Math.min(a[1], b[1]) / 32, w: Math.abs(a[0] - b[0]) / 32, d: Math.abs(a[1] - b[1]) / 32 };
  }

  /** Registers a part: `draw` runs when every part behind the box `bounds` is drawn. */
  add(bounds, draw) {
    this.parts.push({ ...bounds, draw });
  }

  addBox(spec, decorate) {
    this.add(spec, () => {
      const faces = this.box(spec);
      decorate?.(faces);
    });
  }

  render() {
    const boxes = this.parts.map((part) => ({ ...this.bounds(part), z: part.z ?? 0, h: part.h ?? 0, draw: part.draw }));
    for (const part of sortParts(boxes)) part.draw();
    this.canvas.outerOutline(INK, { selout: true });
    return this.canvas;
  }
}

function vent(face, u0, v0, u1, v1) {
  face.fill(u0 - 1, v0 - 1, u1 + 1, v1 + 1, face.t('#2b2140'));
  for (let v = v0; v < v1; v += 2) face.fill(u0, v, u1, v + 1, NIGHT);
}

function powerCable(rig, x, y, z) {
  rig.add({ x: x - 6, y: y - 4, w: 7, d: 4, z: 0, h: z }, () => {
    rig.line([x, y, z], [x, y - 2, 0], '#15101f');
    rig.line([x, y - 2, 0], [x - 5, y - 3, 0], '#15101f');
    rig.dot([x - 5, y - 3, 0], '#3a3350');
  });
}

function bulbs(face, v, count, phase, { step = 2, from = 1, on = '#fff2a6', off = '#8a5a1e' } = {}) {
  for (let i = 0; i < count; i++) face.px(from + i * step, v, (i + phase) % 2 === 0 ? on : off);
}

const CLAW_LOOKS = {
  claw_plush: { body: '#ff5fa2', trim: '#ffd23f', bed: '#ffd6ec', fleck: '#ff8ad4', title: 'PLUSH' },
  claw_dino: { body: '#3fa34d', trim: '#ffd23f', bed: '#c9efd3', fleck: '#58c96a', title: 'DINO' },
  claw_cat: { body: '#3d8bff', trim: '#ffffff', bed: '#ffe8a3', fleck: '#ffb347', title: 'CATS' },
};
const PRIZE_SPOTS = [[8, 8, 30], [14, 7, 30], [24, 7, 30], [9, 14, 30], [17, 13, 30], [15, 20, 30], [23, 20, 30], [20, 10, 34], [21, 16, 34], [22, 13, 38]];
const CLAW_HOME = [8, 20], CLAW_PILE = [22, 13];

function clawInterior(rig, id, look, { mode, frame }) {
  const active = mode === 'active', items = [];
  const put = (p, draw) => items.push({ depth: rig.depth(p), draw });
  for (let i = 0; i < 26; i++) rig.dot([5 + hash2(i, 1, 41) * 22, 5 + hash2(i, 2, 42) * 18, 30], i % 3 ? look.fleck : '#ffffff');
  rig.poly([[4, 17, 30], [11, 17, 30], [11, 24, 30], [4, 24, 30]], NIGHT);
  rig.poly([[5, 18, 30], [10, 18, 30], [10, 19, 30], [5, 19, 30]], '#2a2147');
  const pane = withAlpha('#e8fbff', 74), edge = withAlpha('#ffffff', 190);
  put([11, 20.5, 30], () => {
    rig.poly([[11, 17, 30], [11, 24, 30], [11, 24, 40], [11, 17, 40]], pane);
    rig.line([11, 17, 40], [11, 24, 40], edge);
  });
  put([7.5, 17, 30], () => {
    rig.poly([[4, 17, 30], [11, 17, 30], [11, 17, 40], [4, 17, 40]], pane);
    rig.line([4, 17, 40], [11, 17, 40], edge);
  });

  const prizes = art.PRIZES[id], lifted = active && frame === 3, top = PRIZE_SPOTS.length - 1;
  PRIZE_SPOTS.forEach((spot, i) => {
    if (lifted && i === top) return;
    const [bitmap, palette] = prizes[i % prizes.length];
    put(spot, () => rig.sprite(bitmap, palette, spot, { flipX: hash2(i, 3, 43) > 0.5 }));
  });

  const [cx, cy] = active ? CLAW_PILE : CLAW_HOME;
  const clawZ = active ? [47, 44, 42, 47][frame] : 47, shut = active && frame >= 2;
  for (const y of [6, 22]) {
    put([16, y, 60], () => {
      rig.line([5, y, 59], [27, y, 59], art.CHROME.D);
      rig.line([5, y, 60], [27, y, 60], art.CHROME.M);
      rig.line([5, y, 61], [27, y, 61], art.CHROME.H);
    });
  }
  put([cx, cy, 46], () => {
    rig.line([cx, 6, 57], [cx, 22, 57], art.CHROME.D);
    rig.line([cx, 6, 58], [cx, 22, 58], art.CHROME.M);
    rig.column([cx, cy, clawZ + 5], 54 - clawZ - 5, art.CHROME.M);
    rig.sprite(art.TROLLEY, art.CHROME, [cx, cy, 54]);
    if (lifted) {
      const [bitmap, palette] = prizes[top % prizes.length];
      rig.sprite(bitmap, palette, [cx, cy, clawZ - 4]);
    }
    rig.sprite(shut ? art.CLAW_SHUT : art.CLAW_OPEN, art.CHROME, [cx, cy, clawZ]);
  });
  for (const item of items.sort((a, b) => a.depth - b.depth)) item.draw();
}

function clawMachine(rig, id, anim) {
  const look = CLAW_LOOKS[id], { mode, frame } = anim, active = mode === 'active';
  const shell = mix(look.body, INK, 0.55);
  rig.addBox({ x: 5, y: 5, w: 22, d: 22, z: 0, h: 4, colour: '#2b2140' });
  powerCable(rig, 22, 4, 6);

  rig.addBox({ x: 4, y: 4, w: 24, d: 24, z: 4, h: 22, colour: look.body }, (f) => {
    for (const wall of f.walls) {
      wall.fill(0, 0, 24, 2, wall.t(look.trim));
      wall.fill(0, 19, 24, 22, wall.t(mix(look.body, INK, 0.35)));
    }
    for (const wall of [f.left, f.right]) {
      wall.poly([[3, 19], [8, 19], [17, 4], [12, 4]], wall.t(mix(look.body, '#ffffff', 0.4)));
      wall.poly([[10, 19], [13, 19], [22, 4], [19, 4]], wall.t(look.trim));
    }
    f.front.fill(2, 6, 13, 19, NIGHT).fill(3, 7, 12, 13, '#2a2147').fill(3, 13, 12, 14, '#5a5088').fill(3, 14, 12, 18, '#15101f');
    f.front.fill(4, 8, 7, 9, '#6b6390').px(4, 9, '#6b6390');
    f.front.fill(15, 5, 22, 17, f.front.t('#8d99ae')).fill(17, 7, 20, 12, '#ff8a3d').fill(18, 7, 19, 12, '#fff2a6');
    f.front.px(20, 6, active && frame % 2 ? '#ffb3bf' : '#ff4d6d').fill(17, 13, 21, 15, NIGHT);
    vent(f.back, 6, 7, 18, 15);
    f.back.px(3, 4, f.back.t(CHROME)).px(20, 4, f.back.t(CHROME));
  });

  rig.add({ x: 4, y: 4, w: 24, d: 24, z: 26, h: 4 }, () => {
    rig.prism([[4, 4, 26], [4, 28, 26], [4, 24, 30], [4, 4, 30]], [24, 0, 0], shell);
    const deck = rig.patch([4, 24, 30], [24, 0, 0], [0, 4, -4], { vSize: 6 });
    deck.fill(0, 0, 24, 1, deck.t(look.trim)).fill(5, 2, 11, 5, NIGHT);
    const pressed = active && frame === 1;
    deck.fill(15, 2, 20, 5, pressed ? '#fffbe0' : '#ffd23f').fill(15, 4, 20, 5, pressed ? '#ffd23f' : '#c98f1a').px(16, 2, '#ffffff');
    if (pressed) deck.fill(14, 1, 21, 2, withAlpha('#fff2a6', 150)).fill(14, 5, 21, 6, withAlpha('#fff2a6', 150));
  });
  rig.add({ x: 4, y: 24, w: 24, d: 4, z: 30, h: 8 }, () => {
    const tilt = active ? [1, 0, 0, 2][frame] : 0;
    rig.sprite(art.JOYSTICK[tilt], { R: '#ff4d6d', W: '#ffd0d8', r: '#a8243a', S: CHROME }, [12, 26, 28]);
  });

  const chamber = { x: 4, y: 4, w: 24, d: 20, z: 30, h: 36 };
  rig.add(chamber, () => {
    const at = rig.bounds(chamber);
    rig.canvas.glass({ ...at, z: 30, h: 36, tint: '#9fe8ff', back: '#16233f', through: 0.24, floor: look.bed, props: () => clawInterior(rig, id, look, anim), pillars: CHROME, streaks: 1 });
    if (mode === 'idle' && frame === 1) {
      const [x, y] = rig.canvas.project(at.x + at.w * 0.72, at.y + at.d, 56);
      rig.canvas.stamp(art.SPARKLE, { W: withAlpha('#ffffff', 235) }, x - 2, y - 2);
      const [x2, y2] = rig.canvas.project(at.x + at.w, at.y + at.d * 0.3, 44);
      rig.canvas.stamp(['.W.', 'WWW', '.W.'], { W: withAlpha('#ffffff', 220) }, x2 - 1, y2 - 1);
    }
  });

  rig.addBox({ x: 3, y: 3, w: 26, d: 26, z: 66, h: 12, colour: look.body }, (f) => {
    const glow = mode === 'idle' && frame === 0 ? '#ffe9a8' : '#fffbe0';
    for (const wall of [f.front, f.left, f.right]) {
      wall.fill(1, 0, 25, 10, wall.t(look.trim)).fill(2, 1, 24, 9, glow);
      wall.text(look.title, 2 + Math.round((22 - art.textWidth(look.title)) / 2), 2.5, mix(look.body, INK, 0.6));
    }
    f.back.fill(2, 2, 24, 9, f.back.t(mix(look.body, INK, 0.3)));
    vent(f.back, 8, 4, 18, 8);
    for (const wall of f.walls) bulbs(wall, 10, 12, frame, { from: 1 });
    f.top.fill(2, 2, 24, 24, tone(mix(look.body, '#ffffff', 0.18), 1)).fill(4, 4, 22, 22, tone(look.body, 1));
    f.top.fill(10, 10, 16, 16, tone(look.trim, 1)).fill(11, 11, 15, 15, mode === 'idle' && frame === 0 ? '#ffe9a8' : '#ffffff');
  });
}

const CABINET_LOOKS = {
  cabinet_retro: { body: '#7b2ff7', trim: '#ffd23f', marquee: '#ffd23f', buttons: ['#ff4d6d', '#3de0ff'], art: 'stripes', accents: ['#ff5fa2', '#3de0ff', '#ffd23f'] },
  cabinet_fighter: { body: '#e63946', trim: '#ffffff', marquee: '#ffffff', buttons: ['#ffd23f', '#3d8bff'], art: 'bolt', accents: ['#ffd23f', '#2b2140', '#ff8a3d'] },
  cabinet_space: { body: '#1d3557', trim: '#3de0ff', marquee: '#3de0ff', buttons: ['#ff5fa2', '#7dff8a'], art: 'stars', accents: ['#b28dff', '#ffffff', '#ff5fa2'] },
  cabinet_racer: { body: '#ff8a3d', trim: '#fff2a6', marquee: '#ff4d6d', buttons: ['#e63946', '#ffffff'], art: 'checker', accents: ['#ffffff', '#2b2140', '#e63946'] },
  cabinet_puzzle: { body: '#2a9d8f', trim: '#ff8ad4', marquee: '#ff8ad4', buttons: ['#ffd23f', '#b28dff'], art: 'blocks', accents: ['#ffd23f', '#ff4d6d', '#3de0ff'] },
};
const CABINET_PROFILE = [[7, 0], [25, 0], [25, 4], [27, 4], [27, 23], [30, 25], [30, 27], [23, 32], [23, 50], [25, 55], [25, 66], [11, 66], [7, 62]];

const SIDE_ART = {
  stripes(quad, c, [a, b, d]) {
    [a, b, d].forEach((colour, k) => quad([[7, 6 + k * 8], [7, 11 + k * 8], [27, 31 + k * 8], [27, 26 + k * 8]], c(colour)));
  },
  bolt(quad, c, [a, b]) {
    quad([[21, 60], [12, 36], [17, 36], [10, 12], [25, 42], [19, 42], [26, 60]], c(b));
    quad([[20, 59], [13, 37], [18, 37], [12, 16], [23, 41], [18, 41], [24, 59]], c(a));
  },
  stars(quad, c, [a, b, d]) {
    const circle = (cy, cz, r) => Array.from({ length: 16 }, (_, i) => [cy + r * Math.cos(i * 0.3927), cz + r * Math.sin(i * 0.3927)]);
    quad(circle(16, 22, 6), c(a));
    quad([[8, 19], [25, 25], [25, 26], [8, 20]], c(d));
    for (const [y, z] of [[11, 40], [20, 46], [14, 56], [22, 34], [10, 9], [22, 10], [18, 60]]) {
      quad([[y - 1, z], [y + 2, z], [y + 2, z + 1], [y - 1, z + 1]], c(b));
      quad([[y, z - 1], [y + 1, z - 1], [y + 1, z + 2], [y, z + 2]], c(b));
    }
  },
  checker(quad, c, [a, b, d]) {
    for (let i = 0; i < 6; i++) for (let j = 0; j < 3; j++) quad([[7 + i * 4, 8 + j * 4], [11 + i * 4, 8 + j * 4], [11 + i * 4, 12 + j * 4], [7 + i * 4, 12 + j * 4]], c((i + j) % 2 ? a : b));
    quad([[7, 23], [28, 23], [28, 26], [7, 26]], c(d));
    quad([[7, 36], [27, 52], [27, 56], [7, 40]], c(d));
    quad([[7, 42], [27, 58], [27, 60], [7, 44]], c(a));
  },
  blocks(quad, c, tints) {
    const cells = [[8, 6, 0], [13, 6, 0], [18, 6, 1], [13, 11, 0], [18, 11, 1], [18, 16, 1], [9, 34, 2], [14, 34, 2], [14, 39, 2], [14, 44, 2], [19, 52, 0], [19, 57, 1]];
    for (const [y, z, k] of cells) {
      quad([[y, z], [y + 5, z], [y + 5, z + 5], [y, z + 5]], c(mix(tints[k], INK, 0.35)));
      quad([[y, z + 1], [y + 4, z + 1], [y + 4, z + 5], [y, z + 5]], c(tints[k]));
    }
  },
};

function uprightCabinet(rig, id, { mode, frame }) {
  const look = CABINET_LOOKS[id], active = mode === 'active';
  const dark = mix(look.body, INK, 0.5), lit = mode === 'active' || frame === 1;
  powerCable(rig, 22, 7, 6);
  rig.add({ x: 5, y: 7, w: 22, d: 23, z: 0, h: 66 }, () => {
    rig.prism(CABINET_PROFILE.map(([y, z]) => [5, y, z]), [22, 0, 0], look.body);

    rig.patch([5, 25, 4], [22, 0, 0], [0, 0, -4]).fill(0, 0, 22, 4, '#15101f');
    const door = rig.patch([5, 27, 23], [22, 0, 0], [0, 0, -19]);
    door.fill(0, 7, 22, 9, door.t(look.accents[0])).fill(0, 10, 22, 11, door.t(look.accents[2]));
    door.fill(5, 3, 17, 16, '#15101f').fill(6, 4, 16, 15, door.t(dark));
    const blink = active && frame % 2;
    door.fill(7, 6, 10, 11, blink ? '#ffb347' : '#ff8a3d').px(7, 6, '#ffe0b0').fill(12, 6, 15, 11, blink ? '#ff8a3d' : '#ff4d6d').px(12, 6, '#ffc2cc');
    door.fill(8, 8, 9, 10, NIGHT).fill(13, 8, 14, 10, NIGHT).fill(8, 12, 14, 14, NIGHT);

    rig.patch([5, 30, 27], [22, 0, 0], [0, 0, -2]).fill(0, 0, 22, 2, tone(look.trim, 0));
    const deck = rig.patch([5, 23, 32], [22, 0, 0], [0, 7, -5], { vSize: 8.5, cull: false });
    deck.visible = rig.showsFront;
    deck.fill(0, 0, 22, 8.5, deck.t('#3a3350')).fill(3, 3, 9, 7, NIGHT);
    const press = active ? [-1, 0, -1, 1][frame] : -1;
    look.buttons.forEach((colour, i) => {
      const u = 12 + i * 4, v = 3 + i;
      deck.fill(u, v, u + 3, v + 2, press === i ? mix(colour, INK, 0.4) : colour).px(u, v, mix(colour, '#ffffff', 0.6));
    });
    if (deck.visible) rig.sprite(art.JOYSTICK[active ? [1, 0, 2, 0][frame] : 0], { R: '#ff4d6d', W: '#ffd0d8', r: '#a8243a', S: CHROME }, deck.at(6, 6));

    const screen = rig.patch([5, 23, 50], [22, 0, 0], [0, 0, -18]);
    screen.fill(0, 0, 22, 18, '#15101f').fill(1, 1, 21, 17, '#2a2147');
    screen.grid(art.cabinetScreen(id, mode, frame), 2, 2);
    screen.px(3, 3, withAlpha('#ffffff', 80)).px(4, 3, withAlpha('#ffffff', 50)).px(3, 4, withAlpha('#ffffff', 50));

    const speaker = rig.patch([5, 25, 55], [22, 0, 0], [0, -2, -5], { vSize: 4 });
    speaker.fill(0, 0, 22, 4, '#15101f').fill(2, 1, 20, 3, '#15101f', { dither: { level: 2, colour: '#6b6390' } });

    const marquee = rig.patch([5, 25, 66], [22, 0, 0], [0, 0, -11]);
    marquee.fill(0, 0, 22, 11, '#15101f').fill(1, 2, 21, 9, lit ? look.marquee : mix(look.marquee, INK, 0.4));
    if (lit) marquee.fill(1, 2, 21, 3, mix(look.marquee, '#ffffff', 0.6));
    marquee.text(art.CABINET_TITLES[id], 4, 3, INK);
    marquee.px(1, 10, lit ? '#fff2a6' : '#8a5a1e').px(20, 10, lit ? '#fff2a6' : '#8a5a1e');

    const back = rig.patch([27, 7, 62], [-22, 0, 0], [0, 0, -62]);
    vent(back, 5, 8, 17, 18);
    back.fill(3, 26, 19, 54, back.t(mix(look.body, INK, 0.28))).fill(4, 27, 18, 53, back.t(mix(look.body, INK, 0.16)));
    back.px(16, 40, back.t(CHROME)).fill(5, 29, 9, 31, '#ffd23f').px(4, 4, back.t(CHROME)).px(17, 4, back.t(CHROME));

    const capX = rig.showsRight ? 27 : 5, level = rig.facing([rig.showsRight ? 1 : -1, 0, 0]).level;
    const quad = (points, colour) => rig.poly(points.map(([y, z]) => [capX, y, z]), colour);
    rig.clip(CABINET_PROFILE.map(([y, z]) => [capX, y, z]), () => SIDE_ART[look.art](quad, (colour) => tone(colour, level), look.accents));
    CABINET_PROFILE.forEach(([y, z], i) => {
      const [y1, z1] = CABINET_PROFILE[(i + 1) % CABINET_PROFILE.length];
      if ((z === 0 && z1 === 0) || (y === 7 && y1 === 7) || z < 4 || z1 < 4) return;
      rig.line([capX, y, z], [capX, y1, z1], tone(look.trim, level * 0.5));
    });
  });
}

function capArt(rig, profile, x0, x1, draw) {
  const capX = rig.showsRight ? x1 : x0, level = rig.facing([rig.showsRight ? 1 : -1, 0, 0]).level;
  const quad = (points, colour) => rig.poly(points.map(([y, z]) => [capX, y, z]), tone(colour, level));
  rig.clip(profile.map(([y, z]) => [capX, y, z]), () => draw(quad));
}

function mesh(patch, inside, colour) {
  for (let v = 0; v < patch.vSize; v++) {
    for (let u = 0; u < patch.uSize; u++) if (inside(u, v) && ((u + v) % 6 === 0 || (u - v + 600) % 6 === 0)) patch.px(u, v, colour);
  }
}

function skeeBall(rig, { mode, frame }) {
  const body = '#b5179e', trim = '#3a0ca3', active = mode === 'active';
  const laneProfile = [[26, 0], [62, 0], [62, 10], [26, 16]], houseProfile = [[4, 0], [26, 0], [26, 16], [8, 42], [4, 42]];
  const surface = (y) => (y <= 26 ? 42 - ((y - 8) * 26) / 18 : 16 - ((y - 26) * 6) / 36);
  powerCable(rig, 20, 4, 6);

  rig.add({ x: 5, y: 26, w: 22, d: 36, z: 0, h: 16 }, () => {
    rig.prism(laneProfile.map(([y, z]) => [5, y, z]), [22, 0, 0], body);
    capArt(rig, laneProfile, 5, 27, (quad) => {
      quad([[26, 11], [62, 5], [62, 7], [26, 13]], '#ffd23f');
      quad([[26, 7], [62, 1], [62, 2], [26, 8]], '#3de0ff');
      for (const y of [32, 40, 48, 56]) quad([[y, 3], [y + 2, 3], [y + 2, 5], [y, 5]], '#ffffff');
    });
    const lane = rig.patch([5, 26, 16], [22, 0, 0], [0, 36, -6], { uSize: 22, vSize: 36 });
    lane.grid(art.skeeLane());
    if (active && frame < 3) rig.sprite(art.SKEE_BALL, art.SKEE_BALL_PALETTE, lane.at(11, [28, 15, 3][frame], 1));
    const front = rig.patch([5, 62, 10], [22, 0, 0], [0, 0, -10]);
    front.fill(0, 0, 22, 1, front.t('#ffd23f')).fill(2, 2, 13, 8, NIGHT).fill(15, 2, 20, 8, front.t('#8d99ae')).fill(17, 3, 18, 7, '#ffd23f');
    front.px(16, 3, active && frame % 2 ? '#ffb3bf' : '#ff4d6d');
    for (let i = 0; i < (active && frame < 3 ? 2 : 3); i++) front.fill(3 + i * 3, 4, 6 + i * 3, 7, '#b0412e').px(3 + i * 3, 4, '#ffb39c');
  });

  rig.add({ x: 4, y: 4, w: 24, d: 22, z: 0, h: 42 }, () => {
    rig.prism(houseProfile.map(([y, z]) => [4, y, z]), [24, 0, 0], body);
    capArt(rig, houseProfile, 4, 28, (quad) => {
      quad([[4, 8], [26, 8], [26, 11], [4, 11]], '#ffd23f');
      quad([[4, 13], [26, 13], [26, 14], [4, 14]], '#3de0ff');
      quad([[4, 20], [10, 20], [10, 38], [4, 38]], trim);
    });
    const board = rig.patch([4, 8, 42], [24, 0, 0], [0, 18, -26], { uSize: 24, vSize: 26 });
    board.grid(art.skeeBoard(mode, frame));
    if (rig.showsFront && active && frame === 3) rig.sprite(art.SKEE_BALL, art.SKEE_BALL_PALETTE, board.at(12, 15, 1));
    const back = rig.patch([28, 4, 42], [-24, 0, 0], [0, 0, -42]);
    vent(back, 6, 10, 18, 20);
    back.fill(4, 26, 20, 38, back.t(mix(body, INK, 0.25))).px(18, 32, back.t(CHROME));
  });

  rig.add({ x: 4, y: 8, w: 24, d: 22, z: 42, h: 8 }, () => {
    const wire = withAlpha('#eef1f8', 120), rail = withAlpha('#ffffff', 215);
    for (const x of [4, 28]) {
      for (let y = 8; y <= 30; y += 4) rig.line([x, y, surface(y) + 1], [x, y, 50], wire);
      rig.line([x, 8, 50], [x, 30, 50], rail);
      rig.line([x, 30, surface(30) + 1], [x, 30, 50], rail);
    }
    for (let y = 8; y <= 30; y += 4) rig.line([4, y, 50], [28, y, 50], y === 30 ? rail : wire);
    for (let x = 10; x <= 22; x += 6) rig.line([x, 8, 50], [x, 30, 50], wire);
  });

  rig.addBox({ x: 6, y: 4, w: 20, d: 4, z: 42, h: 18, colour: trim }, (f) => {
    const lit = active || frame === 1;
    f.front.fill(1, 1, 19, 8, lit ? '#fff2a6' : '#c9a23a').text('SKEE', 3, 2, INK);
    f.front.fill(2, 10, 18, 17, NIGHT).text(active ? ['000', '010', '060', '160'][frame] : '000', 5, 11, lit ? '#ff4d6d' : '#8a2438');
    bulbs(f.front, 9, 9, frame, { from: 2 });
    vent(f.back, 5, 4, 15, 12);
    for (const wall of [f.left, f.right]) wall.fill(0, 1, 4, 3, wall.t('#ffd23f'));
  });
}

function airHockey(rig, { mode, frame }) {
  const body = '#3a86ff', trim = '#ff4d6d', active = mode === 'active';
  for (const [x, y] of [[7, 6], [53, 6], [7, 22], [53, 22]]) {
    rig.addBox({ x, y, w: 4, d: 4, z: 0, h: 14, colour: STEEL }, (f) => {
      for (const wall of f.walls) wall.fill(0, 12, 4, 14, wall.t('#15101f')).fill(0, 0, 4, 1, wall.t(CHROME));
    });
  }
  rig.add({ x: 3, y: 4, w: 58, d: 24, z: 14, h: 9 }, () => {
    const f = rig.box({ x: 3, y: 4, w: 58, d: 24, z: 14, h: 9, colour: body });
    for (const wall of f.walls) wall.fill(0, 0, wall.uSize, 2, wall.t(CHROME)).fill(0, 7, wall.uSize, 9, wall.t(mix(body, INK, 0.4)));
    for (const wall of [f.front, f.back]) {
      wall.fill(0, 3, 58, 6, wall.t(trim)).fill(8, 2, 50, 7, wall.t(mix(body, INK, 0.55)));
      wall.text('AIR HOCKEY', 10, 2, '#ffffff');
    }
    for (const wall of [f.left, f.right]) {
      wall.fill(0, 3, 24, 6, wall.t(trim)).fill(7, 3, 17, 8, NIGHT).fill(8, 4, 16, 5, active && frame % 2 ? '#fff2a6' : '#ffd23f');
    }
    f.top.grid(art.rink(active ? frame % 2 === 0 : frame === 1));
    const puck = active ? [[18, 8], [36, 16], [47, 9], [26, 13]][frame] : [29, 12];
    const reds = active ? [[13, 9], [9, 14], [8, 11], [20, 13]][frame] : [8, 12];
    const blues = active ? [[50, 12], [48, 15], [50, 10], [46, 12]][frame] : [50, 12];
    const items = [
      [puck, () => rig.sprite(['PPP', 'ppp'], { P: '#ffd23f', p: '#8a5a1e' }, f.top.at(puck[0], puck[1]))],
      [reds, () => rig.sprite(art.MALLET, { H: '#ffd0d8', M: '#ff8a9c', D: '#c92f44', R: '#e63946', r: '#7a1c24' }, f.top.at(reds[0], reds[1]))],
      [blues, () => rig.sprite(art.MALLET, { H: '#d6ecff', M: '#8ac2ff', D: '#2f6fd6', R: '#3d8bff', r: '#1d3557' }, f.top.at(blues[0], blues[1]))],
    ];
    for (const [, draw] of items.sort((a, b) => rig.depth(f.top.at(...a[0])) - rig.depth(f.top.at(...b[0])))) draw();
  });
  for (const y of [4, 26]) {
    rig.addBox({ x: 31, y, w: 2, d: 2, z: 23, h: 13, colour: CHROME });
  }
  rig.addBox({ x: 30, y: 4, w: 4, d: 24, z: 36, h: 6, colour: '#2b2140' }, (f) => {
    const scores = active && frame === 3 ? ['4', '2'] : ['3', '2'];
    for (const wall of [f.left, f.right]) {
      wall.fill(1, 0, 23, 6, '#12062e').fill(11, 2, 13, 3, '#fff2a6');
      wall.text(scores[0], 4, 0.5, active && frame === 3 ? '#ffffff' : '#ff4d6d').text(scores[1], 17, 0.5, '#3de0ff');
    }
    f.top.fill(0, 0, 4, 24, tone(active || frame ? '#ff5fa2' : '#8a2f5e', 1));
  });
}

function basketball(rig, { mode, frame }) {
  const body = '#f77f00', trim = '#2b2140', active = mode === 'active', lit = active || frame === 1;
  const profile = [[8, 0], [60, 0], [60, 12], [8, 24]], rampZ = (y) => 24 - ((y - 8) * 12) / 52;
  powerCable(rig, 20, 4, 6);

  rig.add({ x: 5, y: 8, w: 22, d: 52, z: 0, h: 24 }, () => {
    rig.prism(profile.map(([y, z]) => [5, y, z]), [22, 0, 0], body);
    capArt(rig, profile, 5, 27, (quad) => {
      quad([[8, 14], [60, 2], [60, 5], [8, 17]], '#ffffff');
      quad([[8, 9], [60, -3], [60, -1], [8, 11]], trim);
      for (const y of [14, 26, 38, 50]) quad([[y, 2], [y + 4, 2], [y + 4, 4], [y, 4]], '#ffd23f');
    });
    rig.patch([5, 8, 24], [22, 0, 0], [0, 52, -12], { uSize: 22, vSize: 52 }).grid(art.court());
    const front = rig.patch([5, 60, 12], [22, 0, 0], [0, 0, -12]);
    front.fill(0, 0, 22, 2, front.t(trim)).fill(1, 3, 21, 10, NIGHT).text('HOOPS', 2, 4, lit ? '#ffd23f' : '#8a6a2a');
    front.px(1, 10, active && frame % 2 ? '#ffb3bf' : '#ff4d6d').px(20, 10, '#ff8a3d');
    for (const [x, y] of active ? [[9, 55], [16, 56]] : [[9, 55], [16, 56], [22, 54]]) rig.sprite(art.BASKETBALL, art.BASKETBALL_PALETTE, [x, y, rampZ(y)]);
  });

  rig.addBox({ x: 5, y: 4, w: 22, d: 4, z: 0, h: 44, colour: trim }, (f) => {
    f.front.fill(2, 4, 20, 6, f.front.t(body)).fill(2, 8, 20, 9, f.front.t('#ffffff'));
    vent(f.back, 6, 24, 16, 34);
    f.back.fill(2, 4, 20, 6, f.back.t(body)).fill(2, 8, 20, 9, f.back.t('#ffffff'));
  });
  rig.addBox({ x: 6, y: 8, w: 20, d: 2, z: 44, h: 20, colour: '#e9ecf2' }, (f) => {
    f.front.fill(0, 0, 20, 20, '#ffffff').fill(0, 0, 20, 1, '#e63946').fill(0, 19, 20, 20, '#e63946').fill(0, 0, 1, 20, '#e63946').fill(19, 0, 20, 20, '#e63946');
    f.front.fill(6, 9, 14, 10, '#e63946').fill(6, 16, 14, 17, '#e63946').fill(6, 9, 7, 17, '#e63946').fill(13, 9, 14, 17, '#e63946');
    f.back.fill(1, 1, 19, 19, f.back.t('#aeb5c2')).fill(9, 1, 11, 19, f.back.t(STEEL)).fill(1, 9, 19, 11, f.back.t(STEEL));
  });
  rig.addBox({ x: 9, y: 4, w: 14, d: 5, z: 64, h: 12, colour: trim }, (f) => {
    f.front.fill(1, 1, 13, 11, NIGHT).text(active ? ['24', '18', '12', '06'][frame] : '24', 4, 3.5, lit ? '#ff4d6d' : '#8a2438');
    f.front.px(2, 2, lit ? '#7dff8a' : '#2f8f4a').px(11, 2, active && frame % 2 ? '#ffd23f' : '#8a6a2a');
    vent(f.back, 3, 3, 11, 9);
  });

  rig.add({ x: 10, y: 10, w: 12, d: 40, z: 27, h: 40 }, () => {
    const hoop = [16, 15, 50], rim = (near) => rig.ring(hoop, 4.6, (_, p) => (rig.depth(p) > rig.depth(hoop) === near ? (near ? '#ff8a3d' : '#c2581a') : null));
    const ball = active ? [[16, 46, 38], [16, 30, 60], [16, 17, 57], [16, 15, 45]][frame] : null;
    rig.line([16, 10, 50], [16, 11, 50], '#c2581a');
    rim(false);
    if (ball && frame === 3) rig.sprite(art.BASKETBALL, art.BASKETBALL_PALETTE, ball);
    const [nx, ny] = rig.P(hoop), sway = active ? [0, 0, 0, 1][frame] : 0;
    rig.canvas.stamp(art.NET, { W: withAlpha('#ffffff', 225) }, nx - 4.5 + sway, ny, { flipX: active && frame === 3 });
    if (ball && frame < 3) {
      const [py, pz] = [[52, 28], [38, 52], [23, 62]][frame];
      rig.dot([16, py, pz], withAlpha('#ffab66', 150));
      rig.dot([16, (py + ball[1]) / 2, (pz + ball[2]) / 2], withAlpha('#ffab66', 210));
      rig.sprite(art.BASKETBALL, art.BASKETBALL_PALETTE, ball);
    }
    rim(true);
  });

  for (const x of [5, 27]) {
    rig.add({ x: x === 5 ? 4 : 27, y: 8, w: 1, d: 52, z: 0, h: 60 }, () => {
      const side = rig.patch([x, 8, 56], [0, 52, 0], [0, 0, -56], { uSize: 52, vSize: 56, cull: false });
      const topAt = (u) => 56 - (u * 20) / 52;
      mesh(side, (u, v) => 56 - v <= topAt(u) && 56 - v > rampZ(8 + u) + 1, withAlpha('#e4e9f4', 145));
      rig.line([x, 8, 56], [x, 60, 36], CHROME);
      rig.column([x, 60, 12], 24, CHROME);
    });
  }
}

function racingSim(rig, { mode, frame }) {
  const body = '#2b2d42', trim = '#e63946', panel = '#1f2033', active = mode === 'active', lit = active || frame === 1;
  const nose = [[6, 4], [30, 4], [30, 24], [25, 28], [12, 20], [6, 12]];
  powerCable(rig, 22, 5, 3);
  rig.addBox({ x: 6, y: 5, w: 20, d: 55, z: 0, h: 4, colour: panel }, (f) => {
    for (const wall of f.walls) wall.fill(0, 1, wall.uSize, 2, wall.t(trim));
    f.top.fill(2, 26, 18, 35, '#15101f', { dither: { level: 2, colour: '#34365a' } });
    for (const x of [11, 18]) rig.box({ x, y: 33, w: 3, d: 2, z: 4, h: 4, colour: '#7d8597' });
  });

  rig.add({ x: 7, y: 6, w: 18, d: 24, z: 4, h: 24 }, () => {
    rig.prism(nose.map(([y, z]) => [7, y, z]), [18, 0, 0], trim);
    capArt(rig, nose, 7, 25, (quad) => {
      quad([[6, 8], [30, 8], [30, 11], [6, 11]], '#ffffff');
      quad([[6, 5], [30, 5], [30, 6], [6, 6]], panel);
      quad([[18, 13], [23, 13], [23, 18], [18, 18]], '#ffd23f');
    });
    for (const [o, V, vSize] of [[[25, 12, 20], [0, -6, -8], 10], [[25, 25, 28], [0, -13, -8], 15]]) {
      const hood = rig.patch(o, [-18, 0, 0], V, { vSize });
      hood.fill(5, 0, 8, vSize, hood.t('#ffffff')).fill(10, 0, 13, vSize, hood.t('#ffffff'));
    }
    const cowl = rig.patch([7, 25, 28], [18, 0, 0], [0, 5, -4], { vSize: 6 });
    cowl.fill(0, 0, 18, 6, cowl.t(panel));
    const dash = rig.patch([7, 30, 24], [18, 0, 0], [0, 0, -20]);
    dash.fill(0, 0, 18, 20, dash.t(panel)).fill(2, 2, 7, 6, NIGHT).fill(11, 2, 16, 6, NIGHT);
    dash.px(active ? 3 + (frame % 3) : 3, 3, '#3de0ff').px(active ? 14 - (frame % 3) : 12, 4, '#ff8a3d').fill(8, 3, 10, 5, lit ? '#7dff8a' : '#2f8f4a');
    const grille = rig.patch([25, 6, 12], [-18, 0, 0], [0, 0, -8]);
    const beam = active ? '#fffbe0' : frame ? '#ffe98a' : '#c9b458';
    grille.fill(6, 2, 12, 6, NIGHT).fill(1, 2, 5, 5, beam).fill(13, 2, 17, 5, beam).px(1, 2, '#ffffff').px(13, 2, '#ffffff');
    if (active) grille.fill(0, 1, 6, 2, withAlpha('#fff2a6', 160)).fill(12, 1, 18, 2, withAlpha('#fff2a6', 160)).fill(0, 5, 6, 6, withAlpha('#fff2a6', 160)).fill(12, 5, 18, 6, withAlpha('#fff2a6', 160));
  });

  rig.add({ x: 11, y: 30, w: 10, d: 6, z: 24, h: 12 }, () => {
    rig.line([16, 30, 25], [16, 34, 30], '#7d8597');
    rig.sprite(art.WHEEL[active ? [1, 0, 2, 0][frame] : 0], { K: '#565d7e', L: '#8d99ae', S: CHROME, H: trim, R: trim }, [16, 35, 31], { ay: 0.5 });
  });

  rig.addBox({ x: 9, y: 40, w: 14, d: 14, z: 4, h: 8, colour: body }, (f) => {
    f.top.fill(4, 0, 10, 14, tone(trim, 1));
    for (const wall of f.walls) wall.fill(0, 6, wall.uSize, 8, wall.t(panel));
  });
  for (const x of [8, 22]) rig.addBox({ x, y: 40, w: 2, d: 12, z: 12, h: 5, colour: mix(body, '#ffffff', 0.12) });
  rig.addBox({ x: 9, y: 52, w: 14, d: 5, z: 12, h: 22, colour: body }, (f) => {
    f.front.fill(4, 0, 6, 22, f.front.t(trim)).fill(8, 0, 10, 22, f.front.t(trim)).fill(2, 15, 12, 16, f.front.t(panel));
    f.back.fill(2, 2, 12, 21, f.back.t('#3a3d5c')).fill(5, 2, 9, 21, f.back.t(trim));
    f.top.fill(4, 0, 6, 5, tone(trim, 1)).fill(8, 0, 10, 5, tone(trim, 1));
  });
  rig.addBox({ x: 11, y: 53, w: 10, d: 4, z: 34, h: 7, colour: body }, (f) => {
    f.front.fill(3, 2, 7, 5, f.front.t(trim));
    f.back.fill(2, 1, 8, 6, f.back.t('#3a3d5c'));
  });

  rig.addBox({ x: 15, y: 14, w: 2, d: 2, z: 28, h: 2, colour: STEEL }, () => rig.box({ x: 15, y: 14, w: 2, d: 2, z: 23, h: 7, colour: STEEL }));
  rig.add({ x: 5, y: 13, w: 22, d: 6, z: 30, h: 16 }, () => {
    rig.prism([[5, 13, 30], [27, 13, 30], [27, 19, 30], [23, 17, 30], [9, 17, 30], [5, 19, 30]], [0, 0, 16], panel);
    const view = art.highwayScreen(mode, frame);
    const wings = [[[5, 19, 45], [4, -2, 0], 4, 0, 3, 1], [[9, 17, 45], [14, 0, 0], 14, 3, 17, 0], [[23, 17, 45], [4, 2, 0], 4, 17, 20, 0]];
    for (const [o, U, uSize, from, to, inset] of wings) {
      const pane = rig.patch(o, U, [0, 0, -14], { uSize });
      pane.fill(0, 0, uSize, 14, NIGHT).grid(view.slice(from, to), inset, 1);
    }
    const back = rig.patch([27, 13, 46], [-22, 0, 0], [0, 0, -16]);
    vent(back, 6, 4, 16, 10);
    back.px(2, 2, back.t(CHROME)).px(19, 2, back.t(CHROME));
  });
  rig.addBox({ x: 5, y: 13, w: 22, d: 4, z: 46, h: 9, colour: trim }, (f) => {
    f.front.fill(1, 1, 21, 8, lit ? '#fff2a6' : '#c9a23a').text('TURBO', 2, 2, INK);
    f.back.fill(1, 1, 21, 8, f.back.t(mix(trim, INK, 0.3)));
    bulbs(f.top, 1, 10, frame, { from: 1, on: '#ffffff', off: '#ffd23f' });
  });
}

const ARROW = [[0.5, 0], [1, 0.5], [0.7, 0.5], [0.7, 1], [0.3, 1], [0.3, 0.5], [0, 0.5]];
const PADS = [
  { arrow: 'left', u: 5, v: 13, w: 14, h: 12, colour: '#ff5fa2' },
  { arrow: 'down', u: 21, v: 25, w: 14, h: 11, colour: '#3de0ff' },
  { arrow: 'up', u: 21, v: 2, w: 14, h: 11, colour: '#ffd23f' },
  { arrow: 'right', u: 37, v: 13, w: 14, h: 12, colour: '#7dff8a' },
];

function danceStage(rig, { mode, frame }) {
  const deck = '#240046', trim = '#7b2ff7', shell = '#2b2140', active = mode === 'active', lit = active || frame === 1;
  powerCable(rig, 40, 6, 6);
  rig.addBox({ x: 4, y: 22, w: 56, d: 38, z: 0, h: 8, colour: deck, top: '#3a2a6e' }, (f) => {
    for (const wall of f.walls) {
      wall.fill(0, 0, wall.uSize, 1, wall.t(CHROME)).fill(0, 6, wall.uSize, 8, wall.t(NIGHT));
      for (let u = 1; u < wall.uSize - 1; u += 3) wall.fill(u, 3, u + 2, 5, lit && (u / 3 + frame) % 2 < 1 ? art.CAPSULE_COLOURS[((u / 3) | 0) % 6] : dimmed(art.CAPSULE_COLOURS[((u / 3) | 0) % 6], 0.6));
    }
    f.top.fill(1, 1, 55, 37, '#2a1a52').fill(2, 2, 54, 36, '#33215f', { dither: { level: 1, colour: '#4a3580' } });
    f.top.fill(21, 14, 35, 24, tone(STEEL, 1)).fill(23, 16, 33, 22, '#2b2d42').fill(26, 18, 30, 20, lit ? '#ff5fa2' : '#7a2f5e');
    PADS.forEach((pad, i) => {
      const hot = active && frame === i, glow = hot ? mix(pad.colour, '#ffffff', 0.45) : lit ? mix(pad.colour, NIGHT, 0.25) : dimmed(pad.colour, 0.6);
      f.top.fill(pad.u, pad.v, pad.u + pad.w, pad.v + pad.h, NIGHT).fill(pad.u + 1, pad.v + 1, pad.u + pad.w - 1, pad.v + pad.h - 1, glow);
      const point = ([a, b]) => ({ up: [a, b], down: [a, 1 - b], left: [b, a], right: [1 - b, a] })[pad.arrow];
      f.top.poly(ARROW.map(point).map(([a, b]) => [pad.u + 2 + a * (pad.w - 4), pad.v + 1.5 + b * (pad.h - 3)]), hot ? '#ffffff' : mix(pad.colour, NIGHT, 0.62));
    });
  });
  rig.add({ x: 8, y: 57, w: 48, d: 2, z: 8, h: 18 }, () => {
    for (const [a, b] of [[8, 28], [36, 56]]) {
      for (const x of [a, b]) {
        rig.column([x, 58, 8], 17, art.CHROME.M, 2);
        rig.column([x, 58, 8], 17, art.CHROME.H);
      }
      rig.line([a, 58, 25], [b, 58, 25], art.CHROME.H);
      rig.line([a, 58, 24], [b, 58, 24], art.CHROME.D);
      rig.line([a, 58, 16], [b, 58, 16], art.CHROME.M);
    }
  });

  [4, 48].forEach((x, i) => {
    rig.addBox({ x, y: 6, w: 12, d: 14, z: 0, h: 40, colour: shell }, (f) => {
      const thump = active ? (frame % 2 === i ? 1 : 2) : 0;
      f.front.grid(art.speakerFace(thump, lit));
      for (const wall of [f.left, f.right]) {
        wall.fill(2, 3, 12, 37, wall.t(NIGHT), { dither: { level: 2, colour: wall.t('#3a3058') } });
        wall.fill(0, 0, 14, 2, wall.t(trim));
      }
      vent(f.back, 3, 6, 9, 16);
      f.top.fill(2, 2, 10, 12, tone(trim, 1));
    });
  });
  rig.addBox({ x: 18, y: 8, w: 28, d: 10, z: 0, h: 24, colour: '#3a0ca3' }, (f) => {
    f.front.fill(2, 2, 26, 10, NIGHT).text('DANCE', 5, 3.5, lit ? '#ff5fa2' : '#7a2f5e');
    f.front.fill(5, 13, 10, 17, lit ? '#7dff8a' : '#2f8f4a').px(5, 13, '#ffffff').fill(18, 13, 23, 17, lit ? '#ff4d6d' : '#7a1c24').px(18, 13, '#ffffff');
    f.front.fill(12, 13, 16, 19, f.front.t('#8d99ae')).fill(13.5, 14, 14.5, 18, '#ffd23f');
    f.top.fill(2, 2, 26, 8, tone('#5a2fd6', 1));
    vent(f.back, 8, 6, 20, 14);
  });
  rig.addBox({ x: 16, y: 6, w: 32, d: 3, z: 24, h: 16, colour: '#1a0b3a' }, (f) => {
    f.front.fill(1, 1, 31, 15, NIGHT);
    for (let i = 0; i < 10; i++) {
      const tall = active ? 3 + Math.floor(hash2(i, frame, 71) * 10) : frame ? 4 + (i % 3) * 2 : 2;
      for (let j = 0; j < tall; j++) f.front.fill(2 + i * 3, 14 - j, 4 + i * 3, 15 - j, j > 8 ? '#ff4d6d' : j > 5 ? '#ffd23f' : '#7dff8a');
    }
  });
  rig.addBox({ x: 12, y: 7, w: 40, d: 6, z: 40, h: 20, colour: shell }, (f) => {
    f.front.fill(1, 1, 39, 19, NIGHT).grid(art.danceScreen(mode, frame), 2, 2);
    f.front.px(3, 3, withAlpha('#ffffff', 90)).px(4, 3, withAlpha('#ffffff', 60));
    vent(f.back, 12, 5, 28, 15);
    for (const wall of [f.left, f.right]) wall.fill(1, 2, 5, 18, wall.t(trim));
  });
  rig.addBox({ x: 12, y: 7, w: 40, d: 6, z: 60, h: 6, colour: trim }, (f) => {
    for (const wall of [f.front, f.back]) for (let i = 0; i < 13; i++) wall.fill(1 + i * 3, 2, 3 + i * 3, 4, (i + (active ? frame : frame * 2)) % 3 === 0 ? '#ffffff' : lit ? art.CAPSULE_COLOURS[i % 6] : dimmed(art.CAPSULE_COLOURS[i % 6], 0.5));
    for (const wall of [f.left, f.right]) wall.fill(1, 2, 5, 4, lit ? '#ffd23f' : '#8a6a2a');
  });
  [16, 44].forEach((x, i) => {
    rig.addBox({ x, y: 8, w: 4, d: 4, z: 66, h: 4, colour: STEEL }, (f) => {
      const beam = (i + frame) % 2 ? '#3de0ff' : '#ff5fa2';
      f.front.fill(1, 1, 3, 3, lit ? beam : dimmed(beam, 0.5));
      f.top.fill(1, 1, 3, 3, tone(CHROME, 1));
    });
  });
}

function pinball(rig, { mode, frame }) {
  const body = '#5a2fd6', active = mode === 'active', lit = active || frame === 1;
  const profile = [[8, 20], [58, 13], [58, 23], [8, 33]];
  for (const [x, y, h] of [[7, 10, 21], [23, 10, 21], [7, 54, 14], [23, 54, 14]]) {
    rig.add({ x, y, w: 2, d: 2, z: 0, h: 13 }, () => {
      const f = rig.box({ x, y, w: 2, d: 2, z: 0, h, colour: CHROME });
      for (const wall of f.walls) wall.fill(0, h - 2, 2, h, wall.t('#15101f'));
    });
  }
  powerCable(rig, 18, 4, 4);
  rig.add({ x: 6, y: 8, w: 20, d: 50, z: 13, h: 20 }, () => {
    rig.prism(profile.map(([y, z]) => [6, y, z]), [20, 0, 0], body);
    capArt(rig, profile, 6, 26, (quad) => {
      quad([[8, 27], [58, 17], [58, 19], [8, 29]], '#ffd23f');
      quad([[8, 23], [58, 13], [58, 14], [8, 24]], '#ff5fa2');
      for (const [y, z] of [[14, 30], [24, 27], [34, 21], [44, 22], [20, 23]]) {
        quad([[y - 1, z], [y + 2, z], [y + 2, z + 1], [y - 1, z + 1]], '#ffffff');
        quad([[y, z - 1], [y + 1, z - 1], [y + 1, z + 2], [y, z + 2]], '#ffffff');
      }
      quad([[52, 19], [55, 19], [55, 22], [52, 22]], '#ffd23f');
    });
    const field = rig.patch([6, 8, 33], [20, 0, 0], [0, 50, -10], { uSize: 20, vSize: 50 });
    field.grid(art.playfield(mode, frame));
    const glass = rig.patch([6, 8, 34.5], [20, 0, 0], [0, 50, -10], { uSize: 20, vSize: 50 });
    glass.fill(0, 0, 20, 50, withAlpha('#bfefff', 45));
    glass.poly([[2, 6], [5, 6], [14, 30], [11, 30]], withAlpha('#ffffff', 78)).poly([[9, 6], [10, 6], [18, 27], [17, 27]], withAlpha('#ffffff', 60));
    for (const x of [6, 26]) rig.line([x, 8, 35], [x, 58, 25], x === 6 ? art.CHROME.H : art.CHROME.M);
    rig.line([6, 58, 25], [26, 58, 25], art.CHROME.H);
    rig.line([6, 58, 24], [26, 58, 24], art.CHROME.D);
    const front = rig.patch([6, 58, 23], [20, 0, 0], [0, 0, -10]);
    front.fill(5, 2, 14, 9, NIGHT).fill(6, 3, 13, 8, front.t(mix(body, INK, 0.5))).px(7, 4, lit ? '#ff4d6d' : '#7a1c24').px(11, 4, lit ? '#ff8a3d' : '#8a4a1e');
    front.fill(1, 3, 3, 5, active && frame % 2 ? '#ffffff' : '#ffd23f').fill(16, 3, 18, 6, front.t(CHROME)).px(16, 3, '#ffffff');
    const back = rig.patch([26, 8, 33], [-20, 0, 0], [0, 0, -13]);
    vent(back, 5, 3, 15, 9);
  });
  rig.addBox({ x: 5, y: 4, w: 22, d: 6, z: 33, h: 29, colour: body }, (f) => {
    f.front.fill(1, 1, 21, 19, NIGHT).grid(art.backboxArt(mode, frame), 2, 2);
    f.front.fill(2, 21, 20, 28, NIGHT).text(active ? ['0050', '0450', '1250', '2450'][frame] : '0000', 4, 22, lit ? '#ff8a3d' : '#8a4a1e');
    for (const wall of [f.left, f.right]) wall.fill(1, 3, 5, 5, wall.t('#ffd23f')).fill(1, 7, 5, 8, wall.t('#ff5fa2'));
    vent(f.back, 5, 6, 17, 18);
    f.top.fill(2, 1, 20, 5, tone(mix(body, '#ffffff', 0.2), 1));
    bulbs(f.front, 19.5, 10, frame, { from: 1.5 });
  });
}

function vrPod(rig, { mode, frame }) {
  const active = mode === 'active', phase = active ? frame : frame * 2, C = [16, 16];
  rig.add({ x: 3, y: 2, w: 26, d: 27, z: 0, h: 64 }, () => {
    for (let z = 0; z < 4; z++) rig.disc([...C, z], 13, tone(STEEL, z === 3 ? -0.3 : -1.3));
    rig.disc([...C, 4], 13, tone(STEEL, 0.7));
    rig.disc([...C, 4], 10, '#1d1b3a');
    rig.ring([...C, 4], 11.5, (t) => ['#ffffff', '#3de0ff', '#ff5fa2'][(Math.floor(t * 18) + phase) % 3]);
    rig.disc([...C, 4], 6, withAlpha('#3de0ff', active ? 70 + 50 * (frame % 2) : 40 + frame * 40));
    rig.ring([...C, 4], 6, (t) => (Math.floor(t * 12 + phase) % 2 ? '#bff6ff' : '#3de0ff'));

    const items = [], put = (p, draw) => items.push({ depth: rig.depth(p), draw });
    put([16, 5, 0], () => {
      rig.prism([[11, 2, 4], [21, 2, 4], [22, 5, 4], [20, 8, 4], [12, 8, 4], [10, 5, 4]], [0, 0, 56], '#4a5074');
      const spine = rig.patch([12, 8, 60], [8, 0, 0], [0, 0, -56]);
      spine.fill(0, 0, 1, 56, spine.t(CHROME));
      for (let v = 4; v < 54; v += 4) spine.fill(3, v, 5, v + 2, (v / 4 + phase) % 3 === 0 ? '#ffffff' : (v / 4) % 2 ? '#3de0ff' : '#ff5fa2');
      const rear = rig.patch([21, 2, 60], [-10, 0, 0], [0, 0, -56]);
      vent(rear, 2, 30, 8, 44);
      rear.fill(2, 6, 8, 8, '#3de0ff').px(4, 12, rear.t(CHROME));
    });

    const R = 11.5, steps = 44, at = (k, z) => [16 + R * Math.cos((k / steps) * Math.PI), 16 - R * Math.sin((k / steps) * Math.PI), z];
    for (let k = 0; k < steps; k++) {
      put(at(k + 0.5, 0), () => {
        rig.poly([at(k, 4), at(k + 1, 4), at(k + 1, 56), at(k, 56)], withAlpha('#7fe8ff', 44));
        if (k >= 26 && k < 30) rig.poly([at(k, 16), at(k + 1, 18), at(k + 1, 52), at(k, 50)], withAlpha('#ffffff', 70));
        rig.line(at(k, 56), at(k + 1, 56), withAlpha('#e8fbff', 190));
        rig.line(at(k, 5), at(k + 1, 5), withAlpha('#e8fbff', 90));
      });
    }
    for (const k of [0, steps]) put(at(k, 0), () => rig.line(at(k, 5), at(k, 56), withAlpha('#f4fdff', 210)));

    put([16, 16, 1], () => {
      rig.column([15.5, 16, 4], 24, art.CHROME.M, 2);
      rig.column([15.5, 16, 4], 24, art.CHROME.H);
      const lens = active ? ['#3de0ff', '#bff6ff', '#ff5fa2', '#ffd0ea'][frame] : frame ? '#3de0ff' : '#1d6f8a';
      rig.sprite(rig.showsFront ? art.HEADSET_FRONT : art.HEADSET_BACK, { K: INK, k: '#3a3350', C: lens, c: mix(lens, INK, 0.4), W: '#ffffff', S: CHROME }, [16, 16, 27]);
      const alpha = active ? 240 : frame ? 205 : 125;
      const { bitmap, palette } = art.hologram(active ? frame : 0, withAlpha('#7ff0ff', alpha), withAlpha('#ff7ab8', alpha)).toStamp();
      rig.sprite(bitmap, palette, [16, 16, 38]);
      for (let i = 0; i < 5; i++) {
        const dx = hash2(i, phase, 81) * 14 - 7, dz = hash2(i, phase, 82) * 16;
        rig.dot([16 + dx / 2, 16 - dx / 2, 37 + dz], withAlpha(i % 2 ? '#bff6ff' : '#ffd0ea', active ? 230 : 130));
      }
    });
    for (const item of items.sort((a, b) => a.depth - b.depth)) item.draw();

    const halo = [16, 15, 62];
    rig.ring([halo[0], halo[1], 61], 10, () => '#1d9fc4');
    rig.ring(halo, 10, (t) => (Math.floor(t * 16 + phase * 2) % 8 < 2 ? '#ffffff' : '#bff6ff'));
    rig.ring([halo[0], halo[1], 63], 10, (t) => (Math.floor(t * 16 + phase * 2) % 8 < 2 ? '#ffffff' : '#3de0ff'));
  });
}

const CAPSULE_SPOTS = [[10, 10, 26], [16, 9, 26], [22, 10, 26], [10, 16, 26], [10, 22, 26], [16, 22, 26], [22, 21, 26], [13, 13, 29], [19, 13, 29], [14, 19, 29], [20, 18, 29], [16, 16, 32]];

function capsule(index) {
  const colour = art.CAPSULE_COLOURS[index % art.CAPSULE_COLOURS.length];
  return { T: colour, H: mix(colour, '#ffffff', 0.55), B: '#fdf3e0', b: '#c9bfa8' };
}

function gachapon(rig, { mode, frame }) {
  const body = '#e63946', trim = '#ffffff', active = mode === 'active', lit = active || frame === 1;
  rig.addBox({ x: 7, y: 7, w: 18, d: 18, z: 0, h: 3, colour: '#2b2140' });
  powerCable(rig, 20, 6, 5);
  rig.addBox({ x: 6, y: 6, w: 20, d: 20, z: 3, h: 23, colour: body }, (f) => {
    for (const wall of f.walls) wall.fill(0, 0, 20, 2, wall.t(trim)).fill(0, 21, 20, 23, wall.t(mix(body, INK, 0.4)));
    for (const wall of [f.left, f.right]) {
      wall.fill(0, 9, 20, 12, wall.t('#ffd23f'));
      wall.fill(8, 5, 12, 16, wall.t('#ffffff')).fill(5, 8, 15, 13, wall.t('#ffffff')).fill(9, 9, 11, 12, wall.t('#ffd23f'));
    }
    f.front.fill(2, 3, 18, 13, f.front.t('#fff6ea'));
    const dial = new art.Grid(7, 7).disc(3.5, 3.5, 3.5, art.CHROME.D).disc(3.5, 3.5, 2.6, art.CHROME.M).px(2, 2, art.CHROME.H);
    const turn = active ? frame : 0;
    for (const [x, y] of [[[1, 3], [2, 3], [3, 3], [4, 3], [5, 3]], [[1, 1], [2, 2], [3, 3], [4, 4], [5, 5]], [[3, 1], [3, 2], [3, 3], [3, 4], [3, 5]], [[5, 1], [4, 2], [3, 3], [2, 4], [1, 5]]][turn]) dial.px(x, y, '#f4f6fa');
    const [kx, ky] = [[5, 3], [5, 5], [3, 5], [1, 5]][turn];
    dial.px(kx, ky, '#a8243a');
    f.front.grid(dial, 4, 5).fill(14, 5, 17, 11, NIGHT).fill(15, 6, 16, 10, lit ? '#fff2a6' : '#ffd23f').px(14, 12, '#ff4d6d');
    f.front.fill(4, 15, 16, 22, NIGHT).fill(5, 15, 15, 16, '#4a4170');
    if (active && frame === 3) {
      f.front.fill(5, 17, 15, 22, withAlpha('#fff2a6', 110));
      f.front.stamp(art.CAPSULE, capsule(CAPSULE_SPOTS.length - 1), 8, 17.5);
      f.front.px(6, 17, '#ffffff').px(13, 18, '#ffffff');
    }
    vent(f.back, 5, 6, 15, 14);
  });
  const chamber = { x: 6, y: 6, w: 20, d: 20, z: 26, h: 24 };
  rig.add(chamber, () => {
    rig.canvas.glass({ ...rig.bounds(chamber), z: 26, h: 24, tint: '#9fe8ff', back: '#16233f', through: 0.24, floor: '#2b3a67', pillars: CHROME, streaks: 1, props: () => {
      const count = active && frame === 3 ? CAPSULE_SPOTS.length - 1 : CAPSULE_SPOTS.length;
      CAPSULE_SPOTS.slice(0, count).map(([x, y, z], i) => {
        const nudge = active ? Math.round(hash2(i, frame, 91) * 2 - 1) : 0;
        return { p: [x + nudge, y - nudge, z + (active && i > 7 ? frame % 2 : 0)], i };
      }).sort((a, b) => rig.depth(a.p) - rig.depth(b.p)).forEach(({ p, i }) => {
        const flipped = hash2(i, active ? frame : 0, 92) > 0.5;
        rig.sprite(flipped ? art.CAPSULE_FLIP : art.CAPSULE, capsule(i), p, { flipX: i % 2 === 1 });
      });
    } });
  });
  rig.addBox({ x: 5, y: 5, w: 22, d: 22, z: 50, h: 5, colour: body }, (f) => {
    for (const wall of f.walls) wall.fill(0, 3, 22, 5, wall.t(trim));
    f.top.fill(2, 2, 20, 20, tone(mix(body, '#ffffff', 0.2), 1));
  });
  rig.add({ x: 11, y: 11, w: 10, d: 10, z: 55, h: 5 }, () => {
    for (let z = 55; z < 58; z++) rig.disc([16, 16, z], 5, tone('#ffd23f', -0.8));
    rig.disc([16, 16, 58], 5, tone('#ffd23f', 1));
    rig.disc([16, 16, 58], 2.5, lit ? '#ffffff' : '#fff2a6');
  });
}

const claws = (id) => ({ id, footprint: [1, 1], tall: 80, build: (rig, anim) => clawMachine(rig, id, anim) });
const cabinets = (id) => ({ id, footprint: [1, 1], tall: 70, build: (rig, anim) => uprightCabinet(rig, id, anim) });

export const FRAMES = { idle: 2, active: 4 };

/** Every machine: its item id, footprint in tiles, and the pixels its sprite has above the footprint. */
export const MACHINE_SPECS = [
  claws('claw_plush'),
  claws('claw_dino'),
  claws('claw_cat'),
  cabinets('cabinet_retro'),
  cabinets('cabinet_fighter'),
  cabinets('cabinet_space'),
  cabinets('cabinet_racer'),
  cabinets('cabinet_puzzle'),
  { id: 'skee_ball', footprint: [1, 2], tall: 72, build: skeeBall },
  { id: 'air_hockey', footprint: [2, 1], tall: 42, build: airHockey },
  { id: 'basketball', footprint: [1, 2], tall: 80, build: basketball },
  { id: 'racing_sim', footprint: [1, 2], tall: 64, build: racingSim },
  { id: 'dance_stage', footprint: [2, 2], tall: 72, build: danceStage },
  { id: 'pinball', footprint: [1, 2], tall: 64, build: pinball },
  { id: 'vr_pod', footprint: [1, 1], tall: 72, build: vrPod },
  { id: 'gachapon', footprint: [1, 1], tall: 62, build: gachapon },
  ...headliners,
];

/** One frame of one machine as a canvas. */
export function renderMachine(id, rotation, mode, frame) {
  const spec = MACHINE_SPECS.find((entry) => entry.id === id);
  if (!spec) throw new Error(`renderMachine: no machine ${id}`);
  const rig = new Rig(spec.footprint, spec.tall, rotation);
  spec.build(rig, { mode, frame });
  return rig.render();
}

/** Calls `write(name, canvas)` for every machine sprite; `name` has no `art-src/` and no `.png`. */
export function generateMachines(write) {
  let count = 0;
  for (const { id } of MACHINE_SPECS) {
    for (let rotation = 0; rotation < 4; rotation++) {
      for (const [mode, frames] of Object.entries(FRAMES)) {
        for (let frame = 0; frame < frames; frame++) {
          write(`machines/${id}/${mode}.${rotation}.${frame}`, renderMachine(id, rotation, mode, frame));
          count++;
        }
      }
    }
  }
  return count;
}

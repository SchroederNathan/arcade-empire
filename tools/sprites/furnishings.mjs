// Food, service and decor items for art-src/, and the drawing kit the wall and world sprites share.
import { Canvas, hash2, mix, ramp, rgba, toHex } from './canvas.mjs';
import { IsoCanvas, drawParts, rotatePoint, rotatedFootprint, sortParts } from './iso.mjs';

export const OUTLINE = '#1a1026';
const SIDES = ['front', 'left', 'back', 'right'];
const ROTATIONS = [0, 1, 2, 3];

export const dark = (colour, t = 0.26) => mix(colour, '#1a1026', t);
export const light = (colour, t = 0.3) => mix(colour, '#ffffff', t);

/** A `[bitmap, palette]` pair for the stamp helpers, from a colour for each texel. */
export function texture(width, height, fn) {
  const palette = {}, bitmap = [];
  for (let j = 0; j < height; j++) {
    const row = [];
    for (let i = 0; i < width; i++) {
      const colour = fn(i, j);
      const key = colour ? toHex(rgba(colour)) : '.';
      if (colour) palette[key] = key;
      row.push(key);
    }
    bitmap.push(row);
  }
  return [bitmap, palette];
}

const FONT = {
  A: ['.#.', '#.#', '###', '#.#', '#.#'],
  B: ['##.', '#.#', '##.', '#.#', '##.'],
  C: ['.##', '#..', '#..', '#..', '.##'],
  D: ['##.', '#.#', '#.#', '#.#', '##.'],
  E: ['###', '#..', '##.', '#..', '###'],
  F: ['###', '#..', '##.', '#..', '#..'],
  G: ['.##', '#..', '#.#', '#.#', '.##'],
  H: ['#.#', '#.#', '###', '#.#', '#.#'],
  I: ['###', '.#.', '.#.', '.#.', '###'],
  J: ['..#', '..#', '..#', '#.#', '.#.'],
  K: ['#.#', '#.#', '##.', '#.#', '#.#'],
  L: ['#..', '#..', '#..', '#..', '###'],
  M: ['#.#', '###', '#.#', '#.#', '#.#'],
  N: ['##.', '#.#', '#.#', '#.#', '#.#'],
  O: ['.#.', '#.#', '#.#', '#.#', '.#.'],
  P: ['##.', '#.#', '##.', '#..', '#..'],
  Q: ['.#.', '#.#', '#.#', '.#.', '.##'],
  R: ['##.', '#.#', '##.', '#.#', '#.#'],
  S: ['.##', '#..', '.#.', '..#', '##.'],
  T: ['###', '.#.', '.#.', '.#.', '.#.'],
  U: ['#.#', '#.#', '#.#', '#.#', '###'],
  V: ['#.#', '#.#', '#.#', '#.#', '.#.'],
  W: ['#.#', '#.#', '#.#', '###', '#.#'],
  X: ['#.#', '#.#', '.#.', '#.#', '#.#'],
  Y: ['#.#', '#.#', '.#.', '.#.', '.#.'],
  Z: ['###', '..#', '.#.', '#..', '###'],
};

/**
 * A sign plate with 3 by 5 pixel letters as a `[bitmap, palette]` pair. `glow` lights the texels
 * beside each letter. The plate is `width` texels wide, or as wide as the text and its margin.
 */
export function signPlate(text, { ink, glow, plate, margin = 2, width }) {
  const columns = text.length * 4 - 1, total = width ?? columns + margin * 2, left = Math.floor((total - columns) / 2);
  const lit = (i, j) => {
    const x = i - left, y = j - margin;
    if (x < 0 || y < 0 || y >= 5 || x >= columns || x % 4 === 3) return false;
    return FONT[text[x >> 2]][y][x % 4] === '#';
  };
  return texture(total, 5 + margin * 2, (i, j) => {
    if (lit(i, j)) return ink;
    if (glow && (lit(i - 1, j) || lit(i + 1, j) || lit(i, j - 1) || lit(i, j + 1))) return glow;
    return plate;
  });
}

/** A sprite of one item at one rotation. Points and sides are the item's own, before the turn. */
export class Item {
  constructor(footprint, tall, rotation = 0) {
    this.footprint = footprint;
    this.rotation = rotation & 3;
    this.canvas = new IsoCanvas(rotatedFootprint(footprint, rotation), tall);
  }

  at(x, y, z = 0) {
    const [rx, ry] = rotatePoint([x, y], this.footprint, this.rotation);
    return [rx, ry, z];
  }

  px(x, y, z = 0) {
    const [sx, sy] = this.canvas.project(...this.at(x, y, z));
    return [Math.round(sx), Math.round(sy)];
  }

  /** `'left'` or `'right'` when a side of the item faces the camera, else `null`. */
  shows(side) {
    const facing = (SIDES.indexOf(side) + this.rotation) & 3;
    return facing === 0 ? 'left' : facing === 3 ? 'right' : null;
  }

  /** True when the item's front faces the camera. */
  get front() {
    return this.rotation === 0 || this.rotation === 3;
  }

  /** True when the sprite is the mirror image of rotation 0 or 1. */
  get mirrored() {
    return this.rotation >= 2;
  }

  /**
   * Draws boxes, slopes, glass chambers and custom parts from back to front. A custom part has a
   * `draw(item)` and the box it stays inside. A face's `u` runs from the viewer's left to right.
   */
  draw(parts) {
    const turned = parts.map((part) => {
      const [ax, ay] = rotatePoint([part.x, part.y], this.footprint, this.rotation);
      const [bx, by] = rotatePoint([part.x + part.w, part.y + part.d], this.footprint, this.rotation);
      return { x: Math.min(ax, bx), y: Math.min(ay, by), w: Math.abs(ax - bx), d: Math.abs(ay - by), z: part.z ?? 0, h: part.h ?? 0, part };
    });
    for (const { part } of sortParts(turned)) {
      if (part.draw) {
        part.draw(this);
        continue;
      }
      const faces = (part.faces ?? []).map((face) => (this.shows(face.side) === 'right' ? { ...face, u: [1 - face.u[1], 1 - face.u[0]] } : face));
      drawParts(this.canvas, this.footprint, this.rotation, [{ ...part, faces }]);
    }
    return this;
  }

  /** Stamps a bitmap that stands upright and faces the camera, its bottom centre at the point. */
  stand(bitmap, palette, x, y, z = 0, { flipX = false, dx = 0, dy = 0 } = {}) {
    const [sx, sy] = this.px(x, y, z);
    this.canvas.stamp(bitmap, palette, sx - Math.floor(bitmap[0].length / 2) + dx, sy - bitmap.length + dy, { flipX });
  }

  /**
   * A solid of revolution about the vertical line at `(x, y)`, lit from the left. `radius(t)`
   * is in tiles for `t` from 0 at `z0` to 1 at `z1`.
   */
  lathe(x, y, z0, z1, radius, colour, { top } = {}) {
    const [cx, base] = this.px(x, y, 0), tones = ramp(colour);
    const ring = (z, fill) => {
      const rx = Math.max(1, Math.round(radius((z - z0) / Math.max(1, z1 - z0)) * 45)), ry = rx / 2;
      for (let dy = -Math.ceil(ry); dy <= Math.ceil(ry); dy++) {
        for (let dx = -rx; dx < rx; dx++) {
          const u = (dx + 0.5) / rx, v = (dy + 0.5) / Math.max(ry, 0.5);
          if (u * u + v * v > 1.05) continue;
          this.canvas.set(cx + dx, base - z + dy, fill ?? (u < -0.5 ? tones[3] : u < 0.2 ? tones[2] : u < 0.62 ? tones[1] : tones[0]));
        }
      }
    };
    for (let z = z0; z <= z1; z++) ring(z);
    ring(z1, top ?? tones[3]);
  }

  finish() {
    this.canvas.outerOutline(OUTLINE, { selout: true });
    return this.canvas;
  }
}

/** A face overlay for `Item.draw`: a bitmap or a colour on part of one side of a box. */
export const face = (side, u, v, paint, palette) => (palette ? { side, u, v, bitmap: paint, palette } : { side, u, v, colour: paint });


/** A `[bitmap, palette]` pair from the opaque pixels of a canvas. */
export const sheet = (canvas) => texture(canvas.width, canvas.height, (i, j) => (canvas.alpha(i, j) ? canvas.get(i, j) : null));

/** A ball lit from the top left. `colour` is one colour or five tones from dark to light. */
export function ball(canvas, cx, cy, r, colour, { squash = 1, seed } = {}) {
  const tones = Array.isArray(colour) && typeof colour[0] !== 'number' ? colour : ramp(colour);
  const ry = r * squash;
  for (let y = Math.floor(cy - ry); y <= Math.ceil(cy + ry); y++) {
    for (let x = Math.floor(cx - r); x <= Math.ceil(cx + r); x++) {
      const u = (x + 0.5 - cx) / r, v = (y + 0.5 - cy) / ry;
      if (u * u + v * v > 1) continue;
      const n = -u * 0.55 - v * 0.8 + (seed === undefined ? 0 : (hash2(x, y, seed) - 0.5) * 0.36);
      canvas.set(x, y, n > 0.62 ? tones[4] : n > 0.25 ? tones[3] : n > -0.2 ? tones[2] : n > -0.6 ? tones[1] : tones[0]);
    }
  }
}

/** The colour of a wall texel in staggered 8 by 4 brick courses. `z` counts up from the floor. */
export function brickAt(i, z, base, mortar, seed = 0) {
  const course = Math.floor(z / 4), across = i + (course % 2) * 4;
  if (z % 4 === 0 || across % 8 === 0) return mortar;
  const tone = hash2(Math.floor(across / 8), course, seed);
  const colour = tone < 0.2 ? dark(base, 0.16) : tone > 0.82 ? light(base, 0.14) : tone > 0.62 ? mix(base, '#ff8ad4', 0.1) : base;
  return z % 4 === 3 ? light(colour, 0.14) : colour;
}

/** An arching leaf frond from `[sx, sy]`, with leaflets that hang from its spine. */
export function frond(canvas, [sx, sy], angle, length, { rise, droop, sway = 0, leaf = 3, tones }) {
  const ex = Math.cos(angle) * length, ey = Math.sin(angle) * length * 0.5;
  const mid = [sx + ex * 0.45, sy + ey * 0.45 - rise], end = [sx + ex + sway, sy + ey + droop];
  const steps = Math.ceil(length * 2);
  let last = null;
  for (let i = 0; i <= steps; i++) {
    const t = i / steps, a = (1 - t) * (1 - t), b = 2 * t * (1 - t);
    const x = Math.round(a * sx + b * mid[0] + t * t * end[0]), y = Math.round(a * sy + b * mid[1] + t * t * end[1]);
    if (last && last[0] === x && last[1] === y) continue;
    last = [x, y];
    const reach = Math.round(leaf * Math.sin(Math.PI * Math.min(1, 0.12 + t))) - (x & 1);
    for (let k = 1; k <= reach; k++) canvas.set(x, y + k, x & 1 ? tones[0] : tones[1]);
    if (!(x & 1) && t > 0.1 && t < 0.92) canvas.set(x, y - 1, tones[3]);
    canvas.set(x, y, tones[2]);
  }
}

const CHROME = '#c9ced6';
const INK = '#1a1026';

function eachView(footprint, tall, list, build) {
  const sprites = [];
  for (const rotation of ROTATIONS) {
    for (const [name, frame] of list) {
      const item = new Item(footprint, tall, rotation);
      build(item, frame);
      sprites.push([`${name}.${rotation}.${frame.index}`, item.finish()]);
    }
  }
  return sprites;
}

const frames = (idle, active = 0) => [
  ...Array.from({ length: idle }, (_, index) => ['idle', { index, active: false, lit: index % 2 }]),
  ...Array.from({ length: active }, (_, index) => ['active', { index, active: true, lit: index + 1 }]),
];

const CAN = ['H', 'B', 'B', 'D'];
const BAG = ['HBB', 'BWB', 'BBB', 'DDD'];
const STOCK_COLOURS = ['#ff4d6d', '#3de0ff', '#7dff8a', '#ffd23f', '#b28dff', '#ff8a3d'];
const stockPalette = (colour) => ({ H: light(colour, 0.45), B: colour, D: dark(colour, 0.3), W: '#ffffff' });

function vending({ body, trim, title, stock, glow }) {
  const tones = ramp(body);
  const sideArt = texture(13, 52, (i, j) => {
    const wave = j - 26 + Math.round(Math.sin(i / 2.2) * 3) + i * 0.5;
    if (wave >= 0 && wave < 5) return '#ffffff';
    if (wave >= 6 && wave < 8) return light(body, 0.4);
    if (hash2(i, j, 5) < 0.04 && j < 22) return light(body, 0.5);
    return null;
  });
  const vents = texture(20, 20, (i, j) => (j % 3 === 0 && i > 2 && i < 17 ? dark(body, 0.45) : null));
  return (item, frame) => {
    const { lit, active, index } = frame;
    const led = active ? ['#7dff8a', '#ffd23f', '#ffffff'][index] : lit ? '#7dff8a' : '#1d6b3a';
    const slot = active ? [mix(glow, INK, 0.35), glow, light(glow, 0.55)][index] : '#120a1e';
    const header = signPlate(title, { ink: active || lit ? '#ffffff' : light(glow, 0.6), glow: active ? glow : null, plate: active ? dark(glow, 0.35) : dark(body, 0.55), margin: 1, width: 20 });
    const keypad = texture(6, 33, (i, j) => {
      if (i === 0 || i === 5) return null;
      if (j >= 2 && j < 6) return j === 3 && i < 4 ? led : '#16233f';
      if (j >= 9 && j < 18 && j % 3 !== 2 && i % 2 === 1) return '#cfd6e0';
      if (j >= 21 && j < 25) return i === 2 || i === 3 ? INK : CHROME;
      if (j === 28) return active && index === 1 ? '#ffd23f' : dark(trim, 0.2);
      return null;
    });
    const tray = texture(13, 9, (i, j) => {
      if (j === 0 || j === 8 || i === 0 || i === 12) return dark(trim, 0.5);
      if (active && index > 0 && j >= 4 && i >= 4 && i < 9) return index === 2 && j === 4 ? '#ffffff' : stock === 'cans' ? '#ff4d6d' : '#ffd23f';
      return j < 3 ? mix(slot, INK, 0.3) : slot;
    });
    const props = [];
    for (let shelf = 0; shelf < 4; shelf++) {
      const z = 20 + shelf * 8, count = stock === 'cans' ? 5 : 3;
      props.push({ x: 0.22, y: 0.64, w: 0.4, d: 0.14, z: z - 1, h: 1, colour: '#eaf6ff', top: '#ffffff', right: '#b9c7d6' });
      for (let n = 0; n < count; n++) {
        const x = 0.25 + (n + 0.5) * (0.34 / count), palette = stockPalette(STOCK_COLOURS[(shelf * 2 + n) % 6]);
        props.push({ x, y: 0.72, z, bitmap: stock === 'cans' ? CAN : BAG, palette });
        if (stock !== 'cans') props.push({ x, y: 0.77, z, bitmap: ['S.S', '.S.'], palette: { S: '#aeb6c4' } });
      }
    }
    item.draw([
      { x: 0.1875, y: 0.2, w: 0.625, d: 0.4, h: 58, colour: body, tops: [{ x: 0.26, y: 0.26, w: 0.48, d: 0.3, colour: tones[2] }], faces: [face('right', [0, 1], [0.05, 0.95], ...sideArt), face('left', [0, 1], [0.05, 0.95], ...sideArt), face('back', [0.1, 0.9], [0.55, 0.9], ...vents), face('back', [0.3, 0.7], [0.1, 0.3], dark(body, 0.4))] },
      { x: 0.1875, y: 0.6, w: 0.625, d: 0.2, h: 18, colour: tones[1], left: tones[1], right: tones[0], faces: [face('front', [0.1, 0.75], [0.22, 0.72], ...tray)] },
      { kind: 'glass', x: 0.21875, y: 0.6, w: 0.40625, d: 0.2, z: 18, h: 33, back: active ? '#3a4f8a' : '#2a3a66', through: 0, floor: '#eaf6ff', pillars: trim, props, streaks: 1 },
      { x: 0.625, y: 0.6, w: 0.1875, d: 0.2, z: 18, h: 33, colour: trim, faces: [face('front', [0, 1], [0, 1], ...keypad)] },
      { x: 0.1875, y: 0.6, w: 0.625, d: 0.2, z: 51, h: 7, colour: body, faces: [face('front', [0, 1], [0, 1], ...header)] },
    ]);
  };
}

const menuBoard = (width, height, accent) => texture(width, height, (i, j) => {
  if (i === 0 || j === 0 || i === width - 1 || j === height - 1) return '#c98b52';
  if (j === 2 && i > 2 && i < width - 3) return accent;
  if (j >= 4 && (j - 4) % 2 === 0 && j < height - 2) {
    if (i === 2) return ['#ff4d6d', '#ffd23f', '#7dff8a', '#3de0ff'][((j - 4) >> 1) % 4];
    if (i >= 4 && i < width - 7 - (j % 3)) return '#e8f0e0';
    if (i >= width - 5 && i < width - 2) return '#ffd23f';
  }
  return '#1f3a2e';
});

/** The stand both food counters share: a back board, a striped counter and a striped awning. */
function kiosk({ body, stripe, board, canopy, title, glow }) {
  const front = (lit) => {
    const [plate, platePalette] = signPlate(title, { ink: lit ? '#ffffff' : light(glow, 0.5), glow: lit ? glow : null, plate: '#2b2140' });
    const left = Math.floor((60 - plate[0].length) / 2);
    return texture(60, 20, (i, j) => {
      if (j >= 5 && j < 14 && i >= left && i < left + plate[0].length) return platePalette[plate[j - 5][i - left]];
      if (j < 2) return dark(stripe, 0.12);
      if (j >= 17) return dark(body, 0.5);
      return Math.floor(i / 5) % 2 ? stripe : body;
    });
  };
  const fringe = texture(62, 4, (i, j) => {
    const colour = canopy[Math.floor(i / 5) % 2];
    return j === 3 && (i % 5 === 0 || i % 5 === 4) ? dark(colour, 0.45) : j === 0 ? dark(colour, 0.18) : colour;
  });
  const rear = texture(60, 50, (i, j) => {
    if (i >= 23 && i < 37 && j >= 14) return i === 34 && j === 32 ? '#ffd23f' : i === 23 || i === 36 || j === 14 ? dark(board, 0.4) : dark(board, 0.16);
    if (i % 15 === 0 || j === 8) return dark(board, 0.28);
    return null;
  });
  const stripes = Array.from({ length: 12 }, (_, n) => {
    const colour = canopy[n % 2];
    return { kind: 'slope', x: 0.02 + (n * 1.96) / 12, y: 0.06, w: 1.96 / 12, d: 0.6, z: 50, h: 9, rise: 'back', colour: dark(colour, 0.2), top: colour, right: dark(colour, 0.32) };
  });
  return (frame, onCounter, boardFaces = []) => [
    { x: 0.06, y: 0.06, w: 1.88, d: 0.14, h: 50, colour: board, faces: [face('back', [0, 1], [0, 1], ...rear), ...boardFaces] },
    { x: 0.0625, y: 0.36, w: 1.875, d: 0.48, h: 20, colour: body, faces: [face('front', [0, 1], [0, 1], ...front(frame.active || frame.lit))] },
    { x: 0.05, y: 0.33, w: 1.9, d: 0.54, z: 20, h: 3, colour: '#f1f1f1' },
    ...onCounter,
    ...stripes,
    { x: 0.02, y: 0.66, w: 1.96, d: 0.03, z: 46, h: 4, colour: canopy[0], faces: [face('front', [0, 1], [0, 1], ...fringe)] },
  ];
}

const HEAP = ['....YYWY....', '..YWYYYYYW..', '.YYYYWYYYYY.', 'YWYYYYYYWYYY', 'YYYYWYYYYYYY', 'DYYDYYYDYYYD'];
const KETTLE = ['..SS..', '.SSSS.', 'RRRRRR', 'RHRRRr', '.rrrr.'];
const CUP_STACK = ['WWWWW', '.RRR.', 'WWWWW', '.RRR.', 'WWWWW', '.RRR.', '.WWW.', '.RRR.', '.WWW.'];
const CUP = ['...P.', '..P..', 'WWWWW', '.RRR.', '.WWW.', '.RRR.', '.WWW.'];
const FOOD = { Y: '#ffd23f', W: '#fff7d6', D: '#e0a020', S: CHROME, R: '#e63946', H: '#ff8a94', r: '#a8222e', P: '#ff5fa2', C: '#c98b52', O: '#ff8a3d' };

function snackCounter() {
  const stand = kiosk({ body: '#ffffff', stripe: '#e63946', board: '#ffd6a8', canopy: ['#e63946', '#ffffff'], title: 'POP', glow: '#ff4d6d' });
  const menu = menuBoard(24, 13, '#ffd23f');
  const kernels = [[], [[-4, -9], [3, -12]], [[1, -10], [-2, -13], [5, -8]], [[-3, -12], [4, -10], [0, -14]]];
  return (item, frame) => {
    const { lit, active, index } = frame;
    const taps = texture(11, 14, (i, j) => {
      if (j < 2) return '#5a4d7a';
      if (i % 3 === 1 && i < 9) {
        const tap = (i - 1) / 3, colour = ['#ff4d6d', '#3de0ff', '#ffd23f'][tap];
        if (j >= 3 && j < 5) return active && index === tap ? '#ffffff' : colour;
        if (j >= 6 && j < 9) return CHROME;
      }
      return j >= 11 && j < 13 && i > 0 && i < 10 ? (i % 2 ? '#1a1026' : '#6b6780') : null;
    });
    const popper = {
      kind: 'glass', x: 0.22, y: 0.44, w: 0.52, d: 0.34, z: 23, h: 19, back: active ? '#a03a2a' : '#6a1f26', through: 0, floor: '#ffe9a6', tint: '#fff0c0', pillars: '#e63946', streaks: 1,
      props: (canvas) => {
        const [cx, cy] = item.px(0.48, 0.61, 23);
        canvas.stamp(HEAP, FOOD, cx - 6, cy - 6);
        canvas.stamp(KETTLE, FOOD, cx - 3, cy - 18);
        for (const [dx, dy] of kernels[active ? index + 1 : lit]) {
          canvas.set(cx + dx, cy + dy, '#fff7d6');
          canvas.set(cx + dx + 1, cy + dy, '#ffd23f');
        }
      },
    };
    item.draw(stand(frame, [
      popper,
      { x: 0.2, y: 0.42, w: 0.56, d: 0.38, z: 42, h: 4, colour: '#e63946', tops: [{ x: 0.3, y: 0.5, w: 0.36, d: 0.22, colour: '#ff8a94' }] },
      { x: 1.12, y: 0.46, w: 0.36, d: 0.3, z: 23, h: 14, colour: '#3b3050', top: CHROME, faces: [face('front', [0, 1], [0, 1], ...taps)] },
      { x: 1.56, y: 0.5, w: 0.3, d: 0.3, z: 23, h: 10, draw: (it) => {
        it.stand(CUP_STACK, FOOD, 1.7, 0.58, 23);
        it.stand(CUP, FOOD, 1.6, 0.76, 23);
      } },
    ], [face('front', [0.56, 0.96], [0.68, 0.94], ...menu)]));
  };
}

const SLICE = ['CCCCCC', 'YRYYRY', '.YYRY.', '..YY..'];

function pizzaCounter() {
  const stand = kiosk({ body: '#fff3c4', stripe: '#2a9d8f', board: '#f4d9a8', canopy: ['#2a9d8f', '#fff3c4'], title: 'PIZZA', glow: '#ff8a3d' });
  const bricks = texture(25, 22, (i, j) => brickAt(i, 21 - j, '#b5562e', '#6e2f1c', 3));
  return (item, frame) => {
    const { active, index, lit } = frame;
    const flame = active ? index : lit;
    const mouth = texture(25, 22, (i, j) => {
      const z = 21 - j, u = (i - 12) / 7, v = (z - 2) / 11;
      const arch = z >= 2 && u * u + v * v <= 1;
      if (!arch) return z >= 1 && u * u + v * v <= 1.45 ? (((i + z) >> 1) % 2 ? '#e8a070' : '#d98a5a') : brickAt(i, z, '#b5562e', '#6e2f1c', 3);
      const height = Math.round((1 - Math.abs(u)) * (5 + hash2(i, flame, 7) * 5)) + 1;
      const up = z - 2;
      if (up >= height) return up < 2 ? '#3a1410' : '#1a0a0a';
      return up < height * 0.35 ? '#fff3a8' : up < height * 0.7 ? '#ffb703' : '#e63946';
    });
    item.draw(stand(frame, [
      { kind: 'glass', x: 0.18, y: 0.44, w: 0.62, d: 0.34, z: 23, h: 15, back: '#5a3018', through: 0, floor: '#d9dee6', tint: '#ffe0a8', pillars: CHROME, streaks: 1,
        props: [0.3, 0.48, 0.66].map((x) => ({ x, y: 0.62, z: 24, bitmap: SLICE, palette: FOOD })) },
      { x: 0.16, y: 0.42, w: 0.66, d: 0.38, z: 38, h: 4, colour: CHROME, faces: [face('front', [0.08, 0.92], [0.25, 0.75], active ? '#ffd23f' : '#ff8a3d')] },
      { x: 1.08, y: 0.4, w: 0.78, d: 0.42, z: 23, h: 22, colour: '#b5562e', top: '#c96a40', faces: [face('front', [0, 1], [0, 1], ...mouth), face('right', [0, 1], [0, 1], ...bricks), face('left', [0, 1], [0, 1], ...bricks), face('back', [0, 1], [0, 1], ...bricks)] },
    ]));
  };
}

const PLUSH = {
  bear: ['.E...E.', 'EBBBBBE', 'BBBBBBB', 'BoBBBoB', 'BBBnBBB', 'BBlllBB', '.BB.BB.'],
  bunny: ['.E...E.', '.E...E.', 'BBBBBBB', 'BoBBBoB', 'BBBnBBB', 'BBlllBB', '.BB.BB.'],
  cat: ['E.....E', 'EB...BE', 'BBBBBBB', 'BoBBBoB', 'BBBnBBB', 'BBlllBB', '.BB.BB.'],
};
const PLUSH_COLOURS = ['#ff8ad4', '#7db4ff', '#ffd23f', '#7dff8a', '#b28dff', '#ff8a3d'];
const plushPalette = (colour) => ({ B: colour, E: dark(colour, 0.2), l: light(colour, 0.55), o: INK, n: '#ff4d6d' });
const plushOf = (n) => [Object.values(PLUSH)[n % 3], plushPalette(PLUSH_COLOURS[n % 6])];
const TROPHY = ['YYYYY', 'YLYYY', '.YYY.', '..Y..', '.YYY.', 'DDDDD'];
const TROPHY_BIG = ['.YYYYYYY.', 'YYLYYYYYY', 'Y.YLYYY.Y', '.YYLYYYY.', '..YYYYY..', '...YYY...', '....Y....', '...YYY...', '..DDDDD..', '..DDDDD..'];
const HANDHELD = ['GGGGG', 'GCCCG', 'GCCCG', 'GGGGG', 'GRGBG', 'GGGGG'];
const GOLD = { Y: '#ffd23f', L: '#fff2a6', D: '#b8860b' };

function prizeCounter() {
  const rear = texture(60, 60, (i, j) => (i % 20 === 0 || j === 10 || j === 40 ? '#5a22c0' : null));
  return (item, frame) => {
    const { active, index, lit } = frame;
    const shelves = new Canvas(60, 36);
    shelves.rect(0, 0, 60, 36, active ? '#4a2a90' : '#35186e');
    for (const row of [0, 1, 2]) {
      const y = row * 12;
      shelves.rect(0, y + 11, 60, 1, '#ffd23f');
      shelves.rect(0, y, 60, 1, '#241050');
      for (let n = 0; n < 7; n++) {
        const x = 2 + n * 8 + (row % 2) * 2, kind = (n + row * 2) % 4;
        if (kind === 3) shelves.stamp(TROPHY, GOLD, x + 1, y + 5);
        else if (kind === 1 && row !== 1) shelves.stamp(HANDHELD, { G: PLUSH_COLOURS[(n + row) % 6], C: '#bfffd6', R: '#e63946', B: '#2b2140' }, x + 1, y + 5);
        else shelves.stamp(...plushOf(n + row * 3), x, y + 4);
      }
    }
    const sign = signPlate('PRIZES', { ink: active || lit ? '#ffffff' : '#ffe08a', glow: active ? '#ffd23f' : '#b8860b', plate: '#2b2140', margin: 1, width: 60 });
    const eater = texture(10, 30, (i, j) => {
      if (i === 0 || i === 9) return null;
      if (j >= 2 && j < 7) return (i + j + (active ? index : 0)) % 3 === 0 && j > 2 && j < 6 ? '#3de0ff' : '#16233f';
      if (j >= 10 && j < 13) return active ? ['#3de0ff', '#9df0ff', '#ffffff'][index] : lit ? '#1d9fc8' : '#167a9a';
      if (j >= 13 && j < 15 + (active ? index : 1) && i >= 3 && i < 7) return j % 2 ? '#ff5fa2' : '#ff8ad4';
      if (j >= 22 && j % 2 === 0 && i > 1 && i < 8) return '#d99116';
      return null;
    });
    const stock = [0, 1, 2, 3, 4, 5, 6].map((n) => {
      const x = 0.22 + n * 0.2;
      if (n % 3 === 1) return { x, y: 0.66, z: 9, bitmap: TROPHY, palette: GOLD };
      if (n % 3 === 2) return { x, y: 0.66, z: 9, bitmap: HANDHELD, palette: { G: PLUSH_COLOURS[n % 6], C: '#bfffd6', R: '#e63946', B: '#2b2140' } };
      const [bitmap, palette] = plushOf(n);
      return { x, y: 0.66, z: 9, bitmap, palette };
    });
    item.draw([
      { x: 0.06, y: 0.06, w: 1.88, d: 0.22, h: 60, colour: '#7b2ff7', faces: [face('front', [0, 1], [0.4, 1], ...sheet(shelves)), face('back', [0, 1], [0, 1], ...rear)] },
      { x: 0.0625, y: 0.06, w: 1.875, d: 0.26, z: 60, h: 7, colour: '#2b2140', top: '#4a3a70', faces: [face('front', [0, 1], [0, 1], ...sign)] },
      { x: 0.1, y: 0.4, w: 1.5, d: 0.44, h: 8, colour: '#4a2a90', faces: [face('front', [0, 1], [0.6, 0.85], '#ffd23f')] },
      { kind: 'glass', x: 0.1, y: 0.4, w: 1.5, d: 0.44, z: 8, h: 14, back: active ? '#5a3aa8' : '#3a2a6a', through: 0, floor: '#ffd6ec', pillars: CHROME, props: stock },
      { x: 0.08, y: 0.38, w: 1.54, d: 0.48, z: 22, h: 2, colour: '#f1f1f1' },
      { x: 1.62, y: 0.38, w: 0.3, d: 0.48, h: 30, colour: '#ffd23f', faces: [face('front', [0, 1], [0, 1], ...eater)] },
      { x: 1.66, y: 0.5, w: 0.22, d: 0.22, z: 30, h: 12, draw: (it) => {
        it.stand(TROPHY_BIG, GOLD, 1.77, 0.62, 30);
        const [sx, sy] = it.px(1.77, 0.62, 30);
        const twinkle = active ? [[-5, -11], [4, -7], [-2, -13]][index] : lit ? [3, -11] : null;
        if (twinkle) {
          for (const [dx, dy] of [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]]) it.canvas.set(sx + twinkle[0] + dx, sy + twinkle[1] + dy, dx || dy ? '#fff2a6' : '#ffffff');
        }
      } },
    ]);
  };
}

function diningTable(item) {
  const stool = (x) => ({ x: x - 0.12, y: 0.38, w: 0.24, d: 0.24, h: 13, draw: (it) => {
    it.lathe(x, 0.5, 0, 1, () => 0.07, '#8d93a6');
    it.lathe(x, 0.5, 1, 9, () => 0.025, CHROME);
    it.lathe(x, 0.5, 9, 12, () => 0.11, '#e63946', { top: '#ff6b78' });
  } });
  item.draw([
    stool(0.15),
    stool(0.85),
    { x: 0.27, y: 0.27, w: 0.46, d: 0.46, h: 24, draw: (it) => {
      it.lathe(0.5, 0.5, 0, 2, () => 0.15, CHROME);
      it.lathe(0.5, 0.5, 2, 15, () => 0.04, CHROME);
      it.lathe(0.5, 0.5, 15, 16, () => 0.27, CHROME);
      it.lathe(0.5, 0.5, 16, 18, () => 0.28, '#e63946', { top: '#fff3c4' });
      const [cx, cy] = it.px(0.5, 0.5, 18);
      it.canvas.rect(cx - 9, cy, 18, 1, '#f0dfa8');
      it.canvas.rect(cx - 2, cy - 5, 4, 4, CHROME);
      it.canvas.rect(cx - 1, cy - 6, 2, 2, '#ffffff');
      it.canvas.rect(cx - 2, cy - 2, 4, 1, '#8d93a6');
      it.canvas.rect(cx + 4, cy - 3, 1, 4, '#e63946');
      it.canvas.set(cx + 4, cy - 4, '#ffffff');
      it.canvas.rect(cx - 6, cy - 2, 1, 3, '#ffd23f');
      it.canvas.set(cx - 6, cy - 3, '#ffffff');
    } },
  ]);
}

/** The parts of a slatted bench that faces +y, for `Item.draw`. */
export function benchParts({ wood, alt, metal, arm }) {
  const leg = (x, y, h) => ({ x, y, w: 0.05, d: 0.05, h, colour: metal });
  return [
    leg(0.12, 0.28, 30), leg(0.83, 0.28, 30), leg(0.12, 0.72, 17), leg(0.83, 0.72, 17),
    ...[0, 1, 2].map((n) => ({ x: 0.1, y: 0.37 + n * 0.13, w: 0.8, d: 0.11, z: 10, h: 2, colour: n % 2 ? alt : wood })),
    ...[0, 1, 2].map((n) => ({ x: 0.1, y: 0.3, w: 0.8, d: 0.04, z: 14 + n * 5, h: 4, colour: n % 2 ? alt : wood })),
    { x: 0.08, y: 0.3, w: 0.07, d: 0.47, z: 17, h: 2, colour: arm },
    { x: 0.85, y: 0.3, w: 0.07, d: 0.47, z: 17, h: 2, colour: arm },
  ];
}

function bench(item) {
  item.draw(benchParts({ wood: '#b9783f', alt: '#a9682f', metal: CHROME, arm: '#8d5a34' }));
}

const RESTROOM_SIGN = ['.WW.....WW..', '.WW.....WW..', 'WWWW...WWWW.', 'WWWW...WWWW.', 'WWWW..WWWWWW', '.WW...WWWWWW', '.WW....WW...', '.WW....WW...'];

function restroom(item) {
  const tiles = (seed) => texture(26, 58, (i, j) => {
    const z = 57 - j, lower = z < 22;
    if (z < 3) return '#2f5f96';
    if (z === 22 || z === 23) return '#3d8bff';
    if (i % 6 === 0 || z % 6 === 3) return lower ? '#86b4e0' : '#c3d6e8';
    if (lower) return hash2(Math.floor(i / 6), Math.floor(z / 6), seed) < 0.3 ? '#b4d4f2' : '#a3c8ec';
    return null;
  });
  const door = texture(14, 46, (i, j) => {
    if (i === 0 || i === 13 || j === 0) return '#1d3557';
    if (i === 1 || j === 1) return '#8fc0ff';
    if (j >= 6 && j < 14 && j % 2 === 0 && i > 3 && i < 11) return '#1d4f9a';
    if (i >= 10 && i < 12 && j >= 24 && j < 27) return CHROME;
    if (j >= 40 && i > 2 && i < 12) return '#2f6fd0';
    return '#3d8bff';
  });
  const sign = texture(16, 10, (i, j) => {
    if (i === 0 || j === 0 || i === 15 || j === 9) return '#1d3557';
    return RESTROOM_SIGN[j - 1][i - 2] === 'W' ? '#ffffff' : '#27b8dc';
  });
  const slats = texture(8, 4, (i, j) => (j % 2 ? '#2b2d42' : null));
  const sides = ['front', 'right', 'left', 'back'];
  item.draw([
    { x: 0.09375, y: 0.09375, w: 0.8125, d: 0.8125, h: 58, colour: '#e3eef8', faces: [
      ...sides.map((side, n) => face(side, [0, 1], [0, 1], ...tiles(n + 1))),
      face('front', [6 / 26, 20 / 26], [0, 46 / 58], ...door), face('front', [5 / 26, 21 / 26], [47 / 58, 57 / 58], ...sign),
    ] },
    { x: 0.0625, y: 0.0625, w: 0.875, d: 0.875, z: 58, h: 4, colour: '#3d6ea8', tops: [{ x: 0.16, y: 0.16, w: 0.68, d: 0.68, colour: '#5b8fd0' }] },
    { x: 0.375, y: 0.375, w: 0.25, d: 0.25, z: 62, h: 4, colour: CHROME, faces: sides.map((side) => face(side, [0, 1], [0, 1], ...slats)) },
  ]);
}

const LEAF = ['#1f6b3a', '#2f8a4a', '#3fa34d', '#7dd66a'];
const LEAF_BACK = ['#18502e', '#1f6b3a', '#2f8a4a', '#3fa34d'];

function palm(item, frame) {
  const c = item.canvas, side = item.mirrored ? -1 : 1;
  item.lathe(0.5, 0.5, 0, 11, (t) => 0.12 + t * 0.07, '#c9703e');
  item.lathe(0.5, 0.5, 11, 13, () => 0.2, '#d98452', { top: '#3b2a1e' });
  const [cx, base] = item.px(0.5, 0.5, 0);
  for (let z = 13; z <= 41; z++) {
    const x = cx + Math.round(Math.sin(((z - 13) / 28) * Math.PI) * 1.6) * side, ring = z % 4 === 0;
    c.set(x - 2, base - z, ring ? '#8a5a30' : '#b07a4a');
    c.set(x - 1, base - z, ring ? '#6b4226' : '#8d5a34');
    c.set(x, base - z, ring ? '#55331c' : '#6b4226');
  }
  const crown = [cx - 1, base - 42];
  const fronds = [0.3, 1.15, 2.0, 2.9, 3.7, 4.6, 5.5].map((angle, k) => ({ angle: angle + item.rotation * 0.9, length: 17 + (k % 3) * 3 }));
  fronds.sort((a, b) => Math.sin(a.angle) - Math.sin(b.angle));
  for (const { angle, length } of fronds) frond(c, crown, angle, length, { rise: 9, droop: 6, sway: frame.index, tones: Math.sin(angle) < -0.2 ? LEAF_BACK : LEAF });
  c.rect(crown[0] - 1, crown[1] - 1, 3, 2, '#2f8a4a');
  c.set(crown[0] - 2, crown[1] + 1, '#6b4226');
  c.set(crown[0] + 2, crown[1] + 1, '#55331c');
}

function fern(item) {
  const c = item.canvas;
  item.lathe(0.5, 0.5, 0, 2, () => 0.1, '#e6eef5');
  item.lathe(0.5, 0.5, 2, 12, (t) => 0.13 + Math.sin(t * Math.PI * 0.6) * 0.07, '#f4f8fb');
  item.lathe(0.5, 0.5, 6, 8, (t) => 0.13 + Math.sin(((4 + t * 2) / 10) * Math.PI * 0.6) * 0.07, '#3d8bff');
  item.lathe(0.5, 0.5, 12, 14, () => 0.19, '#ffffff', { top: '#3b2a1e' });
  const [cx, base] = item.px(0.5, 0.5, 15);
  const fronds = Array.from({ length: 13 }, (_, k) => ({ angle: k * 0.483 + item.rotation * 0.7, length: 12 + (k % 4) * 2, inner: k % 3 === 0 }));
  fronds.sort((a, b) => Math.sin(a.angle) - Math.sin(b.angle) + (a.inner - b.inner) * 3);
  for (const { angle, length, inner } of fronds) {
    frond(c, [cx, base], angle, inner ? length * 0.6 : length, { rise: inner ? 14 : 11, droop: inner ? -4 : 4, leaf: 2, tones: inner ? ['#2a9d6a', '#3fbf7a', '#58d68a', '#b7f5c0'] : Math.sin(angle) < -0.2 ? LEAF_BACK : ['#1d7a5a', '#2a9d6a', '#3fbf7a', '#8ee6a8'] });
  }
}

function floorLamp(item, frame) {
  const c = item.canvas, glow = frame.index ? '#ffe69a' : '#ffd23f';
  item.lathe(0.5, 0.5, 0, 2, () => 0.15, CHROME);
  item.lathe(0.5, 0.5, 2, 3, () => 0.08, '#8d93a6');
  const [cx, base] = item.px(0.5, 0.5, 0);
  c.rect(cx - 1, base - 50, 1, 47, '#eef1f5');
  c.rect(cx, base - 50, 1, 47, '#8d93a6');
  item.lathe(0.5, 0.5, 50, 65, (t) => 0.2 - t * 0.09, glow, { top: frame.index ? '#ffffff' : '#fff7d6' });
  c.rect(cx - 9, base - 50, 18, 1, '#d99116');
  c.rect(cx - 5, base - 66, 10, 1, '#d99116');
  for (let z = 52; z < 64; z += 3) c.rect(cx - 2, base - z, 3, 1, frame.index ? '#ffffff' : '#fff2a6');
  c.set(cx + 3, base - 44, '#ffd23f');
  c.rect(cx + 3, base - 43, 1, 3, '#d99116');
}

function lavaLamp(item, frame) {
  const blobs = [
    [[0, 4, 3, 'M'], [1, 26, 2, 'C'], [-1, 15, 2, 'M']],
    [[0, 9, 3, 'M'], [1, 21, 2, 'C'], [-1, 19, 2, 'M']],
    [[0, 15, 3, 'M'], [0, 18, 3, 'C'], [-1, 27, 2, 'M']],
    [[0, 23, 3, 'M'], [1, 10, 2, 'C'], [0, 5, 2, 'M']],
  ][frame.index];
  item.lathe(0.5, 0.5, 0, 3, () => 0.17, CHROME);
  item.lathe(0.5, 0.5, 3, 10, (t) => 0.15 - t * 0.05, CHROME);
  item.draw([{
    kind: 'glass', x: 0.38, y: 0.38, w: 0.24, d: 0.24, z: 10, h: 38, back: '#2a0a4a', through: 0, floor: '#ff4fd8', tint: '#ffb3f0', pillars: '#b46bff', streaks: 1,
    props: (canvas) => {
      const [cx, cy] = item.px(0.5, 0.5, 10);
      for (const [dx, up, r, key] of blobs) ball(canvas, cx + dx, cy - up - 3, r + 0.5, key === 'M' ? '#ff4fd8' : '#3de0ff');
    },
  }]);
  item.lathe(0.5, 0.5, 48, 55, (t) => 0.13 - t * 0.09, CHROME);
}

const BOLT_SIGN = ['....YYY', '...YYY.', '..YYY..', '.YYYYYY', '...YYY.', '..YYY..', '.YYY...', 'YYY....', 'YY.....'];
const STAR_SIGN = ['...P...', '...P...', 'PPPPPPP', '.PPPPP.', '.PP.PP.', 'P.....P'];
const CROWN_SIGN = ['Y..Y..Y', 'Y.YYY.Y', 'YYYYYYY', 'YYYYYYY'];
const PAD_SIGN = ['.CCCCCCCCC.', 'CC.CCCCC.CC', 'C...CCCCC.C', 'CC.CCCCC.CC', 'CCCC...CCCC', '.CC.....CC.'];

function neonFace(width, height, lit, shapes) {
  const art = new Canvas(width, height);
  art.rect(0, 0, width, height, '#120a1e');
  art.rect(1, 1, width - 2, height - 2, lit ? '#241446' : '#1b1035');
  for (const [rows, colour, x, y] of shapes) {
    const tube = lit ? light(colour, 0.35) : dark(colour, 0.12), halo = mix(colour, '#1b1035', lit ? 0.45 : 0.72);
    for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) art.stamp(rows, { Y: halo, P: halo, C: halo }, x + dx, y + dy);
    art.stamp(rows, { Y: tube, P: tube, C: tube }, x, y);
  }
  return art;
}

function neonSign(item, frame) {
  const lit = frame.active ? 1 : frame.index;
  const art = neonFace(26, 38, lit, [
    [BOLT_SIGN, frame.active && frame.index ? '#3de0ff' : '#ffd23f', 4, 5],
    [STAR_SIGN, frame.active && frame.index ? '#ffd23f' : '#ff4fd8', 15, 9],
    [['PPPPPPPPPPPPPPPPPP'], '#3de0ff', 4, 22],
    [['PPPPPPPPPPPPPP'], '#ff4fd8', 6, 26],
    [['PPPPPPPPPP'], frame.active ? '#ffd23f' : '#b46bff', 8, 30],
  ]);
  const cables = texture(26, 38, (i, j) => (i === 13 && j > 12 ? '#3a3355' : i >= 10 && i < 17 && j >= 8 && j < 13 ? '#4a4270' : null));
  item.draw([
    { x: 0.3, y: 0.36, w: 0.4, d: 0.28, h: 3, colour: '#3a3355' },
    { x: 0.46, y: 0.46, w: 0.08, d: 0.08, z: 3, h: 19, colour: CHROME },
    { x: 0.1, y: 0.42, w: 0.8, d: 0.16, z: 22, h: 38, colour: '#2b2140', top: lit ? '#5a3aa8' : '#3a2466', faces: [face('front', [0, 1], [0, 1], ...sheet(art)), face('back', [0, 1], [0, 1], ...cables)] },
  ]);
}

function arcadeSign(item, frame) {
  const lit = frame.active ? 1 : frame.index, chase = frame.active ? frame.index + 1 : frame.index;
  const art = neonFace(23, 36, lit, [
    [CROWN_SIGN, '#ffd23f', 8, 5],
    [PAD_SIGN, frame.active && frame.index ? '#ff4fd8' : '#3de0ff', 6, 14],
    [['P.P.P.P.P.P'], '#ff4fd8', 6, 25],
  ]);
  for (let i = 0; i < 23; i += 2) {
    const on = ((i >> 1) + chase) % 2 === 0;
    art.set(i, 0, on ? '#fff2a6' : '#b8860b');
    art.set(i, 35, on ? '#b8860b' : '#fff2a6');
  }
  for (let j = 1; j < 35; j += 2) {
    const on = ((j >> 1) + chase) % 2 === 0;
    art.set(0, j, on ? '#fff2a6' : '#b8860b');
    art.set(22, j, on ? '#b8860b' : '#fff2a6');
  }
  const post = texture(4, 28, (i, j) => (((j + i) >> 2) % 2 ? '#ffd23f' : '#e63946'));
  const cables = texture(23, 36, (i, j) => (j % 9 === 4 && i > 2 && i < 20 ? '#3a3355' : null));
  item.draw([
    { x: 0.3, y: 0.32, w: 0.4, d: 0.36, h: 3, colour: '#2b2140' },
    { x: 0.44, y: 0.44, w: 0.12, d: 0.12, z: 3, h: 27, colour: '#ffd23f', faces: ['front', 'right', 'left', 'back'].map((side) => face(side, [0, 1], [0, 1], ...post)) },
    { x: 0.14, y: 0.4, w: 0.72, d: 0.2, z: 30, h: 36, colour: '#e63946', top: '#ff8a94', faces: [face('front', [0, 1], [0, 1], ...sheet(art)), face('back', [0, 1], [0, 1], ...cables)] },
  ]);
}

function plushShelf(item) {
  const wood = '#8d5a34', plush = (n, x, z) => ({ x: x - 0.1, y: 0.46, w: 0.2, d: 0.2, z, h: 8, draw: (it) => it.stand(...plushOf(n), x, 0.58, z, { flipX: it.mirrored }) });
  const trim = texture(22, 2, (i) => (i % 4 < 2 ? '#ff4fd8' : '#ff9be8'));
  item.draw([
    { x: 0.1, y: 0.32, w: 0.05, d: 0.38, h: 58, colour: wood },
    { x: 0.85, y: 0.32, w: 0.05, d: 0.38, h: 58, colour: wood },
    { x: 0.15, y: 0.32, w: 0.7, d: 0.04, h: 56, colour: '#5b3a1e', left: '#4a2d16' },
    ...[2, 20, 38].map((z) => ({ x: 0.15, y: 0.36, w: 0.7, d: 0.34, z, h: 2, colour: '#b9783f' })),
    ...[2, 20, 38].flatMap((z, row) => [0.27, 0.5, 0.73].map((x, n) => plush(row * 3 + n + row, x, z + 2))),
    { x: 0.08, y: 0.3, w: 0.84, d: 0.42, z: 56, h: 3, colour: '#a9682f', faces: [face('front', [0.06, 0.94], [0, 0.67], ...trim)] },
  ]);
}

function plushStatue(item) {
  const velvet = texture(19, 14, (i, j) => (j < 2 || j >= 12 ? '#ffd23f' : j === 2 ? '#b8860b' : (i + j) % 6 === 0 ? '#9a5cff' : null));
  const fur = '#c98b52', cream = '#fff3c4';
  item.draw([
    { x: 0.2, y: 0.2, w: 0.6, d: 0.6, h: 14, colour: '#7b2ff7', faces: ['front', 'right', 'left', 'back'].map((side) => face(side, [0, 1], [0, 1], ...velvet)) },
    { x: 0.17, y: 0.17, w: 0.66, d: 0.66, z: 14, h: 2, colour: '#ffd23f' },
    { x: 0.25, y: 0.25, w: 0.5, d: 0.5, z: 16, h: 44, draw: (it) => {
      const c = it.canvas, s = it.mirrored ? -1 : 1, [cx, cy] = it.px(0.5, 0.5, 16);
      if (!it.front) ball(c, cx, cy - 4, 3.5, cream);
      ball(c, cx - 8, cy - 39, 4.5, fur);
      ball(c, cx + 8, cy - 39, 4.5, fur);
      ball(c, cx, cy - 11, 11.5, fur, { squash: 0.95 });
      ball(c, cx - 11, cy - 15, 4, fur);
      ball(c, cx + 11, cy - 15, 4, fur);
      ball(c, cx - 8, cy - 3, 4.5, fur);
      ball(c, cx + 8, cy - 3, 4.5, fur);
      ball(c, cx, cy - 29, 10.5, fur);
      if (!it.front) return;
      ball(c, cx - 8, cy - 39, 2, '#ff8ad4');
      ball(c, cx + 8, cy - 39, 2, '#ff8ad4');
      ball(c, cx - s, cy - 9, 6.5, cream);
      ball(c, cx - 8, cy - 3, 2.5, cream);
      ball(c, cx + 8, cy - 3, 2.5, cream);
      ball(c, cx - 2 * s, cy - 26, 4.5, cream, { squash: 0.8 });
      c.rect(cx - 2 * s - 1, cy - 29, 3, 2, INK);
      c.rect(cx - 6 * s - 1, cy - 33, 2, 3, INK);
      c.rect(cx + 3 * s - 1, cy - 33, 2, 3, INK);
      c.set(cx - 6 * s - 1, cy - 33, '#ffffff');
      c.set(cx + 3 * s - 1, cy - 33, '#ffffff');
      c.stamp(['RR.RR', 'RRRRR', 'RR.RR'], { R: '#e63946' }, cx - s - 2, cy - 20);
      c.set(cx - s, cy - 19, '#ff8a94');
    } },
  ]);
}

function robotStatue(item, frame) {
  const steel = '#b9c2d0', cyan = '#3de0ff';
  const visor = texture(9, 12, (i, j) => (j >= 3 && j < 7 && i > 0 && i < 8 ? (j === 4 && (i === 2 || i === 6) ? '#ffffff' : j < 5 ? '#9df0ff' : cyan) : j === 9 && i > 2 && i < 6 ? '#5a6478' : null));
  const chest = texture(13, 18, (i, j) => {
    const dx = i - 6, dy = j - 6;
    if (dx * dx + dy * dy <= 5) return dx * dx + dy * dy <= 1 ? '#ffffff' : cyan;
    if (dx * dx + dy * dy <= 10) return '#1d7fa8';
    if (j >= 13 && j < 16 && i > 1 && i < 11) return i % 2 ? '#5a6478' : '#2b2d42';
    return null;
  });
  const pack = texture(13, 18, (i, j) => (i > 2 && i < 10 && j > 2 && j < 12 ? (j % 3 === 0 ? '#5a6478' : '#8d93a6') : j >= 13 && j < 16 && (i === 4 || i === 8) ? '#ff8a3d' : null));
  const band = texture(18, 10, (i, j) => (j === 2 || j === 3 ? cyan : j === 4 ? '#1d7fa8' : null));
  const limb = (x, y, w, d, z, h, colour = steel) => ({ x, y, w, d, z, h, colour });
  item.draw([
    { x: 0.22, y: 0.22, w: 0.56, d: 0.56, h: 10, colour: '#3a3355', faces: ['front', 'right', 'left', 'back'].map((side) => face(side, [0, 1], [0, 1], ...band)) },
    limb(0.32, 0.4, 0.14, 0.22, 10, 4, '#5a6478'), limb(0.54, 0.4, 0.14, 0.22, 10, 4, '#5a6478'),
    limb(0.34, 0.42, 0.11, 0.16, 14, 13), limb(0.55, 0.42, 0.11, 0.16, 14, 13),
    { x: 0.3, y: 0.38, w: 0.4, d: 0.24, z: 27, h: 18, colour: steel, faces: [face('front', [0, 1], [0, 1], ...chest), face('back', [0, 1], [0, 1], ...pack)] },
    limb(0.2, 0.42, 0.09, 0.16, 37, 8, cyan), limb(0.71, 0.42, 0.09, 0.16, 37, 8, cyan),
    limb(0.2, 0.43, 0.08, 0.14, 26, 11), limb(0.72, 0.43, 0.08, 0.14, 26, 11),
    limb(0.44, 0.44, 0.12, 0.12, 45, 2, '#5a6478'),
    { x: 0.36, y: 0.38, w: 0.28, d: 0.24, z: 47, h: 12, colour: '#d6dde8', faces: [face('front', [0, 1], [0, 1], ...visor)] },
    { x: 0.46, y: 0.46, w: 0.08, d: 0.08, z: 59, h: 9, draw: (it) => {
      const [cx, cy] = it.px(0.5, 0.5, 59);
      it.canvas.rect(cx, cy - 6, 1, 7, '#8d93a6');
      ball(it.canvas, cx + 0.5, cy - 7.5, 2, '#ff4d6d');
    } },
  ]);
}

export const FURNISHINGS = {
  'food/vending_soda': { footprint: [1, 1], tall: 64, frames: frames(2, 3), build: vending({ body: '#e63946', trim: '#f1f1f1', title: 'SODA', stock: 'cans', glow: '#3de0ff' }) },
  'food/vending_snack': { footprint: [1, 1], tall: 64, frames: frames(2, 3), build: vending({ body: '#ffb703', trim: '#2b2140', title: 'SNAK', stock: 'bags', glow: '#ff5fa2' }) },
  'food/counter_snack': { footprint: [2, 1], tall: 64, frames: frames(2, 3), build: snackCounter() },
  'food/counter_pizza': { footprint: [2, 1], tall: 64, frames: frames(2, 3), build: pizzaCounter() },
  'services/prize_counter': { footprint: [2, 1], tall: 68, frames: frames(2, 3), build: prizeCounter() },
  'food/dining_table': { footprint: [1, 1], tall: 36, frames: frames(1), build: diningTable },
  'services/bench': { footprint: [1, 1], tall: 34, frames: frames(1), build: bench },
  'services/restroom': { footprint: [1, 1], tall: 68, frames: frames(1), build: restroom },
  'decor/plant_palm': { footprint: [1, 1], tall: 66, frames: frames(2), build: palm },
  'decor/plant_fern': { footprint: [1, 1], tall: 50, frames: frames(1), build: fern },
  'decor/floor_lamp': { footprint: [1, 1], tall: 72, frames: frames(2), build: floorLamp },
  'decor/lava_lamp': { footprint: [1, 1], tall: 64, frames: frames(4), build: lavaLamp },
  'decor/neon_sign': { footprint: [1, 1], tall: 66, frames: frames(2, 2), build: neonSign },
  'decor/arcade_sign': { footprint: [1, 1], tall: 68, frames: frames(2, 2), build: arcadeSign },
  'decor/plush_shelf': { footprint: [1, 1], tall: 64, frames: frames(1), build: plushShelf },
  'decor/plush_statue': { footprint: [1, 1], tall: 68, frames: frames(1), build: plushStatue },
  'decor/robot_statue': { footprint: [1, 1], tall: 72, frames: frames(1), build: robotStatue },
};

export function generateFurnishings(write) {
  for (const [name, { footprint, tall, frames: list, build }] of Object.entries(FURNISHINGS)) {
    for (const [frame, canvas] of eachView(footprint, tall, list, build)) write(`${name}/${frame}`, canvas);
  }
}

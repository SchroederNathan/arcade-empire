import { Canvas, shade } from './canvas.mjs';
import { IsoCanvas, drawParts, rotatedFootprint } from './iso.mjs';

export const OUTLINE = '#1a1026';

const front = (u, v, colour) => ({ side: 'front', u, v, colour });

/**
 * Each shape returns `{ footprint, tall, parts(lit) }`. `lit` is the animation frame's light
 * state: 0 for idle, 1 and 2 for the two frames of the active animation.
 */
export const SHAPES = {
  cabinet: ({ body, trim, screen, marquee }) => ({
    footprint: [1, 1],
    tall: 64,
    parts: (lit) => [
      { x: 0.16, y: 0.14, w: 0.68, d: 0.72, h: 24, colour: body, faces: [front([0.3, 0.7], [0.25, 0.6], shade(body, 0.55))] },
      { x: 0.16, y: 0.62, w: 0.68, d: 0.24, z: 24, h: 5, colour: trim, tops: [{ x: 0.3, y: 0.68, w: 0.12, d: 0.1, colour: '#ff4d6d' }, { x: 0.56, y: 0.68, w: 0.12, d: 0.1, colour: '#ffd23f' }] },
      { x: 0.16, y: 0.14, w: 0.68, d: 0.48, z: 24, h: 30, colour: body, faces: [front([0.1, 0.9], [0.12, 0.9], '#0b0714'), front([0.16, 0.84], [0.2, 0.82], [shade(screen, 0.55), screen, shade(screen, 1.3)][lit])] },
      { x: 0.16, y: 0.14, w: 0.68, d: 0.56, z: 54, h: 9, colour: trim, faces: [front([0.06, 0.94], [0.15, 0.85], [shade(marquee, 0.7), marquee, shade(marquee, 1.25)][lit])] },
    ],
  }),

  claw: ({ body, trim, prize }) => ({
    footprint: [1, 1],
    tall: 68,
    parts: (lit) => [
      { x: 0.14, y: 0.14, w: 0.72, d: 0.72, h: 22, colour: body, faces: [front([0.1, 0.45], [0.25, 0.75], shade(body, 0.5)), front([0.6, 0.85], [0.35, 0.65], [trim, '#ffd23f', '#ffffff'][lit])] },
      { x: 0.14, y: 0.14, w: 0.72, d: 0.72, z: 22, h: 8, colour: prize, top: shade(prize, 1.15) },
      { x: 0.14, y: 0.14, w: 0.72, d: 0.72, z: 30, h: 26, colour: '#bfe9ff', top: '#e8f8ff', right: '#8fcdf0', faces: [front([0, 0.08], [0, 1], trim), front([0.92, 1], [0, 1], trim)] },
      { x: 0.42 + (lit === 2 ? 0.1 : 0), y: 0.44, w: 0.14, d: 0.14, z: 40 - (lit === 1 ? 6 : 0), h: 16 + (lit === 1 ? 6 : 0), colour: '#c9ced6' },
      { x: 0.14, y: 0.14, w: 0.72, d: 0.72, z: 56, h: 8, colour: body, faces: [front([0.06, 0.94], [0.2, 0.8], [shade(trim, 0.8), trim, shade(trim, 1.3)][lit])] },
    ],
  }),

  lane: ({ body, trim, lane }) => ({
    footprint: [1, 2],
    tall: 56,
    parts: (lit) => [
      { x: 0.14, y: 0.7, w: 0.72, d: 1.2, h: 16, colour: body, tops: [{ x: 0.24, y: 0.74, w: 0.52, d: 1.12, colour: lane }] },
      { x: 0.14, y: 0.1, w: 0.72, d: 0.6, h: 26, colour: body, tops: [{ x: 0.24, y: 0.2, w: 0.2, d: 0.2, colour: '#0b0714' }, { x: 0.56, y: 0.2, w: 0.2, d: 0.2, colour: '#0b0714' }, { x: 0.4, y: 0.44, w: 0.2, d: 0.2, colour: '#0b0714' }] },
      { x: 0.14, y: 0.1, w: 0.72, d: 0.16, z: 26, h: 26, colour: trim, faces: [front([0.1, 0.9], [0.2, 0.85], [shade(lane, 0.6), lane, '#ffffff'][lit])] },
    ],
  }),

  table: ({ body, trim, surface }) => ({
    footprint: [2, 1],
    tall: 36,
    parts: (lit) => [
      { x: 0.2, y: 0.24, w: 0.2, d: 0.52, h: 16, colour: shade(body, 0.7) },
      { x: 1.6, y: 0.24, w: 0.2, d: 0.52, h: 16, colour: shade(body, 0.7) },
      { x: 0.1, y: 0.14, w: 1.8, d: 0.72, z: 16, h: 8, colour: body, tops: [{ x: 0.18, y: 0.22, w: 1.64, d: 0.56, colour: surface }, { x: 0.96, y: 0.22, w: 0.08, d: 0.56, colour: trim }, { x: [0.5, 0.9, 1.4][lit], y: 0.42, w: 0.14, d: 0.14, colour: '#ff4d6d' }] },
    ],
  }),

  seat: ({ body, trim, screen }) => ({
    footprint: [1, 2],
    tall: 60,
    parts: (lit) => [
      { x: 0.2, y: 1.1, w: 0.6, d: 0.6, h: 12, colour: trim },
      { x: 0.2, y: 1.56, w: 0.6, d: 0.16, z: 12, h: 22, colour: trim },
      { x: 0.14, y: 0.5, w: 0.72, d: 0.5, h: 20, colour: body, tops: [{ x: 0.4, y: 0.74, w: 0.2, d: 0.2, colour: '#2b2140' }] },
      { x: 0.1, y: 0.1, w: 0.8, d: 0.36, h: 26, colour: body },
      { x: 0.1, y: 0.1, w: 0.8, d: 0.2, z: 26, h: 28, colour: body, faces: [front([0.08, 0.92], [0.1, 0.9], '#0b0714'), front([0.14, 0.86], [0.18, 0.84], [shade(screen, 0.55), screen, shade(screen, 1.3)][lit])] },
    ],
  }),

  hoops: ({ body, trim, net }) => ({
    footprint: [1, 2],
    tall: 76,
    parts: (lit) => [
      { x: 0.12, y: 0.9, w: 0.76, d: 0.96, h: 14, colour: body, tops: [{ x: 0.3, y: 1.3, w: 0.16, d: 0.16, colour: '#ff8a3d' }, { x: 0.56, y: 1.5, w: 0.16, d: 0.16, colour: '#ff8a3d' }] },
      { x: 0.12, y: 0.1, w: 0.76, d: 0.8, h: 22, colour: body },
      { x: 0.12, y: 0.1, w: 0.1, d: 1.76, z: 14, h: 44, colour: net, top: net, right: shade(net, 0.9) },
      { x: 0.12, y: 0.1, w: 0.76, d: 0.14, z: 22, h: 50, colour: trim, faces: [front([0.2, 0.8], [0.3, 0.75], '#ffffff'), front([0.32, 0.68], [0.4, 0.62], [trim, '#ff4d6d', '#ffd23f'][lit])] },
      { x: 0.34, y: 0.24, w: 0.32, d: 0.26, z: 44, h: 3, colour: '#ff8a3d' },
    ],
  }),

  stage: ({ body, trim, screen }) => ({
    footprint: [2, 2],
    tall: 64,
    parts: (lit) => {
      const pads = ['#ff4d6d', '#3de0ff', '#ffd23f', '#7dff8a'];
      return [
        { x: 0.1, y: 0.6, w: 1.8, d: 1.3, h: 8, colour: body, tops: [0, 1, 2, 3].map((i) => ({ x: 0.3 + (i % 2) * 0.76, y: 0.8 + (i >> 1) * 0.52, w: 0.62, d: 0.4, colour: shade(pads[i], (i + lit) % 3 === 0 ? 1.2 : 0.6) })) },
        { x: 0.1, y: 0.1, w: 1.8, d: 0.4, h: 22, colour: body },
        { x: 0.3, y: 0.1, w: 1.4, d: 0.2, z: 22, h: 34, colour: trim, faces: [front([0.05, 0.95], [0.1, 0.9], '#0b0714'), front([0.1, 0.9], [0.18, 0.84], [shade(screen, 0.55), screen, shade(screen, 1.3)][lit])] },
      ];
    },
  }),

  vending: ({ body, trim, screen }) => ({
    footprint: [1, 1],
    tall: 60,
    parts: (lit) => [
      { x: 0.18, y: 0.2, w: 0.64, d: 0.6, h: 54, colour: body, faces: [front([0.1, 0.62], [0.3, 0.9], [shade(screen, 0.7), screen, shade(screen, 1.2)][lit]), front([0.7, 0.9], [0.5, 0.8], trim), front([0.1, 0.62], [0.08, 0.2], '#0b0714')] },
    ],
  }),

  counter: ({ body, trim, sign }) => ({
    footprint: [2, 1],
    tall: 60,
    parts: (lit) => [
      { x: 0.08, y: 0.4, w: 1.84, d: 0.44, h: 22, colour: body, faces: [front([0.04, 0.96], [0.12, 0.8], shade(body, 0.8))], tops: [{ x: 0.2, y: 0.5, w: 0.3, d: 0.2, colour: '#ffffff' }, { x: 1.2, y: 0.5, w: 0.4, d: 0.24, colour: sign }] },
      { x: 0.08, y: 0.08, w: 0.1, d: 0.3, h: 46, colour: trim },
      { x: 1.82, y: 0.08, w: 0.1, d: 0.3, h: 46, colour: trim },
      { x: 0.08, y: 0.08, w: 1.84, d: 0.5, z: 46, h: 10, colour: sign, top: shade(sign, 1.15), faces: [front([0.1, 0.9], [0.2, 0.8], [shade(trim, 0.8), '#ffffff', '#ffd23f'][lit])] },
    ],
  }),

  dining: ({ body, trim }) => ({
    footprint: [1, 1],
    tall: 30,
    parts: () => [
      { x: 0.08, y: 0.36, w: 0.2, d: 0.28, h: 10, colour: trim },
      { x: 0.72, y: 0.36, w: 0.2, d: 0.28, h: 10, colour: trim },
      { x: 0.44, y: 0.44, w: 0.12, d: 0.12, h: 16, colour: shade(body, 0.6) },
      { x: 0.3, y: 0.3, w: 0.4, d: 0.4, z: 16, h: 4, colour: body },
    ],
  }),

  bench: ({ body, trim }) => ({
    footprint: [1, 1],
    tall: 30,
    parts: () => [
      { x: 0.1, y: 0.34, w: 0.8, d: 0.4, h: 10, colour: body },
      { x: 0.1, y: 0.26, w: 0.8, d: 0.1, z: 0, h: 22, colour: trim },
    ],
  }),

  stall: ({ body, trim, sign }) => ({
    footprint: [1, 1],
    tall: 70,
    parts: () => [
      { x: 0.1, y: 0.1, w: 0.8, d: 0.8, h: 58, colour: body, faces: [front([0.25, 0.75], [0.0, 0.78], trim), front([0.4, 0.6], [0.5, 0.7], sign)] },
      { x: 0.06, y: 0.06, w: 0.88, d: 0.88, z: 58, h: 5, colour: trim },
    ],
  }),

  plant: ({ body, trim }) => ({
    footprint: [1, 1],
    tall: 52,
    parts: () => [
      { x: 0.36, y: 0.36, w: 0.28, d: 0.28, h: 12, colour: trim },
      { x: 0.46, y: 0.46, w: 0.08, d: 0.08, z: 12, h: 14, colour: '#5b3a1e' },
      { x: 0.26, y: 0.26, w: 0.48, d: 0.48, z: 22, h: 10, colour: shade(body, 0.8) },
      { x: 0.16, y: 0.4, w: 0.68, d: 0.2, z: 30, h: 8, colour: body },
      { x: 0.4, y: 0.16, w: 0.2, d: 0.68, z: 30, h: 8, colour: body },
      { x: 0.36, y: 0.36, w: 0.28, d: 0.28, z: 38, h: 10, colour: shade(body, 1.15) },
    ],
  }),

  sign: ({ body, trim, screen }) => ({
    footprint: [1, 1],
    tall: 60,
    parts: (lit) => [
      { x: 0.44, y: 0.44, w: 0.12, d: 0.12, h: 26, colour: body },
      { x: 0.3, y: 0.38, w: 0.4, d: 0.24, h: 4, colour: body },
      { x: 0.12, y: 0.42, w: 0.76, d: 0.16, z: 26, h: 28, colour: trim, faces: [front([0.1, 0.9], [0.12, 0.88], '#0b0714'), front([0.2, 0.8], [0.25, 0.75], [shade(screen, 0.6), screen, shade(screen, 1.3)][lit])] },
    ],
  }),

  statue: ({ body, trim }) => ({
    footprint: [1, 1],
    tall: 56,
    parts: () => [
      { x: 0.2, y: 0.2, w: 0.6, d: 0.6, h: 12, colour: trim },
      { x: 0.3, y: 0.3, w: 0.4, d: 0.4, z: 12, h: 20, colour: body },
      { x: 0.26, y: 0.26, w: 0.48, d: 0.48, z: 32, h: 16, colour: body, faces: [front([0.2, 0.36], [0.4, 0.6], '#1a1026'), front([0.64, 0.8], [0.4, 0.6], '#1a1026')] },
      { x: 0.26, y: 0.4, w: 0.12, d: 0.12, z: 48, h: 6, colour: shade(body, 0.85) },
      { x: 0.62, y: 0.4, w: 0.12, d: 0.12, z: 48, h: 6, colour: shade(body, 0.85) },
    ],
  }),

  lamp: ({ body, screen }) => ({
    footprint: [1, 1],
    tall: 64,
    parts: () => [
      { x: 0.4, y: 0.4, w: 0.2, d: 0.2, h: 4, colour: body },
      { x: 0.46, y: 0.46, w: 0.08, d: 0.08, z: 4, h: 40, colour: body },
      { x: 0.36, y: 0.36, w: 0.28, d: 0.28, z: 44, h: 14, colour: screen, top: shade(screen, 1.2), right: shade(screen, 0.85) },
    ],
  }),

  shelf: ({ body, trim }) => ({
    footprint: [1, 1],
    tall: 56,
    parts: () => {
      const toys = ['#ff8ad4', '#ffd23f', '#3de0ff', '#7dff8a', '#ff8a3d', '#b28dff'];
      return [
        { x: 0.1, y: 0.3, w: 0.8, d: 0.4, h: 50, colour: body, faces: [front([0.06, 0.94], [0.06, 0.94], shade(body, 0.55)), ...toys.map((colour, i) => front([0.12 + (i % 3) * 0.28, 0.32 + (i % 3) * 0.28], [0.12 + (i > 2 ? 0.46 : 0), 0.38 + (i > 2 ? 0.46 : 0)], colour)), front([0.06, 0.94], [0.48, 0.54], trim)] },
      ];
    },
  }),

  wallBackN: ({ body, trim, door }) => ({
    footprint: [1, 1],
    tall: 80,
    parts: () => door
      ? [{ x: 0, y: 0, w: 0.14, d: 0.1, h: 80, colour: body }, { x: 0.86, y: 0, w: 0.14, d: 0.1, h: 80, colour: body }, { x: 0, y: 0, w: 1, d: 0.1, z: 62, h: 18, colour: body, faces: [front([0.2, 0.8], [0.25, 0.75], trim)] }]
      : [{ x: 0, y: 0, w: 1, d: 0.1, h: 80, colour: body, faces: [front([0, 1], [0, 0.12], shade(body, 0.6)), front([0, 1], [0.7, 0.76], trim)] }],
  }),

  wallBackW: ({ body, trim, door }) => ({
    footprint: [1, 1],
    tall: 80,
    parts: () => door
      ? [{ x: 0, y: 0, w: 0.1, d: 0.14, h: 80, colour: body }, { x: 0, y: 0.86, w: 0.1, d: 0.14, h: 80, colour: body }, { x: 0, y: 0, w: 0.1, d: 1, z: 62, h: 18, colour: body, faces: [{ side: 'right', u: [0.2, 0.8], v: [0.25, 0.75], colour: trim }] }]
      : [{ x: 0, y: 0, w: 0.1, d: 1, h: 80, colour: body, faces: [{ side: 'right', u: [0, 1], v: [0, 0.12], colour: shade(body, 0.6) }, { side: 'right', u: [0, 1], v: [0.7, 0.76], colour: trim }] }],
  }),

  curbS: ({ body, trim, door }) => ({
    footprint: [1, 1],
    tall: 24,
    parts: () => door
      ? [{ x: 0, y: 0.88, w: 0.14, d: 0.12, h: 22, colour: body, top: trim }, { x: 0.86, y: 0.88, w: 0.14, d: 0.12, h: 22, colour: body, top: trim }]
      : [{ x: 0, y: 0.9, w: 1, d: 0.1, h: 8, colour: body, top: trim }],
  }),

  curbE: ({ body, trim, door }) => ({
    footprint: [1, 1],
    tall: 24,
    parts: () => door
      ? [{ x: 0.88, y: 0, w: 0.12, d: 0.14, h: 22, colour: body, top: trim }, { x: 0.88, y: 0.86, w: 0.12, d: 0.14, h: 22, colour: body, top: trim }]
      : [{ x: 0.9, y: 0, w: 0.1, d: 1, h: 8, colour: body, top: trim }],
  }),
};

/** Renders one frame of a shape: `{ width, height, pixels }`. */
export function renderShape(shape, rotation, lit) {
  const canvas = new IsoCanvas(rotatedFootprint(shape.footprint, rotation), shape.tall);
  drawParts(canvas, shape.footprint, rotation, shape.parts(lit));
  canvas.outline(OUTLINE);
  return canvas.image();
}

const FLOORS = {
  checker: (canvas, { a, b }) => {
    for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) canvas.quad([i / 4, j / 4, (i + 1) / 4, (j + 1) / 4], 0, (i + j) % 2 ? a : b);
  },
  planks: (canvas, { a, b }) => {
    for (let i = 0; i < 4; i++) canvas.quad([i / 4, 0, (i + 1) / 4, 1], 0, i % 2 ? a : b);
    for (let i = 0; i < 4; i++) canvas.quad([i / 4, (i * 0.37) % 1, i / 4 + 0.25, ((i * 0.37) % 1) + 0.04], 0, shade(a, 0.75));
  },
  speckle: (canvas, { a, b, c }) => {
    canvas.quad([0, 0, 1, 1], 0, a);
    for (let i = 0; i < 26; i++) {
      const x = ((i * 7919) % 97) / 97, y = ((i * 6007) % 89) / 89;
      canvas.quad([x * 0.92, y * 0.92, x * 0.92 + 0.08, y * 0.92 + 0.08], 0, i % 3 ? b : c);
    }
  },
  plain: (canvas, { a, b }) => {
    canvas.quad([0, 0, 1, 1], 0, b);
    canvas.quad([0.04, 0.04, 0.96, 0.96], 0, a);
  },
};

/** Renders a 64 by 32 floor tile. */
export function renderFloor(pattern, colours) {
  const canvas = new IsoCanvas([1, 1], 0);
  FLOORS[pattern](canvas, colours);
  return canvas.image();
}

/** Renders the diamond that marks a tile: a ring `thick` tiles wide in `colour`, clear inside. */
export function renderTileMark(colour, fill, thick = 0.1) {
  const canvas = new IsoCanvas([1, 1], 0);
  canvas.quad([0, 0, 1, 1], 0, colour);
  canvas.quad([thick, thick, 1 - thick, 1 - thick], 0, fill);
  return canvas.image();
}

/**
 * Renders a 16 by 30 person. `facing` is 0 for the front and 1 for the back. `step` is 0 for a
 * stand and 1 or 2 for the two walk frames. The feet are on the bottom row.
 */
export function renderPerson({ skin, hair, shirt, pants, shoes = '#2b2140', hat }, facing, step) {
  const canvas = new Canvas(16, 30);
  const bob = step ? 1 : 0;
  canvas.rect(4, 9 + bob, 8, 1, shade(skin, 0.8));
  canvas.rect(4, 2 + bob, 8, 8, skin);
  canvas.rect(3, 1 + bob, 10, 3, hair);
  canvas.rect(3, 3 + bob, 1, 4, hair);
  canvas.rect(12, 3 + bob, 1, 4, hair);
  if (facing === 0) {
    canvas.rect(6, 6 + bob, 1, 2, '#1a1026');
    canvas.rect(9, 6 + bob, 1, 2, '#1a1026');
  } else canvas.rect(4, 3 + bob, 8, 5, hair);
  if (hat) {
    canvas.rect(3, bob, 10, 3, hat);
    if (facing === 0) canvas.rect(2, 2 + bob, 9, 1, shade(hat, 0.75));
  }
  canvas.rect(3, 10 + bob, 10, 10 - bob, shirt);
  canvas.rect(3, 17, 10, 3, shade(shirt, 0.8));
  canvas.rect(2, 11 + bob, 1, 7, shirt);
  canvas.rect(13, 11 + bob, 1, 7, shirt);
  canvas.rect(2, 18 + bob - (step === 1 ? 2 : 0), 1, 2, skin);
  canvas.rect(13, 18 + bob - (step === 2 ? 2 : 0), 1, 2, skin);
  const legs = [[4, step === 1 ? 6 : 8], [8, step === 2 ? 6 : 8]];
  for (const [x, length] of legs) {
    canvas.rect(x, 20, 4, length, pants);
    canvas.rect(x, 20 + length, 4, 2, shoes);
  }
  canvas.outline(OUTLINE);
  return canvas.image();
}

/** Renders a 16 by 16 pixel-art world FX icon from an ASCII pixel grid. */
export function renderFx(rows, palette) {
  const canvas = new Canvas(16, 16);
  for (let y = 0; y < rows.length; y++) {
    for (let x = 0; x < rows[y].length; x++) {
      const ch = rows[y][x];
      if (palette[ch]) canvas.set(x, y, palette[ch]);
    }
  }
  return canvas.image();
}

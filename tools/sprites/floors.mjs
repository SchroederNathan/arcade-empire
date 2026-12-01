// Floor tiles for art-src/floors/. Each style has a base tile and three variants that join it.
import { dithered, hash2, mix } from './canvas.mjs';
import { IsoCanvas } from './iso.mjs';

export const RES = 32;
export const VARIANTS = [0, 1, 2, 3];

/** Paints one 64 by 32 tile with `fn(tx, ty)` at 32 texels along each tile edge. */
export function paintTile(fn) {
  const canvas = new IsoCanvas([1, 1], 0);
  canvas.paintTop([0, 0, 1, 1], 0, fn, { res: RES });
  return canvas;
}

/**
 * A tile shows the texels where `tx + ty` is even, each as a 2 by 1 pixel cell. This is the cell of
 * a texel: `[column, row]`, both from 0 to 31. A shape drawn in cells lies flat on the floor.
 */
export const cell = (tx, ty) => [(tx - ty + 30) >> 1, (tx + ty) >> 1];

const cellKey = (column, row) => row * 64 + column;
const inTile = (column, row) => Math.abs(column - 15) <= Math.min(row, 31 - row);

/** A layer of shapes in cell space. `put` refuses a shape that leaves the tile or covers another. */
export class Cells {
  constructor() {
    this.cells = new Map();
  }

  fits(rows, column, row, margin = 1) {
    for (let j = -margin; j < rows.length + margin; j++) {
      for (let i = -margin; i < rows[0].length + margin; i++) {
        if (!inTile(column + i, row + j) || this.cells.has(cellKey(column + i, row + j))) return false;
      }
    }
    return true;
  }

  put(rows, palette, column, row) {
    if (!this.fits(rows, column, row)) return false;
    rows.forEach((line, j) => [...line].forEach((ch, i) => {
      this.cells.set(cellKey(column + i, row + j), palette[ch] ?? null);
    }));
    return true;
  }

  /** Puts a shape at the first free place in a hashed sequence of places. */
  scatter(rows, palette, seed) {
    for (let attempt = 0; attempt < 40; attempt++) {
      const column = Math.floor(hash2(attempt, 11, seed) * 31), row = Math.floor(hash2(attempt, 23, seed) * 32);
      if (this.put(rows, palette, column, row)) return true;
    }
    return false;
  }

  at(tx, ty) {
    const [column, row] = cell(tx, ty);
    return this.cells.get(cellKey(column, row)) ?? null;
  }
}

const near = (t, period) => ((t + period / 2) % period) - period / 2;

function checker(light, dark, grout, inset, seed) {
  return (variant) => (tx, ty) => {
    const lx = tx % 16, ly = ty % 16, isLight = ((tx >> 4) + (ty >> 4)) % 2 === 0;
    if (inset && Math.max(Math.abs(near(tx, 16)), Math.abs(near(ty, 16))) <= 1) return inset;
    const base = isLight ? light : dark;
    if (lx === 0) return grout ?? mix(base, '#ffffff', 0.3);
    if (ly === 0) return grout ?? mix(base, '#ffffff', 0.16);
    if (lx === 15 || ly === 15) return mix(base, '#120828', grout ? 0.1 : 0.34);
    if (lx === 1 || ly === 1) return mix(base, '#ffffff', grout ? 0.28 : 0.1);
    const sheen = lx + ly - 9 - variant * 2;
    if (isLight && (sheen === 0 || sheen === 1) && lx > 2 && ly > 2 && lx < 12 && ly < 12) return mix(base, '#ffffff', 0.2);
    if (!isLight && sheen === 6 && lx > 8 && ly > 8) return mix(base, '#ffffff', 0.12);
    const worn = hash2(tx, ty, seed + variant);
    if (worn < 0.05) return mix(base, '#120828', 0.12);
    if (worn > 0.96) return mix(base, '#ffffff', 0.08);
    return base;
  };
}

const PLANK_TONES = ['#c98b52', '#b9783f', '#d49a5e', '#c08046'];

function wood(variant) {
  const joints = [0, 1, 2, 3].map((plank) => {
    const first = 3 + Math.floor(hash2(plank, variant, 31) * 10);
    return [first, first + 13 + Math.floor(hash2(plank, variant, 37) * 5)];
  });
  const knot = variant === 2 ? [20, 12] : null;
  return (tx, ty) => {
    const plank = ty >> 3, ly = ty & 7, [j0, j1] = joints[plank];
    if (ly === 0) return '#6e4120';
    if (tx === j0 || tx === j1) return '#7a4a24';
    const inner = tx > j0 && tx < j1;
    const base = PLANK_TONES[inner ? (plank + variant + 1) % 4 : plank];
    if (knot) {
      const dx = (tx - knot[0]) / 2, dy = ty - knot[1], ring = Math.hypot(dx, dy);
      if (ring < 0.8) return '#5f3518';
      if (ring >= 1.6 && ring < 2.4) return '#8a5429';
    }
    if (ly === 1) return mix(base, '#ffe2b0', 0.22);
    if (ly === 7) return mix(base, '#4a2810', 0.2);
    const run = Math.floor(hash2(ty, plank, 41 + variant) * 8);
    const streak = hash2((tx + run) >> 3, ty, 43 + variant);
    if (streak < 0.26) return mix(base, '#6e4120', 0.3);
    if (streak > 0.84) return mix(base, '#ffe2b0', 0.2);
    return base;
  };
}

const SQUIGGLE = ['P...P...', '.P.P.P.P', '..P...P.'];
const SQUIGGLE_TALL = ['P..', '.P.', '..P', '.P.', 'P..', '.P.', '..P'];
const TRIANGLE = ['..C..', '.C.C.', 'CCCCC'];
const TRIANGLE_DOWN = ['CCCCC', '.C.C.', '..C..'];
const STAR = ['..Y..', '..Y..', 'YYWYY', '..Y..', '..Y..'];
const NEON = { P: '#ff3ea5', C: '#3de0ff', Y: '#ffd23f', W: '#fff7c8', L: '#9dff4a', V: '#b46bff' };

function galaxy(variant) {
  const shapes = new Cells();
  const seed = 500 + variant * 17;
  shapes.scatter(STAR, NEON, seed);
  shapes.scatter(variant % 2 ? SQUIGGLE_TALL : SQUIGGLE, NEON, seed + 1);
  shapes.scatter(variant % 2 ? TRIANGLE : TRIANGLE_DOWN, NEON, seed + 2);
  shapes.scatter(variant < 2 ? TRIANGLE_DOWN : SQUIGGLE, NEON, seed + 3);
  for (let i = 0; i < 9; i++) shapes.scatter([i % 3 ? 'L' : 'V'], NEON, seed + 10 + i);
  for (let i = 0; i < 4; i++) shapes.scatter(['V'], NEON, seed + 30 + i);
  return (tx, ty) => {
    const shape = shapes.at(tx, ty);
    if (shape) return shape;
    const [column, row] = cell(tx, ty);
    if (hash2(column, row, seed) < 0.05) return '#2a1856';
    return dithered(column, row, 1) ? '#1e1240' : '#180e34';
  };
}

const CONFETTI = ['#ffd23f', '#ff5fa2', '#3de0ff', '#7dff8a', '#ff8a3d'];

function confetti(variant) {
  const shapes = new Cells();
  const seed = 700 + variant * 13;
  for (let i = 0; i < 22; i++) {
    const palette = { X: CONFETTI[Math.floor(hash2(i, 5, seed) * 5)] };
    shapes.scatter(hash2(i, 7, seed) < 0.5 ? ['XX'] : ['X', 'X'], palette, seed + 40 + i);
  }
  return (tx, ty) => {
    const shape = shapes.at(tx, ty);
    if (shape) return shape;
    const [column, row] = cell(tx, ty);
    const pile = hash2(column, row, seed);
    if (pile < 0.14) return '#431b98';
    if (pile > 0.88) return '#5a2cba';
    return '#4d21a8';
  };
}

function vein(cells, seed, colour, fringe) {
  const drift = hash2(seed, 3, 3) < 0.5 ? -1 : 1;
  let row = 7 + Math.floor(hash2(seed, 2, 3) * 16);
  let column = 15 - drift * (Math.min(row, 31 - row) - 1);
  for (let step = 0; step < 31 && inTile(column, row); step++) {
    cells.set(cellKey(column, row), colour);
    const turn = hash2(seed, step, 5);
    if (turn < 0.3 && inTile(column, row + 1)) cells.set(cellKey(column, row + 1), fringe);
    column += drift;
    if (turn > 0.5) row += turn > 0.86 ? -1 : 1;
  }
}

function marble(variant) {
  const cells = new Map();
  vein(cells, 900 + variant * 7, '#a4adc0', '#cfd5e1');
  if (variant !== 1) vein(cells, 940 + variant * 11, '#c3c9d6', '#dce0e9');
  if (variant === 3) vein(cells, 977, '#d9b45a', '#f1dfa6');
  return (tx, ty) => {
    if (tx === 0 || ty === 0) return '#b3bac9';
    const [column, row] = cell(tx, ty);
    const veined = cells.get(cellKey(column, row));
    if (veined) return veined;
    if (tx === 1 || ty === 1) return '#f7f9fc';
    const cloud = hash2(tx >> 2, ty >> 2, 60 + variant) * 0.7 + hash2(column, row, 61 + variant) * 0.3;
    if (cloud < 0.2) return '#dde1ea';
    if (cloud > 0.82) return '#f3f5f9';
    return '#e9ecf2';
  };
}

function neonGrid(variant) {
  const lit = variant >= 2 ? [[4 + variant * 3, 20 - variant * 4], [22, 6 + variant * 6]] : [];
  return (tx, ty) => {
    const dx = near(tx, 16), dy = near(ty, 16), ax = Math.abs(dx), ay = Math.abs(dy);
    const accent = variant === 1 && tx >= 14 && tx <= 18 && ty >= 14 && ty <= 18;
    if (ax === 0 && ay === 0) return accent ? '#ffd9f6' : '#eaffff';
    if (Math.max(ax, ay) <= 1) return accent ? '#ff4fd8' : '#9df0ff';
    if (ax === 0 || ay === 0) return '#3de0ff';
    if (ax === 1 || ay === 1) return '#1a5a7a';
    if (lit.some(([x, y]) => tx >= x && tx < x + 4 && ty >= y && ty < y + 4)) return '#1d2a5c';
    const [column, row] = cell(tx, ty);
    return hash2(column, row, 80 + variant) < 0.08 ? '#15113a' : '#0c0a1f';
  };
}

export const FLOOR_STYLES = {
  checker_purple: checker('#5b3a9c', '#3b2470', null, null, 10),
  checker_mint: checker('#a9e8d2', '#fbf6e3', '#8fc9b6', '#2a9d8f', 20),
  wood_warm: wood,
  carpet_galaxy: galaxy,
  carpet_confetti: confetti,
  marble,
  neon_grid: neonGrid,
};

export function generateFloors(write) {
  for (const [id, style] of Object.entries(FLOOR_STYLES)) {
    for (const variant of VARIANTS) write(`floors/${id}${variant ? `.${variant}` : ''}`, paintTile(style(variant)));
  }
}

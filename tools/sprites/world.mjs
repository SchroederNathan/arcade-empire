// Ground tiles, tile marks and outdoor scenery for art-src/ground/, art-src/ui/ and art-src/world/.
import { Canvas, hash2, mix, rgba, withAlpha } from './canvas.mjs';
import { Cells, cell, paintTile } from './floors.mjs';
import { Item, ball, benchParts, dark, face, light, texture } from './furnishings.mjs';

const CHROME = '#c9ced6';
const swap = (fn) => (tx, ty) => fn(ty, tx);
const edge = (tx, ty) => Math.min(tx, ty, 31 - tx, 31 - ty);

function grass(variant) {
  const shapes = new Cells(), seed = 300 + variant * 19;
  if (variant === 2) {
    for (let i = 0; i < 6; i++) shapes.scatter(['F', 'S'], { F: ['#ffffff', '#ffd23f', '#ff8ad4'][i % 3], S: '#4fa25a' }, seed + i);
  }
  if (variant === 3) {
    for (let i = 0; i < 5; i++) shapes.scatter(['.C.', 'CDC'], { C: '#4fb45a', D: '#23502b' }, seed + i);
  }
  return (tx, ty) => {
    const shape = shapes.at(tx, ty);
    if (shape) return shape;
    const [column, row] = cell(tx, ty), blade = hash2(column, row, seed);
    if (blade < 0.1) return '#28592f';
    if (blade < 0.19) return '#3f8a4c';
    if (blade > 0.975) return '#57a85e';
    return hash2(column >> 3, row >> 2, seed) < 0.35 ? '#337240' : '#2f6b3a';
  };
}

const grit = (tx, ty, seed, base, low, high, amount = 0.08) => {
  const [column, row] = cell(tx, ty), n = hash2(column, row, seed);
  return n < amount ? low : n > 1 - amount ? high : base;
};

function lot(tx, ty) {
  if (tx === 0 || ty === 0) return '#3f3c4e';
  if (tx === 1 || ty === 1) return '#6b6780';
  const cx = Math.min(tx, 31 - tx), cy = Math.min(ty, 31 - ty);
  if (cx >= 3 && cx <= 4 && cy >= 3 && cy <= 4) return cx === 3 && cy === 3 ? '#a09cb6' : '#3f3c4e';
  return grit(tx, ty, 41, '#565267', '#4a4659', '#625e76');
}

function pavement(tx, ty) {
  const lx = tx % 16, ly = ty % 16;
  if (lx === 0 || ly === 0) return '#5c586e';
  if (lx === 1 || ly === 1) return '#8e8aa4';
  return grit(tx, ty, 43, '#7a7690', '#6e6a84', '#86829c');
}

function paver(tx, ty) {
  const i = tx >> 2, j = ty >> 2, lx = tx & 3, ly = ty & 3, part = (i + j) & 3;
  const groutTop = part !== 3, groutLeft = part !== 1;
  if ((groutTop && ly === 0) || (groutLeft && lx === 0)) return '#6e4a3c';
  const origin = part === 1 ? [i - 1, j] : part === 3 ? [i, j - 1] : [i, j];
  return ['#a0705a', '#b07c62', '#96684f', '#a87458'][Math.floor(hash2(origin[0] & 7, origin[1] & 7, 45) * 4)];
}

const asphalt = (tx, ty) => grit(tx, ty, 47, '#2b2a36', '#22212c', '#383746', 0.1);
const dashes = (tx, ty) => ((ty === 15 || ty === 16) && tx % 16 >= 3 && tx % 16 < 13 ? (ty === 15 ? '#ffd23f' : '#d9a520') : asphalt(tx, ty));
const zebra = (tx, ty) => (tx % 8 >= 2 && tx % 8 < 6 && ty >= 2 && ty < 30 ? (hash2(tx, ty, 49) < 0.12 ? '#b8b6c4' : '#eceaf4') : asphalt(tx, ty));

function curbStone(tx, ty) {
  const rim = edge(tx, ty);
  if (rim < 2) return '#c8c4da';
  if (rim === 2) return '#6b6780';
  if (rim === 3) return '#aba7c0';
  return grit(tx, ty, 51, '#9a96ad', '#8a869e', '#a6a2ba');
}

const GROUND = {
  grass: grass(0),
  'grass.1': grass(1),
  'grass.2': grass(2),
  'grass.3': grass(3),
  lot,
  pavement,
  paver,
  asphalt,
  road_dash_x: dashes,
  road_dash_y: swap(dashes),
  crosswalk_x: zebra,
  crosswalk_y: swap(zebra),
  curb: curbStone,
};

const ring = (colour, fill, inner) => (tx, ty) => {
  const rim = edge(tx, ty);
  return rim < 2 ? colour : rim < 4 ? withAlpha(colour, 150) : inner?.(tx, ty) ?? withAlpha(colour, fill);
};

const MARKS = {
  tile_ok: ring('#7dff8a', 70),
  tile_bad: ring('#ff4d6d', 70, (tx, ty) => ((tx + ty) % 8 < 2 ? withAlpha('#ff4d6d', 170) : null)),
  tile_buy: (tx, ty) => {
    const rim = edge(tx, ty), [column, row] = cell(tx, ty), dx = Math.abs(column - 15), dy = Math.abs(row - 15.5);
    if (rim < 2) return ((tx + ty) >> 2) % 2 ? '#3de0ff' : withAlpha('#3de0ff', 90);
    if ((dx === 0 && dy < 4) || (dy < 1 && dx <= 3)) return '#eaffff';
    return withAlpha('#3de0ff', 56);
  },
  tile_select: (tx, ty) => {
    const rim = edge(tx, ty), corner = Math.min(tx, 31 - tx) < 10 && Math.min(ty, 31 - ty) < 10;
    if (rim < 2 && corner) return '#ffd23f';
    if (rim < 4 && rim >= 2 && Math.min(tx, 31 - tx) < 4 + rim && Math.min(ty, 31 - ty) < 4 + rim) return '#fff2a6';
    return rim < 1 ? withAlpha('#ffd23f', 110) : null;
  },
  tile_use: (tx, ty) => {
    const rim = edge(tx, ty), reach = Math.max(Math.abs(tx - 15.5), Math.abs(ty - 15.5));
    if (rim < 1) return '#ffffff';
    if (rim < 3) return withAlpha('#ffffff', 130);
    if (reach < 3) return withAlpha('#ffffff', 230);
    return withAlpha('#ffffff', 44);
  },
  tile_combo: (tx, ty) => {
    const rim = edge(tx, ty), reach = Math.max(Math.abs(tx - 15.5), Math.abs(ty - 15.5)) / 16;
    if (rim < 2) return ((tx + ty) >> 1) % 4 === 0 ? '#ffffff' : '#fff2a6';
    return withAlpha(mix('#ffd23f', '#3de0ff', reach), 70 + 130 * reach * reach);
  },
};

function mat(tx, ty) {
  if (tx < 4 || tx > 27 || ty < 7 || ty > 24) return null;
  const rim = Math.min(tx - 4, 27 - tx, ty - 7, 24 - ty);
  if (rim < 1) return '#b8860b';
  if (rim < 2) return ((tx + ty) >> 1) % 2 ? '#ffd23f' : '#fff2a6';
  if (rim < 3) return '#7a1030';
  const chevron = (Math.abs(tx - 15.5) + ty) % 6;
  if (chevron < 1.5) return '#ff5fa2';
  if (chevron < 3 && chevron >= 2) return '#e63946';
  return '#b82242';
}

const scenery = (tall, build, footprint = [1, 1], rotation = 0) => {
  const item = new Item(footprint, tall, rotation);
  build(item);
  return item.finish();
};

function trunk(item, top, width) {
  const c = item.canvas, [cx, base] = item.px(0.5, 0.5, 0);
  for (let y = top; y <= base; y++) {
    const flare = y > base - 5 ? Math.ceil((y - base + 5) / 2) : 0, half = width / 2 + flare;
    for (let x = Math.floor(cx - half); x < cx + half; x++) {
      const across = (x - cx + half) / (half * 2), streak = hash2(x, y >> 2, 13) < 0.3;
      c.set(x, y, across < 0.3 ? (streak ? '#8a5a30' : '#a06a3a') : across < 0.7 ? (streak ? '#5e3a1e' : '#7a4a26') : '#4e2f18');
    }
  }
  c.set(cx - 1, base - 20, '#4e2f18');
  c.set(cx, base - 20, '#4e2f18');
}

function tree(tones, clusters, trunkTop, extras) {
  return (item) => {
    trunk(item, trunkTop, 6);
    clusters.forEach(([x, y, r], n) => ball(item.canvas, x, y, r, tones, { seed: 60 + n }));
    extras?.(item.canvas);
  };
}

const TREE_A = tree(['#124a3a', '#1c6a3e', '#2f8a4a', '#57b85c', '#9be070'], [
  [32, 28, 16], [19, 40, 13], [45, 40, 13], [32, 44, 16], [13, 53, 10], [51, 53, 10], [23, 60, 12], [42, 61, 12], [32, 67, 9],
], 66);

const TREE_B = tree(['#5a1a5a', '#8a2a7a', '#c93c8c', '#ff7ab8', '#ffc8e4'], [
  [32, 44, 23], [18, 40, 11], [46, 38, 11], [32, 26, 13], [22, 58, 10], [43, 58, 10], [32, 62, 9],
], 62, (canvas) => {
  for (let n = 0; n < 14; n++) {
    const x = 12 + Math.floor(hash2(n, 1, 71) * 40), y = 20 + Math.floor(hash2(n, 2, 71) * 44);
    if (canvas.alpha(x, y)) canvas.set(x, y, '#fff2fa');
  }
});

function hedge(item) {
  const leaves = (seed, shadeBy) => texture(26, 18, (i, j) => {
    const n = hash2(i, j, seed), base = mix('#2f8a4a', '#124a3a', shadeBy + j / 60);
    return n < 0.18 ? dark(base, 0.25) : n > 0.86 ? light(base, 0.22) : base;
  });
  item.draw([{ x: 0.09375, y: 0.09375, w: 0.8125, d: 0.8125, h: 18, colour: '#2f8a4a', top: '#3f9a52', faces: [face('front', [0, 1], [0, 1], ...leaves(1, 0)), face('right', [0, 1], [0, 1], ...leaves(2, 0.35))] }]);
  const tones = ['#1c6a3e', '#2f8a4a', '#3f9a52', '#63c268', '#a4e87e'];
  for (let n = 0; n < 16; n++) {
    const x = 0.16 + (n % 4) * 0.225 + (hash2(n, 3, 5) - 0.5) * 0.08, y = 0.16 + (n >> 2) * 0.225 + (hash2(n, 4, 5) - 0.5) * 0.08;
    const [sx, sy] = item.px(x, y, 18);
    ball(item.canvas, sx, sy, 4.5 + (n % 3), tones, { squash: 0.7, seed: 20 + n });
  }
  for (const [x, y, colour] of [[0.3, 0.9, '#ff8ad4'], [0.7, 0.9, '#ffffff'], [0.9, 0.5, '#ffd23f']]) {
    const [sx, sy] = item.px(x, y, 10);
    item.canvas.set(sx, sy, colour);
  }
}

function planter(item) {
  const stone = texture(19, 10, (i, j) => (j === 0 ? '#c4c0d6' : j === 9 ? '#5c586e' : i % 10 === 0 ? '#6b6780' : hash2(i, j, 9) < 0.12 ? '#8a869e' : null));
  item.draw([
    { x: 0.2, y: 0.2, w: 0.6, d: 0.6, h: 10, colour: '#9a96ad', faces: [face('front', [0, 1], [0, 1], ...stone), face('right', [0, 1], [0, 1], ...stone)] },
    { x: 0.17, y: 0.17, w: 0.66, d: 0.66, z: 10, h: 2, colour: '#b4b0c8', tops: [{ x: 0.23, y: 0.23, w: 0.54, d: 0.54, colour: '#3b2a1e' }] },
  ]);
  const blooms = ['#ff5fa2', '#ffd23f', '#3de0ff', '#ffffff', '#ff8a3d', '#b28dff'];
  const spots = [[0.3, 0.3, 12], [0.55, 0.28, 16], [0.72, 0.4, 11], [0.32, 0.52, 9], [0.52, 0.5, 14], [0.7, 0.66, 8], [0.42, 0.7, 7], [0.28, 0.72, 10]];
  spots.sort((a, b) => a[0] + a[1] - b[0] - b[1]);
  spots.forEach(([x, y, height], n) => {
    const c = item.canvas, [sx, sy] = item.px(x, y, 12), colour = blooms[n % 6];
    c.rect(sx, sy - height, 1, height, '#2f8a4a');
    c.set(sx + (n % 2 ? 1 : -1), sy - Math.floor(height / 2), '#57b85c');
    c.rect(sx - 1, sy - height - 1, 3, 1, colour);
    c.rect(sx, sy - height - 2, 1, 3, colour);
    c.set(sx, sy - height - 1, n % 6 === 1 ? '#ff8a3d' : '#fff2a6');
  });
}

function streetLamp(item) {
  const c = item.canvas, iron = '#3a3355', [cx, base] = item.px(0.5, 0.5, 0);
  item.lathe(0.5, 0.5, 0, 3, () => 0.12, iron);
  item.lathe(0.5, 0.5, 3, 8, (t) => 0.08 - t * 0.04, iron);
  c.rect(cx - 1, base - 88, 1, 80, '#6a6294');
  c.rect(cx, base - 88, 1, 80, '#2c2648');
  for (const z of [30, 60]) c.rect(cx - 2, base - z, 4, 2, '#4a4270');
  item.lathe(0.5, 0.5, 86, 88, () => 0.09, iron);
  item.lathe(0.5, 0.5, 88, 98, (t) => 0.07 + t * 0.03, '#ffe08a', { top: '#fff7d6' });
  c.rect(cx - 1, base - 97, 2, 8, '#ffffff');
  c.rect(cx - 4, base - 98, 1, 10, iron);
  c.rect(cx + 3, base - 98, 1, 10, iron);
  item.lathe(0.5, 0.5, 98, 104, (t) => 0.15 - t * 0.12, iron, { top: '#6a6294' });
  c.rect(cx - 1, base - 108, 1, 4, '#6a6294');
}

function car(body, { plate = '#fff2a6' } = {}) {
  const side = (noseAtHighI) => texture(58, 9, (i, j) => {
    for (const wheel of [11, 46]) {
      const dx = i - wheel, dy = j - 9;
      if (dx * dx + dy * dy < 30) return dx * dx + dy * dy < 12 ? '#8d93a6' : '#1a1026';
    }
    if (j >= 2 && j < 5) {
      const noseEnd = noseAtHighI ? i >= 55 : i <= 2;
      const tailEnd = noseAtHighI ? i <= 2 : i >= 55;
      if (noseEnd) return '#fff4b8';
      if (tailEnd) return '#ff3b5c';
    }
    if (j === 0) return light(body, 0.3);
    if (j === 4) return dark(body, 0.25);
    if (i === 28 || i === 16 || i === 41) return dark(body, 0.2);
    if (j === 2 && (i === 26 || i === 39)) return CHROME;
    return null;
  });
  const nose = texture(18, 9, (i, j) => {
    if (j >= 7) return CHROME;
    if (j >= 2 && j < 5 && (i < 4 || i >= 14)) return i === 1 || i === 16 ? '#ffffff' : '#fff4b8';
    if (j >= 2 && j < 6 && i >= 5 && i < 13) return j % 2 ? '#2b2d42' : '#5a6478';
    return null;
  });
  const tail = texture(18, 9, (i, j) => {
    if (j >= 7) return CHROME;
    if (j >= 2 && j < 5 && (i < 4 || i >= 14)) return i === 1 || i === 16 ? '#ffb3c0' : '#ff3b5c';
    if (j >= 3 && j < 6 && i >= 6 && i < 12) return plate;
    return null;
  });
  return (item) => item.draw([
    { x: 0.25, y: 0.2, w: 0.2, d: 0.6, h: 3, colour: '#1a1026' },
    { x: 1.34, y: 0.2, w: 0.2, d: 0.6, h: 3, colour: '#1a1026' },
    { x: 0.09375, y: 0.21875, w: 1.8125, d: 0.5625, z: 3, h: 9, colour: body, faces: [face('front', [0, 1], [0, 1], ...side(true)), face('back', [0, 1], [0, 1], ...side(false)), face('right', [0, 1], [0, 1], ...nose), face('left', [0, 1], [0, 1], ...tail)] },
    { kind: 'glass', x: 0.56, y: 0.26, w: 0.84, d: 0.48, z: 12, h: 8, back: '#2b2d42', through: 0, floor: '#3a3355', tint: '#9fe8ff', pillars: body, streaks: 1, props: [{ x: 0.8, y: 0.36, w: 0.14, d: 0.28, z: 12, h: 5, colour: '#5a4d7a' }] },
    { x: 0.53, y: 0.24, w: 0.9, d: 0.52, z: 20, h: 2, colour: body, tops: [{ x: 0.62, y: 0.3, w: 0.5, d: 0.4, colour: light(body, 0.4) }] },
  ]);
}

/**
 * A 72px-tall vertical cross-section lip hanging beneath one outer front-facing tile edge of the
 * floating world. `side` is `'s'` (SW face, lit from top-left) or `'e'` (SE face, in twilight
 * shadow). Drawn on a 64x104 canvas anchored at bottom-center `(32, 104)` so `depth = 0` meets the
 * ground tile's bottom diamond edge with zero gap or overlap.
 */
export const LIP_HEIGHT = 72;

function worldLip(kind, side, variant = 0) {
  const canvas = new Canvas(64, 32 + LIP_HEIGHT);
  const shaded = side === 'e';
  const seed = 710 + variant * 37 + (kind === 'paver' ? 100 : kind === 'road' ? 200 : 0) + (shaded ? 17 : 0);
  const stones = variant === 0
    ? [
      [5, 22, 3, 2], [22, 19, 4, 2],
      [8, 33, 5, 3], [24, 38, 4, 3], [16, 43, 3, 2],
      [4, 53, 6, 4], [19, 56, 5, 3], [27, 51, 4, 3],
      [11, 64, 5, 3],
    ]
    : [
      [12, 20, 4, 2], [26, 24, 3, 2],
      [4, 36, 4, 3], [17, 32, 5, 3], [25, 42, 4, 2],
      [9, 54, 5, 4], [21, 51, 6, 3], [3, 62, 4, 3],
      [18, 65, 5, 3],
    ];
  const stoneAt = (u, d) => {
    for (const [cx, cy, rw, rh] of stones) {
      const dx = u - cx, dy = d - cy;
      if (dx >= 0 && dx < rw && dy >= 0 && dy < rh) {
        if (dy === 0 && dx < rw - 1) return cy >= 50 ? '#78718c' : '#9a93ad';
        if (dy === rh - 1 && dx > 0) return cy >= 50 ? '#312a40' : '#423c52';
        return cy >= 50 ? '#554e69' : '#6f6982';
      }
    }
    return null;
  };
  const roots = variant === 0
    ? [[8, 9, 17, 1], [23, 8, 15, -1]]
    : [[13, 9, 18, -1], [27, 8, 14, 1]];
  const rootAt = (u, d) => {
    if (kind !== 'grass') return false;
    for (const [rx, startD, endD, bend] of roots) {
      if (d < startD || d > endD) continue;
      const shift = Math.floor((d - startD) / 3) * bend;
      if (u === rx + shift) return true;
    }
    return false;
  };
  const earth = (u, d) => {
    const wave1 = Math.round(Math.sin((u / 32) * Math.PI * 2) * 2.0);
    const wave2 = Math.round(Math.sin(((u + 11) / 32) * Math.PI * 2) * 1.8);
    const wave3 = Math.round(Math.sin(((u + 21) / 32) * Math.PI * 2) * 1.5);
    if (d === LIP_HEIGHT) return '#1a1026';
    if (d === LIP_HEIGHT - 1) return '#211529';
    const stone = stoneAt(u, d);
    if (stone) return stone;
    const n = hash2(u, d, seed);
    // Deep twilight bedrock base
    if (d >= 61 + wave3) {
      if (d === 61 + wave3 && n < 0.5) return '#1d1324';
      if (n < 0.18) return '#1e1324';
      if (n > 0.85) return '#39273c';
      return '#291b2e';
    }
    // Compacted dark shale and earth shelf
    if (d >= 47 + wave2) {
      if (d === 47 + wave2 && n < 0.5) return '#2d1d24';
      if (n < 0.16) return '#2f1f26';
      if (n > 0.86) return '#51373c';
      return '#3e2930';
    }
    // Deep clay subsoil
    if (d >= 29 + wave1) {
      if (d === 29 + wave1 && n < 0.45) return '#3f261b';
      if (n < 0.15) return '#462a1d';
      if (n > 0.86) return '#6e4630';
      return '#583726';
    }
    if (rootAt(u, d)) return '#422618';
    if (n < 0.15) return '#623d25';
    if (n > 0.86) return '#8f5f3e';
    return '#794c30';
  };
  for (let u = 0; u < 32; u++) {
    const px = shaded ? 32 + u : u;
    const topY = shaded ? 31 - (u >> 1) : 16 + (u >> 1);
    const turfDrop = 4 + Math.floor(hash2(u >> 1, variant, 701) * 5);
    for (let d = 0; d <= LIP_HEIGHT; d++) {
      let col;
      if (kind === 'grass') {
        if (d === 0) col = hash2(u, 0, seed) < 0.35 ? '#3f8a4c' : '#337240';
        else if (d < turfDrop - 1) col = hash2(u, d, seed) < 0.3 ? '#28592f' : '#2f6b3a';
        else if (d === turfDrop - 1) col = '#1f4526';
        else if (d === turfDrop || d === turfDrop + 1) col = d === turfDrop ? '#2d1a14' : '#4a2d1d';
        else col = earth(u, d);
      } else if (kind === 'paver') {
        const joint = (u + 2) % 8 === 0;
        if (d === 0) col = joint ? '#6e4a3c' : '#b58066';
        else if (d <= 5) col = joint ? '#59372a' : (d === 1 ? '#a36e54' : '#8c5a44');
        else if (d === 6) col = '#443d57';
        else if (d <= 14) {
          const seam = (u + 5) % 16 === 0;
          if (seam) col = '#534e69';
          else if (d === 7) col = '#928ea8';
          else if (d === 14) col = '#5a5570';
          else col = hash2(u, d, seed) < 0.22 ? '#69647e' : '#7b7692';
        } else if (d === 15) col = '#3d261c';
        else col = earth(u, d);
      } else {
        if (d === 0) col = '#3a3948';
        else if (d <= 4) col = hash2(u, d, seed) < 0.25 ? '#22212c' : '#2c2b38';
        else if (d === 5) col = '#1c1a26';
        else if (d <= 15) {
          const g = hash2(u, d, seed);
          if (d === 6) col = '#7f7b94';
          else if (d === 15) col = '#4b475e';
          else if (g < 0.22) col = '#504c63';
          else if (g > 0.78) col = '#908ca4';
          else col = '#6a667e';
        } else if (d === 16) col = '#3b251b';
        else col = earth(u, d);
      }
      const finalCol = shaded && d < LIP_HEIGHT ? mix(col, '#120b24', 0.28) : col;
      canvas.set(px, topY + d, rgba(finalCol));
    }
  }
  return canvas;
}

export function generateWorld(write) {
  for (const [name, fn] of Object.entries(GROUND)) write(`ground/${name}`, paintTile(fn));
  for (const [name, fn] of Object.entries(MARKS)) write(`ui/${name}`, paintTile(fn));
  write('world/mat', paintTile(mat));
  write('world/lip_grass_s', worldLip('grass', 's', 0));
  write('world/lip_grass_s.1', worldLip('grass', 's', 1));
  write('world/lip_grass_e', worldLip('grass', 'e', 0));
  write('world/lip_grass_e.1', worldLip('grass', 'e', 1));
  write('world/lip_paver_s', worldLip('paver', 's', 0));
  write('world/lip_paver_e', worldLip('paver', 'e', 0));
  write('world/lip_road_s', worldLip('road', 's', 0));
  write('world/lip_road_e', worldLip('road', 'e', 0));
  write('world/tree_a', scenery(96, TREE_A));
  write('world/tree_b', scenery(96, TREE_B));
  write('world/hedge', scenery(24, hedge));
  write('world/planter', scenery(32, planter));
  write('world/lamp', scenery(108, streetLamp));
  const outdoorBench = (item) => item.draw(benchParts({ wood: '#8d5a34', alt: '#7a4a26', metal: '#2a6b5a', arm: '#2a6b5a' }));
  write('world/bench_out', scenery(32, outdoorBench));
  write('world/bench_out_e', scenery(32, outdoorBench, [1, 1], 3));
  const cars = [
    ['red', '#e63946', {}],
    ['blue', '#3a86ff', {}],
    ['gold', '#ffb703', { plate: '#ffffff' }],
    ['mint', '#2ec4b6', {}],
  ];
  for (const [name, body, opts] of cars) {
    const drawCar = car(body, opts);
    for (let rot = 0; rot < 4; rot++) {
      write(`world/car_${name}.${rot}`, scenery(28, drawCar, [2, 1], rot));
    }
  }
}

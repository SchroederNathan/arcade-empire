// Ground tiles, tile marks and outdoor scenery for art-src/ground/, art-src/ui/ and art-src/world/.
import { hash2, mix, withAlpha } from './canvas.mjs';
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

export function generateWorld(write) {
  for (const [name, fn] of Object.entries(GROUND)) write(`ground/${name}`, paintTile(fn));
  for (const [name, fn] of Object.entries(MARKS)) write(`ui/${name}`, paintTile(fn));
  write('world/mat', paintTile(mat));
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
  write('world/car_red_x', scenery(28, car('#e63946'), [2, 1], 0));
  write('world/car_blue_x', scenery(28, car('#3a86ff'), [2, 1], 2));
  write('world/car_gold_y', scenery(28, car('#ffb703', { plate: '#ffffff' }), [2, 1], 1));
}

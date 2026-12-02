// Wall, door, curb and gate sprites for art-src/walls/. Each is one tile wide and 64 by 112.
import { Canvas, hash2, mix, withAlpha } from './canvas.mjs';
import { IsoCanvas } from './iso.mjs';
import { OUTLINE, brickAt, dark, light, sheet, signPlate, texture } from './furnishings.mjs';

const TALL = 80, WIDE = 32, THICK = 0.1;
const CHROME = '#c9ced6';
const GLASS = withAlpha('#9fe8ff', 150);

/**
 * One wall sprite. Plane `n` runs along x and shows its +y face. Plane `w` runs along y and shows
 * its +x face, in shade. `u` runs along the wall from the viewer's left and `v` is the depth.
 */
class Wall {
  constructor(plane) {
    this.plane = plane;
    this.canvas = new IsoCanvas([1, 1], TALL);
  }

  tone(colour) {
    return this.plane === 'w' ? mix(colour, '#120828', 0.2) : colour;
  }

  point(u, v, z) {
    return this.plane === 'n' ? [u, v, z] : [v, 1 - u, z];
  }

  box([u0, u1], [v0, v1], [z0, z1], colour, opts = {}) {
    const [x, y] = this.plane === 'n' ? [u0, v0] : [v0, 1 - u1];
    const [w, d] = this.plane === 'n' ? [u1 - u0, v1 - v0] : [v1 - v0, u1 - u0];
    const face = this.tone(colour), side = mix(colour, '#120828', this.plane === 'n' ? 0.3 : 0.08);
    this.canvas.box({ x, y, z: z0, w, d, h: z1 - z0, colour, left: this.plane === 'n' ? face : side, right: this.plane === 'n' ? side : face, top: light(colour, 0.22), ...opts });
  }

  stamp([bitmap, palette], [u0, u1], v, [z0, z1]) {
    if (this.plane === 'n') this.canvas.stampLeft(bitmap, palette, [u0, u1], v, [z0, z1]);
    else this.canvas.stampRight(bitmap, palette, v, [1 - u1, 1 - u0], [z0, z1]);
  }

  fill([u0, u1], v, [z0, z1], colour) {
    this.canvas.poly3([this.point(u0, v, z1), this.point(u1, v, z1), this.point(u1, v, z0), this.point(u0, v, z0)], colour, { over: true });
  }

  /** A quad that stands across the wall at `u`, from depth `v0` to `v1`. */
  leaf(u, [v0, v1], [z0, z1], colour) {
    this.canvas.poly3([this.point(u, v0, z1), this.point(u, v1, z1), this.point(u, v1, z0), this.point(u, v0, z0)], colour, { over: true });
  }

  line(a, b, colour) {
    this.canvas.line3(this.point(...a), this.point(...b), colour, { over: true });
  }

  finish() {
    this.canvas.outerOutline(OUTLINE, { selout: true });
    return this.canvas;
  }
}

const glowRows = (z, centre, colour, base) => {
  const off = Math.abs(z - centre);
  return off === 0 ? light(colour, 0.6) : off === 1 ? colour : off === 2 ? mix(base, colour, 0.45) : off === 3 ? mix(base, colour, 0.2) : null;
};

const INVADER = ['..G.....G..', '...G...G...', '..GGGGGGG..', '.GG.GGG.GG.', 'GGGGGGGGGGG', 'G.GGGGGGG.G', 'G.G.....G.G', '...GG.GG...'];
const ROCKET = ['....W....', '...WWW...', '...WCW...', '..RWWWR..', '..RWWWR..', '.RRWWWRR.', '....O....', '...OYO...', '....Y....'];

function poster(kind) {
  const art = new Canvas(14, 20);
  art.rect(0, 0, 14, 20, '#f1e6c8');
  if (kind === 'invader') {
    art.rect(1, 1, 12, 18, '#16233f');
    art.rect(1, 1, 12, 3, '#ffd23f');
    art.stamp(INVADER, { G: '#7dff8a' }, 1, 6);
    art.rect(3, 16, 8, 1, '#ff5fa2');
    for (const [x, y] of [[2, 5], [11, 14], [10, 5]]) art.set(x, y, '#ffffff');
  } else {
    art.rect(1, 1, 12, 18, '#2a1458');
    for (const [x, y] of [[2, 3], [10, 2], [11, 9], [2, 12], [5, 16]]) art.set(x, y, '#fff2a6');
    art.stamp(ROCKET, { W: '#f1f1f1', C: '#3de0ff', R: '#e63946', O: '#ff8a3d', Y: '#ffd23f' }, 3, 4);
    art.rect(2, 17, 10, 1, '#3de0ff');
  }
  return sheet(art);
}

function framedArt(kind) {
  const art = new Canvas(16, 14);
  art.rect(0, 0, 16, 14, '#ffd23f');
  art.rect(0, 13, 16, 1, '#b8860b');
  art.rect(15, 0, 1, 14, '#b8860b');
  if (kind === 'sunset') {
    art.rect(1, 1, 14, 12, '#ff8a3d');
    art.rect(1, 1, 14, 3, '#b5179e');
    art.rect(1, 4, 14, 2, '#ff5fa2');
    art.circle(8, 8, 3, '#fff2a6');
    art.rect(1, 9, 14, 4, '#3a0ca3');
    for (let x = 1; x < 15; x++) if ((x + 1) % 4 < 2) art.set(x, 8 - (x % 3 === 0 ? 1 : 0), '#3a0ca3');
    art.rect(3, 11, 10, 1, '#7b2ff7');
  } else {
    art.rect(1, 1, 14, 12, '#16233f');
    art.stamp(['.H...H.', 'HHH.HHH', 'HHHHHHH', '.HHHHH.', '..HHH..', '...H...'], { H: '#ff4d6d' }, 4, 4);
    art.set(5, 5, '#ffffff');
    for (const [x, y] of [[2, 2], [12, 3], [13, 10], [3, 11]]) art.set(x, y, '#3de0ff');
  }
  return sheet(art);
}

const GLYPHS = [
  ['..C..', '.C.C.', 'C...C', '.C.C.', '..C..'],
  ['CCCCC', 'C...C', 'C.C.C', 'C...C', 'CCCCC'],
  ['..C..', '.C.C.', 'C...C', 'CCCCC', '.....'],
  ['C.C.C', '.....', 'CCCCC', '.....', 'C.C.C'],
  ['C...C', '.C.C.', '..C..', '.C.C.', 'C...C'],
  ['CCC..', 'C....', 'CCCCC', '....C', '..CCC'],
];

function glyphPanel(variant) {
  const art = new Canvas(26, 9), colour = variant === 1 ? '#3de0ff' : '#ff4fd8';
  for (let n = 0; n < 3; n++) {
    const rows = GLYPHS[(variant - 1) * 3 + n], x = 2 + n * 8;
    for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) art.stamp(rows, { C: mix(colour, '#1b1035', 0.6) }, x + dx, 2 + dy);
  }
  for (let n = 0; n < 3; n++) art.stamp(GLYPHS[(variant - 1) * 3 + n], { C: light(colour, 0.4) }, 2 + n * 8, 2);
  return sheet(art);
}

const STYLES = {
  brick: {
    trim: '#3a2466',
    accent: '#ff5fa2',
    face: (i, z) => {
      const base = '#5a3d8a';
      if (z >= 76) return z === 79 ? '#7a5ab0' : z === 76 ? '#2a1a4c' : '#3a2466';
      if (z < 8) return z === 7 ? '#7a5ab0' : z === 0 ? '#1e1238' : '#2b1d4a';
      return glowRows(z, 57, '#ff5fa2', base) ?? brickAt(i, z, base, '#2e1c52', 11);
    },
    decor: (wall, variant) => {
      if (variant === 1) wall.stamp(poster('invader'), [9 / 32, 23 / 32], THICK, [24, 44]);
      if (variant === 2) {
        wall.stamp(signPlate('PLAY', { ink: '#eaffff', glow: '#3de0ff', plate: '#1e1238' }), [6.5 / 32, 25.5 / 32], THICK, [30, 39]);
        wall.stamp(poster('rocket'), [20 / 32, 30 / 32], THICK, [12, 26]);
      }
    },
  },
  wood: {
    trim: '#6b4226',
    accent: '#ffd23f',
    face: (i, z) => {
      if (z >= 75) return z === 79 ? '#fff2a6' : z === 75 ? '#b8860b' : z === 77 ? '#e0a820' : '#ffd23f';
      if (z >= 38) return Math.floor(i / 4) % 2 ? '#f3e6c8' : z % 9 === 0 && i % 4 === 1 ? '#e0cc9c' : '#e8d6ae';
      if (z >= 34) return z === 37 ? '#e0a877' : z === 34 ? '#7a4a24' : '#c98b52';
      if (z < 5) return z === 4 ? '#8d5a34' : '#5b3a1e';
      if (i % 4 === 0) return '#5b3a1e';
      const plank = Math.floor(i / 4), wood = ['#8d5a34', '#9a6238', '#82512e', '#94603a'][(plank * 3 + (plank >> 2)) % 4];
      if (z === 33 || z === 5) return dark(wood, 0.2);
      return hash2(plank, z >> 2, 21) < 0.2 ? dark(wood, 0.1) : i % 4 === 1 ? light(wood, 0.12) : wood;
    },
    decor: (wall, variant) => {
      if (variant === 1) wall.stamp(framedArt('sunset'), [8 / 32, 24 / 32], THICK, [48, 62]);
      if (variant === 2) wall.stamp(framedArt('heart'), [8 / 32, 24 / 32], THICK, [46, 60]);
    },
  },
  neon: {
    trim: '#0e0820',
    accent: '#3de0ff',
    face: (i, z, variant) => {
      const base = '#1b1035', lx = i % 16, lz = z % 16;
      const tube = glowRows(z, 22, '#ff4fd8', base) ?? glowRows(z, 58, '#3de0ff', base);
      if (!variant && (i === 26 || i === 27)) {
        if (z >= 36 && z < 43) return i === 26 ? '#6a6294' : '#4a4270';
        return i === 26 ? '#4a4270' : '#2c2648';
      }
      if (!variant && i >= 24 && i < 30 && z >= 36 && z < 43) return z === 42 ? '#7a72a8' : i === 25 && z === 39 ? '#7dff8a' : '#4a4270';
      if (tube) return tube;
      if (lx === 0 || lz === 0) return '#0e0820';
      if (lx === 1 || lz === 15) return '#2a1a52';
      if (lx === 15 || lz === 1) return '#140b28';
      return hash2(i, z, 31) < 0.06 ? '#221442' : base;
    },
    decor: (wall, variant) => {
      if (variant) wall.stamp(glyphPanel(variant), [3 / 32, 29 / 32], THICK, [34, 43]);
    },
  },
};

const wallFace = (style, tone, variant) => texture(WIDE, TALL, (i, j) => tone(style.face(i, TALL - 1 - j, variant)));

function backWall(style, plane, variant = 0) {
  const wall = new Wall(plane);
  wall.box([0, 1], [0, THICK], [0, TALL], style.trim);
  wall.stamp(wallFace(style, (colour) => wall.tone(colour), variant), [0, 1], THICK, [0, TALL]);
  style.decor(wall, variant);
  return wall.finish();
}

function doorway(style, plane) {
  const wall = new Wall(plane), face = wallFace(style, (colour) => wall.tone(colour), 1);
  const column = (i0, i1) => [face[0].map((row) => row.slice(i0, i1)), face[1]];
  const header = [face[0].slice(0, 20), face[1]];
  wall.fill([4 / 32, 28 / 32], THICK / 2, [0, 60], GLASS);
  wall.fill([4 / 32, 28 / 32], THICK / 2, [0, 3], CHROME);
  wall.fill([4 / 32, 28 / 32], THICK / 2, [57, 60], CHROME);
  wall.fill([15.5 / 32, 16.5 / 32], THICK / 2, [0, 60], '#8d93a6');
  for (const [a, b] of [[7, 46], [8, 50], [19, 44], [20, 48]]) wall.line([a / 32, THICK / 2, b], [(a + 5) / 32, THICK / 2, b - 22], withAlpha('#ffffff', 190));
  wall.fill([13 / 32, 14 / 32], THICK / 2, [24, 34], '#ffffff');
  wall.fill([18 / 32, 19 / 32], THICK / 2, [24, 34], '#ffffff');
  wall.box([0, 4 / 32], [0, THICK], [0, TALL], style.trim);
  wall.stamp(column(0, 4), [0, 4 / 32], THICK, [0, TALL]);
  wall.box([28 / 32, 1], [0, THICK], [0, TALL], style.trim);
  wall.stamp(column(28, 32), [28 / 32, 1], THICK, [0, TALL]);
  wall.box([0, 1], [0, THICK], [60, TALL], style.trim);
  wall.stamp(header, [0, 1], THICK, [60, TALL]);
  wall.stamp(signPlate('ARCADE', { ink: '#fff7d6', glow: wall.tone(style.accent), plate: '#120a1e', width: 28 }), [2 / 32, 30 / 32], THICK, [64, 73]);
  return wall.finish();
}

function archway(style, plane) {
  const wall = new Wall(plane), face = wallFace(style, (colour) => wall.tone(colour), 1);
  const column = (i0, i1) => [face[0].map((row) => row.slice(i0, i1)), face[1]];
  const header = [face[0].slice(0, 20), face[1]];
  const frame = dark(style.trim, 0.35);
  const frameHi = light(style.trim, 0.14);
  const trimStrip = texture(24, 5, (i, j) => {
    if (j === 0 || j === 4 || i === 0 || i === 23) return wall.tone('#120a1e');
    if (j === 2 && i >= 2 && i < 22) return wall.tone(light(style.accent, 0.5));
    return wall.tone(style.accent);
  });
  const leftPillar = () => {
    wall.box([0, 4 / 32], [0, THICK], [0, TALL], style.trim);
    wall.stamp(column(0, 4), [0, 4 / 32], THICK, [0, TALL]);
  };
  const leftJamb = () => {
    wall.box([4 / 32, 5.5 / 32], [0, THICK], [0, 60], frame);
    wall.box([5.5 / 32, 6.8 / 32], [0, THICK], [53, 56], frame);
    wall.box([5.5 / 32, 8 / 32], [0, THICK], [56, 60], frame);
    wall.line([5.5 / 32, THICK, 0], [5.5 / 32, THICK, 53], wall.tone(frameHi));
  };
  const rightPillar = () => {
    wall.box([28 / 32, 1], [0, THICK], [0, TALL], style.trim);
    wall.stamp(column(28, 32), [28 / 32, 1], THICK, [0, TALL]);
  };
  const rightJamb = () => {
    wall.box([26.5 / 32, 28 / 32], [0, THICK], [0, 60], frame);
    wall.box([25.2 / 32, 26.5 / 32], [0, THICK], [53, 56], frame);
    wall.box([24 / 32, 26.5 / 32], [0, THICK], [56, 60], frame);
    wall.line([26.5 / 32, THICK, 0], [26.5 / 32, THICK, 53], wall.tone(frameHi));
  };
  const lintel = () => {
    wall.box([5.5 / 32, 26.5 / 32], [0, THICK], [58, 60], frame);
    wall.line([8 / 32, THICK, 58], [24 / 32, THICK, 58], wall.tone(frameHi));
  };
  if (plane === 'n') {
    leftPillar();
    leftJamb();
    lintel();
    rightJamb();
    rightPillar();
  } else {
    rightPillar();
    rightJamb();
    lintel();
    leftJamb();
    leftPillar();
  }
  wall.box([0, 1], [0, THICK], [60, TALL], style.trim);
  wall.stamp(header, [0, 1], THICK, [60, TALL]);
  wall.stamp(trimStrip, [4 / 32, 28 / 32], THICK, [64, 69]);
  return wall.finish();
}

function curb(style, plane) {
  const wall = new Wall(plane);
  wall.box([0, 1], [1 - THICK, 1], [0, 8], style.trim, { top: light(style.accent, 0.1) });
  wall.stamp(texture(WIDE, 8, (i, j) => wall.tone(j === 0 ? light(style.accent, 0.3) : j === 1 ? dark(style.accent, 0.25) : style.face(i, 9 + (7 - j), 1))), [0, 1], 1, [0, 8]);
  return wall.finish();
}

function gate(style, plane) {
  const wall = new Wall(plane), near = 1, far = 1 - 0.14;
  const post = texture(4, 60, (i, j) => wall.tone(j < 3 || j >= 56 ? '#8d93a6' : j % 12 === 6 ? style.accent : i === 1 ? '#ffffff' : i === 3 ? '#8d93a6' : CHROME));
  const truss = texture(WIDE, 16, (i, j) => {
    if (j === 0 || j === 15) return (i >> 1) % 2 ? '#fff2a6' : wall.tone('#b8860b');
    if (i === 0 || i === 31) return wall.tone('#4a3a70');
    return wall.tone('#241446');
  });
  for (const u of [5 / 32, 27 / 32]) {
    wall.leaf(u, [0.44, far], [3, 56], GLASS);
    wall.leaf(u, [0.44, far], [53, 56], CHROME);
    wall.leaf(u, [0.44, far], [3, 6], CHROME);
    wall.leaf(u, [0.44, 0.47], [3, 56], CHROME);
    wall.line([u, 0.52, 46], [u, 0.7, 20], withAlpha('#ffffff', 190));
    wall.line([u, 0.6, 46], [u, 0.78, 20], withAlpha('#ffffff', 150));
    wall.leaf(u, [0.5, 0.53], [24, 34], '#ffffff');
  }
  for (const [u0, u1] of [[0, 4 / 32], [28 / 32, 1]]) {
    wall.box([u0, u1], [far, near], [0, 60], CHROME);
    wall.stamp(post, [u0, u1], near, [0, 60]);
  }
  wall.box([0, 1], [far - 0.02, near], [60, 76], '#2b2140', { top: '#5a3aa8' });
  wall.stamp(truss, [0, 1], near, [60, 76]);
  wall.stamp(signPlate('ARCADE', { ink: '#fff7d6', glow: wall.tone(style.accent), plate: wall.tone('#120a1e'), width: 28 }), [2 / 32, 30 / 32], near, [64, 73]);
  return wall.finish();
}

export function generateWalls(write) {
  for (const [name, style] of Object.entries(STYLES)) {
    for (const [side, plane] of [['n', 'n'], ['w', 'w']]) {
      for (const variant of [0, 1, 2]) write(`walls/${name}/back_${side}${variant ? `.${variant}` : ''}`, backWall(style, plane, variant));
      write(`walls/${name}/door_${side}`, doorway(style, plane));
      write(`walls/${name}/arch_${side}`, archway(style, plane));
    }
    for (const [side, plane] of [['s', 'n'], ['e', 'w']]) {
      write(`walls/${name}/curb_${side}`, curb(style, plane));
      write(`walls/${name}/gate_${side}`, gate(style, plane));
    }
  }
}

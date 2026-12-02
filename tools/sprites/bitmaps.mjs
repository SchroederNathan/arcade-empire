import { hash2, mix } from './canvas.mjs';

const GLYPHS = {
  ' ': ['...', '...', '...', '...', '...'],
  '!': ['.X.', '.X.', '.X.', '...', '.X.'],
  '-': ['...', '...', 'XXX', '...', '...'],
  0: ['XXX', 'X.X', 'X.X', 'X.X', 'XXX'],
  1: ['.X.', 'XX.', '.X.', '.X.', 'XXX'],
  2: ['XX.', '..X', '.X.', 'X..', 'XXX'],
  3: ['XX.', '..X', '.X.', '..X', 'XX.'],
  4: ['X.X', 'X.X', 'XXX', '..X', '..X'],
  5: ['XXX', 'X..', 'XX.', '..X', 'XX.'],
  6: ['.XX', 'X..', 'XXX', 'X.X', 'XXX'],
  7: ['XXX', '..X', '.X.', '.X.', '.X.'],
  8: ['XXX', 'X.X', 'XXX', 'X.X', 'XXX'],
  9: ['XXX', 'X.X', 'XXX', '..X', 'XX.'],
  A: ['.X.', 'X.X', 'XXX', 'X.X', 'X.X'],
  B: ['XX.', 'X.X', 'XX.', 'X.X', 'XX.'],
  C: ['.XX', 'X..', 'X..', 'X..', '.XX'],
  D: ['XX.', 'X.X', 'X.X', 'X.X', 'XX.'],
  E: ['XXX', 'X..', 'XX.', 'X..', 'XXX'],
  F: ['XXX', 'X..', 'XX.', 'X..', 'X..'],
  G: ['.XX', 'X..', 'X.X', 'X.X', '.XX'],
  H: ['X.X', 'X.X', 'XXX', 'X.X', 'X.X'],
  I: ['XXX', '.X.', '.X.', '.X.', 'XXX'],
  J: ['..X', '..X', '..X', 'X.X', '.X.'],
  K: ['X.X', 'X.X', 'XX.', 'X.X', 'X.X'],
  L: ['X..', 'X..', 'X..', 'X..', 'XXX'],
  M: ['X.X', 'XXX', 'XXX', 'X.X', 'X.X'],
  N: ['XX.', 'X.X', 'X.X', 'X.X', 'X.X'],
  O: ['XXX', 'X.X', 'X.X', 'X.X', 'XXX'],
  P: ['XX.', 'X.X', 'XX.', 'X..', 'X..'],
  Q: ['XXX', 'X.X', 'X.X', 'XXX', '..X'],
  R: ['XX.', 'X.X', 'XX.', 'X.X', 'X.X'],
  S: ['.XX', 'X..', '.X.', '..X', 'XX.'],
  T: ['XXX', '.X.', '.X.', '.X.', '.X.'],
  U: ['X.X', 'X.X', 'X.X', 'X.X', 'XXX'],
  V: ['X.X', 'X.X', 'X.X', 'X.X', '.X.'],
  W: ['X.X', 'X.X', 'XXX', 'XXX', 'X.X'],
  X: ['X.X', 'X.X', '.X.', 'X.X', 'X.X'],
  Y: ['X.X', 'X.X', '.X.', '.X.', '.X.'],
  Z: ['XXX', '..X', '.X.', 'X..', 'XXX'],
};

export const textWidth = (str) => String(str).length * 4 - 1;

export function glyph(ch) {
  const rows = GLYPHS[ch];
  if (!rows) throw new Error(`glyph: no glyph for ${JSON.stringify(ch)}`);
  return rows;
}

const POOL = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-/:;<=>?@[]^_{|}~';

/**
 * A small framebuffer of colours that converts to the `stamp` bitmap and palette form. Text is
 * kept apart as labels, so a wall can draw each glyph upright and keep it legible.
 */
export class Grid {
  constructor(w, h, fill = null) {
    this.w = w;
    this.h = h;
    this.cells = Array.from({ length: h }, () => Array(w).fill(fill));
    this.labels = [];
  }

  px(x, y, colour) {
    if (x >= 0 && y >= 0 && x < this.w && y < this.h) this.cells[y][x] = colour;
    return this;
  }

  rect(x, y, w, h, colour) {
    for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) this.px(i, j, colour);
    return this;
  }

  disc(cx, cy, r, colour) {
    for (let j = Math.floor(cy - r); j <= Math.ceil(cy + r); j++) {
      for (let i = Math.floor(cx - r); i <= Math.ceil(cx + r); i++) {
        if ((i + 0.5 - cx) ** 2 + (j + 0.5 - cy) ** 2 <= r * r) this.px(i, j, colour);
      }
    }
    return this;
  }

  ring(cx, cy, r, thick, colour) {
    for (let j = Math.floor(cy - r); j <= Math.ceil(cy + r); j++) {
      for (let i = Math.floor(cx - r); i <= Math.ceil(cx + r); i++) {
        const d = Math.hypot(i + 0.5 - cx, j + 0.5 - cy);
        if (d <= r && d > r - thick) this.px(i, j, colour);
      }
    }
    return this;
  }

  stamp(bitmap, palette, x, y, { flipX = false } = {}) {
    bitmap.forEach((row, j) => {
      for (let i = 0; i < row.length; i++) {
        const ch = row[flipX ? row.length - 1 - i : i];
        if (ch !== '.' && ch !== ' ' && palette[ch]) this.px(x + i, y + j, palette[ch]);
      }
    });
    return this;
  }

  line(x0, y0, x1, y1, colour) {
    const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1);
    for (let i = 0; i <= steps; i++) this.px(Math.round(x0 + ((x1 - x0) * i) / steps), Math.round(y0 + ((y1 - y0) * i) / steps), colour);
    return this;
  }

  text(str, x, y, colour) {
    this.labels.push({ str: String(str), x, y, colour });
    return this;
  }

  centre(str, y, colour) {
    return this.text(str, Math.floor((this.w - textWidth(str)) / 2), y, colour);
  }

  slice(x0, x1) {
    const part = new Grid(x1 - x0, this.h);
    part.cells = this.cells.map((row) => row.slice(x0, x1));
    return part;
  }

  toStamp() {
    const keys = new Map(), palette = {};
    const bitmap = this.cells.map((row) => row.map((colour) => {
      if (colour == null) return '.';
      const key = String(colour);
      if (!keys.has(key)) {
        const ch = POOL[keys.size];
        if (!ch) throw new Error('Grid: more colours than the stamp palette holds');
        keys.set(key, ch);
        palette[ch] = colour;
      }
      return keys.get(key);
    }).join(''));
    return { bitmap, palette };
  }
}

const NIGHT = '#0b0714', INKY = '#1a1026';
const dim = (colour, by = 0.5) => mix(colour, NIGHT, by);

const BEAR = ['PP...PP', 'PPPPPPP', 'PePPPeP', 'PPwwwPP', 'PPwewPP', 'pPPPPPp', '.ppppp.'];
const BUNNY = ['.WW.WW.', '.Wk.kW.', '.WWWWW.', 'WeWWWeW', 'WWWkWWW', 'gWWWWWg', '.ggggg.'];
const STAR = ['...Y...', '..YLY..', 'YYYLYYY', '.YeYeY.', '..YYY..', '.YYDYY.', '.YD.DY.'];
const FROG = ['WW...WW', 'WeGGGeW', 'GGGGGGG', 'GmmmmmG', 'GGGGGGG', 'gGGGGGg', '.gg.gg.'];
const DINO = ['...rBBB', '..rBBeB', 'r.BBBBB', 'BrBBbb.', 'BBBBbb.', '.BBBbb.', '.B..B..'];
const CAT = ['C.....C', 'CC...CC', 'CCCCCCC', 'CeCCCeC', 'CCCnCCC', 'cCCCCCc', '.ccccc.'];

const EYE = '#1a1026';

export const PRIZES = {
  claw_plush: [
    [BEAR, { P: '#ff8ad4', p: '#c24f9c', w: '#ffe3f4', e: EYE }],
    [BUNNY, { W: '#ffffff', g: '#c9ced6', k: '#ff8ad4', e: EYE }],
    [STAR, { Y: '#ffd23f', L: '#fff2a6', D: '#d99116', e: EYE }],
    [FROG, { G: '#58c96a', g: '#2f8f4a', W: '#ffffff', m: '#1f5e33', e: EYE }],
  ],
  claw_dino: [
    [DINO, { B: '#58c96a', b: '#d7f5b0', r: '#ffd23f', e: EYE }],
    [DINO, { B: '#ff8a3d', b: '#ffe0a8', r: '#e63946', e: EYE }],
    [DINO, { B: '#a678ff', b: '#e6d8ff', r: '#3de0ff', e: EYE }],
  ],
  claw_cat: [
    [CAT, { C: '#ffe9c2', c: '#d9b98a', n: '#ff8ad4', e: EYE }],
    [CAT, { C: '#a7adba', c: '#6f7686', n: '#ff8ad4', e: EYE }],
    [CAT, { C: '#3a3350', c: '#1f1a30', n: '#ff8ad4', e: '#ffd23f' }],
  ],
};

export const CHROME = { H: '#f4f6fa', M: '#c9ced6', D: '#7d8597', K: '#3a3f5c' };

export const CLAW_OPEN = ['..MMM..', '.HMMMD.', '.H.M.D.', 'H..M..D', 'H..M..D', '.H...D.'];
export const CLAW_SHUT = ['.MMM.', 'HMMMD', 'H.M.D', 'H.M.D', 'H.M.D', '.HMD.'];
export const TROLLEY = ['HMMMD', 'MMMMD', '.KKK.'];

export const JOYSTICK = [
  ['.RR.', 'RWRR', 'RRRr', '.rr.', '.SS.', '.SS.'],
  ['RR..', 'WRR.', 'RRr.', 'rrS.', '.SS.', '.SS.'],
  ['..RR', '.RWR', '.RRr', '.Srr', '.SS.', '.SS.'],
];

export const SPARKLE = ['..W..', '..W..', 'WWWWW', '..W..', '..W..'];

const ARROWS = {
  left: ['..X..', '.XX..', 'XXXXX', '.XX..', '..X..'],
  down: ['..X..', '..X..', 'XXXXX', '.XXX.', '..X..'],
  up: ['..X..', '.XXX.', 'XXXXX', '..X..', '..X..'],
  right: ['..X..', '..XX.', 'XXXXX', '..XX.', '..X..'],
};

export const BASKETBALL = ['.OOO.', 'OoKoO', 'KKKKK', 'OoKoD', '.DDD.'];
export const BASKETBALL_PALETTE = { O: '#ff8a3d', o: '#ffab66', K: '#7a3410', D: '#c2581a' };
export const NET = ['W.W.W.W.W', '.WW.W.WW.', '.W.WWW.W.', '..W.W.W..', '..WW.WW..', '..W.W.W..'];
export const SKEE_BALL = ['.BB.', 'BWBb', 'BBbb', '.bb.'];
export const SKEE_BALL_PALETTE = { B: '#b0412e', W: '#ffb39c', b: '#6e2018' };

export const MALLET = ['.HH.', 'HMMD', 'RRRR', 'rRRr', '.rr.'];

export const HEADSET_FRONT = ['..KKKKKKK..', '.KKKKKKKKK.', 'KKCCCWCCCKK', 'KKCWCCCCcKK', 'KKCCCCCccKK', '.KKKK.KKKK.', '..SS...SS..'];
export const HEADSET_BACK = ['..KKKKKKK..', '.KkkkSkkkK.', 'KKkkkSkkkKK', 'KSSSSSSSSSK', 'KKkkkSkkkKK', '.KKKK.KKKK.', '..SS...SS..'];

export const CAPSULE = ['.HT.', 'HTTT', 'BBBb', '.Bb.'];
export const CAPSULE_FLIP = ['.Bb.', 'BBBb', 'HTTT', '.HT.'];
export const CAPSULE_COLOURS = ['#ff4d6d', '#3de0ff', '#ffd23f', '#7dff8a', '#b28dff', '#ff8a3d'];

const FIGHTER = {
  stance: ['.SS.', '.SS.', 'GGG.', 'GGGS', '.GG.', '.LL.', 'L..L'],
  punch: ['.SS...', '.SS...', 'GGGGGS', 'GGG...', '.GG...', '.LL...', 'L..L..'],
  hit: ['SS..', 'SS..', '.GGG', 'GGG.', '.GG.', '.LL.', '.L.L'],
};

const ALIENS = [
  [['X.X', 'XXX'], ['XXX', 'X.X']],
  [['XXX', '.X.'], ['.X.', 'XXX']],
  [['.X.', 'X.X'], ['X.X', '.X.']],
];

const RACE_CAR = ['.RRR.', 'RWWWR', 'KRRRK'];

function sunsetRoad(g, horizon, frame, { sun = true } = {}) {
  const sky = ['#3a1c6e', '#6b2a8f', '#b23a8c', '#ff5f7e', '#ff8a5c', '#ffb347'];
  for (let y = 0; y < horizon; y++) g.rect(0, y, g.w, 1, sky[Math.min(sky.length - 1, Math.round((y * (sky.length - 1)) / Math.max(1, horizon - 1)))]);
  if (sun) g.disc(g.w / 2, horizon, Math.max(2, g.w / 8), '#fff2a6');
  const centre = g.w / 2, rows = g.h - horizon;
  for (let r = 0; r < rows; r++) {
    const y = horizon + r, half = 1.5 + (r * (g.w / 2 - 1.5)) / Math.max(1, rows - 1);
    const band = (r + frame) % 2 === 0;
    g.rect(0, y, g.w, 1, band ? '#2f8f4a' : '#3fa35a');
    const x0 = Math.round(centre - half), x1 = Math.round(centre + half);
    g.rect(x0, y, x1 - x0, 1, '#4a4660');
    g.px(x0, y, band ? '#ffffff' : '#ff4d6d').px(x1 - 1, y, band ? '#ffffff' : '#ff4d6d');
    if ((r + frame) % 3 !== 2) g.rect(Math.floor(centre) - (r > rows / 2 ? 1 : 0), y, r > rows / 2 ? 2 : 1, 1, '#ffd23f');
  }
  g.rect(0, horizon, g.w, 1, '#2b2140');
}

const CABINET_SCREENS = {
  cabinet_retro(mode, frame) {
    const g = new Grid(18, 14, '#0d0b24');
    const rows = ['#ff4d6d', '#ff8a3d', '#ffd23f', '#7dff8a'];
    if (mode === 'idle') {
      g.centre('BRIX', 2, frame ? '#ffffff' : '#7a72a8');
      for (let i = 0; i < 6; i++) g.rect(i * 3, 9, 3, 1, i % 2 ? rows[i % 4] : dim(rows[i % 4], 0.25));
      g.rect(6, 12, 6, 1, frame ? '#3de0ff' : '#1d6f8a');
      if (frame) g.px(9, 11, '#ffffff');
      return g;
    }
    const gone = new Set(['3:1', '3:4', '2:4', '3:2']);
    if (frame === 3) gone.add('3:3');
    rows.forEach((colour, r) => {
      for (let i = 0; i < 6; i++) {
        if (gone.has(`${r}:${i}`)) continue;
        g.rect(i * 3, r + 1, 3, 1, (i + r) % 2 ? colour : dim(colour, 0.22));
      }
    });
    const ball = [[6, 10], [8, 8], [10, 6], [12, 6]][frame];
    g.px(ball[0], ball[1], '#ffffff');
    if (frame === 3) g.px(10, 4, '#fff2a6').px(9, 5, '#ffd23f').px(11, 3, '#ffd23f');
    g.rect([3, 5, 7, 10][frame], 12, 5, 1, '#3de0ff');
    g.px([3, 5, 7, 10][frame], 12, '#ffffff');
    return g;
  },

  cabinet_fighter(mode, frame) {
    const g = new Grid(18, 14, '#2a1a5e');
    g.rect(0, 4, 18, 4, '#5b2a86').rect(0, 8, 18, 3, '#c2417a').rect(0, 11, 18, 3, '#3b2a1e').rect(0, 11, 18, 1, '#8d5a34');
    const red = { S: '#f6d3b3', G: '#e63946', L: '#7a1c24' }, blue = { S: '#e0a878', G: '#3d8bff', L: '#1d3557' };
    if (mode === 'idle') {
      g.rect(0, 0, 18, 7, '#1a1040');
      g.centre('DUEL', 1, frame ? '#ffd23f' : '#8a6a2a');
      g.stamp(FIGHTER.stance, red, 3, 7).stamp(FIGHTER.stance, blue, 11, 7, { flipX: true });
      if (frame) g.px(8, 9, '#ffffff').px(9, 9, '#ffffff');
      return g;
    }
    const life = [7, 7, 5, 4][frame];
    g.rect(1, 1, 7, 1, '#ffd23f').rect(10, 1, 7, 1, '#5a1a2a').rect(10, 1, life, 1, '#ffd23f');
    g.px(8, 1, '#ffffff').px(9, 1, '#ffffff');
    g.stamp(frame === 1 || frame === 2 ? FIGHTER.punch : FIGHTER.stance, red, 4, 4);
    const struck = frame >= 2;
    g.stamp(struck ? FIGHTER.hit : FIGHTER.stance, frame === 2 ? { S: '#ffffff', G: '#bfe1ff', L: '#3d8bff' } : blue, struck ? 11 : 10, 4, { flipX: true });
    if (frame === 2) g.px(10, 5, '#fff2a6').px(9, 6, '#ffffff').px(10, 6, '#ffd23f').px(11, 6, '#fff2a6').px(10, 7, '#fff2a6');
    if (frame === 3) g.px(13, 3, '#ffd23f').px(15, 4, '#ffd23f');
    return g;
  },

  cabinet_space(mode, frame) {
    const g = new Grid(18, 14, '#05030f');
    for (let i = 0; i < 12; i++) g.px(Math.floor(hash2(i, 3, 11) * 18), Math.floor(hash2(i, 7, 12) * 14), i % 3 ? '#4a4680' : '#b8b4e8');
    const tints = ['#ff5fa2', '#3de0ff', '#7dff8a'], ship = ['.X.', 'XXX'];
    if (mode === 'idle') {
      g.centre('STAR', 2, frame ? '#3de0ff' : '#1d6f8a');
      for (let i = 0; i < 3; i++) g.stamp(ALIENS[i][frame], { X: frame ? tints[i] : dim(tints[i], 0.35) }, 2 + i * 6, 9);
      g.stamp(ship, { X: '#ffffff' }, 8, 12);
      return g;
    }
    const shift = [0, 1, 1, 2][frame];
    for (let r = 0; r < 3; r++) {
      for (let i = 0; i < 4; i++) {
        const x = 1 + i * 4 + shift, y = 1 + r * 3;
        if (r === 2 && i === 2 && frame >= 2) {
          if (frame === 2) g.px(x + 1, y, '#ffffff').px(x, y + 1, '#ffd23f').px(x + 2, y + 1, '#ffd23f').px(x + 1, y + 1, '#fff2a6').px(x + 1, y - 1, '#ffd23f').px(x + 1, y + 2, '#ff8a3d');
          continue;
        }
        g.stamp(ALIENS[r][frame % 2], { X: tints[r] }, x, y);
      }
    }
    const sx = frame === 3 ? 11 : 9;
    g.stamp(ship, { X: '#ffffff' }, sx, 12).px(sx + 1, 13, '#3de0ff');
    if (frame === 0) g.px(10, 10, '#ffd23f').px(10, 11, '#ff8a3d');
    if (frame === 1) g.px(10, 9, '#ffd23f').px(10, 10, '#ff8a3d');
    if (frame === 3) g.px(12, 10, '#ffd23f').px(12, 11, '#ff8a3d');
    return g;
  },

  cabinet_racer(mode, frame) {
    const g = new Grid(18, 14);
    sunsetRoad(g, 6, mode === 'idle' ? 0 : frame);
    if (mode === 'idle') {
      g.rect(0, 0, 18, 6, frame ? '#3a1c6e' : '#241046');
      g.centre('RACE', 0, frame ? '#ffffff' : '#9a86c8');
      g.stamp(RACE_CAR, { R: '#e63946', W: '#1d3557', K: '#0b0714' }, 7, 10);
      return g;
    }
    g.stamp(RACE_CAR, { R: '#e63946', W: '#1d3557', K: '#0b0714' }, [6, 7, 8, 7][frame], 10);
    if (frame % 2) g.px([6, 7, 8, 7][frame] + 2, 13, '#ffd23f');
    return g;
  },

  cabinet_puzzle(mode, frame) {
    const g = new Grid(18, 14, '#12102a');
    const block = (col, row, colour) => g.rect(1 + col * 2, row * 2, 2, 2, colour).px(1 + col * 2, row * 2, mix(colour, '#ffffff', 0.55));
    const shades = ['#ff4d6d', '#ffd23f', '#3de0ff', '#7dff8a', '#b28dff', '#ff8a3d'];
    if (mode === 'idle') {
      g.centre('BLOX', 1, frame ? '#ffffff' : '#7a72a8');
      for (let i = 0; i < 8; i++) {
        const colour = frame ? shades[i % 6] : dim(shades[i % 6], 0.35);
        g.rect(1 + i * 2, 12 - (i % 3 === 1 ? 2 : 0), 2, 2 + (i % 3 === 1 ? 2 : 0), colour).px(1 + i * 2, 12 - (i % 3 === 1 ? 2 : 0), mix(colour, '#ffffff', 0.5));
      }
      return g;
    }
    g.rect(0, 0, 1, 14, '#6b6780').rect(11, 0, 1, 14, '#6b6780');
    const settled = [[0, 6, 0], [1, 6, 1], [2, 6, 2], [4, 6, 3], [0, 5, 4], [1, 5, 5], [4, 5, 2]];
    if (frame < 3) {
      for (const [col, row, tint] of settled) block(col, row, frame === 2 && row === 6 ? '#ffffff' : shades[tint]);
      const top = [1, 3, 5][frame];
      block(3, top, '#ff5fa2');
      block(3, top + 1, frame === 2 ? '#ffffff' : '#ff5fa2');
    } else {
      for (const [col, row, tint] of settled) if (row === 5) block(col, 6, shades[tint]);
      block(3, 6, '#ff5fa2');
      block(1, 0, '#ffd23f');
      block(2, 0, '#ffd23f');
    }
    g.rect(13, 1, 5, 1, '#6b6780').rect(13, 6, 5, 1, '#6b6780').rect(13, 1, 1, 6, '#6b6780').rect(17, 1, 1, 6, '#6b6780');
    g.rect(14, 3, 2, 2, frame === 3 ? '#3de0ff' : '#ffd23f').rect(16, 3, 1, 2, frame === 3 ? '#3de0ff' : '#ffd23f');
    g.rect(13, 9, 2 + frame, 1, '#ffd23f').rect(13, 11, 4, 1, '#7dff8a');
    return g;
  },
};

export const CABINET_TITLES = { cabinet_retro: 'BRIX', cabinet_fighter: 'DUEL', cabinet_space: 'STAR', cabinet_racer: 'RACE', cabinet_puzzle: 'BLOX' };

/** The 18 by 14 screen of an upright cabinet for one animation frame. */
export function cabinetScreen(id, mode, frame) {
  return CABINET_SCREENS[id](mode, frame);
}

const LANE_TINTS = ['#ff5fa2', '#3de0ff', '#ffd23f', '#7dff8a'];
const LANE_ARROWS = ['left', 'down', 'up', 'right'];

/** The 36 by 16 monitor of the dance stage. */
export function danceScreen(mode, frame) {
  const g = new Grid(36, 16);
  const sky = ['#12062e', '#1a0b3a', '#240e52', '#2e126a', '#3a0ca3'];
  for (let y = 0; y < 16; y++) g.rect(0, y, 36, 1, sky[Math.min(4, y >> 2)]);
  const lane = (i) => 3 + i * 8;
  if (mode === 'idle') {
    g.centre('DANCE', 2, frame ? '#ffffff' : '#9a86c8');
    for (let i = 0; i < 4; i++) g.stamp(ARROWS[LANE_ARROWS[i]], { X: frame ? LANE_TINTS[i] : dim(LANE_TINTS[i], 0.4) }, lane(i), 9);
    return g;
  }
  const notes = [[0, 1], [2, 5], [1, 9], [3, 13], [0, 17], [2, 21]];
  for (let i = 0; i < 4; i++) {
    const struck = notes.some(([l, y]) => l === i && y - frame * 4 === 1);
    g.stamp(ARROWS[LANE_ARROWS[i]], { X: struck ? '#ffffff' : '#5a4a8a' }, lane(i), 1);
    if (struck) g.px(lane(i) - 1, 0, LANE_TINTS[i]).px(lane(i) + 5, 0, LANE_TINTS[i]).px(lane(i) - 1, 6, LANE_TINTS[i]).px(lane(i) + 5, 6, LANE_TINTS[i]);
  }
  for (const [l, y] of notes) {
    const at = y - frame * 4;
    if (at > 1 && at < 16) g.stamp(ARROWS[LANE_ARROWS[l]], { X: LANE_TINTS[l] }, lane(l), at);
  }
  g.rect(33, 2, 2, 12, '#12062e').rect(33, 14 - (4 + frame * 2), 2, 4 + frame * 2, '#7dff8a');
  return g;
}

/** The 20 by 12 monitor of the racing simulator. */
export function highwayScreen(mode, frame) {
  const g = new Grid(20, 12);
  sunsetRoad(g, 4, mode === 'idle' ? 0 : frame, { sun: false });
  if (mode === 'idle') {
    g.rect(0, 0, 20, 4, frame ? '#3a1c6e' : '#241046');
    g.px(2, 1, '#ffffff').px(16, 2, '#ffffff').px(9, 0, '#b8b4e8');
    g.rect(7, 6, 6, 1, frame ? '#ffd23f' : '#8a6a2a');
  } else {
    const rival = [[10, 5], [11, 6], [12, 7], [11, 6]][frame];
    g.rect(rival[0], rival[1], 3, 2, '#3d8bff').px(rival[0] + 1, rival[1], '#bfe1ff');
  }
  g.rect(5, 11, 10, 1, '#e63946').rect(7, 10, 6, 1, '#ff6b78');
  return g;
}

/** The 18 by 16 backbox art of the pinball machine. */
export function backboxArt(mode, frame) {
  const g = new Grid(18, 16, '#0d0b2e');
  for (let i = 0; i < 16; i++) g.px(Math.floor(hash2(i, 5, 31) * 18), Math.floor(hash2(i, 9, 32) * 16), (i + frame) % 4 ? '#5a54a0' : '#ffffff');
  g.disc(6, 7, 4, '#ff8a3d').disc(5, 6, 2, '#ffb347').rect(4, 9, 4, 1, '#c2581a');
  g.px(0, 10, '#fff2a6').px(1, 9, '#fff2a6').px(10, 5, '#fff2a6').px(11, 4, '#fff2a6').px(12, 4, '#fff2a6');
  const rocket = ['..W..', '.WRW.', '.WCW.', 'RWWWR', '.F.F.'];
  const lift = mode === 'idle' ? frame : frame % 2;
  g.stamp(rocket, { W: '#ffffff', R: '#ff4d6d', C: '#3de0ff', F: lift ? '#ffd23f' : '#ff8a3d' }, 12, 8 - lift);
  if (mode === 'active') g.px(14, 13 - lift, frame % 2 ? '#ff8a3d' : '#ffd23f');
  return g;
}

/** A pattern of two colours for a textured top or wall. */
function texture(w, h, fn) {
  const g = new Grid(w, h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) g.cells[y][x] = fn(x, y);
  return g;
}

const WHEEL_TURNED = ['..LLLLL..', '.RK...KL.', 'LK.....KL', 'KSS.....K', 'K..SHS..K', 'K....SSSK', 'KK..S..KK', '.KK.S.KK.', '..KKKKK..'];
export const WHEEL = [
  ['..LLRLL..', '.LK...KL.', 'LK.....KL', 'K.......K', 'KSSSHSSSK', 'K...S...K', 'KK..S..KK', '.KK.S.KK.', '..KKKKK..'],
  WHEEL_TURNED,
  WHEEL_TURNED.map((row) => [...row].reverse().join('')),
];

/** An 11 by 13 wire octahedron for the pod's hologram, turned by `turn` sixteenths of a circle. */
export function hologram(turn, cyan, pink) {
  const g = new Grid(11, 13);
  const ring = [0, 1, 2, 3].map((k) => {
    const angle = (turn / 16 + k / 4) * Math.PI * 2;
    return [Math.round(5 + 4.6 * Math.cos(angle)), Math.round(6 + 1.4 * Math.sin(angle))];
  });
  ring.forEach(([x, y], k) => {
    const [nx, ny] = ring[(k + 1) % 4];
    g.line(x, y, nx, ny, pink).line(5, 0, x, y, cyan).line(5, 12, x, y, cyan);
  });
  return g.px(5, 0, '#ffffff').px(5, 12, '#ffffff');
}

/** The 22 by 36 lane of the skee-ball machine: gutters, planks and the foul line. */
export function skeeLane() {
  return texture(22, 36, (u, v) => {
    if (u < 3 || u >= 19) return u === 2 || u === 19 ? '#1a1026' : v % 6 === 0 ? '#4a3a78' : '#3a2a5e';
    if (v === 30) return '#e63946';
    if (u === 8 || u === 13) return '#b07a34';
    if (hash2(u, v >> 1, 5) < 0.16) return '#c98f44';
    return u === 5 || u === 16 ? '#f0c880' : '#e0a85a';
  });
}

/** The 24 by 26 target board: three rings worth 10, 50 and 100, lit from the outside in. */
export function skeeBoard(mode, frame) {
  const g = new Grid(24, 26, '#2a0a5e');
  for (let i = 0; i < 36; i++) g.px(Math.floor(hash2(i, 1, 51) * 24), Math.floor(hash2(i, 2, 52) * 26), '#3d1a80');
  const hot = mode === 'active' ? frame - 1 : -1;
  [[11, '#3de0ff'], [7.2, '#ffd23f'], [3.8, '#ff5fa2']].forEach(([r, colour], i) => {
    const shade = hot === i ? mix(colour, '#ffffff', 0.55) : mode === 'idle' && frame === 1 ? colour : dim(colour, 0.45);
    g.ring(12, 14, r, 2, shade);
    if (hot === i) g.ring(12, 14, r - 2, 1, dim(colour, 0.2));
  });
  g.disc(12, 14, 1.7, NIGHT);
  for (const x of [3, 21]) g.disc(x, 3, 2, '#ffd23f').disc(x, 3, 1.2, NIGHT);
  return g;
}

/** The 58 by 24 rink of the air-hockey table. */
export function rink(bright) {
  const neon = bright ? ['#3de0ff', '#e8fdff'] : ['#1d9fc4', '#9ff3ff'];
  return texture(58, 24, (u, v) => {
    const edge = u < 2 || u >= 56 || v < 2 || v >= 22;
    if (edge && (u < 2 || u >= 56) && v >= 8 && v < 16) return NIGHT;
    if (edge) return u === 0 || u === 57 || v === 0 || v === 23 ? neon[0] : neon[1];
    const spot = Math.hypot(u + 0.5 - 29, v + 0.5 - 12);
    if (spot < 1.3) return '#e63946';
    if (u === 28 || u === 29 || Math.abs(spot - 5.5) < 0.6) return '#3d8bff';
    for (const goal of [2, 56]) if (Math.abs(Math.hypot(u + 0.5 - goal, v + 0.5 - 12) - 5.5) < 0.6) return '#ff8ab0';
    if ((u - v * 2 + 96) % 24 < 2) return '#ffffff';
    return u % 4 === 0 && v % 4 === 0 ? '#c4dcea' : '#e6f4fc';
  });
}

/** The 22 by 52 court of the basketball machine. */
export function court() {
  return texture(22, 52, (u, v) => {
    if (v >= 48) return u % 4 === 0 ? '#15101f' : '#2b2140';
    if (u === 1 || u === 20) return '#ffffff';
    if (u > 4 && u < 17 && v <= 22) {
      if (v === 22 || u === 5 || u === 16) return '#ffffff';
      return v % 6 === 5 ? '#b8501a' : '#d96f2a';
    }
    if (u % 5 === 3) return '#c98a4a';
    return hash2(u, v >> 2, 9) < 0.15 ? '#d99c5c' : '#e8b06a';
  });
}

/** The 20 by 50 playfield of the pinball machine. */
export function playfield(mode, frame) {
  const active = mode === 'active', wood = '#8d5a34';
  const g = new Grid(20, 50, '#1b2470');
  for (let i = 0; i < 46; i++) g.px(1 + Math.floor(hash2(i, 1, 61) * 15), 1 + Math.floor(hash2(i, 2, 62) * 47), i % 5 ? '#2c3a9c' : '#6f7fe0');
  g.rect(17, 1, 2, 48, '#141a52').rect(16, 8, 1, 41, CHROME.M);
  g.rect(0, 0, 20, 1, wood).rect(0, 0, 1, 50, wood).rect(19, 0, 1, 50, wood).rect(0, 49, 20, 1, wood);
  [2, 6, 10, 14].forEach((u, i) => g.rect(u, 3, 2, 3, (active ? (i + frame) % 2 === 0 : frame === 1) ? '#ffd23f' : '#6b5a1e'));
  for (const u of [4, 8, 12]) g.rect(u, 2, 1, 5, '#ffffff');
  const hit = active ? frame - 1 : -1;
  [[5, 14, '#ff4d6d'], [12, 14, '#ffd23f'], [8.5, 22, '#3de0ff']].forEach(([cx, cy, colour], i) => {
    g.disc(cx, cy, 3, hit === i ? '#ffffff' : INKY).disc(cx, cy, 2.2, hit === i ? mix(colour, '#ffffff', 0.35) : dim(colour, 0.25)).disc(cx, cy, 0.9, '#ffffff');
  });
  for (const [u, v, colour] of [[4, 28, '#ff5fa2'], [8, 30, '#7dff8a'], [12, 28, '#ff5fa2'], [8, 34, '#ffd23f']]) g.px(u, v, active && (u + frame) % 2 ? mix(colour, '#ffffff', 0.5) : dim(colour, 0.3));
  for (let j = 0; j < 6; j++) g.rect(2, 35 + j, 1 + (j >> 1), 1, '#7dff8a').rect(15 - (j >> 1) - 1, 35 + j, 1 + (j >> 1), 1, '#7dff8a');
  const flip = active && frame === 0 ? -1 : 1;
  for (const [x, dy] of [[4, 0], [5, 0], [6, flip], [7, flip]]) g.px(x, 43 + dy, x === 4 ? '#ff4d6d' : '#ffffff').px(15 - x, 43 + dy, x === 4 ? '#ff4d6d' : '#ffffff');
  g.rect(7, 47, 2, 2, NIGHT);
  const [bx, by] = active ? [[8, 39], [6, 17], [11, 17], [9, 25]][frame] : [17, 44];
  g.rect(bx, by, 2, 2, '#e9ecf2').px(bx, by, '#ffffff').px(bx + 1, by + 1, '#9aa3b5');
  return g;
}

/** The 12 by 40 front of a dance-stage speaker tower. `thump` is 0 for rest, 1 for the woofer, 2 for the mid cone. */
export function speakerFace(thump, lamp) {
  const g = texture(12, 40, (u, v) => ((u + v) % 2 ? '#2b2140' : '#3a3058'));
  const cone = (cy, r, kick) => {
    g.disc(6, cy, r, kick ? '#ff5fa2' : NIGHT).disc(6, cy, r - 1, '#2e2748');
    for (let j = Math.floor(cy - r); j <= cy + r; j++) for (let i = 0; i < 12; i++) if (Math.hypot(i + 0.5 - 6, j + 0.5 - cy) < r - 1 && (i + j) % 2) g.px(i, j, kick ? '#7a6cb0' : '#4a4170');
    g.disc(6, cy, kick ? 2 : 1.4, kick ? '#f4f6fa' : '#8d99ae');
  };
  cone(29, 5.2, thump === 1);
  cone(16, 3.8, thump === 2);
  g.disc(6, 7, 1.6, '#c9ced6').px(5, 6, '#ffffff');
  g.rect(2, 2, 8, 1, NIGHT).rect(2, 2, 2, 1, lamp ? '#7dff8a' : '#2f8f4a').rect(5, 2, 2, 1, lamp ? '#ffd23f' : '#8a6a2a').rect(8, 2, 2, 1, thump ? '#ff4d6d' : '#7a1c24');
  return g;
}

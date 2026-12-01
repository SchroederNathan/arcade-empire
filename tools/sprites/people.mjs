// Customers and staff for art-src/people/. Every frame is 16 by 30 with the feet on row 28.
// An unmirrored figure faces screen left: `facing` 0 is the front view and 1 is the back view.
import { Canvas, mix } from './canvas.mjs';

const OUTLINE = '#1a1026';
const WIDTH = 16, HEIGHT = 30, FEET = 28;
const dark = (colour, t = 0.26) => mix(colour, '#1a1026', t);
const light = (colour, t = 0.3) => mix(colour, '#ffffff', t);

const SKIN = ['#f6d3b3', '#e0a878', '#b9774d', '#7a4a2c'];
const STEEL = '#c9ced6';

const CUSTOMERS = [
  { skin: 0, hair: '#6b3e1e', style: 'short', outfit: 'tee', top: '#e63946', print: '#ffffff', pants: '#2b3a67', shoes: '#f1f1f1' },
  { skin: 2, hair: '#1f1410', style: 'afro', outfit: 'jacket', top: '#3a86ff', inner: '#ffd23f', pants: '#2b2d42', shoes: '#ff5fa2' },
  { skin: 1, hair: '#d9a441', style: 'long', outfit: 'tee', top: '#7dff8a', print: '#1d7a46', pants: '#5b3a8a', shoes: '#ffffff' },
  { skin: 3, hair: '#1f1410', style: 'buzz', outfit: 'jacket', top: '#ff8a3d', inner: '#ffffff', pants: '#1d3557', shoes: '#ffd23f' },
  { skin: 0, hair: '#c9302c', style: 'ponytail', outfit: 'tee', top: '#b28dff', print: '#ffd23f', pants: '#2b2d42', shoes: '#3de0ff' },
  { skin: 1, hair: '#2b1b12', style: 'spiky', outfit: 'jacket', top: '#2a9d8f', inner: '#ff5fa2', pants: '#3b3050', shoes: '#f1f1f1' },
  { skin: 0, hair: '#6b3e1e', style: 'short', outfit: 'tee', top: '#ffd23f', print: '#e63946', pants: '#3a6ea5', shoes: '#e63946', kid: true, cap: '#e63946', pack: '#3de0ff' },
  { skin: 2, hair: '#1f1410', style: 'short', outfit: 'tee', top: '#ff5fa2', print: '#ffffff', pants: '#2b3a67', shoes: '#7dff8a', kid: true, cap: '#3a86ff', pack: '#ffd23f' },
  { skin: 1, hair: '#2b1b12', style: 'short', outfit: 'hoodie', top: '#3b3050', pants: '#2b2d42', shoes: '#f1f1f1', phones: '#3de0ff' },
  { skin: 3, hair: '#1f1410', style: 'bob', outfit: 'hoodie', top: '#5a2cba', pants: '#1d3557', shoes: '#ffd23f', phones: '#ff4fd8' },
  { skin: 0, hair: '#d9a441', style: 'short', outfit: 'gold', top: '#ffd23f', inner: '#ffffff', pants: '#2b2140', shoes: '#ffffff', shades: true },
  { skin: 2, hair: '#1f1410', style: 'bob', outfit: 'gold', top: '#ffd23f', inner: '#ffffff', pants: '#3a1c5a', shoes: '#ffffff', shades: true },
];

const STAFF = {
  technician: { skin: 1, hair: '#2b1b12', style: 'short', outfit: 'overalls', top: '#f77f00', inner: '#fff3c4', pants: '#f77f00', shoes: '#3b2a1e', cap: '#ffd23f', prop: 'wrench' },
  host: { skin: 0, hair: '#c9302c', style: 'bob', outfit: 'vest', top: '#7dff5a', inner: '#2b2d42', pants: '#2b2d42', shoes: '#f1f1f1', headset: true, prop: 'wave' },
  cashier: { skin: 2, hair: '#1f1410', style: 'ponytail', outfit: 'apron', top: '#ff4fa2', inner: '#ffffff', pants: '#2b2140', shoes: '#f1f1f1', visor: true, prop: 'counter' },
  cleaner: { skin: 3, hair: '#1f1410', style: 'buzz', outfit: 'uniform', top: '#2a9d8f', pants: '#1d6b62', shoes: '#2b2140', prop: 'broom' },
  manager: { skin: 0, hair: '#6b3e1e', style: 'short', outfit: 'blazer', top: '#1d3557', inner: '#ffffff', pants: '#16233f', shoes: '#2b1b12', prop: 'clipboard' },
};

const LIFTS = { 0: [0, 2], 1: [0, 1], 2: [2, 0], 3: [1, 0] };
const LONG_SLEEVES = new Set(['jacket', 'hoodie', 'gold', 'uniform', 'blazer']);

function drawLegs(c, look, back, step, legTop) {
  const lifts = LIFTS[step] ?? [0, 0];
  const forward = step === 0 ? 0 : step === 2 ? 1 : -1;
  c.rect(4, legTop, 8, 2, look.pants);
  c.rect(4, legTop, 8, 1, dark(look.pants, 0.16));
  [4, 9].forEach((x, leg) => {
    const lift = lifts[leg], bottom = FEET - lift, behind = lift === 2;
    const cloth = behind ? dark(look.pants, 0.24) : look.pants, shoe = behind ? dark(look.shoes, 0.24) : look.shoes;
    c.rect(x, legTop + 2, 3, bottom - 1 - (legTop + 2), cloth);
    c.rect(leg ? x : x + 2, legTop + 2, 1, bottom - 1 - (legTop + 2), dark(cloth, 0.2));
    c.rect(x, bottom - 1, 3, 2, shoe);
    c.rect(x, bottom, 3, 1, dark(shoe, 0.22));
    if (!back) c.set(x, bottom - 1, light(shoe));
    if (leg === forward && !back) c.set(x - 1, bottom, dark(shoe, 0.22));
  });
}

function drawTorso(c, look, back, t, rows, legTop) {
  const { outfit, top, inner } = look;
  const base = outfit === 'overalls' || outfit === 'vest' || outfit === 'apron' ? inner : top;
  c.rect(4, t, 8, rows, base);
  if (outfit === 'tee') {
    c.rect(6, t, 4, 1, back ? dark(top, 0.14) : SKIN[look.skin]);
    if (!back) c.rect(6, t + 3, 3, 2, look.print);
    else c.rect(5, t + 2, 6, 1, light(top, 0.16));
  }
  if (outfit === 'jacket') {
    if (back) {
      c.rect(5, t, 6, 1, dark(top, 0.2));
      c.rect(5, t + 3, 6, 1, light(top, 0.22));
    } else {
      c.rect(7, t, 2, rows, inner);
      c.set(6, t, light(top, 0.35));
      c.set(9, t, light(top, 0.35));
      c.rect(4, t + rows - 2, 3, 1, dark(top, 0.18));
      c.rect(9, t + rows - 2, 3, 1, dark(top, 0.18));
    }
  }
  if (outfit === 'hoodie') {
    if (back) c.rect(5, t, 6, 3, dark(top, 0.2));
    else {
      c.rect(5, t, 6, 1, dark(top, 0.2));
      c.set(7, t + 1, '#ffffff');
      c.set(8, t + 2, '#ffffff');
      c.rect(5, t + 5, 6, 2, dark(top, 0.22));
      c.rect(5, t + 5, 6, 1, light(top, 0.14));
    }
  }
  if (outfit === 'gold') {
    c.rect(4, t + 1, 1, 3, light(top, 0.55));
    c.set(10, t + 5, light(top, 0.55));
    if (back) c.rect(5, t, 6, 1, '#2b2140');
    else {
      c.rect(7, t, 2, 3, inner);
      for (const [x, y] of [[6, 0], [9, 0], [6, 1], [9, 1], [6, 2], [9, 2], [7, 3], [8, 3]]) c.set(x, t + y, '#2b2140');
      c.set(7, t + 5, '#b8860b');
    }
  }
  if (outfit === 'overalls') {
    c.rect(4, t + 3, 8, rows - 3, top);
    if (back) {
      for (let i = 0; i < 3; i++) {
        c.set(5 + i, t + i, top);
        c.set(10 - i, t + i, top);
      }
    } else {
      c.rect(5, t + 2, 6, 1, top);
      c.rect(5, t, 1, 2, top);
      c.rect(10, t, 1, 2, top);
      c.rect(7, t + 4, 2, 1, dark(top, 0.3));
      c.set(5, t + 2, '#ffd23f');
      c.set(10, t + 2, '#ffd23f');
    }
  }
  if (outfit === 'vest') {
    if (back) c.rect(4, t, 8, rows, top);
    else {
      c.rect(4, t, 3, rows, top);
      c.rect(9, t, 3, rows, top);
    }
    c.rect(4, t + 4, back ? 8 : 3, 1, '#f4fff0');
    if (!back) c.rect(9, t + 4, 3, 1, '#f4fff0');
  }
  if (outfit === 'apron') {
    if (back) {
      c.rect(4, t + 4, 8, 1, top);
      c.rect(7, t + 5, 2, 2, top);
      c.rect(6, t, 1, 2, top);
      c.rect(9, t, 1, 2, top);
    } else {
      c.rect(5, t + 2, 6, rows - 2, top);
      c.rect(5, legTop, 6, 3, top);
      c.rect(6, t, 1, 2, top);
      c.rect(9, t, 1, 2, top);
      c.rect(6, t + 5, 4, 1, dark(top, 0.25));
      c.rect(5, legTop + 2, 6, 1, dark(top, 0.25));
    }
  }
  if (outfit === 'uniform') {
    c.rect(4, t + rows - 2, 8, 1, dark(top, 0.34));
    c.rect(6, t, 4, 1, light(top, 0.4));
    if (!back) {
      c.set(9, t + 2, '#ffffff');
      c.rect(7, t + 1, 1, rows - 3, dark(top, 0.16));
    }
  }
  if (outfit === 'blazer') {
    if (back) {
      c.rect(5, t, 6, 1, light(top, 0.2));
      c.rect(7, t + 5, 1, rows - 5, dark(top, 0.3));
    } else {
      c.rect(7, t, 2, 4, inner);
      c.rect(7, t + 1, 2, 3, '#e63946');
      c.set(8, t + 1, '#b82242');
      c.set(6, t, light(top, 0.3));
      c.set(9, t, light(top, 0.3));
      c.set(6, t + 5, '#ffd23f');
    }
  }
  if (look.pack) {
    if (back) {
      c.rect(5, t + 1, 6, rows - 2, look.pack);
      c.rect(5, t + 1, 6, 1, light(look.pack, 0.4));
      c.rect(6, t + 4, 4, 2, dark(look.pack, 0.2));
      c.rect(5, t + rows - 2, 6, 1, dark(look.pack, 0.3));
    } else {
      c.rect(5, t, 1, 4, dark(look.pack, 0.1));
      c.rect(10, t, 1, 4, dark(look.pack, 0.1));
    }
  }
  const shade = (x, y) => c.set(x, y, dark(c.get(x, y), 0.2));
  for (let y = t; y < t + rows; y++) shade(11, y);
  for (let x = 4; x < 11; x++) shade(x, t + rows - 1);
}

function drawArm(c, look, x, t, length, sleeveColour) {
  const skin = SKIN[look.skin];
  const sleeves = LONG_SLEEVES.has(look.outfit) ? length - 1 : 3;
  for (let i = 0; i < length; i++) c.set(x, t + i, i < sleeves ? sleeveColour : skin);
  if (x > 8) for (let i = 0; i < sleeves; i++) c.set(x, t + i, dark(sleeveColour, 0.18));
}

function drawHead(c, look, back, top) {
  const skin = SKIN[look.skin], { hair, style } = look;
  const sheen = light(hair, 0.28);
  if (back) {
    c.rect(5, top + 7, 6, 2, dark(skin, 0.12));
    c.rect(5, top, 6, 1, hair);
    c.rect(4, top + 1, 8, style === 'buzz' ? 5 : 6, hair);
    c.rect(5, top + 1, 4, 1, sheen);
    if (style === 'long') c.rect(4, top + 6, 8, 5, hair);
    if (style === 'bob') c.rect(4, top + 6, 8, 2, hair);
    if (style === 'afro') {
      c.rect(4, top, 8, 1, hair);
      c.rect(3, top + 1, 10, 5, hair);
      c.rect(5, top + 1, 4, 1, sheen);
    }
    if (style === 'spiky') for (const x of [6, 8, 10]) c.set(x, top, [0, 0, 0, 0]);
    if (style === 'ponytail') {
      c.rect(7, top + 5, 2, 6, hair);
      c.rect(7, top + 5, 2, 1, '#ff5fa2');
    }
  } else {
    c.rect(4, top + 3, 8, 5, skin);
    c.rect(5, top + 8, 6, 1, dark(skin, 0.14));
    c.rect(5, top, 6, 1, hair);
    c.rect(4, top + 1, 8, 2, hair);
    c.rect(5, top + 1, 3, 1, sheen);
    c.rect(10, top + 3, 2, 2, hair);
    c.set(10, top + 5, dark(skin, 0.16));
    c.set(11, top + 5, hair);
    c.rect(10, top + 6, 2, 2, dark(skin, 0.1));
    if (style === 'long') {
      c.rect(10, top + 3, 2, 8, hair);
      c.set(4, top + 3, hair);
    }
    if (style === 'bob') {
      c.rect(10, top + 3, 2, 5, hair);
      c.rect(4, top + 3, 3, 1, hair);
    }
    if (style === 'afro') {
      c.rect(4, top, 8, 1, hair);
      c.rect(3, top + 1, 10, 3, hair);
      c.rect(10, top + 4, 3, 2, hair);
      c.rect(5, top + 1, 3, 1, sheen);
    }
    if (style === 'buzz') c.rect(4, top + 2, 6, 1, skin);
    if (style === 'spiky') {
      for (const x of [6, 8, 10]) c.set(x, top, [0, 0, 0, 0]);
      c.set(4, top + 3, hair);
      c.set(6, top + 3, hair);
    }
    if (style === 'ponytail') {
      c.rect(12, top + 2, 1, 4, hair);
      c.set(12, top + 2, '#ff5fa2');
    }
    if (look.shades) {
      c.rect(4, top + 5, 6, 1, '#1a1026');
      c.set(5, top + 5, '#5a5a7a');
    } else {
      c.rect(5, top + 5, 1, 2, '#1a1026');
      c.rect(8, top + 5, 1, 2, '#1a1026');
    }
    c.set(6, top + 7, dark(skin, 0.22));
  }
  if (look.cap) {
    c.rect(5, top, 6, 1, look.cap);
    c.rect(4, top + 1, 8, 2, look.cap);
    c.rect(5, top + 1, 3, 1, light(look.cap, 0.4));
    if (back) c.rect(7, top + 2, 2, 1, dark(look.cap, 0.3));
    else c.rect(2, top + 3, 6, 1, dark(look.cap, 0.22));
  }
  if (look.visor) {
    c.rect(4, top + 2, 8, 1, '#e6e6f0');
    if (!back) c.rect(2, top + 3, 6, 1, '#ffffff');
  }
  if (look.phones) {
    c.rect(5, top, 6, 1, '#2b2d42');
    c.set(4, top + 1, '#2b2d42');
    c.set(11, top + 1, '#2b2d42');
    c.rect(3, top + 3, 1, 4, look.phones);
    c.rect(12, top + 3, 1, 4, dark(look.phones, 0.18));
    c.set(3, top + 3, light(look.phones, 0.5));
    if (!back) c.rect(11, top + 3, 1, 4, look.phones);
  }
  if (look.headset) {
    c.rect(6, top, 4, 1, '#2b2d42');
    c.rect(back ? 4 : 11, top + 4, 1, 2, '#2b2d42');
    if (!back) {
      c.set(10, top + 7, '#2b2d42');
      c.set(9, top + 7, '#2b2d42');
      c.set(8, top + 7, '#7dff5a');
    }
  }
}

function drawProp(c, look, back, t, work, bob) {
  const skin = SKIN[look.skin], sleeve = look.outfit === 'overalls' ? look.inner : look.top;
  if (look.prop === 'wrench') {
    if (work === null) {
      c.rect(13, t + 5, 1, 4, STEEL);
      c.rect(12, t + 9, 3, 1, STEEL);
      c.set(12, t + 10, STEEL);
      c.set(14, t + 10, dark(STEEL, 0.25));
    } else if (work === 0) {
      c.rect(12, t, 1, 2, sleeve);
      c.set(13, t - 1, skin);
      c.rect(13, t - 5, 1, 4, STEEL);
      c.rect(12, t - 6, 3, 1, STEEL);
      c.set(12, t - 7, light(STEEL, 0.5));
      c.set(14, t - 7, STEEL);
    } else {
      c.rect(12, t + 1, 1, 2, sleeve);
      c.set(11, t + 3, skin);
      c.line(10, t + 3, 7, t + 5, STEEL);
      c.rect(5, t + 5, 2, 1, STEEL);
      c.set(5, t + 6, STEEL);
      c.set(5, t + 4, light(STEEL, 0.5));
      c.set(4, t + 3, '#fff3a8');
      c.set(3, t + 6, '#fff3a8');
    }
  }
  if (look.prop === 'wave' && work !== null) {
    c.rect(12, t - 1, 1, 3, look.inner);
    c.rect(13, t - 3, 1, 2, look.inner);
    c.set(13 + work, t - 4, skin);
    c.set(13 + work, t - 5, skin);
    if (work) c.set(13, t - 4, look.inner);
  }
  if (look.prop === 'counter' && work !== null && !back) {
    const reach = work ? 1 : 0;
    c.set(4, t + 4, look.inner);
    c.set(5 + reach, t + 5, skin);
    c.set(11, t + 4, dark(look.inner, 0.18));
    c.set(10 - reach, t + 5 - reach, skin);
  }
  if (look.prop === 'broom') {
    const wood = '#b9783f', straw = '#ffd23f';
    const head = (x) => {
      c.rect(x, FEET - 2, 3, 3, straw);
      c.rect(x, FEET - 2, 3, 1, '#e63946');
      c.rect(x, FEET, 3, 1, dark(straw, 0.25));
    };
    if (work === null) {
      c.rect(2, t - 2 - bob, 1, FEET - 2 - (t - 2 - bob), wood);
      head(1);
    } else if (work === 0) {
      c.line(3, t + 3, 2, FEET - 3, wood);
      head(1);
    } else {
      c.line(3, t + 3, 7, FEET - 3, wood);
      head(6);
      c.set(10, FEET, '#cfc4ea');
      c.set(11, FEET - 1, '#cfc4ea');
    }
  }
  if (look.prop === 'clipboard') {
    const board = '#c98b52', paper = '#ffffff';
    if (work === null) {
      c.rect(1, t + 4, 3, 5, board);
      c.rect(2, t + 5, 1, 3, paper);
      c.set(2, t + 4, STEEL);
    } else if (!back) {
      c.rect(4, t + 2, 5, 6, board);
      c.rect(5, t + 3, 3, 4, paper);
      c.rect(5, t + 4, 2, 1, '#8f80b8');
      c.set(6, t + 2, STEEL);
      c.rect(5, t + 5 + work, 2 + work, 1, '#8f80b8');
      c.set(9, t + 4 + work * 2, skin);
      c.set(10, t + 3 + work * 2, look.top);
    } else {
      c.set(3, t + 3, look.top);
      c.set(12, t + 3 + work, look.top);
    }
  }
}

/** Draws one frame. `step` is a walk frame from 0 to 3 and `work` is a work frame, or `null`. */
export function drawPerson(look, facing, { step = null, work = null } = {}) {
  const c = new Canvas(WIDTH, HEIGHT), back = facing === 1;
  const bob = step === 0 || step === 2 ? 1 : 0, small = look.kid ? 1 : 0;
  const top = 1 + small * 2 + bob, t = top + 9, rows = 9 - small, legTop = t + rows;
  drawLegs(c, look, back, step, legTop);
  drawTorso(c, look, back, t, rows, legTop);
  const sleeve = ['overalls', 'vest', 'apron'].includes(look.outfit) ? look.inner : look.top;
  const swing = step === 0 ? [-1, 1] : step === 2 ? [1, -1] : [0, 0];
  const busy = work !== null && ['wrench', 'wave'].includes(look.prop);
  drawArm(c, look, 3, t, 7 + swing[0], sleeve);
  if (!busy) drawArm(c, look, 12, t, 7 + swing[1], sleeve);
  drawHead(c, look, back, top);
  drawProp(c, look, back, t, work, bob);
  c.outerOutline(OUTLINE, { selout: true });
  return c;
}

export function generatePeople(write) {
  const emit = (name, look, withWork) => {
    for (const facing of [0, 1]) {
      write(`people/${name}/idle.${facing}.0`, drawPerson(look, facing));
      for (const step of [0, 1, 2, 3]) write(`people/${name}/walk.${facing}.${step}`, drawPerson(look, facing, { step }));
      if (withWork) for (const work of [0, 1]) write(`people/${name}/work.${facing}.${work}`, drawPerson(look, facing, { work }));
    }
  };
  CUSTOMERS.forEach((look, i) => emit(`customer_${String(i).padStart(2, '0')}`, look, false));
  for (const [name, look] of Object.entries(STAFF)) emit(name, look, true);
}

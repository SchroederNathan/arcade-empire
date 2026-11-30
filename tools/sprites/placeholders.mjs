#!/usr/bin/env bun
// Writes the placeholder sprites to art-src/. Each file name is the sprite's atlas name.
// Final art replaces these files one for one; rerun `bun tools/sprites/pack.mjs` afterwards.
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { encodePng } from './png.mjs';
import { SHAPES, renderFloor, renderFx, renderPerson, renderShape, renderTileMark } from './shapes.mjs';

const ITEMS = {
  'machines/cabinet_retro': ['cabinet', { body: '#7b2ff7', trim: '#2b2140', screen: '#3de0ff', marquee: '#ffd23f' }],
  'machines/cabinet_fighter': ['cabinet', { body: '#e63946', trim: '#2b2140', screen: '#ffb703', marquee: '#ffffff' }],
  'machines/cabinet_space': ['cabinet', { body: '#1d3557', trim: '#0b0714', screen: '#b28dff', marquee: '#3de0ff' }],
  'machines/cabinet_racer': ['cabinet', { body: '#ff8a3d', trim: '#2b2140', screen: '#7dff8a', marquee: '#ff4d6d' }],
  'machines/cabinet_puzzle': ['cabinet', { body: '#2a9d8f', trim: '#12343b', screen: '#ffd23f', marquee: '#ff8ad4' }],
  'machines/claw_plush': ['claw', { body: '#ff5fa2', trim: '#ffd23f', prize: '#ffd6ec' }],
  'machines/claw_dino': ['claw', { body: '#3fa34d', trim: '#ffd23f', prize: '#b7e4c7' }],
  'machines/claw_cat': ['claw', { body: '#3d8bff', trim: '#ffffff', prize: '#ffe8a3' }],
  'machines/skee_ball': ['lane', { body: '#b5179e', trim: '#3a0ca3', lane: '#ffd23f' }],
  'machines/air_hockey': ['table', { body: '#3a86ff', trim: '#ff4d6d', surface: '#e8f8ff' }],
  'machines/racing_sim': ['seat', { body: '#2b2d42', trim: '#e63946', screen: '#3de0ff' }],
  'machines/basketball': ['hoops', { body: '#f77f00', trim: '#2b2140', net: '#8d99ae' }],
  'machines/dance_stage': ['stage', { body: '#240046', trim: '#7b2ff7', screen: '#ff5fa2' }],
  'food/vending_soda': ['vending', { body: '#e63946', trim: '#ffffff', screen: '#bfe9ff' }],
  'food/vending_snack': ['vending', { body: '#ffb703', trim: '#2b2140', screen: '#fff3c4' }],
  'food/counter_snack': ['counter', { body: '#ffffff', trim: '#e63946', sign: '#ff4d6d' }],
  'food/counter_pizza': ['counter', { body: '#fff3c4', trim: '#2a9d8f', sign: '#f77f00' }],
  'food/dining_table': ['dining', { body: '#e9c46a', trim: '#e63946' }],
  'services/prize_counter': ['counter', { body: '#ffd6ec', trim: '#7b2ff7', sign: '#ffd23f' }],
  'services/restroom': ['stall', { body: '#bcd4e6', trim: '#3d8bff', sign: '#ffffff' }],
  'services/bench': ['bench', { body: '#8d5a34', trim: '#5b3a1e' }],
  'decor/plant_palm': ['plant', { body: '#3fa34d', trim: '#c97b4a' }],
  'decor/plant_fern': ['plant', { body: '#2a9d8f', trim: '#ffffff' }],
  'decor/neon_sign': ['sign', { body: '#2b2140', trim: '#3a0ca3', screen: '#ff5fa2' }],
  'decor/arcade_sign': ['sign', { body: '#2b2140', trim: '#0b0714', screen: '#3de0ff' }],
  'decor/plush_statue': ['statue', { body: '#ffb3d9', trim: '#ffd23f' }],
  'decor/robot_statue': ['statue', { body: '#8d99ae', trim: '#2b2d42' }],
  'decor/floor_lamp': ['lamp', { body: '#2b2140', screen: '#ffd23f' }],
  'decor/lava_lamp': ['lamp', { body: '#3a0ca3', screen: '#ff5fa2' }],
  'decor/plush_shelf': ['shelf', { body: '#8d5a34', trim: '#5b3a1e' }],
};
const ANIMATED = new Set(['cabinet', 'claw', 'lane', 'table', 'seat', 'hoops', 'stage', 'vending', 'counter', 'sign']);

const WALLS = {
  'walls/brick': { body: '#5a3d8a', trim: '#ff5fa2' },
  'walls/neon': { body: '#1b1035', trim: '#3de0ff' },
  'walls/wood': { body: '#8d5a34', trim: '#ffd23f' },
};
const WALL_PARTS = { back_n: ['wallBackN', false], back_w: ['wallBackW', false], door_n: ['wallBackN', true], door_w: ['wallBackW', true], curb_s: ['curbS', false], curb_e: ['curbE', false], gate_s: ['curbS', true], gate_e: ['curbE', true] };

const FLOORS = {
  'floors/checker_purple': ['checker', { a: '#4a2d7a', b: '#3a2262' }],
  'floors/checker_mint': ['checker', { a: '#bfe9d9', b: '#f1faee' }],
  'floors/carpet_galaxy': ['speckle', { a: '#2a1a4a', b: '#ff5fa2', c: '#3de0ff' }],
  'floors/carpet_confetti': ['speckle', { a: '#7b2ff7', b: '#ffd23f', c: '#7dff8a' }],
  'floors/wood_warm': ['planks', { a: '#c98b52', b: '#b87a44' }],
  'floors/marble': ['plain', { a: '#e9ecf2', b: '#c9ced6' }],
  'ground/grass': ['speckle', { a: '#2f6b3a', b: '#3a7d46', c: '#28592f' }],
  'ground/lot': ['plain', { a: '#565267', b: '#6b6780' }],
  'ground/pavement': ['checker', { a: '#7a7690', b: '#726e88' }],
};

const MARKS = {
  'ui/tile_ok': ['#7dff8a', '#7dff8a60'],
  'ui/tile_bad': ['#ff4d6d', '#ff4d6d60'],
  'ui/tile_select': ['#ffd23f', '#00000000'],
  'ui/tile_buy': ['#3de0ff', '#3de0ff40'],
  'ui/tile_use': ['#ffffff', '#ffffff30'],
};

const FX = {
  'fx/coin': [
    [
      '................',
      '.....oooooo.....',
      '...ooYYYYYYoo...',
      '..oYYLLLLLLYYo..',
      '..oYLooYYooLYo..',
      '.oYLoYYWWYYoLYo.',
      '.oYLoYYWWYYoLYo.',
      '.oYLoYYYYYYoLYo.',
      '.oYLoYYDDYYoLYo.',
      '.oYLoYYDDYYoLYo.',
      '..oYLooDDooLYo..',
      '..oYYDDDDDDYYo..',
      '...ooDDDDDDoo...',
      '.....oooooo.....',
      '................',
      '................',
    ],
    { o: '#1a1026', Y: '#ffd23f', L: '#fff2a6', D: '#d99116', W: '#ffffff' },
  ],
  'fx/wrench': [
    [
      '................',
      '....oooooooo....',
      '..ooRRRRRRRRoo..',
      '.oRRRRWWWWWRRRo.',
      '.oRRWWWRRRWWWRo.',
      '.oRRWWWRRRWWWRo.',
      '.oRRRRRWWWRRRRo.',
      '.oRRRRWWWRRRRRo.',
      '.oRRRWWWRRRRRRo.',
      '.oRRWWWRRRRRRRo.',
      '.oRRWWWRRRRRRRo.',
      '.oRRRRRRRRRRRRo.',
      '..ooRRRRRRRRoo..',
      '....ooRRRRoo....',
      '......oooo......',
      '................',
    ],
    { o: '#1a1026', R: '#ff4d6d', W: '#ffffff' },
  ],
  'fx/sparkle': [
    [
      '.......oo.......',
      '......oWWo......',
      '......oYYo......',
      '.....oYWWYo.....',
      '....oYYWWYYo....',
      '..ooYYWWWWYYoo..',
      '.oWYYWWWWWWYYWo.',
      '.oWWYWWWWWWYWWo.',
      '.oWYYWWWWWWYYWo.',
      '..ooYYWWWWYYoo..',
      '....oYYWWYYo....',
      '.....oYWWYo.....',
      '......oYYo......',
      '......oWWo......',
      '.......oo.......',
      '................',
    ],
    { o: '#1a1026', Y: '#ffd23f', W: '#ffffff' },
  ],
};

const SKINS = ['#f6d3b3', '#e0a878', '#b9774d', '#7a4a2c'];
const HAIRS = ['#2b1b12', '#6b3e1e', '#d9a441', '#c9302c', '#ff8ad4', '#3de0ff'];
const SHIRTS = ['#e63946', '#3a86ff', '#ffd23f', '#7dff8a', '#b28dff', '#ff8a3d', '#ffffff', '#2b2d42'];
const PANTS = ['#2b2d42', '#1d3557', '#5b3a1e', '#8d99ae'];
const PEOPLE = Object.fromEntries(Array.from({ length: 12 }, (_, i) => [
  `people/customer_${String(i).padStart(2, '0')}`,
  { skin: SKINS[i % 4], hair: HAIRS[(i * 5 + 1) % 6], shirt: SHIRTS[(i * 3) % 8], pants: PANTS[(i * 7 + 2) % 4], hat: i % 4 === 3 ? SHIRTS[(i * 3 + 4) % 8] : undefined },
]));
Object.assign(PEOPLE, {
  'people/technician': { skin: SKINS[1], hair: HAIRS[0], shirt: '#f77f00', pants: '#2b2d42', hat: '#ffd23f' },
  'people/cleaner': { skin: SKINS[2], hair: HAIRS[1], shirt: '#2a9d8f', pants: '#12343b', hat: '#ffffff' },
  'people/cashier': { skin: SKINS[0], hair: HAIRS[3], shirt: '#ff5fa2', pants: '#2b2140' },
  'people/manager': { skin: SKINS[3], hair: HAIRS[0], shirt: '#1d3557', pants: '#0b0714' },
});

/** Every placeholder sprite as `[name, image]`, in name order. */
export function placeholders() {
  const sprites = [];
  for (const [name, [shape, colours]] of Object.entries(ITEMS)) {
    const built = SHAPES[shape](colours);
    for (let rotation = 0; rotation < 4; rotation++) {
      sprites.push([`${name}/idle.${rotation}.0`, renderShape(built, rotation, 0)]);
      if (!ANIMATED.has(shape)) continue;
      for (const frame of [0, 1]) sprites.push([`${name}/active.${rotation}.${frame}`, renderShape(built, rotation, frame + 1)]);
    }
  }
  for (const [style, colours] of Object.entries(WALLS)) {
    for (const [part, [shape, door]] of Object.entries(WALL_PARTS)) sprites.push([`${style}/${part}`, renderShape(SHAPES[shape]({ ...colours, door }), 0, 0)]);
  }
  for (const [name, [pattern, colours]] of Object.entries(FLOORS)) sprites.push([name, renderFloor(pattern, colours)]);
  for (const [name, [ring, fill]] of Object.entries(MARKS)) sprites.push([name, renderTileMark(ring, fill)]);
  for (const [name, [rows, palette]] of Object.entries(FX)) sprites.push([name, renderFx(rows, palette)]);
  for (const [name, look] of Object.entries(PEOPLE)) {
    for (const facing of [0, 1]) {
      sprites.push([`${name}/idle.${facing}.0`, renderPerson(look, facing, 0)]);
      for (const frame of [0, 1]) sprites.push([`${name}/walk.${facing}.${frame}`, renderPerson(look, facing, frame + 1)]);
    }
  }
  return sprites.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
}

if (import.meta.main) {
  const out = resolve(import.meta.dir, '../../art-src');
  rmSync(out, { recursive: true, force: true });
  const sprites = placeholders();
  for (const [name, image] of sprites) {
    const file = resolve(out, `${name}.png`);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, encodePng(image));
  }
  console.log(`placeholders: wrote ${sprites.length} sprites to art-src/`);
}

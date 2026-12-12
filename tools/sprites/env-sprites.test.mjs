import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { generateFloors } from './floors.mjs';
import { generateFurnishings } from './furnishings.mjs';
import { generateFx } from './fx.mjs';
import { MAX_SIZE, pack, refusal } from './pack.mjs';
import { generatePeople } from './people.mjs';
import { generateThemes } from './themes.mjs';
import { generateWalls } from './walls.mjs';
import { generateWorld } from './world.mjs';

const catalog = JSON.parse(readFileSync(resolve(import.meta.dir, '../../items.json'), 'utf8'));
const OUTLINE = [26, 16, 38, 255];

const sprites = new Map();
for (const generate of [generateFurnishings, generateFloors, generateThemes, generateWalls, generatePeople, generateFx, generateWorld]) {
  generate((name, canvas) => {
    if (sprites.has(name)) throw new Error(`${name} is written twice`);
    sprites.set(name, canvas.image());
  });
}

const pixel = (name, x, y) => {
  const { width, pixels } = sprites.get(name);
  return [...pixels.subarray((y * width + x) * 4, (y * width + x) * 4 + 4)];
};

test('every environment sprite meets the art standard', () => {
  expect(sprites.size).toBeGreaterThan(400);
  for (const [name, image] of sprites) expect(`${name}: ${refusal(name, image)}`).toBe(`${name}: `);
});

test('the environment sprites pack onto one 2048 by 2048 page', () => {
  const { image, atlas } = pack([...sprites].map(([name, sprite]) => ({ name, ...sprite })));
  expect(image.width).toBeLessThanOrEqual(MAX_SIZE);
  expect(atlas.pages).toEqual(['atlas.tex']);
  expect(atlas.sprites.length).toBe(sprites.size);
});

test('every sprite the catalog and the scene name is generated', () => {
  for (const item of catalog.items.filter((entry) => !entry.sprite.startsWith('machines/'))) {
    for (let rotation = 0; rotation < item.rotations; rotation++) {
      for (const animation of item.animations) expect(sprites.has(`${item.sprite}/${animation}.${rotation}.0`)).toBe(true);
    }
  }
  for (const floor of catalog.floors) for (const variant of ['', '.1', '.2', '.3']) expect(sprites.has(`${floor.sprite}${variant}`)).toBe(true);
  for (const wall of catalog.walls) {
    for (const part of ['back_n', 'back_w', 'door_n', 'door_w', 'arch_n', 'arch_w', 'curb_s', 'curb_e', 'gate_s', 'gate_e', 'back_n.1', 'back_n.2', 'back_w.1', 'back_w.2']) expect(sprites.has(`${wall.sprite}/${part}`)).toBe(true);
  }
  for (const colour of ['red', 'blue', 'gold', 'mint']) {
    for (let rot = 0; rot < 4; rot++) {
      expect(sprites.has(`world/car_${colour}.${rot}`)).toBe(true);
    }
  }
  for (const name of ['floors/neon_grid', 'ground/grass', 'ground/lot', 'ui/tile_ok', 'ui/tile_combo', 'world/mat', 'world/lip_grass_s', 'world/lip_grass_s.1', 'world/lip_grass_e', 'world/lip_grass_e.1', 'world/lip_paver_s', 'world/lip_paver_e', 'world/lip_road_s', 'world/lip_road_e', 'world/tree_a', 'world/bench_out', 'world/bench_out_e', 'fx/coin', 'fx/coin.3', 'fx/sparkle', 'fx/no_prizes']) expect(sprites.has(name)).toBe(true);
});

test('animation frames count up from 0 with no gap', () => {
  const groups = new Map();
  for (const name of sprites.keys()) {
    const match = /^(.+\/[a-z]+\.\d+)\.(\d+)$/.exec(name);
    if (match) groups.set(match[1], [...(groups.get(match[1]) ?? []), Number(match[2])]);
  }
  for (const [group, frames] of groups) expect(`${group}: ${frames.sort((a, b) => a - b)}`).toBe(`${group}: ${frames.map((_, i) => i)}`);
  const { perks } = JSON.parse(readFileSync(resolve(import.meta.dir, '../../perks.json'), 'utf8'));
  const roles = perks.filter((perk) => perk.kind === 'staff').map((perk) => perk.id);
  const workers = [...groups.keys()].filter((name) => name.endsWith('/work.0')).map((name) => name.split('/')[1]);
  expect(workers.sort()).toEqual(roles.sort());
  for (const staff of roles) {
    expect(groups.get(`people/${staff}/walk.0`).length).toBe(4);
    expect(groups.get(`people/${staff}/work.1`).length).toBe(2);
  }
  expect(groups.get('people/customer_11/walk.1').length).toBe(4);
  expect(groups.get('food/vending_soda/active.3').length).toBe(3);
  expect(groups.get('decor/lava_lamp/idle.2').length).toBe(4);
});

test('the outline of a person leaves the arms, hands and feet in colour', () => {
  const name = 'people/customer_00/idle.0.0';
  expect(pixel(name, 3, 11)).toEqual([230, 57, 70, 255]);
  expect(pixel(name, 3, 15)).toEqual([246, 211, 179, 255]);
  expect(pixel(name, 12, 15)).toEqual([246, 211, 179, 255]);
  expect(pixel(name, 2, 11)[3]).toBe(255);
  expect(pixel(name, 2, 11)).not.toEqual([230, 57, 70, 255]);
  expect(pixel(name, 5, 28)[3]).toBe(255);
  expect(pixel(name, 5, 28)).not.toEqual(OUTLINE);
  expect(pixel(name, 5, 29)).toEqual(OUTLINE);
  expect(pixel(name, 0, 0)[3]).toBe(0);
});

test('the galaxy carpet scatters its neon shapes with no diagonal stripes', () => {
  for (const name of ['floors/carpet_galaxy', 'floors/carpet_galaxy.1', 'floors/carpet_galaxy.2', 'floors/carpet_galaxy.3']) {
    const { width, height, pixels } = sprites.get(name);
    const rising = new Map(), falling = new Map();
    let neon = 0;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const at = (y * width + x) * 4;
        if (Math.max(pixels[at], pixels[at + 1], pixels[at + 2]) < 150) continue;
        neon++;
        const up = (((x + 2 * y) >> 2) % 16 + 16) % 16, down = (((x - 2 * y) >> 2) % 16 + 16) % 16;
        rising.set(up, (rising.get(up) ?? 0) + 1);
        falling.set(down, (falling.get(down) ?? 0) + 1);
      }
    }
    expect(neon).toBeGreaterThan(60);
    for (const lines of [rising, falling]) {
      expect(lines.size).toBeGreaterThan(9);
      expect(Math.max(...lines.values()) / neon).toBeLessThan(0.3);
    }
  }
});

test('glass shows what is behind it and stays above the alpha mask', () => {
  const { width, height, pixels } = sprites.get('walls/brick/door_n');
  let glass = 0;
  for (let i = 3; i < width * height * 4; i += 4) {
    if (pixels[i] === 0 || pixels[i] === 255) continue;
    expect(pixels[i]).toBeGreaterThanOrEqual(140);
    glass++;
  }
  expect(glass).toBeGreaterThan(300);
});

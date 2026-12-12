import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { CHROME } from './bitmaps.mjs';
import { headliners } from './headliners.mjs';
import { encodePng } from './png.mjs';
import { rgba } from './canvas.mjs';
import { FRAMES, MACHINE_SPECS, Rig, generateMachines, renderMachine } from './machines.mjs';
import { MAX_SIZE, pack, refusal } from './pack.mjs';

const sprites = new Map();
generateMachines((name, canvas) => sprites.set(name, canvas));

test('all 22 machines draw 4 rotations of 2 idle and 4 active frames, and the packer accepts each one', () => {
  expect(MACHINE_SPECS.length).toBe(22);
  expect(sprites.size).toBe(22 * 4 * (FRAMES.idle + FRAMES.active));
  expect(sprites.size).toBe(528);
  for (const { id, footprint, tall } of MACHINE_SPECS) {
    for (let rotation = 0; rotation < 4; rotation++) {
      const turned = rotation & 1 ? [footprint[1], footprint[0]] : footprint;
      for (const frame of ['idle.0', 'idle.1', 'active.0', 'active.1', 'active.2', 'active.3'].map((f) => f.replace('.', `.${rotation}.`))) {
        const name = `machines/${id}/${frame}`, canvas = sprites.get(name);
        expect(canvas, name).toBeDefined();
        expect([canvas.width, canvas.height], name).toEqual([(turned[0] + turned[1]) * 32, (turned[0] + turned[1]) * 16 + tall]);
        expect(refusal(name, canvas.image()), name).toBe('');
      }
    }
  }
});

test('every arcade item in items.json has a machine with the same footprint', () => {
  const { items } = JSON.parse(readFileSync(resolve(import.meta.dir, '../../items.json'), 'utf8'));
  const arcade = items.filter((item) => item.sprite?.startsWith('machines/'));
  expect(arcade.length).toBeGreaterThan(0);
  for (const item of arcade) {
    const spec = MACHINE_SPECS.find((entry) => `machines/${entry.id}` === item.sprite);
    expect(spec, item.sprite).toBeDefined();
    expect(spec.footprint, item.sprite).toEqual(item.footprint);
  }
});

test('the plush claw machine is see-through: glass, prizes behind it, and a canopy that hides the far rail', () => {
  const canvas = sprites.get('machines/claw_plush/active.0.2');
  let glass = 0, prizes = 0;
  for (let y = 0; y < canvas.height; y++) {
    for (let x = 0; x < canvas.width; x++) {
      const [r, g, b, a] = canvas.get(x, y);
      if (a > 0 && a < 255) glass++;
      const insideChamber = x >= 20 && x < 46 && y >= 46 && y < 68;
      const frogGreen = g > r + 30 && g > b + 30, starGold = r > 200 && g > 160 && b < 130;
      if (insideChamber && a === 255 && (frogGreen || starGold)) prizes++;
    }
  }
  expect(glass).toBeGreaterThan(300);
  expect(prizes).toBeGreaterThan(20);

  const rig = new Rig([1, 1], 80, 0);
  const [farX, farY] = rig.P([16, 6, 60]).map(Math.floor), behindCanopy = canvas.get(farX, farY);
  const chrome = Object.values(CHROME).map((hex) => rgba(hex).join());
  expect(behindCanopy[3]).toBe(255);
  expect(chrome).not.toContain(behindCanopy.join());

  const [clawX, clawY] = rig.P([22, 13, 44]).map(Math.floor);
  let claw = 0;
  for (let y = clawY - 3; y <= clawY + 3; y++) {
    for (let x = clawX - 4; x <= clawX + 4; x++) {
      const [r, g, b] = canvas.get(x, y);
      if (Math.max(r, g, b) - Math.min(r, g, b) < 40 && r > 150) claw++;
    }
  }
  expect(claw).toBeGreaterThan(3);
});

test('the four active frames of every machine differ at rotation 0', () => {
  for (const { id } of MACHINE_SPECS) {
    const frames = [0, 1, 2, 3].map((frame) => Bun.hash(sprites.get(`machines/${id}/active.0.${frame}`).pixels));
    expect(new Set(frames).size, id).toBe(4);
    const idle = [0, 1].map((frame) => Bun.hash(sprites.get(`machines/${id}/idle.0.${frame}`).pixels));
    expect(new Set(idle).size, id).toBe(2);
  }
});

test('a machine draws the same pixels each time', () => {
  for (const id of ['claw_cat', 'dance_stage', 'vr_pod']) {
    expect(Bun.hash(renderMachine(id, 1, 'active', 2).pixels)).toBe(Bun.hash(sprites.get(`machines/${id}/active.1.2`).pixels));
  }
});

test('all 528 machine sprites fit one 2048 by 2048 atlas page with rows to spare', () => {
  const { image, atlas } = pack([...sprites].map(([name, canvas]) => ({ name, ...canvas.image() })));
  expect(image.width).toBeLessThanOrEqual(MAX_SIZE);
  expect(atlas.sprites.length).toBe(528);
  const bottom = Math.max(...atlas.sprites.map((sprite) => sprite.y + sprite.h));
  expect(bottom).toBeLessThanOrEqual(image.height - 64);
});

test('the six late-game machines have their complete animation sets on disk', () => {
  expect(headliners.map(({ id }) => id)).toEqual(['prism', 'pearl', 'vinyl', 'turbo', 'orbit', 'encore']);
  for (const [name, canvas] of sprites) {
    if (!headliners.some(({ id }) => name.startsWith(`machines/${id}/`))) continue;
    const png = readFileSync(resolve(import.meta.dir, '../../art-src', `${name}.png`));
    expect(png, name).toEqual(encodePng(canvas.image()));
  }
});

import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { districtSprites } from './districts.mjs';
import { refusal } from './pack.mjs';
import { decodePng } from './png.mjs';

const root = resolve(import.meta.dir, '../..');
const ids = ['0', '1', '2', '3', '4', '5', 'crown'];
const sprites = districtSprites();

test('every district and the final crown have a distinct badge and a one-tile trophy', () => {
  for (const [dir, height] of [['assets/districts', 64], ['art-src/trophies', 80]]) {
    const unique = new Set();
    for (const id of ids) {
      const png = sprites.get(`${dir}/${id}.png`);
      const image = decodePng(png);
      expect([image.width, image.height]).toEqual([64, height]);
      if (dir === 'art-src/trophies') expect(refusal(`trophies/${id}`, image)).toBe('');
      const alpha = image.pixels.filter((_, index) => index % 4 === 3);
      expect(alpha.filter((a) => a === 255).length).toBeGreaterThan(1200);
      expect([alpha[0], alpha[63], alpha.at(-64), alpha.at(-1)]).toEqual([0, 0, 0, 0]);
      unique.add(png.toString('base64'));
    }
    expect(unique.size).toBe(ids.length);
  }
});

test('committed district sprites match the generator', () => {
  for (const [path, png] of sprites) expect(readFileSync(resolve(root, path))).toEqual(png);
});

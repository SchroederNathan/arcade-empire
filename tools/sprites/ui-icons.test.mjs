import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { decodePng } from './png.mjs';
import { themeIds } from './themes.mjs';
import { buildAll, checkAll } from './ui-icons.mjs';

const root = resolve(import.meta.dir, '../..');
const catalog = JSON.parse(readFileSync(resolve(root, 'items.json'), 'utf8'));

test('every UI icon and item, staff, floor, and wall thumbnail is generated and non-empty', () => {
  const files = buildAll(root);
  for (const id of themeIds) expect(files.has(`assets/thumbs/theme_${id}.png`)).toBe(true);
  for (const item of catalog.items) {
    expect(files.has(`assets/thumbs/${item.id}.png`)).toBe(true);
  }
  const { perks } = JSON.parse(readFileSync(resolve(root, 'perks.json'), 'utf8'));
  for (const { kind, id } of perks) {
    if (kind === 'staff') expect(files.has(`assets/thumbs/staff_${id}.png`)).toBe(true);
  }
  for (const floor of catalog.floors) {
    expect(files.has(`assets/thumbs/floor_${floor.id}.png`)).toBe(true);
  }
  for (const wall of catalog.walls) {
    expect(files.has(`assets/thumbs/wall_${wall.id}.png`)).toBe(true);
  }
  for (const [path, bytes] of files) {
    const img = decodePng(bytes);
    const expectedSize = path.startsWith('assets/ui/') ? 48 : 64;
    expect(img.width).toBe(expectedSize);
    expect(img.height).toBe(expectedSize);
    let opaque = 0;
    for (let i = 3; i < img.pixels.length; i += 4) if (img.pixels[i] > 0) opaque++;
    expect(opaque).toBeGreaterThan(20);
  }
});

test('committed UI icons and thumbnails match the generator', () => {
  expect(checkAll(root)).toEqual([]);
});

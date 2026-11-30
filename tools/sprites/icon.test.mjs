import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ICON_SIZE, renderIcon } from './icon.mjs';
import { decodePng } from './png.mjs';

const root = resolve(import.meta.dir, '../..');

test('the app icon is a square of 1024 pixels with no transparent pixel', () => {
  const icon = decodePng(renderIcon());
  expect([icon.width, icon.height]).toEqual([ICON_SIZE, ICON_SIZE]);
  expect(ICON_SIZE).toBe(1024);
  for (let at = 3; at < icon.pixels.length; at += 4) {
    if (icon.pixels[at] !== 255) throw new Error(`pixel ${(at - 3) / 4} has alpha ${icon.pixels[at]}`);
  }
});

test('the app icon shows the cabinet, not only the background', () => {
  const icon = decodePng(renderIcon());
  const colours = new Set();
  for (let at = 0; at < icon.pixels.length; at += 4 * 97) colours.add(`${icon.pixels[at]},${icon.pixels[at + 1]},${icon.pixels[at + 2]}`);
  expect(colours.size).toBeGreaterThan(4);
});

test('the committed icon matches the sprites, and app.json names it', () => {
  expect(Buffer.from(renderIcon()).equals(readFileSync(resolve(root, 'assets/icon-1024.png')))).toBe(true);
  const manifest = JSON.parse(readFileSync(resolve(root, 'app.json'), 'utf8'));
  expect(manifest.icons).toEqual([{ src: 'assets/icon-1024.png', sizes: '1024x1024', type: 'image/png' }]);
});

import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { decodePng } from './png.mjs';

const ICON_SIZE = 1024;
const root = resolve(import.meta.dir, '../..');
const iconBytes = () => readFileSync(resolve(root, 'assets/icon-1024.png'));

test('the app icon is a square of 1024 pixels with no transparent pixel', () => {
  const icon = decodePng(iconBytes());
  expect([icon.width, icon.height]).toEqual([ICON_SIZE, ICON_SIZE]);
  for (let at = 3; at < icon.pixels.length; at += 4) {
    if (icon.pixels[at] !== 255) throw new Error(`pixel ${(at - 3) / 4} has alpha ${icon.pixels[at]}`);
  }
});

test('the app icon contains detailed artwork, not a flat fill', () => {
  const icon = decodePng(iconBytes());
  const colours = new Set();
  for (let at = 0; at < icon.pixels.length; at += 4 * 97) colours.add(`${icon.pixels[at]},${icon.pixels[at + 1]},${icon.pixels[at + 2]}`);
  expect(colours.size).toBeGreaterThan(16);
});

test('app.json names the committed 1024x1024 app icon', () => {
  const manifest = JSON.parse(readFileSync(resolve(root, 'app.json'), 'utf8'));
  expect(manifest.icons).toEqual([{ src: 'assets/icon-1024.png', sizes: '1024x1024', type: 'image/png' }]);
});

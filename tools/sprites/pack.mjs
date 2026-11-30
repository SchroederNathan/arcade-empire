#!/usr/bin/env bun
// Packs art-src/**/*.png into art/atlas.png and writes each sprite's rectangle to atlas.json.
// `--check` writes nothing and fails when the committed atlas differs from a fresh pack.
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import { decodePng, encodePng } from './png.mjs';

export const MAX_SIZE = 2048;
const GUTTER = 2;

const SIZE_RULES = [
  [/^(floors|ground|ui)\//, (w, h) => (w === 64 && h === 32 ? '' : 'a tile sprite is 64 by 32')],
  [/^fx\//, (w, h) => (w === 16 && h === 16 ? '' : 'an fx sprite is 16 by 16')],
  [/^people\//, (w, h) => (w === 16 && h === 30 ? '' : 'a person sprite is 16 by 30')],
  [/./, (w, h) => (w >= 64 && w % 32 === 0 && h >= 32 ? '' : 'an object sprite is at least 64 wide, a multiple of 32, and at least 32 tall')],
];

/** Returns why a sprite breaks the art standard, or an empty string. */
export function refusal(name, { width, height, pixels }) {
  if (!/^[a-z0-9_]+(\/[a-z0-9_.]+)+$/.test(name)) return 'a name holds lowercase letters, digits, underscores and dots, in at least one folder';
  const size = SIZE_RULES.find(([pattern]) => pattern.test(name))[1](width, height);
  if (size) return `${size}, not ${width} by ${height}`;
  if (!/^people\//.test(name) && pixels[3] + pixels[(width - 1) * 4 + 3] !== 0) return 'the top corners must be transparent: the background is not removed';
  return '';
}

/**
 * Places sprites on shelves, tallest first, in the smallest power-of-two square that holds
 * them. Returns `{ size, placed: [{ name, x, y, w, h }] }` in name order.
 */
export function layout(sprites) {
  const order = [...sprites].sort((a, b) => b.height - a.height || b.width - a.width || (a.name < b.name ? -1 : 1));
  for (let size = 64; size <= MAX_SIZE; size *= 2) {
    const placed = [];
    let x = 0, y = 0, shelf = 0;
    for (const sprite of order) {
      if (x + sprite.width > size) {
        x = 0;
        y += shelf + GUTTER;
        shelf = 0;
      }
      if (sprite.width > size || y + sprite.height > size) break;
      placed.push({ name: sprite.name, x, y, w: sprite.width, h: sprite.height });
      x += sprite.width + GUTTER;
      shelf = Math.max(shelf, sprite.height);
    }
    if (placed.length === order.length) return { size, placed: placed.sort((a, b) => (a.name < b.name ? -1 : 1)) };
  }
  throw new Error(`pack: the sprites do not fit in ${MAX_SIZE} by ${MAX_SIZE}`);
}

/**
 * Packs `[{ name, width, height, pixels }]` into `{ image, atlas }`. Sprites with the same pixels
 * share one rectangle. Throws on a refused sprite.
 */
export function pack(sprites) {
  const refused = sprites.map((sprite) => [sprite.name, refusal(sprite.name, sprite)]).filter(([, why]) => why);
  if (refused.length) throw new Error(`pack: ${refused.map(([name, why]) => `${name}: ${why}`).join('\n      ')}`);
  const first = new Map(), same = new Map();
  for (const sprite of sprites) {
    const key = `${sprite.width}x${sprite.height}:${Bun.hash(sprite.pixels)}`;
    if (!first.has(key)) first.set(key, sprite);
    same.set(sprite.name, first.get(key).name);
  }
  const { size, placed } = layout([...first.values()]);
  const pixels = new Uint8Array(size * size * 4), at = new Map(placed.map((entry) => [entry.name, entry]));
  for (const sprite of first.values()) {
    const { x, y, w, h } = at.get(sprite.name);
    for (let row = 0; row < h; row++) pixels.set(sprite.pixels.subarray(row * w * 4, (row + 1) * w * 4), ((y + row) * size + x) * 4);
  }
  const named = sprites.map((sprite) => ({ ...at.get(same.get(sprite.name)), name: sprite.name })).sort((a, b) => (a.name < b.name ? -1 : 1));
  return { image: { width: size, height: size, pixels }, atlas: { width: size, height: size, sprites: named } };
}

function readSprites(folder) {
  const names = readdirSync(folder, { recursive: true }).filter((file) => file.endsWith('.png')).sort();
  return names.map((file) => ({ name: relative(folder, resolve(folder, file)).replaceAll('\\', '/').slice(0, -4), ...decodePng(readFileSync(resolve(folder, file))) }));
}

if (import.meta.main) {
  const root = resolve(import.meta.dir, '../..');
  const { image, atlas } = pack(readSprites(resolve(root, 'art-src')));
  const png = encodePng(image), json = `${JSON.stringify(atlas, null, 1)}\n`;
  const files = [[resolve(root, 'art/atlas.png'), png], [resolve(root, 'atlas.json'), Buffer.from(json)]];
  if (process.argv.includes('--check')) {
    const stale = files.filter(([file, bytes]) => !existsSync(file) || !readFileSync(file).equals(bytes)).map(([file]) => relative(root, file));
    if (stale.length) {
      console.error(`pack: ${stale.join(' and ')} differ from art-src/. Run bun tools/sprites/pack.mjs and commit the result.`);
      process.exit(1);
    }
    console.log(`pack: the atlas matches art-src/ (${atlas.sprites.length} sprites, ${atlas.width} by ${atlas.height})`);
  } else {
    mkdirSync(resolve(root, 'art'), { recursive: true });
    for (const [file, bytes] of files) writeFileSync(file, bytes);
    console.log(`pack: wrote ${atlas.sprites.length} sprites to art/atlas.png (${atlas.width} by ${atlas.height}) and atlas.json`);
  }
}

#!/usr/bin/env bun
// Writes .exact/atlas-preview.png: part of the atlas on a dark background, scaled with no smoothing.
// Usage: bun tools/sprites/preview.mjs [x y width height] [scale]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { decodePng, encodePng } from './png.mjs';

const root = resolve(import.meta.dir, '../..');
const atlas = decodePng(readFileSync(resolve(root, 'art/atlas.png')));
const [x = 0, y = 0, width = atlas.width, height = atlas.height, scale = 1] = process.argv.slice(2).map(Number);
const pixels = new Uint8Array(width * scale * height * scale * 4);
for (let row = 0; row < height * scale; row++) {
  for (let column = 0; column < width * scale; column++) {
    const from = ((y + Math.floor(row / scale)) * atlas.width + x + Math.floor(column / scale)) * 4, alpha = atlas.pixels[from + 3] / 255;
    const backdrop = (Math.floor(row / 16) + Math.floor(column / 16)) % 2 ? 44 : 36;
    for (let channel = 0; channel < 3; channel++) pixels[(row * width * scale + column) * 4 + channel] = Math.round(atlas.pixels[from + channel] * alpha + backdrop * (1 - alpha));
    pixels[(row * width * scale + column) * 4 + 3] = 255;
  }
}
mkdirSync(resolve(root, '.exact'), { recursive: true });
writeFileSync(resolve(root, '.exact/atlas-preview.png'), encodePng({ width: width * scale, height: height * scale, pixels }));
console.log(`preview: wrote .exact/atlas-preview.png (${width * scale} by ${height * scale})`);

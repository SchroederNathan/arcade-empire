#!/usr/bin/env bun
// Writes assets/icon-1024.png, the placeholder app icon: one floor tile and one cabinet from art-src/,
// scaled 10 times with no smoothing, on an opaque background. The App Store refuses an icon with alpha.
// Usage: bun tools/sprites/icon.mjs [--check]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { rgba } from './canvas.mjs';
import { decodePng, encodePng } from './png.mjs';

export const ICON_SIZE = 1024;
const SCALE = 10;
const BACKGROUND = '#241538';
const root = resolve(import.meta.dir, '../..');
const out = resolve(root, 'assets/icon-1024.png');

function draw(pixels, sprite, left, bottom) {
  const top = bottom - sprite.height * SCALE;
  for (let row = 0; row < sprite.height * SCALE; row++) {
    for (let column = 0; column < sprite.width * SCALE; column++) {
      const from = (Math.floor(row / SCALE) * sprite.width + Math.floor(column / SCALE)) * 4;
      const alpha = sprite.pixels[from + 3] / 255;
      const x = left + column, y = top + row;
      if (alpha === 0 || x < 0 || y < 0 || x >= ICON_SIZE || y >= ICON_SIZE) continue;
      const to = (y * ICON_SIZE + x) * 4;
      for (let channel = 0; channel < 3; channel++) {
        pixels[to + channel] = Math.round(sprite.pixels[from + channel] * alpha + pixels[to + channel] * (1 - alpha));
      }
    }
  }
}

export function renderIcon() {
  const pixels = new Uint8Array(ICON_SIZE * ICON_SIZE * 4);
  const [red, green, blue] = rgba(BACKGROUND);
  for (let at = 0; at < pixels.length; at += 4) pixels.set([red, green, blue, 255], at);
  const sprite = (path) => decodePng(readFileSync(resolve(root, 'art-src', path)));
  const floor = sprite('floors/checker_purple.png'), cabinet = sprite('machines/cabinet_retro/active.0.0.png');
  const bottom = ICON_SIZE - 32;
  // An item's anchor is the south corner of its tile: both sprites share the bottom centre.
  draw(pixels, floor, (ICON_SIZE - floor.width * SCALE) / 2, bottom);
  draw(pixels, cabinet, (ICON_SIZE - cabinet.width * SCALE) / 2, bottom);
  return encodePng({ width: ICON_SIZE, height: ICON_SIZE, pixels });
}

if (import.meta.main) {
  const bytes = renderIcon();
  if (process.argv.includes('--check')) {
    const current = (() => { try { return readFileSync(out); } catch { return null; } })();
    if (!current || !Buffer.from(bytes).equals(current)) {
      console.error('icon: assets/icon-1024.png does not match art-src/. Run bun tools/sprites/icon.mjs.');
      process.exit(1);
    }
    console.log('icon: assets/icon-1024.png matches art-src/');
  } else {
    mkdirSync(resolve(root, 'assets'), { recursive: true });
    writeFileSync(out, bytes);
    console.log(`icon: wrote assets/icon-1024.png (${ICON_SIZE} by ${ICON_SIZE})`);
  }
}

#!/usr/bin/env bun
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import { encodePng } from './png.mjs';

export const GLOW_SIZE = 64;
const BORDER = 4;

export function renderGlow() {
  const pixels = new Uint8Array(GLOW_SIZE * GLOW_SIZE * 4);
  const center = GLOW_SIZE / 2;
  const radius = center - BORDER;
  for (let y = 0; y < GLOW_SIZE; y++) {
    for (let x = 0; x < GLOW_SIZE; x++) {
      const dx = x + 0.5 - center, dy = y + 0.5 - center;
      const r = Math.hypot(dx, dy) / radius;
      const a = r >= 1 ? 0 : Math.round(255 * (1 - r) * (1 - r));
      const i = (y * GLOW_SIZE + x) * 4;
      pixels[i] = 255;
      pixels[i + 1] = 255;
      pixels[i + 2] = 255;
      pixels[i + 3] = a;
    }
  }
  return { width: GLOW_SIZE, height: GLOW_SIZE, pixels };
}

if (import.meta.main) {
  const root = resolve(import.meta.dir, '../..');
  const file = resolve(root, 'art/textures/glow.png');
  const bytes = encodePng(renderGlow());
  if (process.argv.includes('--check')) {
    if (!existsSync(file) || !readFileSync(file).equals(bytes)) {
      console.error(`glow: ${relative(root, file)} is out of date. Run bun tools/sprites/glow.mjs and commit the result.`);
      process.exit(1);
    }
    console.log(`glow: ${relative(root, file)} is up to date (${GLOW_SIZE} by ${GLOW_SIZE})`);
  } else {
    mkdirSync(resolve(root, 'art/textures'), { recursive: true });
    writeFileSync(file, bytes);
    console.log(`glow: wrote ${relative(root, file)} (${GLOW_SIZE} by ${GLOW_SIZE})`);
  }
}

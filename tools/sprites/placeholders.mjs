#!/usr/bin/env bun
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { generateFloors } from './floors.mjs';
import { generateFurnishings } from './furnishings.mjs';
import { generateFx } from './fx.mjs';
import { generateMachines } from './machines.mjs';
import { generatePeople } from './people.mjs';
import { encodePng } from './png.mjs';
import { generateThemes } from './themes.mjs';
import { generateWalls } from './walls.mjs';
import { generateWorld } from './world.mjs';

export function placeholders() {
  const map = new Map();
  const write = (name, canvas) => {
    map.set(name, canvas.image ? canvas.image() : canvas);
  };
  generateMachines(write);
  generateFurnishings(write);
  generateFloors(write);
  generateWalls(write);
  generateThemes(write);
  generatePeople(write);
  generateFx(write);
  generateWorld(write);
  return [...map.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
}

if (import.meta.main) {
  const out = resolve(import.meta.dir, '../../art-src');
  rmSync(out, { recursive: true, force: true });
  const sprites = placeholders();
  for (const [name, image] of sprites) {
    const file = resolve(out, `${name}.png`);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, encodePng(image));
  }
  console.log(`placeholders: wrote ${sprites.length} sprites to art-src/`);
}

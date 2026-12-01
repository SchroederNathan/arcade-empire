import { expect, test } from 'bun:test';
import { decodePng, encodePng } from './png.mjs';
import { layout, pack, packPages, refusal } from './pack.mjs';

const solid = (name, width, height, value) => {
  const pixels = new Uint8Array(width * height * 4);
  for (let i = 0; i < width * height; i++) pixels.set([value, value, value, 255], i * 4);
  for (const x of [0, width - 1]) pixels[x * 4 + 3] = 0;
  return { name, width, height, pixels };
};

test('each packed sprite keeps its pixels at the rectangle the atlas names', () => {
  const sprites = [solid('machines/a/idle.0.0', 64, 96, 10), solid('machines/b/idle.0.0', 128, 80, 20), solid('floors/c', 64, 32, 30), solid('people/d/idle.0.0', 16, 30, 40)];
  const { image, atlas } = pack(sprites);
  const decoded = decodePng(encodePng(image));
  for (const sprite of sprites) {
    const at = atlas.sprites.find((entry) => entry.name === sprite.name);
    expect([at.w, at.h]).toEqual([sprite.width, sprite.height]);
    for (const [dx, dy] of [[1, 1], [sprite.width - 2, sprite.height - 1]]) {
      const index = ((at.y + dy) * decoded.width + at.x + dx) * 4;
      expect([...decoded.pixels.subarray(index, index + 4)]).toEqual([...sprite.pixels.subarray((dy * sprite.width + dx) * 4, (dy * sprite.width + dx) * 4 + 4)]);
    }
  }
});

test('packed rectangles stay inside the atlas and two pixels apart', () => {
  const sprites = Array.from({ length: 40 }, (_, i) => ({ name: `machines/m${i}/idle.0.0`, width: 64 + 32 * (i % 3), height: 40 + i }));
  const { size, placed } = layout(sprites);
  expect(Math.log2(size) % 1).toBe(0);
  for (const a of placed) {
    expect(a.x >= 0 && a.y >= 0 && a.x + a.w <= size && a.y + a.h <= size).toBe(true);
    for (const b of placed) {
      if (a === b) continue;
      const apart = a.x + a.w + 2 <= b.x || b.x + b.w + 2 <= a.x || a.y + a.h + 2 <= b.y || b.y + b.h + 2 <= a.y;
      expect(apart).toBe(true);
    }
  }
});

test('the atlas lists sprites in name order, whatever order they arrive in', () => {
  const sprites = [solid('floors/b', 64, 32, 1), solid('floors/a', 64, 32, 2), solid('machines/z/idle.0.0', 64, 64, 3)];
  const names = (list) => pack(list).atlas.sprites.map((sprite) => sprite.name);
  expect(names(sprites)).toEqual(['floors/a', 'floors/b', 'machines/z/idle.0.0']);
  expect(names([...sprites].reverse())).toEqual(names(sprites));
});

test('sprites with the same pixels share one rectangle', () => {
  const sprites = [solid('machines/a/idle.1.0', 64, 64, 7), solid('machines/a/active.1.0', 64, 64, 7), solid('machines/a/idle.0.0', 64, 64, 8)];
  const { atlas } = pack(sprites);
  const at = (name) => atlas.sprites.find((sprite) => sprite.name === name);
  expect(atlas.sprites.length).toBe(3);
  expect([at('machines/a/active.1.0').x, at('machines/a/active.1.0').y]).toEqual([at('machines/a/idle.1.0').x, at('machines/a/idle.1.0').y]);
  expect([at('machines/a/idle.0.0').x, at('machines/a/idle.0.0').y]).not.toEqual([at('machines/a/idle.1.0').x, at('machines/a/idle.1.0').y]);
});

test('a sprite that breaks the art standard is refused with the reason', () => {
  expect(refusal('floors/a', solid('floors/a', 64, 33, 1))).toContain('64 by 32');
  expect(refusal('fx/a', solid('fx/a', 20, 20, 1))).toContain('16 by 16');
  expect(refusal('fx/a', solid('fx/a', 16, 16, 1))).toBe('');
  expect(refusal('people/a/idle.0.0', solid('people/a/idle.0.0', 18, 30, 1))).toContain('16 by 30');
  expect(refusal('machines/a/idle.0.0', solid('machines/a/idle.0.0', 70, 64, 1))).toContain('multiple of 32');
  expect(refusal('Machines/A', solid('Machines/A', 64, 64, 1))).toContain('lowercase');
  const opaque = solid('machines/a/idle.0.0', 64, 64, 1);
  opaque.pixels[3] = 255;
  expect(refusal('machines/a/idle.0.0', opaque)).toContain('background');
  expect(() => pack([solid('floors/a', 64, 33, 1)])).toThrow('floors/a');
  expect(refusal('machines/a/idle.0.0', solid('machines/a/idle.0.0', 96, 64, 1))).toBe('');
});

test('sprites that cannot fit in 2048 by 2048 are refused', () => {
  const sprites = Array.from({ length: 5 }, (_, i) => ({ name: `machines/m${i}/idle.0.0`, width: 1024, height: 1024 }));
  expect(() => layout(sprites)).toThrow('do not fit');
});

test('packPages splits machines and other sprites across two pages with stable names', () => {
  const sprites = [
    solid('machines/a/idle.0.0', 64, 96, 10),
    solid('floors/c', 64, 32, 30),
    solid('world/mat', 64, 32, 40),
  ];
  const { images, files, atlas } = packPages(sprites);
  expect(images.length).toBe(2);
  expect(files).toEqual(['art/atlas.png', 'art/atlas2.png']);
  expect(atlas.pages).toEqual(['atlas.tex', 'atlas2.tex']);
  expect(atlas.sprites.find((s) => s.name === 'machines/a/idle.0.0').page).toBe(0);
  expect(atlas.sprites.find((s) => s.name === 'floors/c').page).toBe(1);
  expect(atlas.sprites.find((s) => s.name === 'world/mat').page).toBe(1);
});

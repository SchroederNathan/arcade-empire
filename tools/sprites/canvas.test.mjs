import { expect, test } from 'bun:test';
import { Canvas, hash2, ramp } from './canvas.mjs';
import { GLOW_SIZE, renderGlow } from './glow.mjs';

test('blend performs Porter-Duff straight-alpha source-over compositing', () => {
  const c = new Canvas(4, 4);
  c.set(1, 1, [200, 100, 0, 255]);
  c.blend(1, 1, [0, 100, 200, 128]);
  const [r, g, b, a] = c.get(1, 1);
  expect(a).toBe(255);
  expect(r).toBeGreaterThanOrEqual(98);
  expect(r).toBeLessThanOrEqual(101);
  expect(g).toBe(100);
  expect(b).toBeGreaterThanOrEqual(99);
  expect(b).toBeLessThanOrEqual(102);
});

test('outerOutline paints only transparent borders and preserves interior pixels', () => {
  const c = new Canvas(8, 8);
  c.set(3, 3, '#ff4080');
  c.set(4, 3, '#ff4080');
  c.outerOutline('#1a1026', { selout: true });
  expect(c.get(3, 3)).toEqual([255, 64, 128, 255]);
  expect(c.get(4, 3)).toEqual([255, 64, 128, 255]);
  expect(c.alpha(2, 3)).toBe(255);
  expect(c.alpha(5, 3)).toBe(255);
  expect(c.alpha(3, 2)).toBe(255);
  expect(c.alpha(3, 4)).toBe(255);
  expect(c.alpha(2, 2)).toBe(0);
});

test('ramp returns five distinct ordered shading steps', () => {
  const steps = ramp('#ff66aa');
  expect(steps.length).toBe(5);
  expect(steps[2]).toBe('#ff66aa');
  expect(steps[0]).not.toBe(steps[2]);
  expect(steps[4]).not.toBe(steps[2]);
});

test('hash2 scatters deterministically without lattice stripes', () => {
  const cols = new Set();
  for (let y = 0; y < 32; y++) {
    for (let x = 0; x < 32; x++) {
      if (hash2(x, y, 7) < 0.08) cols.add((x - y + 32) % 32);
    }
  }
  expect(cols.size).toBeGreaterThan(12);
});

test('glow texture has a clear 4px border and bright white centre', () => {
  const img = renderGlow();
  expect([img.width, img.height]).toEqual([GLOW_SIZE, GLOW_SIZE]);
  expect(img.pixels[3]).toBe(0);
  expect(img.pixels[(3 * GLOW_SIZE + 32) * 4 + 3]).toBe(0);
  const mid = (32 * GLOW_SIZE + 32) * 4;
  expect(img.pixels[mid]).toBe(255);
  expect(img.pixels[mid + 3]).toBeGreaterThan(240);
});

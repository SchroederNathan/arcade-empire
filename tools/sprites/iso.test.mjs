import { expect, test } from 'bun:test';
import { IsoCanvas, drawParts, rotatePoint, rotatedFootprint } from './iso.mjs';

const opaque = (canvas, x, y) => canvas.alpha(x, y) === 255;

test('floor tiles are 64 by 32 and join their neighbours with no gap and no overlap', () => {
  const canvas = new IsoCanvas([1, 1], 0);
  canvas.quad([0, 0, 1, 1], 0, '#ffffff');
  expect([canvas.width, canvas.height]).toEqual([64, 32]);
  expect(opaque(canvas, 32, 16)).toBe(true);
  for (const [x, y] of [[0, 0], [63, 0], [0, 31], [63, 31]]) expect(opaque(canvas, x, y)).toBe(false);
  for (let y = 0; y < 32; y++) {
    for (let x = 0; x < 64; x++) {
      const covers = [[0, 0], [32, 16], [-32, 16], [32, -16], [-32, -16]].filter(([dx, dy]) => opaque(canvas, x - dx, y - dy));
      expect(covers.length).toBe(1);
    }
  }
});

test('the south corner of a footprint is on the bottom row, `width` half tiles from the left', () => {
  for (const footprint of [[1, 1], [2, 1], [1, 3]]) {
    const canvas = new IsoCanvas(footprint, 40);
    expect(canvas.project(footprint[0], footprint[1])).toEqual([footprint[0] * 32, canvas.height]);
  }
});

test('four quarter turns return a point to its place', () => {
  let point = [0.25, 1.5], footprint = [1, 2];
  for (let turn = 0; turn < 4; turn++) {
    point = rotatePoint(point, footprint, 1);
    footprint = rotatedFootprint(footprint, 1);
  }
  expect(point).toEqual([0.25, 1.5]);
  expect(footprint).toEqual([1, 2]);
});

test('one quarter turn moves the tile in front of a 1 by 1 item from +y to -x', () => {
  expect(rotatePoint([0.5, 1.5], [1, 1], 1)).toEqual([-0.5, 0.5]);
  expect(rotatePoint([0.5, 1.5], [1, 1], 3)).toEqual([1.5, 0.5]);
});

test('a front face shows on the +y wall at rotation 0 and on the +x wall at rotation 3', () => {
  const part = { x: 0, y: 0, w: 1, d: 1, h: 32, colour: '#808080', faces: [{ side: 'front', u: [0.2, 0.8], v: [0.2, 0.8], colour: '#ff0000' }] };
  const red = (rotation) => {
    const canvas = new IsoCanvas([1, 1], 32);
    drawParts(canvas, [1, 1], rotation, [part]);
    const found = { left: 0, right: 0 };
    for (let y = 0; y < canvas.height; y++) {
      for (let x = 0; x < canvas.width; x++) {
        const at = (y * canvas.width + x) * 4;
        if (canvas.pixels[at] === 255 && canvas.pixels[at + 1] === 0) found[x < 32 ? 'left' : 'right']++;
      }
    }
    return found;
  };
  expect(red(0).left).toBeGreaterThan(100);
  expect(red(0).right).toBe(0);
  expect(red(3).right).toBeGreaterThan(100);
  expect(red(3).left).toBe(0);
  expect(red(1)).toEqual({ left: 0, right: 0 });
  expect(red(2)).toEqual({ left: 0, right: 0 });
});

test('topological 3D box sort draws an interior claw below the top canopy', () => {
  const claw = { x: 0.42, y: 0.44, z: 36, w: 0.16, d: 0.16, h: 16, colour: '#cccccc' };
  const canopy = { x: 0.12, y: 0.12, z: 54, w: 0.76, d: 0.76, h: 10, colour: '#ff4fd8' };
  const canvas = new IsoCanvas([1, 1], 72);
  drawParts(canvas, [1, 1], 0, [claw, canopy]);
  const [cx, cy] = canvas.project(0.5, 0.5, 58);
  const pixel = canvas.get(Math.round(cx), Math.round(cy));
  expect(pixel[0]).toBeGreaterThan(180);
  expect(pixel[1]).toBeLessThan(170);
});

test('glass chamber leaves interior props visible through tinted panes', () => {
  const canvas = new IsoCanvas([1, 1], 80);
  canvas.glass({
    x: 0.14, y: 0.14, z: 24, w: 0.72, d: 0.72, h: 36,
    tint: '#9fe8ff', back: '#16233f', floor: '#ffd6ec',
    props: [{ x: 0.35, y: 0.35, z: 24, w: 0.3, d: 0.3, h: 14, colour: '#ff2255' }],
  });
  const [px, py] = canvas.project(0.5, 0.5, 31);
  const [r, g, b, a] = canvas.get(Math.round(px), Math.round(py));
  expect(a).toBe(255);
  expect(r).toBeGreaterThan(140);
  expect(b).toBeGreaterThan(60);
});

import { expect, test } from 'bun:test';
import { deflateSync } from 'node:zlib';
import { decodePng, encodePng } from './png.mjs';

test('an encoded image decodes to the same pixels', () => {
  const pixels = Uint8Array.from({ length: 5 * 3 * 4 }, (_, i) => (i * 37) % 256);
  const decoded = decodePng(encodePng({ width: 5, height: 3, pixels }));
  expect(decoded.width).toBe(5);
  expect(decoded.height).toBe(3);
  expect([...decoded.pixels]).toEqual([...pixels]);
});

test('the encoder writes a file that another PNG reader accepts', async () => {
  const pixels = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128]);
  const file = `${import.meta.dir}/.png-test.png`;
  await Bun.write(file, encodePng({ width: 2, height: 1, pixels }));
  const described = Bun.spawnSync(['file', file]).stdout.toString();
  await Bun.file(file).delete();
  expect(described).toContain('PNG image data, 2 x 1, 8-bit/color RGBA');
});

test('the decoder reverses the Paeth, average, up and sub filters', () => {
  const width = 3, height = 5, stride = width * 4;
  const pixels = Uint8Array.from({ length: stride * height }, (_, i) => (i * 53 + 11) % 256);
  const paeth = (a, b, c) => {
    const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
    return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
  };
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = y;
    for (let x = 0; x < stride; x++) {
      const left = x >= 4 ? pixels[y * stride + x - 4] : 0, up = y ? pixels[(y - 1) * stride + x] : 0, corner = y && x >= 4 ? pixels[(y - 1) * stride + x - 4] : 0;
      const predicted = [0, left, up, (left + up) >> 1, paeth(left, up, corner)][y];
      raw[y * (stride + 1) + 1 + x] = (pixels[y * stride + x] - predicted) & 0xff;
    }
  }
  const reference = encodePng({ width, height, pixels });
  const idatAt = reference.indexOf('IDAT') - 4, idatLength = reference.readUInt32BE(idatAt);
  const body = deflateSync(raw);
  const head = Buffer.alloc(8);
  head.writeUInt32BE(body.length, 0);
  head.write('IDAT', 4, 'latin1');
  const filtered = Buffer.concat([reference.subarray(0, idatAt), head, body, Buffer.alloc(4), reference.subarray(idatAt + 12 + idatLength)]);
  expect([...decodePng(filtered).pixels]).toEqual([...pixels]);
});

test('a file that is not a PNG is refused', () => {
  expect(() => decodePng(Buffer.from('GIF89a..........'))).toThrow('not a PNG');
});

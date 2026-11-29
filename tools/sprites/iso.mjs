import { Canvas, shade } from './canvas.mjs';

export const TILE_WIDTH = 64;
export const TILE_HEIGHT = 32;
const HALF_W = TILE_WIDTH / 2, HALF_H = TILE_HEIGHT / 2;

/** Rotates the point `(x, y)` of a `width` by `depth` footprint by `rotation` quarter turns. */
export function rotatePoint([x, y], [width, depth], rotation) {
  return [[x, y], [depth - y, x], [width - x, depth - y], [y, width - x]][rotation & 3];
}

export function rotatedFootprint([width, depth], rotation) {
  return rotation & 1 ? [depth, width] : [width, depth];
}

/**
 * A canvas for one sprite of a `width` by `depth` tile footprint with `tall` pixels above the
 * footprint's north corner. The footprint's south corner is on the bottom edge, `width` half tiles
 * from the left. The game anchors the sprite there.
 */
export class IsoCanvas extends Canvas {
  constructor([width, depth], tall) {
    super((width + depth) * HALF_W, (width + depth) * HALF_H + tall);
    this.origin = [depth * HALF_W, tall];
  }

  /** Projects a point in tile units, `z` in pixels above the floor, to canvas pixels. */
  project(x, y, z = 0) {
    return [this.origin[0] + (x - y) * HALF_W, this.origin[1] + (x + y) * HALF_H - z];
  }

  /** Fills the floor quad `[x0, x1] x [y0, y1]` at height `z`. */
  quad([x0, y0, x1, y1], z, colour) {
    this.fill([this.project(x0, y0, z), this.project(x1, y0, z), this.project(x1, y1, z), this.project(x0, y1, z)], colour);
  }

  /** Fills part of the wall that faces +y. `u` runs along x and `v` up from `z0`. */
  left([x0, x1], y, [z0, z1], colour) {
    this.fill([this.project(x0, y, z1), this.project(x1, y, z1), this.project(x1, y, z0), this.project(x0, y, z0)], colour);
  }

  /** Fills part of the wall that faces +x. */
  right(x, [y0, y1], [z0, z1], colour) {
    this.fill([this.project(x, y0, z1), this.project(x, y1, z1), this.project(x, y1, z0), this.project(x, y0, z0)], colour);
  }

  /** Draws a box lit from the top left: the top is lightest and the +x wall is darkest. */
  box({ x, y, z = 0, w, d, h, colour, top = shade(colour, 1.25), right = shade(colour, 0.7) }) {
    this.left([x, x + w], y + d, [z, z + h], colour);
    this.right(x + w, [y, y + d], [z, z + h], right);
    this.quad([x, y, x + w, y + d], z + h, top);
  }
}

/**
 * Draws boxes in painter's order for one rotation. Each part is a box in the footprint's
 * unrotated coordinates and may carry `faces`: rectangles on one of its walls, named by the
 * unrotated direction the wall faces (`front` is +y, then `left`, `back`, `right` clockwise).
 */
export function drawParts(canvas, footprint, rotation, parts) {
  const turned = parts.map((part) => {
    const a = rotatePoint([part.x, part.y], footprint, rotation), b = rotatePoint([part.x + part.w, part.y + part.d], footprint, rotation);
    return { ...part, x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(a[0] - b[0]), d: Math.abs(a[1] - b[1]) };
  });
  turned.sort((p, q) => p.x + p.y + (p.z ?? 0) / 64 - (q.x + q.y + (q.z ?? 0) / 64));
  const sides = ['front', 'left', 'back', 'right'];
  for (const part of turned) {
    canvas.box(part);
    for (const face of part.faces ?? []) {
      const facing = (sides.indexOf(face.side) + rotation) & 3, z = part.z ?? 0;
      const [u0, u1] = face.u, [v0, v1] = face.v, heights = [z + v0 * part.h, z + v1 * part.h];
      if (facing === 0) canvas.left([part.x + u0 * part.w, part.x + u1 * part.w], part.y + part.d, heights, face.colour);
      if (facing === 3) canvas.right(part.x + part.w, [part.y + u0 * part.d, part.y + u1 * part.d], heights, face.colour);
    }
    for (const patch of part.tops ?? []) {
      const a = rotatePoint([patch.x, patch.y], footprint, rotation), b = rotatePoint([patch.x + patch.w, patch.y + patch.d], footprint, rotation);
      canvas.quad([Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])], (part.z ?? 0) + part.h, patch.colour);
    }
  }
}

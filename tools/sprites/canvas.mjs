/** Parses `#rrggbb` or `#rrggbbaa` to `[r, g, b, a]`. */
export function rgba(hex) {
  const digits = hex.replace('#', '');
  if (!/^([0-9a-f]{6}|[0-9a-f]{8})$/i.test(digits)) throw new Error(`rgba: ${hex}`);
  const n = (at) => parseInt(digits.slice(at, at + 2), 16);
  return [n(0), n(2), n(4), digits.length === 8 ? n(6) : 255];
}

/** Scales the RGB channels of a hex colour. A factor above 1 lightens it. */
export function shade(hex, factor) {
  const [r, g, b, a] = rgba(hex);
  const channel = (v) => Math.max(0, Math.min(255, Math.round(v * factor))).toString(16).padStart(2, '0');
  return `#${channel(r)}${channel(g)}${channel(b)}${a.toString(16).padStart(2, '0')}`;
}

export class Canvas {
  constructor(width, height) {
    this.width = width;
    this.height = height;
    this.pixels = new Uint8Array(width * height * 4);
  }

  set(x, y, colour) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    this.pixels.set(typeof colour === 'string' ? rgba(colour) : colour, (y * this.width + x) * 4);
  }

  alpha(x, y) {
    return x < 0 || y < 0 || x >= this.width || y >= this.height ? 0 : this.pixels[(y * this.width + x) * 4 + 3];
  }

  /** Fills a polygon. A pixel is inside when its centre is inside (even-odd rule). */
  fill(points, colour) {
    const value = rgba(colour);
    const top = Math.max(0, Math.floor(Math.min(...points.map((p) => p[1]))));
    const bottom = Math.min(this.height - 1, Math.ceil(Math.max(...points.map((p) => p[1]))));
    for (let y = top; y <= bottom; y++) {
      const centre = y + 0.5, crossings = [];
      for (let i = 0; i < points.length; i++) {
        const [ax, ay] = points[i], [bx, by] = points[(i + 1) % points.length];
        if (ay <= centre === by <= centre) continue;
        crossings.push(ax + ((centre - ay) / (by - ay)) * (bx - ax));
      }
      crossings.sort((a, b) => a - b);
      for (let i = 0; i + 1 < crossings.length; i += 2) {
        for (let x = Math.max(0, Math.ceil(crossings[i] - 0.5)); x <= Math.min(this.width - 1, Math.floor(crossings[i + 1] - 0.5)); x++) this.set(x, y, value);
      }
    }
  }

  rect(x, y, width, height, colour) {
    const value = rgba(colour);
    for (let j = y; j < y + height; j++) for (let i = x; i < x + width; i++) this.set(i, j, value);
  }

  /** Recolours each opaque pixel that touches a transparent pixel or the image edge. */
  outline(colour) {
    const value = rgba(colour), edge = [];
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        if (this.alpha(x, y) && !(this.alpha(x - 1, y) && this.alpha(x + 1, y) && this.alpha(x, y - 1) && this.alpha(x, y + 1))) edge.push([x, y]);
      }
    }
    for (const [x, y] of edge) this.set(x, y, value);
  }

  image() {
    return { width: this.width, height: this.height, pixels: this.pixels };
  }
}

import { expect, test } from "bun:test";
import { mercator } from "./ground";
import { albers, lonlat } from "./look";
import { blank, bright, Relief, shade, VIEW } from "./relief";

const SCREENS = { phone: [390, 844], laptop: [1440, 900], "2560 wide": [2560, 1440], "4K": [3840, 2160] } as const;
/** Metres to a pixel, from the whole country to a street. */
const SCALES = Array.from({ length: 90 }, (_, i) => 6000 / 1.1 ** i);

test("every view has ground under all of it, on any screen, without too many tiles", () => {
  for (const [w, h] of Object.values(SCREENS))
    for (const [lon, lat] of [[-98, 39], [-95.4, 29.8], [-104, 48.6]] as const)
      for (const metres of SCALES) {
        const [x, y] = albers(lon, lat);
        for (const kind of ["photo", "terrain"] as const) {
          const { z, tiles } = Relief.cover(kind, { x, y, scale: 1 / metres }, w, h), has = new Set(tiles.map(String));
          expect(tiles.length).toBeGreaterThan(0);
          expect(tiles.length).toBeLessThanOrEqual(VIEW);
          for (const [a, b] of [[0, 0], [-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]] as const) {
            const [u, v] = mercator(...lonlat(x + a * w * metres, y + b * h * metres));
            // Off the edge of the projection, or of the web's own square map, there is nothing to draw.
            if (!(u >= 0 && u < 1 && v >= 0 && v < 1)) continue;
            expect(has.has(`${Math.floor(u * 2 ** z)},${Math.floor(v * 2 ** z)}`)).toBe(true);
          }
        }
      }
});

test("a laptop's tiles are drawn at about their own size", () => {
  const [x, y] = albers(-98, 39);
  for (const metres of SCALES.filter((m) => m < 4000 && m > 4)) {
    const { z } = Relief.cover("photo", { x, y, scale: 1 / metres }, 1440, 900);
    const pixels = (156543.034 * Math.cos((39 * Math.PI) / 180) * 256) / 2 ** z / metres;
    expect(pixels).toBeGreaterThan(130);
    expect(pixels).toBeLessThan(300);
  }
});

const picture = (point: (i: number) => number[]) => new Uint8ClampedArray(Array.from({ length: 256 }, (_, i) => point(i)).flat());
test("a photograph with nothing in it is told from one with an edge, and from one with a white roof", () => {
  const field = [104, 112, 78, 255];
  expect(blank(picture(() => [0, 0, 0, 255]))).toBe("all");
  expect(blank(picture(() => [255, 255, 255, 255]))).toBe("all");
  // Clear, whatever colour is written under it.
  expect(blank(picture(() => [104, 112, 78, 0]))).toBe("all");
  expect(blank(picture((i) => (i < 90 ? [0, 0, 0, 0] : field)))).toBe("some");
  expect(blank(picture((i) => (i < 90 ? [255, 255, 255, 255] : field)))).toBe("some");
  expect(blank(picture((i) => (i < 2 ? [255, 255, 255, 255] : field)))).toBe("none");
  expect(blank(picture(() => field))).toBe("none");
});

test("the shade of the hills fades out as the photographs come close enough to show their own", () => {
  expect(shade(1 / 4000)).toBeCloseTo(0.9);
  expect(shade(1 / 20)).toBe(0);
  for (const [far, near] of [[300, 150], [150, 80], [80, 50]] as const) expect(shade(1 / near)).toBeLessThan(shade(1 / far) + 1e-9);
  // Dimmed at every zoom, so that a line over them is always the brighter.
  for (let z = 3; z <= 16; z++) expect(bright(z)).toBeLessThanOrEqual(0.62);
});

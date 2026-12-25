/** The water of the 3D view: what is asked of the National Map, and what is made of its answer. */
import { expect, test } from "bun:test";
import { mercator, unmercator } from "./ground";
import { address, ashore, SIDE, Water, type Square } from "./water";

/** The square of the web's map, `tiles` tiles wide at a zoom, about a place. */
const about = (lon: number, lat: number, zoom: number, tiles: number): Square => {
  const [u, v] = mercator(lon, lat), n = 2 ** zoom, x = Math.floor(u * n) - (tiles >> 1), y = Math.floor(v * n) - (tiles >> 1);
  return [x / n, y / n, (x + tiles) / n, (y + tiles) / n];
};

test("the picture asked for is of the right place, right way up, and drawn from the finest shapes", () => {
  for (const [lon, lat, zoom] of [[-90.09, 35.1, 14], [-90.09, 35.1, 11], [-122.4, 47.6, 11]] as const) {
    const box = about(lon, lat, zoom, 5), ask = new URL(address(box)).searchParams;
    const [west, south, east, north] = ask.get("bbox")!.split(",").map(Number) as [number, number, number, number], R = 6378137;
    // Back to degrees by the web map's own formula, written out here on its own.
    const lonOf = (x: number) => (x / R) * (180 / Math.PI), latOf = (y: number) => (Math.atan(Math.sinh(y / R)) * 180) / Math.PI;
    expect(west < east && south < north).toBe(true);
    expect(lonOf(west) < lon && lon < lonOf(east) && latOf(south) < lat && lat < latOf(north)).toBe(true);
    const [w, n] = unmercator(box[0], box[1]), [e, s] = unmercator(box[2], box[3]);
    for (const [got, want] of [[lonOf(west), w], [lonOf(east), e], [latOf(north), n], [latOf(south), s]] as const) expect(got).toBeCloseTo(want, 5);
    // The scale as the service reckons it. Its large-scale layers stop at 1:73,220.
    const dots = Number(ask.get("dpi")), scale = (east - west) / ((SIDE / dots) * 0.0254);
    expect(scale).toBeLessThan(73_220);
    const layers = JSON.parse(ask.get("dynamicLayers")!) as { definitionExpression: string }[];
    // Marsh (466), playa (361), dry wash (484) and beds dry for part of the year are not water to stand by.
    for (const { definitionExpression: d } of layers) expect(d).not.toMatch(/466|361|484/);
    expect(layers.map((l) => l.definitionExpression).join()).toMatch(/46003.*39001/);
  }
});

test("water is found where the picture has it, and nowhere past its edge", () => {
  const box: Square = [0.2, 0.3, 0.3, 0.4], mask = new Uint8Array(SIDE * SIDE);
  // A lake in the north-east quarter.
  for (let y = 0; y < SIDE / 2; y++) mask.fill(255, y * SIDE + SIDE / 2, (y + 1) * SIDE);
  const water = new Water(box, mask);
  expect(water.any).toBe(true);
  expect(water.at(0.28, 0.32)).toBe(true);
  expect(water.at(0.22, 0.32)).toBe(false);
  expect(water.at(0.28, 0.38)).toBe(false);
  for (const [u, v] of [[0.31, 0.32], [0.28, 0.29], [0.19, 0.32], [0.3001, 0.32]] as const) expect(water.at(u, v)).toBe(false);
  // The ground's own rim lies on the edge itself.
  expect(water.at(0.3, 0.3)).toBe(true);
  expect(new Water(box, new Uint8Array(SIDE * SIDE)).any).toBe(false);
});

test("the sea goes on past the last shapes and photographs, but not onto land nor over a photograph", () => {
  const water = new Water([0, 0, 1, 1], new Uint8Array(SIDE * SIDE));
  // Photographs end at u = 0.5. East of it the ground is under the sea in the north and dry in the south.
  water.offshore((u) => u > 0.5, (_, v) => (v < 0.5 ? -20 : 4));
  expect(water.at(0.75, 0.25)).toBe(true);
  expect(water.at(0.75, 0.75)).toBe(false);
  // Below the sea but photographed as land, as in the Imperial Valley.
  expect(water.at(0.25, 0.25)).toBe(false);
});

test("a dig chosen in a river moves along the line to the nearer bank, with room to stand", () => {
  // A line that comes from the west, bends in mid-river and leaves to the north-east. The river runs north, 400 m wide.
  const line = [[-2000, 0], [100, 0], [1100, -1000]] as const, river = (x: number) => x > -250 && x < 150;
  const bank = ashore(line, river)!;
  // The east bank is 50 m past the bend and nearer, though the line slants there.
  expect(bank.at[0]).toBeGreaterThanOrEqual(165);
  expect(bank.at[0]).toBeLessThan(170);
  expect(bank.at[1]).toBeCloseTo(100 - bank.at[0], 6);
  expect(bank.gone).toBeCloseTo(100 + (bank.at[0] - 100) * Math.SQRT2, 6);
  expect(bank.way[0]).toBeCloseTo(Math.SQRT1_2, 6);
  expect(bank.way[1]).toBeCloseTo(-Math.SQRT1_2, 6);
  // Dry ground is left alone, and a line that never comes ashore says so.
  expect(ashore(line, () => false)).toMatchObject({ at: [0, 0], gone: 0 });
  expect(ashore(line, () => true)).toBeUndefined();
});

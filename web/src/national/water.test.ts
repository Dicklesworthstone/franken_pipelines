/** The water of the 3D view: what is asked of the National Map, and what is made of its answer. */
import { expect, test } from "bun:test";
import { mercator, unmercator } from "./ground";
import { address, ashore, filled, share, SIDE, tiles, Water, type Square, whole } from "./water";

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
    const layers = JSON.parse(ask.get("dynamicLayers")!) as { definitionExpression: string; drawingInfo: { renderer: { symbol: { color: number[] } } } }[];
    const paint = layers.map((l) => ({ what: l.definitionExpression, colour: l.drawingInfo.renderer.symbol.color.join() }));
    // Marsh (466), playa (361), dry wash (484) and beds dry for part of the year are not water to stand by.
    for (const { what, colour } of paint) if (colour === "0,0,255,255") expect(what).not.toMatch(/466|361|484/);
    expect(paint.map((l) => l.what).join()).toMatch(/46003.*39001/);
    // Marsh is laid as land over the estuary it is part of, and under the ponds and creeks in it.
    const place = (code: string) => paint.findIndex((l) => l.what.includes(code)), marsh = place("466");
    expect(paint[marsh]!.colour).toBe("255,0,0,255");
    for (const code of ["460", "390"]) expect(place(code)).toBeLessThan(marsh);
    expect(place("493")).toBeGreaterThan(marsh);
    expect(paint.filter((l) => l.what.includes("493")).length).toBe(1);
  }
});

test("only water counts as water in the service's picture, also where it mixes colours at an edge", () => {
  // Water, marsh, clear ground, marsh half over clear ground, marsh a quarter over water, and water half over clear ground.
  const seen = share(new Uint8ClampedArray([[0, 0, 255, 255], [255, 0, 0, 255], [0, 0, 0, 0], [255, 137, 137, 255], [64, 0, 191, 255], [127, 127, 255, 255]].flat()));
  expect([...seen]).toEqual([255, 0, 0, 0, 191, 128]);
});

/** A picture like the ready-made tiles', from a rule that says what is drawn at a pixel. */
const drawing = (side: number, at: (x: number, y: number) => "water" | "line" | "name" | "") => {
  const colours = { water: [203, 230, 255, 255], line: [120, 176, 240, 255], name: [36, 51, 92, 255], "": [0, 0, 0, 0] };
  return new Uint8ClampedArray(Array.from({ length: side * side }, (_, i) => colours[at(i % side, Math.floor(i / side))]).flat());
};

test("water is read off a ready-made tile under a name, a stream and its own edge, and not where those are on land", () => {
  // West of 512 is a lake with a name and a stream across it. East of it are a stream and a name on dry land.
  const image = drawing(SIDE, (x, y) => (y >= 300 && y < 303 ? "line" : x > 200 && x < 800 && y > 600 && y < 640 && (x + y) % 9 < 3 ? "name" : x < 511 ? "water" : x === 511 ? "line" : ""));
  const water = new Water([0, 0, 1, 1], filled(image, SIDE)), at = (x: number, y: number) => water.at((x + 0.5) / SIDE, (y + 0.5) / SIDE);
  for (const [x, y] of [[0, 0], [100, 300], [100, 301], [100, 302], [510, 700], [0, SIDE - 1]] as const) expect(at(x, y)).toBe(true);
  for (const [x, y] of [[512, 0], [900, 301], [SIDE - 1, SIDE - 1]] as const) expect(at(x, y)).toBe(false);
  // Every pixel of the name is water over the lake, and none is over land.
  for (let y = 601; y < 640; y++) for (let x = 201; x < 800; x++) if (x < 508 || x > 515) expect(at(x, y)).toBe(x < 511);
});

test("a picture of another size is brought to the same one, without its shores moving", () => {
  for (const side of [320, 1280]) {
    const water = new Water([0, 0, 1, 1], filled(drawing(side, (x, y) => (x < side / 4 && y < side / 2 ? "water" : "")), side));
    for (const [u, v, wet] of [[0.247, 0.1, true], [0.253, 0.1, false], [0.1, 0.497, true], [0.1, 0.503, false], [0.9, 0.9, false]] as const) expect(water.at(u, v)).toBe(wet);
    expect(water.mask.length).toBe(SIDE * SIDE);
  }
});

test("the ready-made tiles take in the whole square, at the usual zoom and two further out", () => {
  // At Memphis and where the Mississippi ends the wide square lies over the edge of two blocks of tiles, at column 512.
  for (const [lon, lat, zoom] of [[-90.09, 35.1, 14], [-122.4, 47.6, 11], [-90.09, 35.1, 11], [-89.9, 29.6, 11]] as const)
    for (const out of [0, 2]) {
      const box = about(lon, lat, zoom, 5), { side, all, held } = tiles(box, out), n = 2 ** (zoom - out);
      expect(side).toBe(out ? 320 : 1280);
      // The questions which tiles there are name just these, by the zoom, the first row and column and how many of each. None goes over the edge of a block.
      const asked = held.flatMap(({ url, count }) => {
        const [z, top, left, wide, high] = url.split("/tilemap/")[1]!.split("?")[0]!.split("/").map(Number) as [number, number, number, number, number];
        expect(count).toBe(wide * high);
        expect([Math.floor(top / 128), Math.floor(left / 128)]).toEqual([Math.floor((top + high - 1) / 128), Math.floor((left + wide - 1) / 128)]);
        return Array.from({ length: count }, (_, i) => `/tile/${z}/${top + Math.floor(i / wide)}/${left + (i % wide)}`);
      });
      expect(asked.sort()).toEqual(all.map((t) => t.url.slice(t.url.indexOf("/tile/"))).sort());
      expect(held.length).toBe(zoom === 11 && lon > -100 ? 2 : 1);
      if (!out) expect(all.length).toBe(25);
      const covered = new Set<string>();
      for (const { url, x, y } of all) {
        const [z, row, column] = url.split("/").slice(-3).map(Number) as [number, number, number];
        expect(z).toBe(zoom - out);
        // Each lies where the web map has it, reckoned from the square's own corner.
        expect(x / side).toBeCloseTo((column / n - box[0]) / (box[2] - box[0]), 9);
        expect(y / side).toBeCloseTo((row / n - box[1]) / (box[3] - box[1]), 9);
        for (let i = Math.max(0, x); i < Math.min(side, x + 256); i += 32) for (let j = Math.max(0, y); j < Math.min(side, y + 256); j += 32) covered.add(`${i},${j}`);
      }
      expect(covered.size).toBe((side / 32) ** 2);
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

test("tiles are only asked for where the National Map says it has every one of them", () => {
  // Its answers for Louisiana and for North Dakota at the finer zoom, and one for a square that is held in part.
  expect(whole({ data: Array(25).fill(1) }, 25)).toBe(true);
  expect(whole({ error: { code: 422, message: "Tiles not present" } } as object, 25)).toBe(false);
  expect(whole({ data: [...Array(24).fill(1), 0] }, 25)).toBe(false);
  // What it says when asked over the edge of a block: only what the first one has.
  expect(whole({ data: Array(15).fill(1) }, 25)).toBe(false);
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

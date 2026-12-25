/** Grass in the 3D view: that the photograph's colour says rightly where it grows, and that none stands where it can't. */
import { expect, test } from "bun:test";
import { beyond } from "./earthwork";
import { cover, tufts } from "./grass";
import { air, still } from "./ground";

/** Average colours of the page's own photographs with the haze out, a square of 500 m each, at places known for what grows there. */
const GRASSLAND = {
  "prairie on Northern Border, Montana": [149, 140, 115],
  "badlands edge, North Dakota": [88, 95, 72],
  "Flint Hills, Kansas": [86, 110, 66],
  "Sandhills, Nebraska": [106, 114, 71],
  "Pawnee grassland, Colorado": [125, 113, 83],
  "Texas panhandle": [126, 114, 86],
  "hills by Livermore, California": [90, 93, 79],
} as const;
const DESERT = { "Loving County, Texas": [180, 165, 148], "San Rafael, Utah": [204, 192, 178] } as const;

test("prairie is grass, green or dry, and desert, road and red clay are not", () => {
  const share = (all: Record<string, readonly [number, number, number]>) => Object.values(all).map((c) => cover(...c));
  expect(Math.min(...share(GRASSLAND))).toBeGreaterThan(0.45);
  expect(Math.max(...share(DESERT))).toBeLessThan(0.1);
  // Scrub lies between: colour alone can't tell the Mojave's dry shrubs from thin dry grass, so some is drawn there.
  const mojave = cover(102, 96, 83);
  expect(mojave > 0.15 && mojave < 0.45).toBe(true);
  // Concrete, asphalt and a tin roof, then clay.
  for (const grey of [200, 90, 235]) expect(cover(grey, grey, grey)).toBe(0);
  expect(cover(170, 105, 75)).toBe(0);
});

test("no grass stands in the dig, on the soil thrown out of it, or where the ground is bare", () => {
  const cut = { turn: 0.7, half: [6.5, 1.9] as [number, number], round: 0.8 };
  const spoil = { over: (x: number, z: number) => (Math.abs(x) < 6 && z < -3 && z > -8 ? 1 : -1) };
  // West of the dig the photograph shows grass, and east of it a road.
  const land = { height: (x: number, z: number) => 0.1 * x - 0.05 * z, colour: (x: number): [number, number, number] => (x < 0 ? [90, 110, 71] : [120, 120, 120]), water: () => false };
  const all = tufts(land, cut, spoil, 4000);
  expect(all.length).toBeGreaterThan(1000);
  for (const { at: [x, y, z], tall } of all) {
    const along = x * Math.cos(cut.turn) + z * Math.sin(cut.turn), over = z * Math.cos(cut.turn) - x * Math.sin(cut.turn);
    expect(beyond(cut, along, over)).toBeGreaterThanOrEqual(0.45);
    expect(spoil.over(along, over)).toBeLessThanOrEqual(0);
    // Half the photograph's own pixel past the edge of the road at most.
    expect(x).toBeLessThanOrEqual(1);
    expect(Math.abs(y - land.height(x, z))).toBeLessThan(0.02);
    expect(tall).toBeLessThanOrEqual(0.4);
  }
  expect(tufts({ ...land, colour: () => [199, 191, 176] }, cut, spoil, 4000).length).toBe(0);
  // A green pond south of the dig.
  const dry = tufts({ ...land, water: (_, z) => z > 6 }, cut, spoil, 4000);
  expect(dry.length).toBeGreaterThan(1000);
  expect(Math.max(...dry.map(({ at }) => at[2]))).toBeLessThanOrEqual(6);
});

test("still water is told from the flattest field, right up to its shore", () => {
  const n = 40, heights = new Float32Array(n * n), chance = (i: number) => Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1;
  // A round lake in the corner of a field that falls a metre in a kilometre, ploughed five centimetres deep, on pixels of 7 metres.
  const lake = (x: number, y: number) => Math.hypot(x - 12, y - 12) < 9;
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) heights[y * n + x] = lake(x, y) ? 312.4 : 313 + x * 0.007 + 0.05 * chance(y * n + x);
  const water = still(heights, n);
  let missed = 0, all = 0;
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      if (!lake(x, y)) expect(water[y * n + x]).toBe(0);
      else if (all++ >= 0 && !water[y * n + x]) missed++;
    }
  // Only the shore's sharpest corners are too tight for the measure.
  expect(missed / all).toBeLessThan(0.1);
});

test("haze comes off a photograph as light, and leaves it as bright as it was", () => {
  const light = (v: number) => (v <= 10.31 ? v / 3294.6 : ((v / 255 + 0.055) / 1.055) ** 2.4), shown = (l: number) => 255 * (l <= 0.0031308 ? 12.92 * l : 1.055 * l ** (1 / 2.4) - 0.055);
  // Fields, a wood and the shade under it, as they are and then through air that adds blue-green light.
  const true_ = [[120, 112, 80], [70, 95, 50], [160, 150, 118], [6, 7, 5]], haze = [0.012, 0.03, 0.034];
  const picture = (seen: number[][]) => Uint8ClampedArray.from(Array.from({ length: 4000 }, (_, i) => [...seen[i % 50 ? i % 3 : 3]!, 255]).flat());
  const hazy = true_.map((c) => c.map((v, k) => Math.round(shown(light(v) + haze[k]!)))), lut = air(picture(hazy)), out = hazy.map((c) => c.map((v, k) => lut[k]![v]!));
  const balance = ([r, g, b]: number[]) => [r! / g!, b! / g!];
  for (const k of [0, 1, 2]) {
    const [want, before, got] = [true_[k]!, hazy[k]!, out[k]!].map(balance) as [number[], number[], number[]];
    // Most of the cast is gone from every colour, though not all: shade is not quite black.
    for (const c of [0, 1]) expect(Math.abs(got[c]! - want[c]!)).toBeLessThan(0.45 * Math.abs(before[c]! - want[c]!) + 0.01);
  }
  const bright = (all: number[][]) => [0, 1, 2].reduce((sum, k) => sum + [0.2126, 0.7152, 0.0722].reduce((l, w, c) => l + w * light(all[k]![c]!), 0), 0);
  expect(bright(out) / bright(hazy)).toBeCloseTo(1, 1);
  // In a clear picture with no shade in it, the darkest soil is not taken for haze: its hue stays.
  const soil = air(picture([[180, 160, 120], [170, 150, 112], [190, 170, 130], [110, 96, 60]]));
  expect(Math.abs(soil[0][180]! / soil[2][120]! - 1.5)).toBeLessThan(0.2);
});

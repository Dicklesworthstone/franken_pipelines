/** The dig a pipe lies open in: that it meets the ground with no gap, and leaves the pipe clear. */
import { expect, test } from "bun:test";
import type { Mesh } from "three";
import { beyond, dug, earthworks, edge, heap, inside, OUT, type Pit, type Point, rounded } from "./earthwork";
import { dig, lie, outside, soilOf } from "./stand";

/** Sloping, uneven ground, with the floor and the pipe where the view lays them. */
function pit(pipes: readonly number[]): { pit: Pit; at: ReturnType<typeof dig>; laid: ReturnType<typeof lie> } {
  const at = dig(pipes), top = (x: number, z: number) => 0.06 * x - 0.09 * z + 0.04 * Math.sin(x) * Math.cos(z * 1.3), laid = lie(at, top);
  return { pit: { half: at.half, round: rounded(at.deep), deep: at.deep, top, bottom: laid.floor }, at, laid };
}
const SIZES = [[2], [8, 8], [24], [42], [48, 48, 48, 48], [30, 16], [42, 36, 24]];
const rows = (p: Pit) => edge(p, 700).map((at) => Array.from({ length: OUT }, (_, k) => dug(p, at, k)));

test("each pipe lies at its own width, three feet apart, the widest nearest to the visitor", () => {
  for (const sizes of SIZES) {
    const { lies, half, od } = dig(sizes);
    expect(lies.map((l) => l.od)).toEqual(sizes.map(outside).reverse());
    expect(lies.at(-1)!.od).toBe(od);
    lies.slice(1).forEach((l, i) => expect(l.z - l.od / 2 - (lies[i]!.z + lies[i]!.od / 2)).toBeCloseTo(0.9, 9));
    // As much room to work on either side.
    expect(half[1] - (lies.at(-1)!.z + od / 2)).toBeCloseTo(half[1] + (lies[0]!.z - lies[0]!.od / 2), 9);
  }
  expect(dig([48, 48, 48, 48, 48]).lies.length).toBe(4);
});

test("the edge goes once round the hole, on it all the way", () => {
  for (const sizes of SIZES) {
    const { pit: p } = pit(sizes), round = edge(p, 900);
    let long = 0, off = 0;
    round.forEach((at, i) => {
      // A step out along its own way is a step away from the hole.
      off = Math.max(off, Math.abs(beyond(p, at.x, at.z)), Math.abs(Math.hypot(...at.out) - 1), Math.abs(beyond(p, at.x + at.out[0] * 0.2, at.z + at.out[1] * 0.2) - 0.2));
      if (i) long += Math.hypot(at.x - round[i - 1]!.x, at.z - round[i - 1]!.z);
    });
    expect(off).toBeLessThan(1e-9);
    const [a, b] = p.half, r = p.round;
    expect(long).toBeCloseTo(4 * (a + b - 2 * r) + 2 * Math.PI * r, 2);
    expect(Math.hypot(round[0]!.x - round.at(-1)!.x, round[0]!.z - round.at(-1)!.z)).toBeLessThan(1e-9);
  }
});

test("no daylight shows where the dig meets the ground", () => {
  for (const sizes of SIZES) {
    const { pit: p } = pit(sizes), over = (q: Point) => q.y - p.top(q.x, q.z);
    let least = Infinity, last = -Infinity, back = 0;
    for (const row of rows(p)) {
      // The ground is taken away inside the hole. Where its edge is crossed the soil lies on top, and then it goes under.
      const k = row.findIndex((q) => beyond(p, q.x, q.z) > 0), [a, b] = [row[k - 1]!, row[k]!];
      const [da, db] = [beyond(p, a.x, a.z), beyond(p, b.x, b.z)], at = da / (da - db);
      least = Math.min(least, over(a) + at * (over(b) - over(a)));
      last = Math.max(last, over(row.at(-1)!));
      back += row.slice(k).filter((q) => beyond(p, q.x, q.z) <= 0).length;
    }
    expect(least).toBeGreaterThan(0.005);
    expect(last).toBeLessThan(-0.05);
    expect(back).toBe(0);
  }
});

test("the floor faces up everywhere, its middle too", () => {
  for (const sizes of SIZES) {
    const { pit: p, at } = pit(sizes), hole = earthworks(p, heap(p, at.lies.map((l) => l.od))).children[0] as Mesh, way = hole.geometry.getAttribute("normal");
    let least = Infinity, off = 0;
    for (let i = 0; i < way.count; i++) {
      off = Math.max(off, Math.abs(Math.hypot(way.getX(i), way.getY(i), way.getZ(i)) - 1));
      // The first six points of each row are floor, short of the crumbs at the foot of the wall.
      if (i % OUT < 6) least = Math.min(least, way.getY(i));
    }
    expect(off).toBeLessThan(1e-6);
    expect(least).toBeGreaterThan(0.8);
  }
});

test("the walls and the floor leave every pipe clear, and the pipe's ends are in the earth", () => {
  for (const sizes of SIZES) {
    const { pit: p, at, laid } = pit(sizes), od = at.od;
    const all = rows(p);
    let nearest = Infinity;
    for (const row of all)
      for (const q of row)
        for (const pipe of at.lies) {
          if (Math.abs(q.x) < p.half[0] - inside(at.deep) - 0.3) nearest = Math.min(nearest, Math.hypot(q.y - laid.axis(q.x) - (pipe.od - od) / 2, q.z - pipe.z) - pipe.od / 2);
        }
    // Earth touches no pipe, not even with the crumbs at the foot of the wall.
    expect(nearest).toBeGreaterThan(0);
    // The end wall at the height of the pipe's top stands inside the pipe's end.
    const wall = all.flat().filter((q) => q.x > p.half[0] - 1.2 && Math.abs(q.z) < od && q.deep > 0.95 && q.deep < at.deep - 0.1);
    expect(wall.length).toBeGreaterThan(0);
    expect(Math.max(...wall.map((q) => q.x))).toBeLessThan((at.long / 2) * Math.cos(Math.atan(laid.grade)));
  }
});

test("the earth takes the colour of bare ground in the photograph, and nothing from plants", () => {
  const over = (r: number, g: number, b: number) => soilOf({ colour: () => [r, g, b] }).toArray();
  expect(over(70, 110, 60)).toEqual([1, 1, 1]);
  // Montana's pale silt: lighter than the valley's brown, and more so in green and blue.
  const [r, g, b] = over(178, 166, 145) as [number, number, number];
  expect(r).toBeGreaterThan(1);
  expect(g).toBeGreaterThan(r);
  expect(b).toBeGreaterThanOrEqual(g);
  // Red Oklahoma clay keeps its red.
  const red = over(150, 84, 56) as [number, number, number];
  expect(red[0]).toBeGreaterThan(red[1]);
  // Half in grass, it goes half as far.
  let i = 0;
  const half = soilOf({ colour: () => (i++ % 2 ? [178, 166, 145] : [70, 110, 60]) }).toArray();
  expect(half[1]! ** 2).toBeCloseTo(g, 6);
  // However bright or dark the picture, never more than half as light again or three tenths darker.
  for (const c of [over(255, 255, 255), over(4, 4, 4)]) for (const k of c) expect(k > 0.7 && k < 1.5).toBe(true);
});

test("the heap is what came out, as far as it isn't held down, and stands clear of the lip", () => {
  for (const sizes of SIZES) {
    const { pit: p, at } = pit(sizes), spoil = heap(p, at.lies.map((l) => l.od));
    const step = 0.1;
    let soil = 0, near = -Infinity, astray = 0;
    const [wide, back] = [spoil.half[0] + 1, spoil.half[1] + 1];
    for (let x = -wide; x <= wide; x += step)
      for (let z = spoil.z - back; z <= spoil.z + back; z += step) {
        const y = Math.max(0, spoil.over(x, z));
        soil += y * step * step;
        if (!y) continue;
        near = Math.max(near, z);
        if (Math.abs(x) > spoil.half[0] + 0.15 || Math.abs(z - spoil.z) > spoil.half[1] + 0.15) astray++;
      }
    expect(astray).toBe(0);
    // Loose soil must be kept two feet back from the edge: 29 CFR 1926.651(j)(2).
    expect(-near - p.half[1]).toBeGreaterThan(0.61);
    const out = (at.deep * (2 * p.half[1] - 0.6 - 0.3 * at.deep) - at.lies.reduce((sum, l) => sum + (Math.PI * l.od ** 2) / 4, 0)) * 1.25 * 2 * p.half[0];
    expect(soil).toBeLessThan(out);
    if (spoil.high < 1.7) expect(soil).toBeGreaterThan(0.5 * out);
  }
});

import { expect, test } from "bun:test";
import { address, around, averages, match } from "./sharp";

const ROUND = 40075016.686, FINE = 256;
/** A made-up piece of country: a pale field, a green one and dark woods, with a grain of its own. */
const country = (n: number) => {
  const p = new Uint8ClampedArray(n * n * 4);
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const i = (y * n + x) * 4, s = x / n, t = y / n, grain = 14 * Math.sin(s * 190) * Math.sin(t * 170), base = t > 0.6 ? [46, 62, 40] : s < 0.5 ? [168, 146, 108] : [92, 128, 70];
      for (let c = 0; c < 3; c++) p[i + c] = base[c]! + grain;
      p[i + 3] = 255;
    }
  return p;
};
/** What the shader makes of the middle of one of the squares the colours are matched over, where no blending comes in. */
const laid = ({ was, want, gain }: ReturnType<typeof match>, sharp: Uint8ClampedArray, i: number, j: number, c: number) => {
  const x = i * 32 + 16, y = j * 32 + 16, k = (j * 8 + i) * 3 + c;
  return want[k]! + (sharp[(y * FINE + x) * 4 + c]! - was[k]!) * gain;
};

test("the sharper photograph takes in 1,200 metres of ground about the place, wherever it is", () => {
  for (const lat of [26, 38.6, 48.9]) {
    const [u0, v0, u1, v1] = around(0.23, 0.38, lat), metres = ROUND * Math.cos((lat * Math.PI) / 180);
    expect((u1 - u0) * metres).toBeCloseTo(1200, 6);
    expect((v1 - v0) * metres).toBeCloseTo(1200, 6);
    expect((u0 + u1) / 2).toBeCloseTo(0.23, 12);
    expect((v0 + v1) / 2).toBeCloseTo(0.38, 12);
  }
  // The middle of the web's map is 0 east and 0 north, and north is up although the shares count down from it.
  const url = new URL(address([0.5, 0.25, 0.75, 0.5], 2048));
  expect(url.searchParams.get("bbox")!.split(",").map(Number)).toEqual([0, 0, 10018754.17, 10018754.17]);
  expect(url.searchParams.get("size")).toBe("2048,2048");
});

test("averages are taken over the part of the picture asked for, and no other", () => {
  const p = new Uint8ClampedArray(8 * 8 * 4);
  for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) p.set([x < 4 ? 10 : 30, y < 4 ? 50 : 90, 200, 255], (y * 8 + x) * 4);
  expect([...averages(p, 8, [0, 0, 8, 8], 2)]).toEqual([10, 50, 200, 30, 50, 200, 10, 90, 200, 30, 90, 200]);
  expect([...averages(p, 8, [4, 4, 8, 8], 1)]).toEqual([30, 90, 200]);
});

test("a hazy photograph gets the colours and the contrast of the clear one it is laid over", () => {
  const now = country(FINE), hazy = now.map((v, i) => (i % 4 === 3 ? 255 : 0.5 * v + 74)), all = [0, 0, FINE, FINE] as const, how = match(hazy, now, FINE, all);
  expect(how.gain).toBeGreaterThan(1.9);
  expect(how.gain).toBeLessThan(2.1);
  let before = 0, after = 0;
  for (let j = 0; j < 8; j++)
    for (let i = 0; i < 8; i++)
      for (let c = 0; c < 3; c++) {
        const k = ((j * 32 + 16) * FINE + i * 32 + 16) * 4 + c;
        before = Math.max(before, Math.abs(hazy[k]! - now[k]!));
        after = Math.max(after, Math.abs(laid(how, hazy, i, j, c) - now[k]!));
      }
  expect(before).toBeGreaterThan(40);
  expect(after).toBeLessThan(4);
  // The same picture again is left as it is, and one with nothing in it is not blown up.
  expect(match(now, now, FINE, all).gain).toBeCloseTo(1, 6);
  expect(match(new Uint8ClampedArray(FINE * FINE * 4).fill(120), now, FINE, all).gain).toBe(2.2);
});

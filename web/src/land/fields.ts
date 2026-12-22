/**
 * What grows on every ten metres of the country, and where one field ends and the next begins, from two years of the
 * Department of Agriculture's Cropland Data Layer. A field is ground that grew the same things in both years, which is
 * how the department draws its own field boundaries. Rows run along a field's long axis. Used by bake.ts only.
 */
import { COVER, FIELD } from "./land";

/** The layer's codes for what is not a crop, as the page's covers. Every other code under 256 is a crop. */
const GROUND: Record<number, number> = {
  61: COVER.crops, // fallow
  63: COVER.mixed,
  64: COVER.shrub,
  65: COVER.bare,
  81: COVER.grass, // cloud
  82: COVER.houses,
  83: COVER.water,
  87: COVER.marsh,
  111: COVER.water,
  121: COVER.lawn,
  122: COVER.houses,
  123: COVER.streets,
  124: COVER.downtown,
  131: COVER.bare,
  141: COVER.broadleaf,
  142: COVER.evergreen,
  143: COVER.mixed,
  152: COVER.shrub,
  176: COVER.pasture,
  190: COVER.swamp,
  195: COVER.marsh,
};
const SMALL_GRAIN = new Set([21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 39, 205, 225, 226, 230, 231, 232, 233, 234, 235, 236, 237, 238, 240, 241, 254]);
/** What a field looks like in the middle of October, after that year's crop. */
const after = (code: number): number =>
  code === 1 || code === 12 || code === 13 || code === 4
    ? FIELD.corn
    : code === 5 || code === 42
      ? FIELD.soy
      : SMALL_GRAIN.has(code)
        ? FIELD.sown
        : code === 36 || code === 37 || code === 58 || code === 59 || code === 60
          ? FIELD.hay
          : FIELD.bare;

const AROUND = [[-1, -1], [0, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [0, 1], [1, 1]] as const;
/** Gives a cell that few of its neighbours agree with the commonest value among them. */
function settle(a: Uint8Array, n: number, few: number): Uint8Array {
  const out = a.slice();
  const count = new Map<number, number>();
  for (let j = 1; j < n - 1; j++)
    for (let i = 1; i < n - 1; i++) {
      const k = j * n + i;
      count.clear();
      for (const [x, y] of AROUND) count.set(a[k + y * n + x]!, (count.get(a[k + y * n + x]!) ?? 0) + 1);
      if ((count.get(a[k]!) ?? 0) >= few) continue;
      let most = 0;
      for (const [v, c] of count) if (c > most) [out[k], most] = [v, c];
    }
  return out;
}

export interface Fields {
  /** What covers each cell, in the page's own classes. */
  cover: Uint8Array;
  /** At twice the cover's fineness: what a field holds and which way its rows run, then a number of its own; 0 for no field. */
  fields: Uint8Array;
  count: number;
}
/** `codes` are the layer's classes for this year and the last, `n` cells a side, first row north. */
export function fields(now: Uint8Array, before: Uint8Array, n: number): Fields {
  const tidy = settle(settle(now, n, 3), n, 3);
  const cover = Uint8Array.from(tidy, (c) => GROUND[c] ?? COVER.crops);
  // A scrap of grass or brush in the middle of a field is a mistake of the camera's: it is given to the crop round it.
  const open = new Set<number>([COVER.pasture, COVER.grass, COVER.shrub, COVER.bare, COVER.marsh, COVER.swamp, COVER.lawn, COVER.houses]);
  const met = new Uint8Array(n * n);
  for (let s = 0; s < n * n; s++) {
    if (met[s] || !open.has(cover[s]!)) continue;
    const cells = [s];
    met[s] = 1;
    const beside = new Map<number, number>();
    for (let q = 0; q < cells.length; q++) {
      const k = cells[q]!;
      for (const d of [k % n ? -1 : 0, k % n < n - 1 ? 1 : 0, k >= n ? -n : 0, k < n * (n - 1) ? n : 0]) {
        const m = k + d;
        if (!d || met[m]) continue;
        if (open.has(cover[m]!)) ((met[m] = 1), cells.push(m));
        else beside.set(tidy[m]!, (beside.get(tidy[m]!) ?? 0) + 1);
      }
    }
    if (cells.length > 45) continue;
    let [all, most, code] = [0, 0, 0];
    for (const [c, k] of beside) ((all += k), GROUND[c] === undefined && k > most && ([most, code] = [k, c]));
    if (most < all * 0.6) continue;
    for (const k of cells) ((tidy[k] = code), (cover[k] = COVER.crops));
  }
  // A field is one crop this year on ground that had one crop last year; whatever wasn't cropped last year counts as one.
  const last = settle(settle(settle(before, n, 3), n, 3), n, 4);
  const id = new Int32Array(n * n).fill(-1);
  const parcels: { cells: number[]; code: number }[] = [];
  for (let s = 0; s < n * n; s++) {
    if (cover[s] !== COVER.crops || id[s]! >= 0) continue;
    const one = parcels.length;
    const was = after(last[s]!);
    const cells = [s];
    id[s] = one;
    for (let q = 0; q < cells.length; q++) {
      const k = cells[q]!;
      for (const d of [k % n ? -1 : 0, k % n < n - 1 ? 1 : 0, k >= n ? -n : 0, k < n * (n - 1) ? n : 0]) {
        const m = k + d;
        if (!d || id[m]! >= 0 || cover[m] !== COVER.crops || tidy[m] !== tidy[s] || after(last[m]!) !== was) continue;
        id[m] = one;
        cells.push(m);
      }
    }
    parcels.push({ cells, code: tidy[s]! });
  }
  // Scraps smaller than half an acre belong to the field they lie against.
  const order = parcels.map((_, i) => i).sort((a, b) => parcels[a]!.cells.length - parcels[b]!.cells.length);
  for (const i of order) {
    const { cells } = parcels[i]!;
    if (!cells.length || cells.length >= 25) continue;
    const beside = new Map<number, number>();
    for (const k of cells)
      for (const d of [-1, 1, -n, n]) {
        const m = id[k + d];
        if (m !== undefined && m >= 0 && m !== i) beside.set(m, (beside.get(m) ?? 0) + 1);
      }
    let [to, most] = [-1, 0];
    for (const [m, c] of beside) if (c > most) [to, most] = [m, c];
    if (to < 0) continue;
    for (const k of cells) id[k] = to;
    parcels[to]!.cells.push(...cells);
    parcels[i]!.cells = [];
  }
  const kept = parcels.map(({ cells, code }, i) => {
    if (!cells.length) return 0;
    let [x, z, xx, xz, zz] = [0, 0, 0, 0, 0];
    for (const k of cells) ((x += k % n), (z += Math.floor(k / n)));
    [x, z] = [x / cells.length, z / cells.length];
    for (const k of cells) {
      const [a, b] = [(k % n) - x, Math.floor(k / n) - z];
      ((xx += a * a), (xz += a * b), (zz += b * b));
    }
    const heading = Math.atan2(2 * xz, xx - zz) / 2; // of the long axis, from +x toward +z
    const way = ((Math.round((heading / Math.PI) * 32) % 32) + 32) % 32;
    const hash = Math.abs(Math.sin(i * 12.9898 + 4.1414) * 43758.5453) % 1;
    return (after(code) + way * 8) | ((1 + Math.floor(hash * 254)) << 8);
  });

  // Twice as fine, each new cell going to whichever field weighs most round it. Weighing over some thirty metres draws a
  // straight edge through the steps the camera's cells make of one, and turns corners as a tractor does.
  const m = n * 2;
  const out = new Uint8Array(m * m * 2);
  const SIGMA = 1.7;
  const weights = [-0.25, 0.25].map((off) => Array.from({ length: 9 }, (_, i) => Math.exp(-((i - 4 - off) ** 2) / (2 * SIGMA * SIGMA))));
  const sum = new Map<number, number>();
  for (let j = 0; j < m; j++)
    for (let i = 0; i < m; i++) {
      const [x0, z0] = [(i >> 1) - 4, (j >> 1) - 4];
      const [u, v] = [weights[i & 1]!, weights[j & 1]!];
      sum.clear();
      for (let b = 0; b < 9; b++)
        for (let a = 0; a < 9; a++) {
          const [x, z] = [Math.min(n - 1, Math.max(0, x0 + a)), Math.min(n - 1, Math.max(0, z0 + b))];
          const f = id[z * n + x]!;
          // Hedges, ditches and lanes are narrow, and would be lost to the fields either side.
          sum.set(f, (sum.get(f) ?? 0) + u[a]! * v[b]! * (f < 0 ? 1.2 : 1));
        }
      let [best, most] = [-1, 0];
      for (const [f, w] of sum) if (w > most) [best, most] = [f, w];
      const value = best < 0 ? 0 : kept[best]!;
      out[j * m + i] = value & 255;
      out[m * m + j * m + i] = value >> 8;
    }
  return { cover, fields: out, count: kept.filter(Boolean).length };
}

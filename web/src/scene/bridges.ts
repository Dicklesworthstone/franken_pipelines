/**
 * Bridges where the country's roads and railroads cross its rivers. Where each one stands, its length and its ends' heights
 * are the maps': the surveyed ground is the river's own under a bridge, and the embankment's at either end. Piers and
 * girders are ordinary ones for such spans, since no survey here has them.
 */
import type { Land } from "../land/land";
import { Sheet, tint } from "./cladding";

type P = readonly [number, number];
type P3 = readonly [number, number, number];

/** One bridge: its middle line from bank to bank, level across and straight in its slope. Country metres. */
export interface Crossing {
  line: { x: number; z: number; y: number }[];
  wide: number;
  rail: boolean;
}
/** Metres between two looks at the water, and what a bridge reaches onto each bank. */
const STEP = 4;
const BANK = 10;
/** Shorter than this over water is a culvert. */
const LEAST = 14;

/** Answers whether a place is in a river or a pond. */
export function wet(land: Land): (x: number, z: number) => boolean {
  const all = land.water.map((line) => {
    let [x0, x1, z0, z1] = [Infinity, -Infinity, Infinity, -Infinity];
    for (let i = 0; i < line.length; i += 2) ((x0 = Math.min(x0, line[i]!)), (x1 = Math.max(x1, line[i]!)), (z0 = Math.min(z0, line[i + 1]!)), (z1 = Math.max(z1, line[i + 1]!)));
    return { line, x0, x1, z0, z1 };
  });
  return (x, z) =>
    all.some(({ line, x0, x1, z0, z1 }) => {
      if (x < x0 || x > x1 || z < z0 || z > z1) return false;
      let inside = false;
      for (let i = 0, j = line.length - 2; i < line.length; j = i, i += 2) {
        const [ax, az, bx, bz] = [line[i]!, line[i + 1]!, line[j]!, line[j + 1]!];
        if (az > z !== bz > z && x < ((bx - ax) * (z - az)) / (bz - az) + ax) inside = !inside;
      }
      return inside;
    });
}

/** The bridges one road needs. */
export function crossings(land: Land, line: ArrayLike<number>, wide: number, rail = false, isWet = wet(land)): Crossing[] {
  const even: P[] = [];
  for (let i = 0; i + 3 < line.length; i += 2) {
    const [ax, az, bx, bz] = [line[i]!, line[i + 1]!, line[i + 2]!, line[i + 3]!];
    const n = Math.max(1, Math.round(Math.hypot(bx - ax, bz - az) / STEP));
    for (let k = 0; k < n; k++) even.push([ax + ((bx - ax) * k) / n, az + ((bz - az) * k) / n]);
  }
  // The rivers' outlines take their islands in with them. The survey lays water flat, so ground that stands over the lowest
  // place near by is dry.
  const within = even.map((q) => isWet(...q));
  if (!within.includes(true)) return [];
  const ground = even.map((q, i) => (within[i] ? land.height(...q) : Infinity));
  const under = within.map((yes, i) => yes && ground[i]! < Math.min(...ground.slice(Math.max(0, i - 50), i + 51)) + 1.6);
  const out: Crossing[] = [];
  const more = Math.round(BANK / STEP);
  for (let i = 0; i < even.length; i++) {
    if (!under[i]) continue;
    // A bar in the stream does not break a bridge in two.
    let [last, dry] = [i, 0];
    for (let k = i + 1; k < even.length && dry < 8; k++) under[k] ? ((last = k), (dry = 0)) : dry++;
    const [from, to] = [Math.max(0, i - more), Math.min(even.length - 1, last + more)];
    if ((last - i) * STEP >= LEAST) {
      const [a, b] = [land.height(...even[from]!), land.height(...even[to]!)];
      const clear = Math.max(...even.slice(i, last + 1).map(([x, z]) => land.height(x, z))) + 4.5;
      const lift = Math.max(0, clear - Math.min(a, b));
      out.push({ wide, rail, line: even.slice(from, to + 1).map(([x, z], k, l) => ({ x, z, y: a + ((b - a) * k) / (l.length - 1) + lift * Math.min(1, k / 6, (l.length - 1 - k) / 6) })) });
    }
    i = to;
  }
  return out;
}

/** Height of the roadway: a bridge's, or the ground's. */
export function deckHeight(land: Land, list: readonly Crossing[]): (x: number, z: number) => number {
  const boxes = list.map((c) => ({ c, x0: Math.min(...c.line.map((p) => p.x)) - 9, x1: Math.max(...c.line.map((p) => p.x)) + 9, z0: Math.min(...c.line.map((p) => p.z)) - 9, z1: Math.max(...c.line.map((p) => p.z)) + 9 }));
  return (x, z) => {
    for (const { c, x0, x1, z0, z1 } of boxes) {
      if (x < x0 || x > x1 || z < z0 || z > z1) continue;
      for (let i = 0; i + 1 < c.line.length; i++) {
        const [a, b] = [c.line[i]!, c.line[i + 1]!];
        const l = (b.x - a.x) ** 2 + (b.z - a.z) ** 2;
        const s = ((x - a.x) * (b.x - a.x) + (z - a.z) * (b.z - a.z)) / l;
        if (s < 0 || s > 1 || Math.abs((x - a.x) * (b.z - a.z) - (z - a.z) * (b.x - a.x)) > c.wide * 0.6 * Math.sqrt(l)) continue;
        return a.y + (b.y - a.y) * s;
      }
    }
    return land.height(x, z);
  };
}

const [CONCRETE, ASPHALT, STEEL, TIES] = [tint("#a9a69c"), tint("#4a4a4a"), tint("#5b6460"), tint("#5a4f45")];
/** Builds bridges about `at`, with `level` as height 0. */
export function bridges(land: Land, list: readonly Crossing[], at: P, level: number): Sheet {
  const sheet = new Sheet();
  for (const { line, wide, rail } of list) {
    const p = line.map(({ x, z, y }) => ({ x: x - at[0], z: z - at[1], y: y - level }));
    const side = p.map((_, i) => {
      const [a, b] = [p[Math.max(0, i - 1)]!, p[Math.min(p.length - 1, i + 1)]!];
      const l = Math.hypot(b.x - a.x, b.z - a.z) || 1;
      return [-(b.z - a.z) / l, (b.x - a.x) / l] as const;
    });
    const put = (i: number, across: number, up: number): P3 => [p[i]!.x + side[i]![0] * across, p[i]!.y + up, p[i]!.z + side[i]![1] * across];
    /** A bar along the bridge between two offsets across it and two heights about the roadway. */
    const bar = (colour: typeof CONCRETE, v0: number, v1: number, y0: number, y1: number) => {
      for (let i = 0; i + 1 < p.length; i++) {
        const k = i + 1;
        sheet.poly("paint", colour, [put(i, v1, y1), put(k, v1, y1), put(k, v0, y1), put(i, v0, y1)], [0, 0, 0]);
        sheet.poly("paint", colour, [put(i, v0, y0), put(k, v0, y0), put(k, v1, y0), put(i, v1, y0)], [0, 0, 0]);
        sheet.poly("paint", colour, [put(i, v1, y0), put(k, v1, y0), put(k, v1, y1), put(i, v1, y1)], [0, 0, 0]);
        sheet.poly("paint", colour, [put(k, v0, y0), put(i, v0, y0), put(i, v0, y1), put(k, v0, y1)], [0, 0, 0]);
      }
    };
    const half = rail ? 2.6 : wide / 2 + 0.6;
    if (rail) bar(TIES, -1.5, 1.5, -0.3, 0.05);
    else {
      bar(ASPHALT, -half + 0.4, half - 0.4, -0.25, 0.04);
      for (const s of [-1, 1]) bar(CONCRETE, Math.min(s * half, s * (half - 0.4)), Math.max(s * half, s * (half - 0.4)), -0.3, 0.85);
    }
    // Plate girders, deeper for a railroad.
    const girders = rail ? [-1.1, 1.1] : [-0.72, -0.24, 0.24, 0.72].map((t) => t * half);
    for (const v of girders) bar(STEEL, v - 0.2, v + 0.2, rail ? -2.6 : -1.9, rail ? -0.3 : -0.25);
    // A pier every thirty-odd metres, standing on the river's bed.
    const count = Math.max(1, Math.round(((p.length - 1) * STEP) / 34));
    for (let k = 1; k < count; k++) {
      const i = Math.round((k / count) * (p.length - 1));
      const { x, y, z } = p[i]!;
      const top = y - (rail ? 2.6 : 1.9);
      const foot = land.height(x + at[0], z + at[1]) - level - 1.5;
      if (top - foot < 1) continue;
      const [sx, sz] = side[i]!;
      const corner = (u: number, v: number, h: number): P3 => [x + sx * v + sz * u, h, z + sz * v - sx * u];
      const ring = [[-0.8, -half + 0.4], [0.8, -half + 0.4], [0.8, half - 0.4], [-0.8, half - 0.4]] as const;
      for (let e = 0; e < 4; e++) {
        const [a, b] = [ring[e]!, ring[(e + 1) % 4]!];
        sheet.poly("paint", CONCRETE, [corner(b[0], b[1], foot), corner(a[0], a[1], foot), corner(a[0], a[1], top), corner(b[0], b[1], top)], [0, 0, 0]);
      }
    }
  }
  return sheet;
}

/** Every bridge of the country's square. A road listed under two names has one. */
export function allCrossings(land: Land): Crossing[] {
  const isWet = wet(land);
  const out: Crossing[] = [];
  const add = (c: Crossing) => {
    const m = c.line[c.line.length >> 1]!;
    if (!out.some((o) => o.line.some((q) => Math.hypot(q.x - m.x, q.z - m.z) < 7))) out.push(c);
  };
  for (const { width, line } of [...land.roads].sort((a, b) => b.width - a.width)) if (width >= 6) crossings(land, line, width, false, isWet).forEach(add);
  for (const line of land.rails) crossings(land, line, 5, true, isWet).forEach(add);
  return out;
}

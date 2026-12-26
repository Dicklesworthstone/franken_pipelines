/** The storage tanks beside the map's plants, as OpenStreetMap's volunteers drew them from above (scripts/national/tanks.py). */
import type { Packed } from "./data";
import type { Kind, Site } from "./sites";

export interface Tank {
  /** On the map, metres, and how wide and high it is. */
  x: number;
  y: number;
  wide: number;
  high: number;
  /** Whether a volunteer gave the height. If not it is worked out. */
  measured: boolean;
  /** What closes it: a cone, a roof that floats on the oil, or the dome over a tank of liquefied gas. */
  roof: "cone" | "float" | "dome";
}

/** Cubic metres in a barrel. */
export const BARREL = 0.158987;
/**
 * How high a tank stands for its width, metres. Small ones are nearly as high as they are wide, and few are over 48 feet, since
 * the wall's thickness goes with both. Two things check it, and they pull apart. The 2,133 heights that volunteers gave for
 * these tanks, most of them in California, lie about 3 m above it from 12 to 35 m wide and within 2 m elsewhere up to 70. But by it the
 * tanks at the middle one of 1,414 farms would already hold 11% more than their owner reports, and a steeper rule makes that
 * 20% or more. At Cushing they would hold 93.9 million barrels, where the owners report 88.7.
 */
export const tall = (wide: number) => Math.min(14.6, 4.9 + 0.29 * wide);
/** What a tank would hold if it were filled to the top, barrels. */
export const holds = (t: Pick<Tank, "wide" | "high">) => ((Math.PI / 4) * t.wide ** 2 * t.high) / BARREL;
/** Wider ones have roofs that float, so that no vapour gathers over the oil. */
const FLOATS = 36;
/** No tank is farther than this from the plant it is counted with, metres. */
const NEAR = 1609;

export class Tanks {
  /** The first tank of each plant, by the plant's place in the page's list, and one past the last. */
  private readonly from: Uint32Array;
  private readonly to: Uint32Array;
  constructor(private readonly file: Packed, private readonly plants: Site[]) {
    const counts = file.head.plants as Partial<Record<Kind, number[]>>, first = new Map<Kind, number[]>(), seen = new Map<Kind, number>();
    let at = 0;
    for (const [kind, n] of Object.entries(counts) as [Kind, number[]][]) first.set(kind, n.map((k) => (at += k) - k));
    if (at !== file.arrays.wide!.length) throw Error("The tanks and their plants don't add up.");
    this.from = new Uint32Array(plants.length);
    this.to = new Uint32Array(plants.length);
    plants.forEach(({ kind }, i) => {
      const k = seen.get(kind) ?? 0;
      seen.set(kind, k + 1);
      this.from[i] = first.get(kind)?.[k] ?? 0;
      this.to[i] = this.from[i]! + (counts[kind]?.[k] ?? 0);
    });
  }
  /** How many are drawn at a plant. */
  count(plant: number): number {
    return this.to[plant]! - this.from[plant]!;
  }
  /** The tanks at a plant, widest first. */
  of(plant: number): Tank[] {
    const { x, y, wide, high } = this.file.arrays, p = this.plants[plant]!, out: Tank[] = [];
    for (let i = this.from[plant]!; i < this.to[plant]!; i++) {
      const w = wide![i]! / 10, h = high![i]! / 10;
      out.push({ x: p.x + x![i]! / 10, y: p.y + y![i]! / 10, wide: w, high: h || tall(w), measured: !!h, roof: w >= FLOATS ? "float" : "cone" });
    }
    if (p.kind !== "lng" || !p.tanks) return out;
    // An LNG terminal says how many tanks it has, and other people's may stand beside them. Its own are the widest, and of those as wide, the nearest.
    const least = Math.max(FLOATS, 0.9 * (out[p.tanks - 1]?.wide ?? 0)), off = (t: Tank) => Math.hypot(t.x - p.x, t.y - p.y);
    const great = out.filter((t) => t.wide >= least).sort((a, b) => off(a) - off(b)).slice(0, p.tanks), room = great.reduce((a, t) => a + (Math.PI / 4) * t.wide ** 2, 0);
    for (const t of great) {
      t.roof = "dome";
      // It says how much they hold too, and they are far higher than any oil tank: high enough to hold that, if all of them are drawn.
      if (!t.measured && p.size && great.length === p.tanks) t.high = Math.max(tall(t.wide), Math.min(45, (p.size * BARREL) / room));
    }
    return out;
  }
  /** Every tank that stands within `reach` of a place on the map, metres. */
  near(x: number, y: number, reach: number): Tank[] {
    return this.plants.flatMap((p, i) => (this.to[i]! > this.from[i]! && Math.hypot(p.x - x, p.y - y) < reach + NEAR ? this.of(i).filter((t) => Math.hypot(t.x - x, t.y - y) < reach) : []));
  }
}

/** The middle of a plant's tanks, by how much ground they cover, and how far from there the outermost stands. */
export function spread(tanks: Tank[]): { x: number; y: number; reach: number } {
  let x = 0, y = 0, all = 0;
  for (const t of tanks) {
    const w = t.wide ** 2;
    x += t.x * w;
    y += t.y * w;
    all += w;
  }
  x /= all;
  y /= all;
  return { x, y, reach: Math.max(...tanks.map((t) => Math.hypot(t.x - x, t.y - y) + t.wide / 2)) };
}

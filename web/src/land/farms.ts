/**
 * The houses, barns and sheds outside the town that the laser survey was read over. Where each one stands, its outline and
 * its use are from the national file of buildings, which has no heights for this country, so those are chosen by use and
 * size: one or two floors for a house, a barn as tall as its mow, a shed as a truck needs.
 */
import { TOWN, type Block, type Land } from "./land";

const chance = (n: number) => {
  const s = Math.sin(n * 78.233 + 11.3) * 43758.5453;
  return s - Math.floor(s);
};

/** The tightest rectangle round an outline: its middle, half its length and width, and the bearing of its length. */
function box(line: ArrayLike<number>): { x: number; z: number; long: number; wide: number; turn: number } {
  let best = { x: 0, z: 0, long: 0, wide: 0, turn: 0 };
  let least = Infinity;
  const n = line.length / 2;
  for (let i = 0; i < n; i++) {
    const k = (i + 1) % n;
    const [ex, ez] = [line[k * 2]! - line[i * 2]!, line[k * 2 + 1]! - line[i * 2 + 1]!];
    const l = Math.hypot(ex, ez);
    if (l < 0.5) continue;
    const [c, s] = [ex / l, ez / l];
    let [u0, u1, v0, v1] = [Infinity, -Infinity, Infinity, -Infinity];
    for (let j = 0; j < n; j++) {
      const [u, v] = [line[j * 2]! * c + line[j * 2 + 1]! * s, line[j * 2 + 1]! * c - line[j * 2]! * s];
      ((u0 = Math.min(u0, u)), (u1 = Math.max(u1, u)), (v0 = Math.min(v0, v)), (v1 = Math.max(v1, v)));
    }
    const area = (u1 - u0) * (v1 - v0);
    if (area >= least) continue;
    least = area;
    const [u, v] = [(u0 + u1) / 2, (v0 + v1) / 2];
    const along = u1 - u0 >= v1 - v0;
    best = { x: u * c - v * s, z: u * s + v * c, long: (along ? u1 - u0 : v1 - v0) / 2, wide: (along ? v1 - v0 : u1 - u0) / 2, turn: Math.atan2(s, c) + (along ? 0 : Math.PI / 2) };
  }
  return best;
}

/** `free` says whether a building may stand somewhere: the company's own yards take the place of what is there. */
export function farms(land: Land, free: (x: number, z: number) => boolean = () => true): Block[] {
  const out: Block[] = [];
  land.buildings.forEach(({ kind, line }, i) => {
    const { x, z, long, wide, turn } = box(line);
    if (Math.max(Math.abs(x - TOWN.at[0]), Math.abs(z - TOWN.at[1])) < TOWN.half || !free(x, z) || long < 1.5) return;
    const area = 4 * long * wide;
    const works = kind === 1 || kind === 2 || kind === 4 || kind === 5;
    const flat = works && area > 900;
    const barn = !works && area > 260;
    const eave = flat ? 6 + 2.5 * chance(i) : works ? 4 + chance(i) : barn ? 4.6 + 1.6 * chance(i) : area < 60 ? 2.4 : chance(i) < 0.55 ? 2.9 : 5.5;
    const rise = flat ? 0 : wide * (barn ? 0.5 : works ? 0.3 : 0.42 + 0.3 * chance(i + 0.5));
    out.push({ x, z, long, wide, turn, roof: flat ? "flat" : "gable", base: land.height(x, z), eave, rise, house: 100_000 + i, use: barn ? 3 : kind });
  });
  return out;
}

/**
 * A valve slammed shut on an oil line. This cuts the company's drawn network at the valve for the solver to follow the wave
 * through (web/flow/src/wave.rs), and turns the film it sends back into strokes on the map.
 */
import { LAYERS, type Layer, type Lines } from "./data";
import { bore } from "./look";
import { LIQUID } from "./oil";

/** Seconds: how long the valve takes, the solver's step, how long the wave is followed, and between pictures. */
export const TAKE = { shut: 10, step: 0.1, length: 240, frame: 2 };
/** Metres a second. No wave in these lines is as fast, so it can't get further than this allows. */
const FASTEST = 1200;
/** Metres between the points of the film. */
const APART = 2000;
/** Metres from the end of a line to the nearest a valve can stand, so that there is pipe on both sides of it. */
const ROOM = 500;
/** What stands at a place, as the solver counts them. */
const JOINT = 0, ON = 1, TANK = 2, BEFORE = 3, AFTER = 4;

export interface Valve {
  places: number;
  pieces: number;
  /** What the solver reads. */
  room: Float64Array;
  /** Numbers in each picture of the film. */
  marks: number;
  /** Six numbers for each stroke: both ends on the map, then both ends' places in a picture. */
  strokes: Float32Array;
}
/**
 * What the solver found: the jump, which is the largest change on either side of the valve while it shut (Pa), its speed (m/s),
 * and how far it goes before half is gone (m, 0 if it never is).
 */
export interface Slam {
  jump: number;
  sound: number;
  half: number;
  frames: number;
  /** The change in pressure at every mark of every picture, Pa. */
  film: Float32Array;
}

/** How far along a shape the nearest point to (x, y) lies, from 0 to 1. */
export function share(p: ArrayLike<number>, x: number, y: number): number {
  let best = 0, near = Infinity, gone = 0;
  for (let i = 0; i + 3 < p.length; i += 2) {
    const dx = p[i + 2]! - p[i]!, dy = p[i + 3]! - p[i + 1]!, long = Math.hypot(dx, dy);
    const t = long ? Math.max(0, Math.min(1, ((x - p[i]!) * dx + (y - p[i + 1]!) * dy) / long ** 2)) : 0;
    const off = Math.hypot(p[i]! + t * dx - x, p[i + 1]! + t * dy - y);
    if (off < near) [near, best] = [off, gone + t * long];
    gone += long;
  }
  return gone ? best / gone : 0;
}

/** Adds the strokes of a shape from one share of its length to another, broken at its own corners and at every mark. */
function trace(p: ArrayLike<number>, from: number, to: number, marks: number, first: number, out: number[]) {
  const far = [0];
  for (let i = 2; i < p.length; i += 2) far.push(far.at(-1)! + Math.hypot(p[i]! - p[i - 2]!, p[i + 1]! - p[i - 1]!));
  const long = far.at(-1)! || 1, way = (s: number) => (to === from ? 0 : (s - from) / (to - from));
  const stops = [...far.map((d) => d / long).filter((s) => way(s) > 0 && way(s) < 1), ...Array.from({ length: marks + 1 }, (_, m) => from + ((to - from) * m) / marks)].sort((a, b) => way(a) - way(b));
  const at = (s: number): [number, number] => {
    let k = 1;
    while (k < far.length - 1 && far[k]! < s * long) k++;
    const t = (s * long - far[k - 1]!) / (far[k]! - far[k - 1]! || 1), j = (k - 1) * 2;
    return [p[j]! + t * (p[j + 2]! - p[j]!), p[j + 1]! + t * (p[j + 3]! - p[j + 1]!)];
  };
  for (let i = 1; i < stops.length; i++) out.push(...at(stops[i - 1]!), ...at(stops[i]!), first + way(stops[i - 1]!) * marks, first + way(stops[i]!) * marks);
}

/**
 * The line cut at the point of `link` nearest (x, y), with everything of the same company and product the wave can reach. A
 * drawn line's end is taken for a tank. `speed` is how fast the oil moves, m/s, above zero the way that the line is drawn, and `rough` the
 * steel's roughness, m.
 */
export function valve(net: Lines, link: number, x: number, y: number, speed: number, rough: number): Valve {
  const shape = (i: number) => net.points.subarray(net.starts[i]! * 2, net.starts[i + 1]! * 2);
  const metres = (i: number) => net.miles[i]! * 1.609344;
  const at = new Map<number, number[]>();
  for (let i = net.gas; i < net.links; i++)
    if (net.company[i] === net.company[link] && net.layer[i] === net.layer[link])
      for (const p of [net.a[i]!, net.b[i]!]) at.set(p, [...(at.get(p) ?? []), i]);

  const reach = (TAKE.length + TAKE.shut) * FASTEST, [a, b] = [net.a[link]!, net.b[link]!];
  const off = Math.min(0.5, ROOM / metres(link)), stops = (p: number) => at.get(p)!.length === 1;
  const cut = Math.min(stops(b) ? 1 - off : 1, Math.max(stops(a) ? off : 0, share(shape(link), x, y)));
  const far = new Map([[b, (1 - cut) * metres(link)]]);
  far.set(a, Math.min(cut * metres(link), far.get(a) ?? Infinity));
  const next = [a, b], found = new Set<number>();
  for (let p = next.shift(); p !== undefined; p = next.shift()) {
    if (far.get(p)! >= reach) continue;
    for (const i of at.get(p)!) {
      if (i === link) continue;
      found.add(i);
      const q = net.a[i] === p ? net.b[i]! : net.a[i]!, d = far.get(p)! + metres(i);
      if (d >= (far.get(q) ?? Infinity)) continue;
      far.set(q, d);
      next.push(q);
    }
  }

  const kinds = [BEFORE, AFTER], number = new Map<number, number>();
  const place = (p: number) => {
    let n = number.get(p);
    if (n === undefined) {
      number.set(p, (n = kinds.length));
      kinds.push(far.get(p)! >= reach ? ON : stops(p) ? TANK : JOINT);
    }
    return n;
  };
  const rows: number[][] = [], strokes: number[] = [];
  let marks = 0;
  const lay = (from: number, to: number, i: number, start: number, end: number) => {
    const long = Math.abs(end - start) * metres(i);
    // A valve right where lines join has none of its own line on one side. A centimetre is no more than a place to stand.
    const n = Math.max(1, Math.ceil(long / APART));
    rows.push([from, to, Math.max(0.01, long), bore(net.inches[i]!), net.strands[i]!, Math.abs(speed), n]);
    trace(shape(i), start, end, n, marks, strokes);
    marks += n + 1;
  };
  // The side that the oil comes from is first.
  const sides: [end: number, share: number][] = [[a, 0], [b, 1]];
  if (speed < 0) sides.reverse();
  sides.forEach(([end, to], side) => lay(side, place(end), link, cut, to));
  for (const i of found) lay(place(net.a[i]!), place(net.b[i]!), i, 0, 1);

  const { rho, mu, sound } = LIQUID[LAYERS[net.layer[link]!] as Exclude<Layer, "gas">];
  const columns = Array.from({ length: 7 }, (_, k) => rows.map((r) => r[k]!)).flat();
  return { places: kinds.length, pieces: rows.length, room: Float64Array.from([rho, mu, sound, rough, TAKE.shut, TAKE.step, TAKE.length, TAKE.frame, ...columns, ...kinds]), marks, strokes: new Float32Array(strokes) };
}

/** The change in pressure at the valve `seconds` after it began to shut, Pa. */
export const atValve = (v: Valve, s: Slam, seconds: number) => {
  const k = Math.min(s.frames - 1, seconds / TAKE.frame), i = Math.floor(k), read = (n: number) => s.film[Math.min(n, s.frames - 1) * v.marks]!;
  return read(i) + (k - i) * (read(i + 1) - read(i));
};

/** The map's strokes (eight numbers each) for the wave as it stands `seconds` after the valve began to shut. */
export function wash(v: Valve, s: Slam, seconds: number): number[] {
  const k = Math.min(s.frames - 1, seconds / TAKE.frame), i = Math.floor(k), on = Math.min(i + 1, s.frames - 1) * v.marks, t = k - i, out: number[] = [];
  const read = (m: number) => {
    const j = Math.min(Math.floor(m), v.marks - 1), f = m - j, n = Math.min(j + 1, v.marks - 1);
    const p = (at: number) => s.film[at + j]! + f * (s.film[at + n]! - s.film[at + j]!);
    return p(i * v.marks) + t * (p(on) - p(i * v.marks));
  };
  for (let q = 0; q < v.strokes.length; q += 6) {
    const high = Math.min(1, Math.abs(read((v.strokes[q + 4]! + v.strokes[q + 5]!) / 2)) / s.jump);
    if (high > 0.02) out.push(v.strokes[q]!, v.strokes[q + 1]!, v.strokes[q + 2]!, v.strokes[q + 3]!, 1, 0.3 + 0.65 * high, 0.2 + 0.6 * high ** 3, 2.5 + 6 * high);
  }
  return out;
}

/**
 * The crude oil in each line in 2025 and in each of its months, as scripts/national/crude.py shares out what was pumped, landed,
 * refined and shipped. A line is cut wherever oil joins it or leaves it, and each of its parts has a flow of its own.
 */
import { type Lines, type Packed, pipesOf } from "./data";
import { downstream } from "./flow";
import { bore } from "./look";
import { LIQUID } from "./oil";
import { share } from "./surge";

/** Cubic metres a second in a barrel a day. */
const BARREL = 0.158987294928 / 86400;
/** Ten feet a second, as fast as oil goes on all but a few lines. There the marks run at their quickest. */
const FAST = 3.048;

export interface Crude {
  year: number;
  /** The first of the map's crude links, how many there are, and how many parts they are cut into. */
  first: number;
  links: number;
  parts: number;
  /** The parts of the crude link k, from `start[k]` to `start[k + 1]`, and where each begins and ends along it, out of 65,535. */
  start: Uint16Array;
  from: ArrayLike<number>;
  to: ArrayLike<number>;
  /** The most that each can carry, thousands of barrels a day, and which of `papers` says so, counted from 1. 0 where it is from the size of its pipe. */
  most: ArrayLike<number>;
  paper: ArrayLike<number>;
  papers: string[];
  /** Inches, where a part is narrower than the rest of its line, or 0. */
  wide: ArrayLike<number>;
  /** Which of `whys` has the name of a line that carries nothing and the reason, counted from 1, or 0. */
  still: ArrayLike<number>;
  whys: [name: string, why: string][];
  /** Thousands of barrels a day along the way the line is drawn: a year of it, and then each month, part by part. And how much of that is Canada's. */
  flow: Float32Array;
  canada: Float32Array;
}
export function crudeFile({ head, arrays }: Packed): Crude {
  const start = new Uint16Array(head.links + 1);
  for (const k of arrays.link!) start[k + 1]!++;
  for (let k = 0; k < head.links; k++) start[k + 1]! += start[k]!;
  const { from, to, most, paper, wide, still, flow, canada } = arrays as Record<string, Float32Array>;
  return { year: head.year, first: head.first, links: head.links, parts: head.parts, start, from: from!, to: to!, most: most!, paper: paper!, papers: head.papers, wide: wide!, still: still!, whys: head.still, flow: flow!, canada: canada! };
}

/** The pipes of one part of a line, inches, the widest first. */
const pipes = (oil: Crude, net: Lines, part: number, link: number) => (oil.wide[part] ? [oil.wide[part]!] : pipesOf(net, link));
/** How fast the average barrel goes, m/s, for so many barrels a day. */
const mean = (barrels: number, sizes: readonly number[]) => (barrels * BARREL) / ((Math.PI / 4) * sizes.reduce((sum, d) => sum + bore(d) ** 2, 0));
/** How fast it goes in the widest pipe. Pipes side by side lose the same pressure, so each takes a flow as the 2.5th power of its bore. */
const widest = (barrels: number, sizes: readonly number[]) => (barrels * BARREL * bore(sizes[0]!) ** 0.5) / ((Math.PI / 4) * sizes.reduce((sum, d) => sum + bore(d) ** 2.5, 0));

/** Under a hundredth of what a line can carry is a trickle that the sharing out left there, and no way that oil is sent. */
const trickle = (oil: Crude, part: number) => Math.max(50, oil.most[part]! * 10);

/** What a place on a crude line carries, in the average day of a month counted from 0, or of the year at −1. */
export interface Here {
  part: number;
  /** Barrels a day, above zero the way that the line is drawn, and Canada's share of them, 0 to 1. */
  barrels: number;
  canada: number;
  /** m/s, signed in the same way: of the average barrel, and in the widest pipe. */
  speed: number;
  quickest: number;
  sizes: readonly number[];
  /** The most it can carry, barrels a day, and whose figure that is, if it isn't just from its pipe. */
  most: number;
  by?: string;
  /** Whether there is more in it than a trickle. */
  runs: boolean;
  /** What a line that carries nothing is called, and why it doesn't. */
  why?: [name: string, why: string];
}
export function here(oil: Crude, net: Lines, link: number, x: number, y: number, month: number): Here {
  const k = link - oil.first, along = share(net.points.subarray(net.starts[link]! * 2, net.starts[link + 1]! * 2), x, y) * 65535;
  let part = oil.start[k]!;
  while (part < oil.start[k + 1]! - 1 && along > oil.to[part]!) part++;
  const at = (month + 1) * oil.parts + part, barrels = oil.flow[at]! * 1000, sizes = pipes(oil, net, part, link);
  return {
    part, barrels, canada: barrels ? Math.min(1, Math.abs((oil.canada[at]! * 1000) / barrels)) : 0, speed: mean(barrels, sizes), quickest: widest(barrels, sizes), sizes,
    most: oil.most[part]! * 1000, runs: Math.abs(barrels) >= trickle(oil, part), by: oil.papers[oil.paper[part]! - 1], why: oil.whys[oil.still[part]! - 1],
  };
}

/** For each crude link of the map in a month: barrels a day over its length, and the two numbers that the map's marks run by. */
export function flowing(oil: Crude, net: Lines, month: number): { barrels: Float32Array; motion: Float32Array } {
  const barrels = new Float32Array(oil.links), motion = new Float32Array(oil.links * 2), base = (month + 1) * oil.parts;
  for (let k = 0; k < oil.links; k++) {
    let v = 0, runs = false;
    for (let p = oil.start[k]!; p < oil.start[k + 1]!; p++) {
      const long = (oil.to[p]! - oil.from[p]!) / 65535, q = oil.flow[base + p]! * 1000;
      barrels[k]! += q * long;
      v += mean(q, pipes(oil, net, p, k + oil.first)) * long;
      runs ||= Math.abs(q) >= trickle(oil, p);
    }
    if (!runs) barrels[k] = 0;
    motion[k * 2 + 1] = !barrels[k] ? 0 : Math.sign(v) * Math.max(0.04, Math.min(1, Math.abs(v) / FAST));
  }
  // The marks pass from link to link unbroken, as the gas does: every link is a run of its own between the ends that it is drawn with.
  const ends = new Map<number, number>(), end = (p: number) => ends.get(p) ?? (ends.set(p, ends.size), ends.size - 1);
  const a = new Uint32Array(oil.links), b = new Uint32Array(oil.links), km = new Float32Array(oil.links);
  for (let k = 0; k < oil.links; k++) {
    a[k] = end(net.a[k + oil.first]!);
    b[k] = end(net.b[k + oil.first]!);
    km[k] = net.miles[k + oil.first]! * 1.609344e-3;
  }
  const far = downstream({ places: ends.size, runs: oil.links, links: oil.links, a, b, run: Uint32Array.from(km, (_, k) => k + 1), sign: new Uint8Array(oil.links), before: new Float32Array(oil.links), k: new Float32Array(oil.links).fill(1) }, barrels, km);
  far.forEach((v, k) => (motion[k * 2] = v));
  return { barrels, motion };
}

/** What the solver needs for friction in every part of every line, for the year and then each month: speed, bore, density and viscosity in turn. */
export function rubs(oil: Crude, net: Lines): Float64Array {
  const out = new Float64Array(oil.parts * 13 * 4), { rho, mu } = LIQUID.crude;
  for (let k = 0; k < oil.links; k++)
    for (let p = oil.start[k]!; p < oil.start[k + 1]!; p++) {
      const sizes = pipes(oil, net, p, k + oil.first);
      for (let m = 0; m < 13; m++) out.set([Math.abs(widest(oil.flow[m * oil.parts + p]! * 1000, sizes)), bore(sizes[0]!), rho, mu], (m * oil.parts + p) * 4);
    }
  return out;
}

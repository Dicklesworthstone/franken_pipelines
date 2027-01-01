/** Colours, widths and words for the national map, kept apart from the page so that they can be tested. */
import type { Layer, Lines, Reported } from "./data";
import { LAYERS } from "./data";
import type { Painted } from "./flow";

export type Colour = "product" | "flow" | "pressure" | "size" | "company";
type RGB = [number, number, number];
export const PRODUCT: Record<Layer, { name: string; colour: string }> = {
  gas: { name: "Natural gas", colour: "#3fd9c7" },
  crude: { name: "Crude oil", colour: "#ff9466" },
  products: { name: "Fuels", colour: "#ffe04a" },
  hgl: { name: "Gas liquids", colour: "#b8a1ff" },
};
const rgb = (hex: string): RGB => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16)) as RGB;
/** Dark to light in steps that read as equal, and told apart without telling red from green. */
export const RAMP = ["#23386b", "#2b6a9b", "#2aa3a3", "#7fd07a", "#ffe04a"].map(rgb);
export function ramp(t: number): RGB {
  const x = Math.max(0, Math.min(1, t)) * (RAMP.length - 1), i = Math.min(RAMP.length - 2, Math.floor(x));
  return RAMP[i]!.map((v, k) => Math.round(v + (RAMP[i + 1]![k]! - v) * (x - i))) as RGB;
}
const FAINT: RGB = [46, 66, 68];

/** A mechanical horsepower, W. */
export const HP = 745.7;
export const PSI = 6894.757;
/** Standard cubic metres a second in a million cubic feet a day. */
export const MMCFD = 28316.846592 / 86400;
/** 0 to 1 over the flows a line can carry, 10 million to 3 billion cubic feet a day, by equal ratios. */
export const flowShare = (q: number) => Math.log(Math.max(Math.abs(q) / MMCFD, 1e-6) / 10) / Math.log(300);
/** The same over the pressures that gas lines run at, 400 to 2,200 lb/in², again by equal ratios. */
export const pressureShare = (p: number) => Math.log(Math.max(p / PSI, 1) / 400) / Math.log(5.5);
export const sizeShare = (inches: number) => (inches - 4) / 38;
/** The same scale for a crude line's own flow or a liquids company's average, 10,000 to 2 million barrels a day. */
export const barrelShare = (b: number) => Math.log(Math.max(b, 1) / 1e4) / Math.log(200);

export const LEGEND: Record<Exclude<Colour, "product" | "company">, { name: string; marks: [share: number, text: string][]; also?: [share: number, text: string][] }> = {
  flow: { name: "Flow a day", marks: [[0, "10 million ft³"], [flowShare(170 * MMCFD), "170 million"], [1, "3 billion"]], also: [[0, "10,000 barrels"], [barrelShare(140_000), "140,000"], [1, "2 million"]] },
  pressure: { name: "Gas pressure", marks: [[0, "400 psi"], [pressureShare(1000 * PSI), "1,000"], [1, "2,200"]] },
  size: { name: "Pipe size", marks: [[0, "4 in"], [sizeShare(24), "24 in"], [1, "42 in"]] },
};

/** One texel a link: colour, and width in sixteenths of a pixel. Lines left out get no width, and when one company is
 *  picked out the others step back. */
export function style(net: Lines, by: Colour, shown: ReadonlySet<Layer>, painted: Painted, barrels: (link: number) => number | undefined, only = -1): Uint8Array {
  const out = new Uint8Array(Math.ceil(net.links / 512) * 512 * 4);
  const plain = LAYERS.map((l) => rgb(PRODUCT[l].colour));
  const hues = new Map<number, RGB>();
  for (let i = 0; i < net.links; i++) {
    const layer = LAYERS[net.layer[i]!]!;
    if (!shown.has(layer)) continue;
    let c: RGB = plain[net.layer[i]!]!, width = 0.75 + (net.inches[i]! / 42) * 1.35;
    if (by === "size") c = ramp(sizeShare(net.inches[i]!));
    else if (by === "company") {
      const id = net.company[i]!;
      if (!hues.has(id)) hues.set(id, hue(id));
      c = hues.get(id)!;
    } else if (by === "flow" || by === "pressure") {
      const v = i >= net.gas ? (by === "flow" ? barrels(i) : undefined) : by === "flow" ? painted.flow[i]! : painted.pressure[i];
      const share = v === undefined || (i < net.gas && !v) ? undefined : i >= net.gas ? barrelShare(v) : by === "flow" ? flowShare(v) : pressureShare(v);
      c = share === undefined ? FAINT : ramp(share);
      width = by === "flow" ? 0.6 + Math.max(0, Math.min(1, share ?? 0)) * 2.2 : width;
    }
    if (only >= 0 && net.company[i] !== only) {
      c = c.map((v, k) => v * 0.3 + FAINT[k]! * 0.35) as RGB;
      width *= 0.7;
    }
    out.set(c, i * 4);
    out[i * 4 + 3] = Math.min(255, Math.max(1, Math.round((width / 16) * 255)));
  }
  return out;
}
/** A steady colour for a company, spread by the golden angle so that neighbours in the list differ. */
export function hue(id: number): RGB {
  const h = (id * 137.508) % 360, s = 0.62, l = 0.6 + 0.12 * ((id % 3) - 1), a = s * Math.min(l, 1 - l);
  const f = (n: number) => Math.round(255 * (l - a * Math.max(-1, Math.min((n + h / 30) % 12 - 3, 9 - ((n + h / 30) % 12), 1))));
  return [f(0), f(8), f(4)];
}
/** How fast marks run for a flow, 0.04 to 1, signed. */
export const pace = (q: number) => (q === 0 ? 0 : Math.sign(q) * Math.max(0.04, Math.min(1, flowShare(q))));

/** Inside diameter in metres for a nominal size, as scripts/national/model.py takes it. */
export const bore = (inches: number) => (inches < 14 ? inches + 0.6 : inches) * 0.0254 * 0.975;
/** The name of a line's size, with where it is from (`known` in data.ts): the pipe its own company reports, or for a company that reports none, everyone's. */
export const basis = (known: number) => ["Pipe, from common sizes", "Pipe, from the company’s own sizes", "Pipe, as listed by Texas", "Pipe, as listed by BSEE", "Pipe, as listed for the rest of this line", "Pipe, as approved by FERC", "Pipe, as OpenStreetMap has it", "Pipe, as its papers give it", "Pipe, as wide as its gas needs", "Pipe, as its company files it"][known]!;
/** Whether a size is the pipe's own, off a public list or from its permit, and the tag it wears. One from the rest of the line is only as good as
 *  the line is even. */
export const onList = (known: number) => known === 2 || known === 3 || (known >= 5 && known <= 7) || known === 9;
/** What a panel calls the most pressure that a line may hold. */
export const MOST = "The most it may hold";
export const sizeTag = (known: number): [kind: string, name: string] => (known === 6 ? ["reported", "Mapped"] : onList(known) ? ["reported", "Listed"] : ["assumed", "Estimated"]);
/** Gas speed in m/s from flow, pressure and the size of each of the pipes side by side. */
export const speed = (q: number, p: number, pipes: readonly number[], gas: { rho: number; zrt: number }) => (Math.abs(q) * gas.rho * gas.zrt) / (p * (Math.PI / 4) * pipes.reduce((sum, inches) => sum + bore(inches) ** 2, 0));
/** The sizes of a line's pipes in words, the widest first. */
export const sized = (pipes: readonly number[]) =>
  pipes.every((d) => d === pipes[0]) ? `${pipes[0]} inches${pipes.length > 1 ? `, ${pipes.length} side by side` : ""}` : `${pipes.slice(0, -1).join(", ")} and ${pipes.at(-1)} inches, side by side`;

/** A speed, m/s, as miles an hour and the time a hundred miles takes. */
export function stroll(v: number) {
  const mph = v * 2.236936, hours = 100 / mph;
  return `${mph.toFixed(mph < 0.095 ? 2 : 1)} mph: 100 miles in ${hours < 72 ? `${Math.round(hours)} hours` : `${Math.round(hours / 24)} days`}`;
}
/** A flow of oil to the nearest thousand barrels a day, or the nearest hundred of a small one. */
export function oilFlow(barrels: number) {
  const v = Math.abs(barrels), to = v < 9950 ? 100 : 1000;
  return `${n0(Math.round(v / to) * to)} barrels a day`;
}
/** What friction takes, Pa a metre, as pounds a square inch over a mile. */
export function drag(loss: number) {
  const psi = (loss * 1609.344) / PSI;
  return `${psi < 0.1 ? "Under 0.1" : psi.toFixed(psi < 10 ? 1 : 0)} psi a mile`;
}

export const capital = (words: string) => words[0]!.toUpperCase() + words.slice(1);
const n0 = (v: number) => Math.round(v).toLocaleString("en-US");
/** A gas flow as people in the business say it. */
export function gasFlow(q: number) {
  const v = Math.abs(q) / MMCFD;
  return v >= 1000 ? `${(v / 1000).toFixed(2)} billion ft³ a day` : `${v >= 10 ? n0(v) : v.toFixed(1)} million ft³ a day`;
}
/** One flow past a point in Canada: which way and to where, then how much. */
export function past(f: Reported): [what: string, amount: string] {
  const trade = { export: "leaving Canada", import: "entering Canada", intracanada: "within Canada", "intracanada / export": "within Canada and leaving it" }[f.trade];
  const product = f.product.replace(" / ngl", " and gas liquids").replace("petroleum products", "fuels");
  const what = [f.at, product, `${f.way.replaceAll("&", "and")}, ${trade}`].filter(Boolean).join(": ");
  // 6.2898 barrels to a cubic metre, given to the nearest thousand.
  return [what[0]!.toUpperCase() + what.slice(1), f.layer === "gas" ? gasFlow((f.volume * 1000) / 86400) : `${n0(f.volume * 6.2898) + ",000"} barrels a day`];
}
export const long = (miles: number) => `${miles >= 100 ? n0(miles) : miles >= 0.95 ? miles.toFixed(1) : miles.toFixed(2)} miles`;

/* ---------- The map's projection: Albers equal-area for the lower 48, as scripts/national/network.py ---------- */
const R = 6371007.2, rad = Math.PI / 180;
const P1 = 29.5 * rad, P2 = 45.5 * rad, LAT0 = 23 * rad, LON0 = -96 * rad;
const N = (Math.sin(P1) + Math.sin(P2)) / 2, C = Math.cos(P1) ** 2 + 2 * N * Math.sin(P1), RHO0 = (R * Math.sqrt(C - 2 * N * Math.sin(LAT0))) / N;
export function albers(lon: number, lat: number): [number, number] {
  const t = N * (lon * rad - LON0), rho = (R * Math.sqrt(C - 2 * N * Math.sin(lat * rad))) / N;
  return [rho * Math.sin(t), RHO0 - rho * Math.cos(t)];
}
export function lonlat(x: number, y: number): [number, number] {
  const rho = Math.hypot(x, RHO0 - y), t = Math.atan2(x, RHO0 - y);
  return [(LON0 + t / N) / rad, Math.asin((C - ((rho * N) / R) ** 2) / (2 * N)) / rad];
}

/** Whether a point lies in a closed ring given as x, y, x, y… Counts the sides a line drawn from the point crosses. */
export function within(ring: ArrayLike<number>, x: number, y: number) {
  let odd = false;
  for (let i = 0, j = ring.length - 2; i < ring.length; j = i, i += 2) {
    const yi = ring[i + 1]!, yj = ring[j + 1]!;
    if (yi > y !== yj > y && x < ((ring[j]! - ring[i]!) * (y - yi)) / (yj - yi) + ring[i]!) odd = !odd;
  }
  return odd;
}

/** A pipe's width as a volunteer mapper wrote it. OpenStreetMap takes a bare number as millimetres. */
export function wide(written: string): string {
  const m = written.trim().match(/^(\d+(?:\.\d+)?)\s*(mm|in|inch|inches|")?$/i);
  if (!m) return written;
  const metric = !m[2] || m[2].toLowerCase() === "mm", inches = Number(m[1]) / (metric ? 25.4 : 1);
  return `${Number(inches.toFixed(1))} inches${metric ? ` (${m[1]} mm)` : ""}`;
}

/** The nearest point of a shape to a place, and the way the shape runs there, in radians from east. */
export function nearestOn(p: ArrayLike<number>, x: number, y: number) {
  let best = { x: p[0]!, y: p[1]!, along: 0 }, near = Infinity;
  for (let i = 0; i + 3 < p.length; i += 2) {
    const ax = p[i]!, ay = p[i + 1]!, dx = p[i + 2]! - ax, dy = p[i + 3]! - ay, l2 = dx * dx + dy * dy;
    const t = l2 ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / l2)) : 0, qx = ax + t * dx, qy = ay + t * dy, d = (qx - x) ** 2 + (qy - y) ** 2;
    if (d >= near) continue;
    near = d;
    best = { x: qx, y: qy, along: Math.atan2(dy, dx) };
  }
  return best;
}

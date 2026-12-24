/**
 * Holds the network solver to a line whose fuel is on record: bun scripts/national/alliance.ts GAS_SQLITE
 *
 * Alliance Pipeline runs from the Canadian border in North Dakota to Illinois with seven compressor stations and hardly a
 * branch, and it files the gas its stations burn. GAS_SQLITE is the earlier study's file (research-twin/study/Gas.sqlite),
 * which pairs that fuel with the gas measured at the border, month by month. The months, the training cut-off and the score
 * are the study's own, so the numbers here compare directly with its table. Nothing after the cut-off touches a fit.
 */
import { Database } from "bun:sqlite";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { type Facts, flowFile, type FlowFile, lines, unpack } from "../../src/national/data";
import { FlowNet } from "../../src/national/flow";
import { bore } from "../../src/national/look";

const data = (name: string) => readFileSync(join(import.meta.dir, "../../data/national", name));
const net = lines(unpack(Bun.gunzipSync(data("lines.bin.gz"))));
const flow = flowFile(unpack(Bun.gunzipSync(data("flow.bin.gz"))));
const facts: Facts = JSON.parse(data("facts.json").toString());
const wasm = readFileSync(join(import.meta.dir, "../../flow/dist/flow.wasm"));

/** Joules in a dekatherm, and the share of the fuel's heat that a gas turbine turns into shaft work. */
const DTH = 1055055852.62, DRIVE = 0.33;
/** Alliance's gas as the study has it: kg and J in a standard m³, and Z R T at 285 K with Z of 0.9. */
const RHO = 0.78, HEAT = 52e6 * RHO, ZRT = (0.9 * 285 * 8.314462618) / (RHO * 0.0236449);
const INCHES = 36;
/**
 * Alliance runs at 12.7 MPa, and the solver holds every line to 1,000 psi. Friction takes the square of the pressure down
 * by K q², and a compressor's work goes by the ratio of its pressures alone, so a line with K scaled by the square of the
 * two tops has the same ratios everywhere, burns the same fuel, and is the same problem.
 */
const HELD = 12.7e6, TOP = 1000 * 6894.757, SCALE = (TOP / HELD) ** 2;

/* ---------- The line: the border, its seven stations in order, and the far end ---------- */
const company = facts.companies.findIndex((c) => c.name.startsWith("Alliance Pipeline"));
// The border is its northernmost point. Its westernmost is the end of a branch, at Tioga.
let border = [0, -Infinity], end = [-Infinity, 0];
for (let i = 0; i < net.gas; i++) {
  if (net.company[i] !== company) continue;
  for (let k = net.starts[i]!; k < net.starts[i + 1]!; k++) {
    const p = [net.points[k * 2]!, net.points[k * 2 + 1]!];
    if (p[1]! > border[1]!) border = p;
    if (p[0]! > end[0]!) end = p;
  }
}
const stations = facts.stations.filter((s) => s.company === "Alliance Pipeline").sort((a, b) => a.x - b.x);
if (stations.length !== 7) throw Error(`${stations.length} Alliance stations, not 7`);
const stops = [border, ...stations.map((s) => [s.x * 10, s.y * 10]), end];
const far = (a: number[], b: number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!);
// The route wanders a little more than straight hops between its stops. Pembina gives its US part as 887 miles.
const straight = stops.slice(1).reduce((sum, p, i) => sum + far(stops[i]!, p), 0), wander = (887 * 1609.344) / straight;
if (wander < 1 || wander > 1.1) throw Error(`the route is ${wander.toFixed(3)} times its straight hops, so a stop is in the wrong place`);
const height = (p: number[]) => {
  let best = 0, near = Infinity;
  for (let i = 0; i < flow.places; i++) {
    const d = Math.hypot(flow.arrays.x![i]! * 10 - p[0]!, flow.arrays.y![i]! * 10 - p[1]!);
    if (d < near) [near, best] = [d, flow.arrays.height![i]!];
  }
  return best;
};

const d = bore(INCHES), rough = flow.head.rough as number;
const f = (-2 * Math.log10(rough / (3.7 * d))) ** -2;
const lengths = stops.slice(1).map((p, i) => far(stops[i]!, p) * wander), n = stops.length;
const line = (q: number): FlowFile => {
  const f32 = (v: number[]) => Float32Array.from(v), a = Uint32Array.from(lengths, (_, i) => i), b = Uint32Array.from(lengths, (_, i) => i + 1);
  const arrays = {
    k: f32(lengths.map((l) => (SCALE * 16 * f * ZRT * RHO * RHO * l) / (Math.PI ** 2 * d ** 5))),
    volume: f32(lengths.map((l) => (Math.PI / 4) * d * d * l)),
    bore: f32(lengths.map(() => d)),
    pipes: f32(lengths.map(() => 1)),
    flow: f32(lengths.map(() => q)),
    height: f32(stops.map(height)),
    put: f32(stops.map((_, i) => (i === 0 ? q : i === n - 1 ? -q : 0))),
    pumping: Uint32Array.from(stops, (_, i) => (i && i < n - 1 ? 31207 : 0)),
  };
  return { ...flow, places: n, runs: n - 1, a, b, flow: arrays.flow, pumping: arrays.pumping, arrays, head: { ...flow.head, rho: RHO, zrt: ZRT } };
};

/* ---------- Every month ---------- */
interface Month {
  period: string;
  phase: "train" | "test";
  days: number;
  border_dth: number;
  reported_fuel_dth: number;
}
const db = new Database(process.argv[2] ?? "", { readonly: true });
const months = db.query("select period, phase, days, border_dth, reported_fuel_dth from months where phase in ('train', 'test') order by period").all() as Month[];
const work: number[] = [], hard: string[] = [];
let least = Infinity;
for (const m of months) {
  const q = (m.border_dth * DTH) / HEAT / (m.days * 86400), one = await FlowNet.open(wasm, line(q)), t = one.totals();
  // More gas than the seven stations can take at twice their suction pressure: the model splits the work of the hardest.
  if (t.supposed > 1) throw Error(`${m.period}: the model needed ${t.supposed} stations Alliance doesn't have`);
  if (t.supposed) hard.push(m.period);
  least = Math.min(least, ...one.pressures().map((p) => (p * HELD) / TOP));
  work.push((t.power * m.days * 86400) / DRIVE / DTH);
}
const of = (phase: Month["phase"]) => months.flatMap((m, i) => (m.phase === phase ? [i] : []));
const train = of("train"), test = of("test"), fuel = months.map((m) => m.reported_fuel_dth), sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
const wape = (guess: (i: number) => number, over: number[]) => sum(over.map((i) => Math.abs(guess(i) - fuel[i]!))) / sum(over.map((i) => fuel[i]!));
/** One factor, the study's way: the middle of the training months' own ratios. */
const scale = (x: (i: number) => number) => train.map((i) => fuel[i]! / x(i)).sort((a, b) => a - b)[train.length >> 1]!;
const byWork = scale((i) => work[i]!), byShare = scale((i) => months[i]!.border_dth);
// A steady burn a day and a part that follows the work, by least squares over the training months.
const x = train.map((i) => work[i]! / months[i]!.days), y = train.map((i) => fuel[i]! / months[i]!.days), mx = sum(x) / x.length, my = sum(y) / y.length;
const slope = sum(x.map((v, i) => (v - mx) * (y[i]! - my))) / sum(x.map((v) => (v - mx) ** 2)), base = my - slope * mx;

const rows: [string, (i: number) => number][] = [
  ["solver, untouched", (i) => work[i]!],
  ["solver, one factor", (i) => work[i]! * byWork],
  ["solver, base and factor", (i) => base * months[i]!.days + slope * work[i]!],
  ["share of the gas moved", (i) => months[i]!.border_dth * byShare],
];
console.log(`${train.length} training months to ${months[train.at(-1)!]!.period}, ${test.length} test months to ${months[test.at(-1)!]!.period}; lowest pressure ${(least / 6894.757).toFixed(0)} psi`);
if (hard.length) console.log(`One station more than Alliance has, in ${hard.length} of ${months.length} months: ${hard.join(", ")}`);
for (const [name, guess] of rows) console.log(`${name.padEnd(26)} training ${(wape(guess, train) * 100).toFixed(2)}%   test ${(wape(guess, test) * 100).toFixed(2)}%`);
// The study scores the last rule at 3.99% on the test months. Anything else means this script reads the data differently.
if (Math.abs(wape(rows[3]![1], test) - 0.0399) > 0.0001) throw Error("the simple rule doesn't score what the study found");
console.log(`factor ${byWork.toFixed(3)}, base ${base.toFixed(0)} Dth a day, slope ${slope.toFixed(3)}`);

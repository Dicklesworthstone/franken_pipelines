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
/** Alliance's gas as the study has it: kg and J in a standard m³, its temperature, K, and R T. */
const RHO = 0.78, HEAT = 52e6 * RHO, WARM = 285, RT = (WARM * 8.314462618) / (RHO * 0.0236449);
/**
 * Z, the room that the gas takes over an ideal gas's, at a pressure in Pa. By Dranchuk and Abou-Kassem's fit (1975) to Standing and
 * Katz's chart, with the critical point that Sutton (1985) gives a gas of this weight. The study has 0.9 throughout, which is right at
 * 600 psi. At Alliance's pressures it is nearer 0.74, so the gas rubs less along the pipe and takes less work to compress.
 */
const zAt = (p: number, warm = WARM, g = (RHO * 0.0236449) / 0.0289647) => {
  const t = warm / ((169.2 + 349.5 * g - 74 * g * g) / 1.8), pr = p / ((756.8 - 131 * g - 3.6 * g * g) * 6894.757), late = -0.7361 / t + 0.1844 / t ** 2;
  const one = 0.3265 - 1.07 / t - 0.5339 / t ** 3 + 0.01569 / t ** 4 - 0.05165 / t ** 5;
  let [low, high] = [0.3, 1.2];
  for (let i = 0; i < 60; i++) {
    const z = (low + high) / 2, r = (0.27 * pr) / (z * t), r2 = r * r;
    if (1 + one * r + (0.5475 + late) * r2 - 0.1056 * late * r ** 5 + 0.6134 * (1 + 0.721 * r2) * (r2 / t ** 3) * Math.exp(-0.721 * r2) > z) low = z;
    else high = z;
  }
  return (low + high) / 2;
};
// The chart reads 0.78 where the pressure is three times the critical one and the temperature one and a half times.
if (Math.abs(zAt(3 * 677 * 6894.757, 1.5 * 195.7, 0.6) - 0.78) > 0.01) throw Error("Z isn't what the chart gives");
const INCHES = 36;
/**
 * Alliance may run at 1,935 psig, 13.44 MPa (its federal pressure waiver, 71 FR 39145), and the solver holds every line to
 * 1,000 psi. Friction takes the square of the pressure down by K q², and a compressor's work goes by the ratio of its
 * pressures alone, so a line with K scaled by the square of the two tops has the same ratios everywhere, burns the same
 * fuel, and is the same problem.
 */
const HELD = 13.44e6, TOP = 1000 * 6894.757, SCALE = (TOP / HELD) ** 2;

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
const line = (q: number, zrt: number): FlowFile => {
  const f32 = (v: number[]) => Float32Array.from(v), a = Uint32Array.from(lengths, (_, i) => i), b = Uint32Array.from(lengths, (_, i) => i + 1);
  const arrays = {
    k: f32(lengths.map((l) => (SCALE * 16 * f * zrt * RHO * RHO * l) / (Math.PI ** 2 * d ** 5))),
    volume: f32(lengths.map((l) => (Math.PI / 4) * d * d * l)),
    bore: f32(lengths.map(() => d)),
    pipes: f32(lengths.map(() => 1)),
    flow: f32(lengths.map(() => q)),
    height: f32(stops.map(height)),
    put: f32(stops.map((_, i) => (i === 0 ? q : i === n - 1 ? -q : 0))),
    pumping: Uint32Array.from(stops, (_, i) => (i && i < n - 1 ? 31207 : 0)),
  };
  return { ...flow, places: n, runs: n - 1, a, b, flow: arrays.flow, pumping: arrays.pumping, arrays, head: { ...flow.head, rho: RHO, zrt } };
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
const work: number[] = [], zs: number[] = [], beyond: number[] = [];
let least = Infinity;
for (const [i, m] of months.entries()) {
  const q = (m.border_dth * DTH) / HEAT / (m.days * 86400);
  /** The month solved with a given Z, and the Z that belongs to the pressures this gives. */
  const at = async (z: number) => {
    const one = await FlowNet.open(wasm, line(q, z * RT)), power = one.working(), after = [...one.pressures()].map((p) => (p * HELD) / TOP);
    // The pressure that a station's work raises the gas from, by the solver's own law for it (pipe.rs).
    const before = after.map((p, k) => p * (1 + (power[k]! * 0.8 * 0.231) / (q * RHO * z * RT)) ** (-1 / 0.231));
    // The mean pressure along a pipe is two thirds of (a³ − b³) / (a² − b²), for a at one end and b at the other.
    const mean = lengths.map((_, k) => ((2 / 3) * (after[k]! ** 3 - before[k + 1]! ** 3)) / (after[k]! ** 2 - before[k + 1]! ** 2));
    return { totals: one.totals(), before, next: mean.reduce((n, p, k) => n + zAt(p) * lengths[k]!, 0) / lengths.reduce((n, l) => n + l, 0) };
  };
  // Z goes by the pressure and the pressure by Z, so the two are brought together by halving. At the very edge of what the stations can
  // do no Z agrees with itself, as they hold with a hair less of it and not with a hair more. Halving then ends at that edge.
  let [low, high] = [0.6, 0.95];
  while (high - low > 1e-4) {
    const z = (low + high) / 2;
    if ((await at(z)).next > z) low = z;
    else high = z;
  }
  const { totals, before } = await at(low);
  // The solver adds a station where the listed ones can't hold the line up. Alliance has no such station, so these months are named.
  if (totals.supposed) beyond.push(i);
  least = Math.min(least, ...before.slice(1));
  zs.push(low);
  work.push((totals.power * m.days * 86400) / DRIVE / DTH);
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
console.log(`${train.length} training months to ${months[train.at(-1)!]!.period}, ${test.length} test months to ${months[test.at(-1)!]!.period}; Z ${Math.min(...zs).toFixed(3)} to ${Math.max(...zs).toFixed(3)}; lowest pressure ${(least / 6894.757).toFixed(0)} psi`);
const carried = test.filter((i) => !beyond.includes(i)), percent = (v: number) => `${(v * 100).toFixed(2)}%`;
console.log(`Alliance's own seven stations carry ${months.length - beyond.length} of the ${months.length} months in the model. The others take one more: ${beyond.map((i) => months[i]!.period).join(", ") || "none"}`);
for (const [name, guess] of rows) console.log(`${name.padEnd(26)} training ${percent(wape(guess, train))}   test ${percent(wape(guess, test))}   the ${carried.length} test months it carries ${percent(wape(guess, carried))}`);
// The study scores the last rule at 3.99% on the test months. Anything else means this script reads the data differently.
if (Math.abs(wape(rows[3]![1], test) - 0.0399) > 0.0001) throw Error("the simple rule doesn't score what the study found");
console.log(`factor ${byWork.toFixed(3)}, base ${base.toFixed(0)} Dth a day, slope ${slope.toFixed(3)}`);

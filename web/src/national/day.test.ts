/** The map's solver against `fpline-hydro`, the project's full day solver, on a real stretch of pipe. They share no code:
 * one is made to be quick for the whole country, the other follows the gas mile by mile in one line. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Engine } from "../client/engine";
import { type Facts, flowFile, lines, unpack } from "./data";
import { FlowNet } from "./flow";
import { PSI } from "./look";

const read = (path: string) => new Uint8Array(readFileSync(join(import.meta.dir, "../..", path)));
const file = flowFile(unpack(Bun.gunzipSync(read("data/national/flow.bin.gz")))), net = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz"))));
const facts: Facts = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/facts.json"), "utf8"));
const wasm = read("flow/dist/flow.wasm"), HP = 745.7, { zrt, rho } = file.gas, rough = file.head.rough as number;
const { k, volume, bore, pipes, height } = file.arrays as Record<string, Float32Array>;

/** A stretch of one company's trunk line: the busiest run and what follows and leads to it, to `count` listed stations. */
async function stretch(company: RegExp, count: number) {
  const q = (await FlowNet.open(wasm, file)).flows(), who = facts.companies.findIndex((c) => company.test(c.name)), own = new Set<number>();
  for (let i = 0; i < net.gas; i++) if (net.company[i] === who && file.run[i]) own.add(file.run[i]! - 1);
  const ends = (r: number) => (q[r]! >= 0 ? [file.a[r]!, file.b[r]!] : [file.b[r]!, file.a[r]!]) as [number, number], busiest = (all: number[]) => all.sort((x, y) => Math.abs(q[y]!) - Math.abs(q[x]!))[0];
  const runs = [busiest([...own])!], listed = (place: number) => Math.max(0, file.pumping[place]! - 1);
  // Upstream to a station, which is where the stretch is fed, then downstream past the others.
  while (!listed(ends(runs[0]!)[0])) runs.unshift(busiest([...own].filter((r) => ends(r)[1] === ends(runs[0]!)[0]))!);
  while (runs.filter((r) => listed(ends(r)[1])).length < count || listed(ends(runs.at(-1)!)[1])) runs.push(busiest([...own].filter((r) => ends(r)[0] === ends(runs.at(-1)!)[1]))!);
  const places = [ends(runs[0]!)[0], ...runs.map((r) => ends(r)[1])];
  return { runs, places, flow: runs.reduce((s, r) => s + Math.abs(q[r]!), 0) / runs.length, hp: places.map(listed) };
}

test("when a station on Northern Border stops, the map and the full day solver tell the same story", async () => {
  const { runs, places, flow, hp } = await stretch(/^Northern Border/, 3), end = places.length - 1, HOURS = 12, only = (v: Float32Array) => Float32Array.from(runs, (r) => v[r]!);
  // At the line’s own pressure. At the 1,000 psi that the map supposes where nobody says, its gas wouldn’t get through.
  const most = Math.max(...places.map((p) => file.arrays.top![p]!)), TOP = most * PSI;
  expect(most).toBe(1435);
  const stations = places.flatMap((_, i) => (i && hp[i] ? [i] : [])), stops = stations[1]!;
  expect(stations.length).toBe(3);

  const put = Float32Array.from(places, (_, i) => (i === 0 ? flow : i === end ? -flow : 0));
  const quick = await FlowNet.open(wasm, {
    ...file, places: places.length, runs: runs.length, a: Uint32Array.from(runs, (_, i) => i), b: Uint32Array.from(runs, (_, i) => i + 1),
    arrays: { k: only(k!), volume: only(volume!), bore: only(bore!), pipes: only(pipes!), flow: Float32Array.from(runs, () => flow), height: Float32Array.from(places, (p) => height![p]!), put, pumping: Uint32Array.from(hp, (h) => (h ? h + 1 : 0)), top: Float32Array.from(places, () => most) },
  } as unknown as typeof file);

  // The same pipes in the day solver's own words. `efficiency` carries the map's fitted resistance over.
  const pipe = (r: number, i: number) => {
    const d = bore![r]!, n = pipes![r]!, metres = volume![r]! / ((Math.PI / 4) * d * d * n), plain = (16 * (-1.8 * Math.log10((rough / d / 3.7) ** 1.11)) ** -2 * zrt * rho ** 2 * metres) / (Math.PI ** 2 * d ** 5 * n ** 2);
    return `pipe r${i} p${i} ${hp[i + 1] ? "s" : "p"}${i + 1} length_m=${metres} bore_m=${d} roughness_m=${rough} efficiency=${Math.sqrt(plain / k![r]!)}`;
  };
  const MOLAR = 0.0174, KELVIN = 288.15, day = (await Engine.fromBytes(read("engine/dist/engine.wasm").buffer as ArrayBuffer)).hydroDay([
    "system NORTHERN-BORDER", `gas molar_mass_kg_mol=${MOLAR} temperature_k=${KELVIN} viscosity_pa_s=1.1e-5 z=${(zrt * MOLAR) / 8.314462618 / KELVIN}`,
    ...places.map((p, i) => `place p${i} height_m=${height![p]}${i === 0 ? ` pressure_pa=${TOP}` : i === end ? ` take_kg_s=${flow * rho}` : ""}`),
    ...stations.map((i) => `place s${i} height_m=${height![places[i]!]}`), ...runs.map(pipe),
    ...stations.map((i) => `station c${i} s${i} p${i} outlet_pa=${TOP} power_w=${hp[i]! * HP}`),
    `run hours=${HOURS}`, `at 0 stop c${stops}`,
  ].join("\n"));
  const all = new Map(day.pressures_pa), hours = day.linepack_kg.map(([hour]) => hour), at = (h: number) => hours.reduce((best, x, i) => (Math.abs(x - h) < Math.abs(hours[best]! - h) ? i : best), 0);

  // They hold the same gas to begin with, so neither has more to live on than the other.
  expect(Math.abs((quick.totals().pack * rho) / day.linepack_kg[0]![1] - 1)).toBeLessThan(0.02);
  quick.stop(stops, true);
  let apart = 0, fell = 0, first = 0;
  for (let h = 1; h <= HOURS; h++) {
    for (let t = 0; t < 6; t++) quick.step(600);
    quick.pressures().forEach((p, i) => {
      // The day solver is told what its first place holds. On the map gas goes on arriving there, and packs in a little.
      if (i === 0) return void (first = Math.max(first, Math.abs(p / TOP - 1)));
      apart = Math.max(apart, Math.abs(p - all.get(`p${i}`)![at(h)]!) / PSI);
      fell = Math.max(fell, (TOP - p) / PSI);
    });
  }
  expect(fell).toBeGreaterThan(250);
  expect(apart).toBeLessThan(25);
  expect(first).toBeLessThan(0.05);
}, 60_000);

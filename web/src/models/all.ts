/**
 * `bun run models [name ...]`: makes every 3D model of the site, or the named ones, and writes them to media/models. Each
 * is cut from solids by a process of its own, a few side by side. The solver hands over the measurements of what it
 * moves, so machines.wasm has to be built first (`bun run wasm machines`).
 */
import { cpus } from "node:os";
import { bake, type Order } from "./bake";
import type { Model } from "./shop";

/** A model made to measure for a machine that the solver runs. */
type Maker = () => Promise<Model> | Model;
const solved = async () => (await import("./works")).machines;
const from =
  <K extends string>(file: () => Promise<Record<K, () => Model>>, name: K): Maker =>
  async () =>
    (await file())[name]();
const [station, power, terminal, truck, spread, rooms] = [() => import("./station"), () => import("./power"), () => import("./terminal"), () => import("./truck"), () => import("./spread"), () => import("./rooms")];

const ORDERS: Record<string, Order> = {
  engine: {
    async make() {
      const [{ works }, { engine }, { LIFTER, ROCKER }] = await Promise.all([import("./works"), import("./engine"), import("./engine-plan")]);
      return engine(works({ base: LIFTER.base, roller: LIFTER.roller, ratio: ROCKER[0] / ROCKER[1] }));
    },
    floor: -0.95,
  },
  compressor: {
    async make() {
      // After the timing train and the engine's valve events come the angles of the four throws.
      const throws = (await solved()).shape("unit").slice(24, 28);
      return (await import("./compressor")).compressor(throws);
    },
    floor: -0.72,
  },
  meter: {
    async make() {
      const [machines, { meter }, { plan }] = await Promise.all([solved(), import("./meter"), import("./meter-plan")]);
      return meter((...a) => machines.shape(...a), plan(machines.shape("meter")));
    },
    floor: -1.15,
  },
  "meter-run": { make: from(() => import("./meter"), "meterRun"), floor: -1.15, loose: 0.0008 },
  excavator: {
    async make() {
      const [machines, { excavator }, { linkage }] = await Promise.all([solved(), import("./excavator"), import("./spread-plan")]);
      return excavator(linkage(machines.shape("digger")));
    },
    floor: 0,
    loose: 0.001,
    grain: 0.07,
  },
  pipelayer: { make: from(() => import("./pipelayer"), "pipelayer"), floor: 0, loose: 0.001 },
  timber: { make: from(spread, "timber"), floor: 0, loose: 0.001 },
  "bell-hole": { make: from(spread, "bellHole"), floor: -2.35, loose: 0.001 },
  hall: { make: from(station, "hall"), floor: 0, loose: 0.0012 },
  "unit-yard": { make: from(station, "unitYard"), floor: -2.05, loose: 0.0012 },
  cooler: { make: from(station, "cooler"), floor: 0, loose: 0.0012 },
  separator: { make: from(station, "separator"), floor: 0, loose: 0.0012 },
  switchgear: { make: from(station, "switchgear"), floor: 0, loose: 0.0012 },
  "side-gate": { make: from(station, "sideGate"), floor: 0, loose: 0.0012 },
  "gate-yard": { make: from(() => import("./gate"), "gateYard"), floor: 0, loose: 0.001 },
  tractor: { make: from(truck, "tractor"), floor: 0, loose: 0.001, grain: 0.05 },
  trailer: { make: from(truck, "trailer"), floor: 0, loose: 0.001 },
  tank: { make: from(terminal, "tank"), floor: 0, loose: 0.0015 },
  "cone-tank": { make: from(terminal, "coneTank"), floor: 0, loose: 0.0015 },
  rack: { make: from(terminal, "rack"), floor: 0, loose: 0.0012 },
  "gate-valve": { make: from(terminal, "gateValve"), floor: -1 },
  pumps: { make: from(terminal, "pumps"), floor: 0, loose: 0.0012 },
  "gas-turbine": { make: from(power, "gasTurbine"), floor: -5.2, loose: 0.0015 },
  generator: { make: from(power, "generator"), floor: -5.2, loose: 0.0015 },
  "turbine-hall": { make: from(power, "turbineHall"), floor: 0, loose: 0.003 },
  intake: { make: from(power, "intake"), floor: 0, loose: 0.003 },
  boiler: { make: from(power, "boiler"), floor: 0, loose: 0.004 },
  "cooling-cell": { make: from(power, "coolingCell"), floor: 0, loose: 0.003 },
  transformer: { make: from(power, "transformer"), floor: 0, loose: 0.002 },
  "lattice-tower": { make: from(power, "latticeTower"), floor: 0, loose: 0.002 },
  switchyard: { make: from(power, "switchyard"), floor: 0, loose: 0.002 },
  "steam-hall": { make: from(power, "steamHall"), floor: 0, loose: 0.003 },
  "pipe-rack": { make: from(power, "pipeRack"), floor: 0, loose: 0.003 },
  cars: { make: from(() => import("./cars"), "cars"), floor: 0 },
  furniture: { make: from(() => import("./furniture"), "furniture"), floor: 0, loose: 0.0004, given: 0.09 },
  "control-room": { make: from(rooms, "controlRoom"), floor: 0, loose: 0.0008, lit: 0.5 },
  "office-yard": { make: from(rooms, "officeYard"), floor: 0, loose: 0.0008 },
};

if (import.meta.main) {
  const [first, ...rest] = process.argv.slice(2);
  if (first === "--here") {
    for (const name of rest) await bake(name, ORDERS[name]!);
  } else {
    const names = first ? [first, ...rest] : Object.keys(ORDERS);
    const unknown = names.filter((n) => !ORDERS[n]);
    if (unknown.length) throw Error(`There is no model called ${unknown.join(" or ")}. There are: ${Object.keys(ORDERS).join(", ")}`);
    const failed: string[] = [];
    const work = async () => {
      for (let name = names.shift(); name; name = names.shift()) {
        const p = Bun.spawn(["bun", import.meta.path, "--here", name], { stdout: "inherit", stderr: "inherit" });
        if (await p.exited) failed.push(name);
      }
    };
    await Promise.all(Array.from({ length: Math.min(4, Math.max(1, cpus().length >> 2)) }, work));
    if (failed.length) throw Error(`Not made: ${failed.join(", ")}`);
  }
}

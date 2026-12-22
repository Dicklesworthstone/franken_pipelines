import { expect, test } from "bun:test";
import { join } from "node:path";
import { Machines } from "./machines";

const wasm = () => Bun.file(join(import.meta.dir, "../../machines/dist/machines.wasm")).arrayBuffer();

test("a machine's numbers can still be read after others have made the memory grow", async () => {
  const machines = await Machines.from(await wasm());
  const wind = machines.open("wind");
  wind.step(1);
  const before = wind.value("span0");
  expect(Number.isFinite(before) && before !== 0).toBe(true);
  // Opened and never stepped again, as when a place is being set up.
  for (let i = 0; i < 12; i++) machines.open("wind");
  expect(wind.value("span0")).toBe(before);
}, 60_000);

test("every machine runs, and reports nothing but numbers", async () => {
  const machines = await Machines.from(await wasm());
  for (const [kind, control, channels] of [
    ["wind", "speed", ["g0.u", "span5"]],
    ["meter", "open", ["wheel", "volume", "digit0"]],
    ["unit", "run", ["rpm", "e1.pin", "c4.crank.pressure"]],
    ["digger", "run", ["boom", "arm.rod", "load"]],
    ["lowering", "speed", ["walked", "r1.pull"]],
    ["terminal", "haste", ["roof", "t2.steer", "pump1.rpm"]],
    ["plant", "load", ["gas", "steam", "p0.up"]],
  ] as const) {
    const machine = machines.open(kind);
    machine.set(control, kind === "terminal" ? 60 : 1);
    for (let i = 0; i < 120; i++) machine.step(1 / 60);
    for (const name of channels) expect([kind, name, Number.isFinite(machine.value(name))]).toEqual([kind, name, true]);
  }
}, 60_000);

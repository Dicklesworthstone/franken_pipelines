/** Machines whose parts move must have room to: each moving part is put through its travel and may not cut into another. */
import { expect, test } from "bun:test";
import { pipelayer } from "./pipelayer";
import { fuse, loosely, Manifold, type Solid } from "./shop";
import { RIG } from "./spread-plan";
import { path, PIPELAYER, type Track } from "./track";

/** Litres of steel two solids share. */
const shared = (a: Solid, b: Solid) => Manifold.intersection(a, b).volume() * 1000;
const deg = (r: number) => (r * 180) / Math.PI;

/** Every shoe of one track, with the chain run on by `gone` metres. */
function chain(shoe: Solid, t: Track, side: 1 | -1, gone: number): Solid {
  const loop = path(t);
  const step = loop.length / t.shoes;
  return fuse(
    Array.from({ length: t.shoes }, (_, i) => {
      const s = i * step + gone;
      const [x, y] = loop.at(s);
      const [bx, by] = loop.at(s - step);
      return shoe.rotate([0, 0, deg(Math.atan2(by - y, bx - x))]).translate([x, y, (side * t.gauge) / 2]);
    }),
  );
}

test("the pipelayer's parts clear one another through all their travel", () => {
  const m = loosely(0.002, pipelayer);
  const part = Object.fromEntries(m.pieces.map((p) => [p.name, p.solid!]));
  const t = PIPELAYER;
  const body = part.body!;
  const chains = [-1, 1].map((s) => chain(part.shoe!, t, s as 1 | -1, 0));
  const found: Record<string, number> = {};
  const check = (name: string, a: Solid, b: Solid) => (found[name] = shared(a, b));
  chains.forEach((c, i) => check(`body and ${i ? "right" : "left"} chain`, body, c));
  [-1, 1].forEach((s) => check(`body and sprocket ${s}`, body, (s < 0 ? part.sprocket!.rotate([180, 0, 0]) : part.sprocket!).translate([t.sprocket.x, t.sprocket.y, (s * t.gauge) / 2])));
  // The counterweight from home to all the way out, its middle tubes half as far.
  for (const out of [0, 1, 2.02]) {
    const [weight, slide] = [part.weight!.translate([0, 0, out]), part.slide!.translate([0, 0, out / 2])];
    check(`counterweight ${out} m out and chain`, weight, chains[1]!);
    check(`slides ${out} m out and chain`, slide, chains[1]!);
    check(`counterweight ${out} m out and body`, weight, body);
    check(`counterweight ${out} m out and slides`, weight, slide);
    check(`slides ${out} m out and body`, slide, body);
  }
  // The boom from nearly upright to its lowest.
  for (const angle of [78, 65, 50, 35]) {
    const boom = part.boom!.rotate([angle - 90, 0, 0]).translate([RIG.along, RIG.high, -RIG.foot]);
    check(`boom at ${angle} and chain`, boom, chains[0]!);
    check(`boom at ${angle} and body`, boom, body);
  }
  const drums = (["hook drum", "boom drum"] as const).map((name, i) => part[name]!.translate([RIG.along, ...(i ? RIG.boomDrum.at : RIG.hookDrum.at)]));
  check("drums", drums[0]!, drums[1]!);
  drums.forEach((d, i) => {
    check(`drum ${i} and body`, d, body);
    check(`drum ${i} and chain`, d, chains[1]!);
  });
  const touching = Object.entries(found).filter(([, litres]) => litres > 0.02);
  expect(touching).toEqual([]);
}, 120_000);

test("the counterweight weighs what the solver says", () => {
  const { wide, high, thick, count } = RIG.plates;
  const m = loosely(0.002, pipelayer);
  const weight = m.pieces.find((p) => p.name === "weight")!.solid!;
  // Plates only: slice away the carriage behind them and the shelf below.
  const plates = Manifold.intersection(weight, fuse(Array.from({ length: count }, (_, i) => Manifold.cube([wide, high, thick], true).translate([RIG.plates.at[0], RIG.plates.at[1], RIG.plates.first + i * RIG.plates.apart + thick / 2]))));
  expect(Math.abs((plates.volume() * 7850) / 10_844 - 1)).toBeLessThan(0.02);
}, 60_000);

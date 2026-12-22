/** Machines whose parts move must have room to: each moving part is put through its travel and may not cut into another. */
import { expect, test } from "bun:test";
import { excavator } from "./excavator";
import { pipelayer } from "./pipelayer";
import { fuse, loosely, Manifold, type Solid } from "./shop";
import { BESIDE, linkage, RIG } from "./spread-plan";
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

/** The middle of a solid's volume. */
function middle(s: Solid): [number, number, number] {
  const { numProp, triVerts, vertProperties: v } = s.getMesh();
  const sum = [0, 0, 0, 0];
  for (let i = 0; i < triVerts.length; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => triVerts[i + k]! * numProp).map((o) => [v[o]!, v[o + 1]!, v[o + 2]!] as const);
    const six = a![0] * (b![1] * c![2] - b![2] * c![1]) - a![1] * (b![0] * c![2] - b![2] * c![0]) + a![2] * (b![0] * c![1] - b![1] * c![0]);
    sum[3]! += six;
    for (let k = 0; k < 3; k++) sum[k]! += (six * (a![k]! + b![k]! + c![k]!)) / 4;
  }
  return [sum[0]! / sum[3]!, sum[1]! / sum[3]!, sum[2]! / sum[3]!];
}

test("the excavator digs, swings and dumps without one part cutting into another", async () => {
  const { machines } = await import("./works");
  const k = linkage(machines.shape("digger"));
  const model = loosely(0.002, () => excavator(k));
  const part = Object.fromEntries(model.pieces.map((p) => [p.name, p.solid!]));
  const machine = machines.open("digger");
  const v = (name: string) => machine.value(name);
  const found: Record<string, number> = {};
  let [most, carried] = [0, 0];
  // Two loads from cut to heap, looked at twice a second.
  for (let tick = 0; tick < 90; tick++) {
    machine.step(0.5);
    const inBoom = (s: Solid) => s.rotate([0, 0, deg(v("boom"))]).translate([k.boomFoot[0], k.boomFoot[1], 0]);
    const inArm = (s: Solid) => inBoom(s.rotate([0, 0, deg(v("arm"))]).translate([k.boom, 0, 0]));
    const ram = (name: string, [x, y]: readonly [number, number], z: number) => {
      const [long, lean] = [v(`${name}.rod`), v(`${name}.lean`)];
      const turned = (s: Solid) => s.rotate([0, 0, deg(lean)]);
      return [turned(part[`${name} barrel`]!).translate([x, y, z]), turned(part[`${name} rod`]!).translate([x + long * Math.cos(lean), y + long * Math.sin(lean), z])] as const;
    };
    const bucket = inArm(part.bucket!.rotate([0, 0, deg(v("bucket"))]).translate([k.arm, 0, 0]));
    const now: Record<string, Solid> = {
      house: part.house!,
      boom: inBoom(part.boom!),
      arm: inArm(part.arm!),
      bucket,
      side: inArm(part.side!.rotate([0, 0, deg(v("side.lean"))]).translate([k.sidePin[0], k.sidePin[1], 0])),
      link: inArm(part.link!.rotate([0, 0, deg(v("link.lean"))]).translate([v("link.x"), v("link.y"), 0])),
    };
    [now["boom barrel"], now["boom rod"]] = ram("boom", k.cylinderFoot, BESIDE);
    [now["arm barrel"], now["arm rod"]] = ram("arm", k.armFoot, 0).map(inBoom) as [Solid, Solid];
    [now["bucket barrel"], now["bucket rod"]] = ram("bucket", k.bucketFoot, 0).map(inArm) as [Solid, Solid];
    const names = Object.keys(now);
    names.forEach((p, i) =>
      names.slice(i + 1).forEach((q) => {
        // A cylinder's rod runs inside its own barrel.
        if (p.split(" ")[0] !== q.split(" ")[0] || !p.includes(" ")) found[`${p} and ${q}`] = Math.max(found[`${p} and ${q}`] ?? 0, shared(now[p]!, now[q]!));
      }),
    );
    // A full bucket is held with its mouth up: the room inside it lies over its steel.
    if (v("load") > most) most = v("load");
    if (v("load") > 0.98 * most && v("bucket") < -1.5) {
      carried++;
      expect(middle(bucket.hull().subtract(bucket))[1]).toBeGreaterThan(middle(bucket)[1]);
    }
  }
  expect(v("loads")).toBeGreaterThanOrEqual(1);
  expect(carried).toBeGreaterThan(3);
  expect(Object.entries(found).filter(([, litres]) => litres > 0.03)).toEqual([]);
}, 300_000);

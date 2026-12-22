/**
 * The engine's mechanism, read from the solver that runs it (web/machines): the same teeth, cams and angles are cut
 * into the parts here and turned by the machine there, so what is drawn fits.
 */
import { join, resolve } from "node:path";
import { Machines } from "../scene/machines";
import { bore, cut, disc, paint, prism, rod, CrossSection, type Outline, type Solid, type Vec2 } from "./shop";

export const machines = await Machines.from(await Bun.file(join(resolve(import.meta.dir, "../.."), "machines/dist/machines.wasm")).arrayBuffer());

/** Module and pressure angle of the timing gears, and the backlash cut into every tooth. */
export const MODULE = 0.007;
const ANGLE = (20 * Math.PI) / 180;
const BACKLASH = 0.000_12;

/** A whole spur gear, a tooth centred on +x at angle zero. */
export function wheel(teeth: number, module = MODULE, backlash = BACKLASH, fine = true): Outline {
  const flat = machines.shape("tooth", teeth, module, ANGLE, 0, backlash);
  const tooth: Vec2[] = [];
  for (let i = 0; i < flat.length; i += 2) if (fine || (i / 2) % 3 === 0 || i >= flat.length - 2) tooth.push([flat[i]!, flat[i + 1]!]);
  const out: Outline = [];
  for (let t = 0; t < teeth; t++) {
    const a = (2 * Math.PI * t) / teeth;
    const [c, s] = [Math.cos(a), Math.sin(a)];
    for (const [x, y] of tooth) out.push([x * c - y * s, x * s + y * c]);
  }
  return out;
}
const spun = (o: Outline, a: number): Outline => o.map(([x, y]) => [x * Math.cos(a) - y * Math.sin(a), x * Math.sin(a) + y * Math.cos(a)]);
/** How far ahead of the big gears the pinion, the idler and the camshaft's gear run; in one plane they would foul. */
export const AHEAD = 0.07;
/** The train is worked out in a plane seen from the engine's front, where +x points away from the open side. */
const toEngine = (o: Outline): Outline => o.map(([u, v]) => [-u, v]);

export interface Works {
  fires: number[];
  /** Crankshaft, cluster gear, cluster pinion, idler, camshaft: teeth, and centre in the engine's y and z. */
  train: { teeth: number; r: number; y: number; z: number; rest: number }[];
  /** An outline (z, y) of a gear of the train standing at angle zero. */
  wheel(i: number): Outline;
  ringGear: Outline;
  lobe(cylinder: number, which: "exhaust" | "inlet"): Outline;
  hull(...circles: [r: number, at: Vec2][]): Outline;
  /** The opening in the gear case that shows the train, wider by `more`. */
  window(more: number): Outline;
  cluster(x: number): Solid[];
  idler(x: number): Solid[];
}

export function works(shape: { base: number; roller: number; ratio: number }): Works {
  const n = machines.shape("unit");
  const take = (count: number) => n.splice(0, count);
  const [teeth, bearings, rests, fires, exhaust, inlet] = [take(5), take(3), take(3), take(8), take(2), take(2)];
  const pair = (a: number, b: number) => machines.shape("pair", a, b, MODULE, ANGLE, 0, 0, BACKLASH)[0]!;
  const steps = [pair(teeth[0]!, teeth[1]!), pair(teeth[2]!, teeth[3]!), pair(teeth[3]!, teeth[4]!)];
  const at: Vec2[] = [[0, 0]];
  bearings.forEach((b, i) => {
    const [u, v] = at[i]!;
    at.push([u + steps[i]! * Math.cos(b), v + steps[i]! * Math.sin(b)]);
  });
  const centres = [at[0]!, at[1]!, at[1]!, at[2]!, at[3]!];
  const rest = [0, rests[0]!, rests[0]!, rests[1]!, rests[2]!];
  const train = teeth.map((t, i) => ({ teeth: t, r: (t * MODULE) / 2, y: centres[i]![1], z: -centres[i]![0], rest: rest[i]! }));
  const outline = (i: number) => toEngine(wheel(teeth[i]!));
  const hull = (...circles: [number, Vec2][]) => CrossSection.hull(circles.map(([r, p]) => [disc(r, p)])).toPolygons()[0]!;
  const spokes = (r0: number, r1: number, count: number, x: number): Solid[] =>
    Array.from({ length: count }, (_, i) => {
      const a = (2 * Math.PI * i) / count;
      const m = (r0 + r1) / 2;
      return bore("x", (r1 - r0) / 2, x - 0.2, x + 0.2, [0, m * Math.cos(a), m * Math.sin(a)]);
    });
  return {
    fires,
    train,
    wheel: outline,
    ringGear: toEngine(wheel(255, 0.005, 0.000_4, false)),
    lobe(cylinder, which) {
      const flat = machines.shape("cam", which === "exhaust" ? 0 : 1, shape.base, shape.roller, shape.ratio);
      const o: Outline = [];
      for (let i = 0; i < flat.length; i += 2) o.push([flat[i]!, flat[i + 1]!]);
      // The camshaft turns half as far as the crankshaft, the other way, and the lobe meets the lifter from below at
      // the moment the valve starts to open.
      const opens = fires[cylinder]! + (which === "exhaust" ? exhaust[0]! : inlet[0]!);
      return toEngine(spun(o, Math.PI / 2 - rests[2]! + opens / 2));
    },
    hull,
    window(more) {
      const g = train.map(({ r, y, z }) => disc(r + 0.012 + more, [z, y]));
      const links = [[0, 1], [2, 3], [3, 4]].map(([a, b]) => hull([0.06 + more, [train[a!]!.z, train[a!]!.y]], [0.06 + more, [train[b!]!.z, train[b!]!.y]]));
      return CrossSection.union([...g, ...links].map((o) => CrossSection.evenOdd([o]))).offset(0.02, "Round").offset(-0.02, "Round").simplify(0.0004).toPolygons().sort((a, b) => b.length - a.length)[0]!;
    },
    cluster(x) {
      const [big, small] = [outline(1), outline(2)];
      return [
        cut(paint("steel", prism("x", big, x - 0.03, x + 0.03, { edge: 0.0015 }), prism("x", small, x - AHEAD - 0.035, x - AHEAD + 0.035, { edge: 0.0015 }), rod("x", 0.09, x - 0.1, x + 0.036)), paint("forged", spokes(0.105, 0.195, 6, x)), paint("bronze", bore("x", 0.0505, x - 0.2, x + 0.2))),
      ];
    },
    idler(x) {
      return [cut(paint("steel", prism("x", outline(3), x - AHEAD - 0.035, x - AHEAD + 0.035, { edge: 0.0015 }), rod("x", 0.075, x - AHEAD - 0.035, x + 0.036)), paint("forged", spokes(0.085, 0.165, 5, x)), paint("bronze", bore("x", 0.0505, x - 0.2, x + 0.2)))];
    },
  };
}

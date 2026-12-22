/**
 * The pipelayer: a tracked tractor with a boom on its left, two winches and a counterweight that runs out on its right.
 * Metres; x is the way it faces, y up from the ground, z to its driver's right.
 *
 * Sizes: Cat PL87 (24 ft boom, 19 mm rope, 267 mm hook drum and 254 mm boom drum with flanges of 521 and 508 mm, fourteen
 * counterweight plates of 10.8 t together). The boom is pinned to a girder on the left track's own frame, outside its
 * shoes, so the load goes to the ground without passing through the tractor. Pins stand where the solver puts them
 * (web/machines/src/lowering.rs). Panels, brackets and the counterweight's slides are estimates of the usual kind.
 */
import { gauge, lamp, pedal, seat, stick } from "./seat";
import { ball, bend, block, bore, cast, coil, cut, face, fuse, meet, Model, nut, paint, pane, prism, ring, rod, round, sweep, TAU, turn, type Solid, type Vec3 } from "./shop";
import { shift, type Parts } from "./kit";
import { DRIVER, RIG } from "./spread-plan";
import { shoe, sprocket, undercarriage } from "./spread";
import { PIPELAYER } from "./track";

const both = (parts: Parts): Parts => [...parts, ...parts.map((p) => p.mirror([0, 0, 1]))];
const soft = (x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, r = 0.06) =>
  cast((p) => meet(r, p[0] - x0, x1 - p[0], p[1] - y0, y1 - p[1], p[2] - z0, z1 - p[2]), { min: [x0 - 0.05, y0 - 0.05, z0 - 0.05], max: [x1 + 0.05, y1 + 0.05, z1 + 0.05] }, 0.045);

/** An engine door on the right of the hood between two places along it: pressed louvres, two hinges and a paddle latch. */
function door(x0: number, x1: number): Parts {
  const [mid, long] = [(x0 + x1) / 2, x1 - x0 - 0.02];
  const slats = Array.from({ length: 8 }, (_, i) => 1.93 - i * 0.068);
  return [
    paint("machine", block([long, 0.86, 0.022], [mid, 1.64, 0.627], { edge: 0.005, round: 0.035, up: "z" }), ...slats.map((y) => prism("x", [[0.636, y - 0.034], [0.66, y - 0.034], [0.636, y]], mid - long * 0.34, mid + long * 0.34, { edge: 0.002 }))),
    paint("black", ...slats.map((y) => block([long * 0.67, 0.009, 0.012], [mid, y - 0.039, 0.638], { edge: 0 }))),
    paint("zinc", ...[1.34, 1.94].map((y) => rod("y", 0.011, y - 0.045, y + 0.045, { at: [x0 + 0.004, 0, 0.642] })), block([0.045, 0.1, 0.012], [x1 - 0.075, 1.32, 0.643], { edge: 0.004 }), block([0.028, 0.06, 0.012], [x1 - 0.075, 1.325, 0.652], { edge: 0.004 })),
  ];
}

/** The hood with its doors, the grille in front of the radiator, the exhaust and the air cleaner's bowl. */
function hood(): Parts {
  const grille = Array.from({ length: 19 }, (_, i) => block([0.022, 0.92, 0.012], [2.335, 1.58, -0.468 + i * 0.052], { edge: 0.002 }));
  const at: Vec3 = [1.62, 0, 0.2];
  return [
    paint("machine", soft(-0.28, 2.3, 0.95, 2.2, -0.615, 0.615, 0.075), cut(block([0.075, 1.12, 1.16], [2.315, 1.58, 0], { edge: 0.01 }), block([1, 0.94, 0.98], [2.315, 1.58, 0], { edge: 0 }))),
    ...both([...door(1.62, 2.22), ...door(1.0, 1.6)]),
    ...[...door(0.38, 0.98), ...door(-0.24, 0.36)].map((p) => p.mirror([0, 0, 1])),
    paint("black", block([0.02, 0.96, 1.0], [2.296, 1.58, 0]), ...grille, block([0.02, 0.02, 0.98], [2.345, 1.75, 0]), block([0.02, 0.02, 0.98], [2.345, 1.4, 0])),
    // The stack stands in a slotted guard; its mouth is cut back so that rain runs off.
    paint("black", rod("y", 0.052, 2.18, 3.02, { at }), cut(rod("y", 0.092, 2.2, 2.78, { inner: 0.087, at }), ...Array.from({ length: 5 }, (_, i) => Array.from({ length: 10 }, (_, k) => block([0.3, 0.07, 0.016], [0.1, 2.3 + i * 0.1, 0], { edge: 0 }).rotate([0, k * 36 + (i % 2) * 18, 0]).translate(at)).flat())), rod("y", 0.1, 2.19, 2.215, { at })),
    paint("chrome", cut(sweep(bend([[at[0], 3.0, at[2]], [at[0], 3.14, at[2]], [at[0] - 0.13, 3.24, at[2]]], 0.08), 0.055), sweep(bend([[at[0], 2.99, at[2]], [at[0], 3.14, at[2]], [at[0] - 0.15, 3.255, at[2]]], 0.08), 0.049))),
    paint("black", turn("y", round([[0, 2.2], [0.06, 2.2], [0.06, 2.42], [0.13, 2.45], [0.13, 2.6], [0.1, 2.66], [0, 2.67]], 0.008)).translate([1.18, 0, -0.26])),
    paint("zinc", turn("y", [[0.05, 2.2], [0.075, 2.2], [0.075, 2.215], [0.05, 2.215]]).translate([1.18, 0, -0.26]), rod("y", 0.04, 2.19, 2.225, { at: [2.08, 0, 0] })),
    paint("steel", ...both([sweep(bend([[0.98, 2.18, 0.45], [0.98, 2.25, 0.45], [1.12, 2.25, 0.45], [1.12, 2.18, 0.45]], 0.03), 0.01, { n: 8 })])),
    ...both([...lamp([2.2, 2.31, 0.43], [1, -0.16, 0.05], 0.075), paint("skid", block([0.05, 0.1, 0.05], [2.15, 2.24, 0.43]))]),
  ];
}

/** Where the operator sits: floor, instrument panel, pedals, seat, and the canopy that would hold the machine's weight if it rolled. */
function station(): Parts {
  const [x, y, z] = DRIVER.pipelayer.at;
  const panel: Vec3 = [-0.474, 0.88, 0];
  const on = (across: number, down = 0): Vec3 => [-0.49 - 0.88 * down, 2.37 - 0.474 * down, across];
  const post = (px: number, w: number, foot: number): Parts => [
    paint("machine", block([w, 3.47 - foot, w], [px, (3.47 + foot) / 2, 0.75], { edge: 0.008, round: 0.012 }), prism("y", pane(w + 0.12, w + 0.1, 0.02, [px, 0.75]), foot, foot + 0.018), prism("z", [[px + w / 2 - 0.01, 3.24], [px + w / 2 + 0.2, 3.45], [px + w / 2 - 0.01, 3.45]], 0.742, 0.758)),
    paint("zinc", ...[-1, 1].flatMap((a) => [-1, 1].map((b) => nut(0.016).translate([px + a * (w / 2 + 0.034), foot + 0.018, 0.75 + b * (w / 2 + 0.026)])))),
  ];
  const roof = cut(prism("y", pane(2.1, 1.84, 0.13, [-1.1, 0]), 3.44, 3.54, { edge: 0.012 }), prism("y", pane(1.96, 1.7, 0.08, [-1.1, 0]), 3.4, 3.525, { edge: 0 }));
  return [
    paint("machine", block([1.86, 0.6, 1.5], [-1.18, 1.42, 0], { edge: 0.012 }), soft(-2.32, -1.78, 1.0, 2.05, -0.7, 0.7, 0.08)),
    paint("rubber", block([1.36, 0.012, 1.3], [-1.02, 1.726, 0], { round: 0.05 })),
    // Fenders over the tracks, with gritted strips to stand on and a rail to hold.
    ...both([
      paint("machine", block([1.65, 0.035, 0.5], [-0.725, 2.045, 1.04], { edge: 0.006, round: 0.03 }), block([1.65, 0.36, 0.035], [-0.725, 1.88, 0.782]), block([1.65, 0.06, 0.02], [-0.725, 2.02, 1.28])),
      paint("rubber", ...[0.93, 1.13].map((w) => block([1.5, 0.004, 0.14], [-0.725, 2.064, w], { round: 0.02 }))),
      paint("skid", sweep(bend([[-1.5, 2.05, 1.23], [-1.5, 2.62, 1.23], [-0.75, 2.62, 1.23], [-0.75, 2.05, 1.23]], 0.09), 0.016, { n: 12 })),
      ...post(-2.0, 0.13, 1.72),
      ...post(-0.23, 0.095, 1.72),
      paint("black", sweep(bend([[-0.2, 3.12, 0.79], [-0.02, 3.12, 1.02], [-0.02, 3.0, 1.1]], 0.05), 0.011, { n: 8 }), block([0.03, 0.34, 0.21], [-0.02, 2.88, 1.13], { edge: 0.01 })),
      paint("polished", block([0.004, 0.31, 0.18], [-0.036, 2.88, 1.13], { edge: 0.001, round: 0.02, up: "x" })),
      ...lamp([-1.1, 3.4, 0.98], [0, -0.35, 1], 0.062),
      ...lamp([0.0, 3.4, 0.62], [1, -0.25, 0], 0.062),
    ]),
    ...lamp([0.0, 3.4, 0], [1, -0.25, 0], 0.062),
    ...lamp([-2.2, 3.4, 0.5], [-1, -0.35, 0], 0.062),
    paint("machine", roof, ...[-0.55, 0, 0.55].map((w) => block([1.8, 0.016, 0.07], [-1.1, 3.545, w], { edge: 0.006 })), ...[-1.75, -1.1, -0.45].map((a) => block([0.06, 0.06, 1.72], [a, 3.5, 0]))),
    // The panel: a screen between two pairs of gauges, a key and a row of switches.
    paint("skid", prism("z", round([[-0.26, 1.72], [-0.26, 2.4], [-0.36, 2.44], [-0.62, 2.3], [-0.62, 2.22], [-0.43, 2.0], [-0.43, 1.72]], 0.015), -0.43, 0.43, { edge: 0.012 })),
    paint("black", face(block([0.24, 0.022, 0.17], [0, 0.006, 0], { edge: 0.006, round: 0.014 }), on(0), panel), ...[-0.32, -0.29, -0.26, 0.26, 0.29, 0.32].map((w) => face(rod("y", 0.005, 0, 0.018), on(w, 0.075), panel))),
    paint("glass", face(block([0.21, 0.003, 0.135], [0, 0.018, 0], { edge: 0 }), on(0), panel)),
    ...[[-0.33, 0.62], [-0.22, 0.45], [0.22, 0.7], [0.33, 0.55]].flatMap(([w, s]) => gauge(on(w!, -0.02), panel, s!)),
    paint("zinc", face(rod("y", 0.011, 0, 0.012), on(0.19, 0.08), panel), face(block([0.004, 0.03, 0.02], [0, 0.022, 0], { edge: 0.001 }), on(0.19, 0.08), panel)),
    ...[-0.17, 0.05, 0.19].flatMap((w) => pedal([-0.54, 1.83, w], [-0.78, 0.62, 0], [-0.44, 2.04, w])),
    ...shift(seat(DRIVER.pipelayer.floor - y), [x, y, z]),
    // An extinguisher on the right rear post, fuel cap, tail lamp.
    paint("red", turn("y", round([[0, 0], [0.055, 0], [0.055, 0.3], [0.02, 0.36], [0, 0.36]], 0.012)).translate([-1.84, 2.2, 0.72])),
    paint("black", rod("y", 0.016, 2.55, 2.61, { at: [-1.84, 0, 0.72] }), block([0.1, 0.02, 0.025], [-1.81, 2.62, 0.72]), block([0.1, 0.03, 0.13], [-1.87, 2.42, 0.72]), rod("y", 0.065, 2.04, 2.09, { at: [-2.06, 0, -0.35] })),
  ];
}

/** What carries the boom: a girder on the left track's frame, outside its shoes, with a forked post for each foot. */
function mount(): Parts {
  const [f, h] = [RIG.foot, RIG.high];
  const feet = [RIG.along - RIG.spread, RIG.along + RIG.spread];
  const cheek = (x: number) =>
    cut(prism("x", round([[-f - 0.1, 0.42], [-f + 0.13, 0.42], [-f + 0.13, h - 0.12], [-f + 0.1, h + 0.1], [-f - 0.1, h + 0.1], [-f - 0.13, h - 0.1]], 0.035), x - 0.016, x + 0.016, { edge: 0.004 }), bore("x", 0.05, x - 0.1, x + 0.1, [0, h, -f]));
  return [
    paint(
      "machine",
      block([feet[1]! - feet[0]! + 0.5, 0.28, 0.13], [RIG.along, 0.52, -f + 0.05], { edge: 0.01 }),
      ...[-0.95, 0.25, 1.28].map((x) => block([0.26, 0.2, 0.5], [x, 0.5, -1.63], { edge: 0.008 })),
      ...feet.flatMap((x) => [-0.115, 0.115].map((d) => cheek(x + d))),
      ...feet.map((x) => block([0.2, 0.34, 0.19], [x, 0.76, -f + 0.01], { edge: 0.008 })),
    ),
    paint("steel", ...feet.map((x) => rod("x", 0.05, x - 0.15, x + 0.15, { at: [0, h, -f] }))),
    paint("zinc", ...feet.flatMap((x) => [-1, 1].map((s) => block([0.012, 0.05, 0.13], [x + s * 0.137, h + 0.052, -f], { edge: 0.003 }))), ...[-0.95, 0.25, 1.28].flatMap((x) => [-0.07, 0.07].flatMap((dx) => [0.44, 0.6].map((y) => face(nut(0.024), [x + dx, y, -f - 0.015], [0, 0, -1]))))),
  ];
}

/** The winches' frame on the tractor's right: it rises between hood and track, then spreads out over the track. */
function winches(): Parts {
  const side = RIG.wide / 2 + 0.17;
  const plate = round([[0.6, 1.0], [0.8, 1.0], [0.8, 1.74], [1.62, 1.8], [1.64, 2.36], [1.44, 3.36], [1.36, 3.44], [1.12, 3.44], [1.02, 3.36], [0.92, 2.94], [0.5, 2.72], [0.46, 2.34], [0.6, 2.24]], 0.05);
  const lightened = [prism("x", round([[1.05, 2.72], [1.38, 2.66], [1.27, 3.02], [1.12, 3.02]], 0.05), -2, 2, { edge: 0 }), prism("x", round([[0.68, 1.3], [0.74, 1.3], [0.74, 1.8], [0.68, 1.8]], 0.02), -2, 2, { edge: 0 })];
  const motors = [RIG.hookDrum, RIG.boomDrum].map((d) => [d.at[0], d.at[1]] as const);
  const outer = RIG.along + side + 0.02;
  return [
    paint("machine", ...[-1, 1].map((k) => cut(prism("x", plate, RIG.along + k * side - 0.02, RIG.along + k * side + 0.02, { edge: 0.004 }), ...lightened)), ...[[2.0, 0.7, 0.05], [3.36, 1.4, 0.035], [1.84, 1.56, 0.04]].map(([y, z, r]) => rod("x", r!, RIG.along - side, RIG.along + side, { at: [0, y!, z!] }))),
    paint("steel", rod("x", 0.04, RIG.along - side - 0.04, RIG.along + side + 0.04, { at: [0, ...RIG.gantry] })),
    paint("skid", ...motors.map(([y, z]) => fuse(turn("x", round([[0, outer], [0.2, outer], [0.2, outer + 0.1], [0.15, outer + 0.13], [0.14, outer + 0.22], [0.09, outer + 0.24], [0.085, outer + 0.33], [0, outer + 0.33]], [0, 0.008, 0.008, 0.008, 0.008, 0.008, 0.008, 0])).translate([0, y, z]), rod("x", 0.15, RIG.along - side - 0.06, RIG.along - side - 0.02, { at: [0, y, z] })))),
    paint("zinc", ...motors.flatMap(([y, z]) => [...ring(0.016, 10, 0.175, "x", [outer + 0.1, y, z], 1), ...ring(0.014, 6, 0.115, "x", [RIG.along - side - 0.06, y, z], -1)])),
    // Pressure and return lines to each motor from the valves under the hood's rear corner.
    paint("rubber", ...motors.flatMap(([y, z], i) => [0, 1].map((k) => sweep(bend([[1.36 + k * 0.05, 1.55, 0.6], [1.36 + k * 0.05, 1.72 + i * 0.06, 0.72], [1.34 + k * 0.05, y - 0.35, z - 0.08], [outer + 0.27, y - 0.17, z + (k ? 0.03 : -0.03)], [outer + 0.27, y - 0.06, z + (k ? 0.03 : -0.03)]], 0.1), 0.015, { n: 10 })))),
    paint("zinc", ...motors.flatMap(([y, z]) => [-0.03, 0.03].map((d) => rod("y", 0.021, y - 0.13, y - 0.07, { at: [outer + 0.27, 0, z + d], n: 6, edge: 0.002 })))),
  ];
}

/** Hull and what hangs from it: the axles that carry the track frames, final drives, drawbar and pull hook. */
const hull = (): Parts => [
  paint("machine", prism("z", round([[-1.95, 0.82], [-1.7, 0.575], [1.75, 0.575], [2.17, 0.84], [2.17, 1.14], [-1.95, 1.14]], 0.03), -0.75, 0.75, { edge: 0.01 }), ...both([rod("z", 0.3, 0.62, 1.06, { at: [PIPELAYER.sprocket.x, PIPELAYER.sprocket.y, 0], edge: 0.02 })])),
  paint("skid", rod("z", 0.085, -1.1, 1.1, { at: [0.75, 0.47, 0] }), block([0.2, 0.17, 2.2], [1.22, 0.47, 0], { edge: 0.01 }), block([0.42, 0.13, 0.2], [-2.1, 0.76, 0], { edge: 0.01 }), ...[-0.045, 0.075].map((y) => prism("y", round([[-2.55, -0.09], [-2.2, -0.09], [-2.2, 0.09], [-2.55, 0.09]], 0.07), 0.7 + y, 0.74 + y))),
  paint("zinc", ...both(ring(0.02, 12, 0.27, "z", [PIPELAYER.sprocket.x, PIPELAYER.sprocket.y, 0.78], 1))),
  paint("steel", rod("y", 0.028, 0.62, 0.9, { at: [-2.46, 0, 0] }), sweep(bend([[2.12, 0.92, 0], [2.32, 0.92, 0], [2.32, 0.78, 0], [2.2, 0.76, 0]], 0.06), 0.028)),
];

/** Three lengths of square tube that slide one in another, `slide` places along the tractor, and the ram that runs them out. */
const SLIDE = { high: 0.95, from: -0.7, out: 1.66, wide: [0.21, 0.18, 0.15] } as const;
const tube = (x: number, wide: number, from: number, to: number) => cut(prism("z", pane(wide, wide, 0.012, [x, SLIDE.high]), from, to, { edge: 0.002 }), prism("z", pane(wide - 0.026, wide - 0.026, 0.006, [x, SLIDE.high]), from - 0.1, to + 0.1, { edge: 0 }));

export function pipelayer(): Model {
  const m = new Model("pipelayer", 0.65);
  const t = PIPELAYER;
  for (const s of [-1, 1]) m.still(s < 0 ? "left track" : "right track", ...undercarriage(t, "machine", true).map((p) => (s < 0 ? p.mirror([0, 0, 1]) : p).translate([0, 0, (s * t.gauge) / 2])));
  m.moving("sprocket", paint("iron", sprocket(t, 0.085), rod("z", 0.26, -0.2, 0.12, { edge: 0.01 })), paint("machine", rod("z", 0.3, 0.04, 0.2, { edge: 0.03 })), paint("zinc", ...ring(0.02, 9, 0.35, "z", [0, 0, 0.0425], 1)));
  m.moving("shoe", ...shoe(t, 0.093 * 0.72));
  const ram = (RIG.slide[0] + RIG.slide[1]) / 2;
  m.still(
    "body",
    // The slides and the ram pass right through the hull, in tunnels of their own.
    ...[...hull(), ...hood(), ...station()].map((p) => cut(p, paint("skid", ...RIG.slide.map((x) => prism("z", pane(SLIDE.wide[0], SLIDE.wide[0], 0.012, [x, SLIDE.high]), SLIDE.from - 0.2, SLIDE.out, { edge: 0 })), rod("z", 0.056, -0.8, 1.5, { at: [ram, RIG.ram, 0], edge: 0 })))),
    ...mount(), ...winches(),
    paint("machine", ...RIG.slide.map((x) => tube(x, SLIDE.wide[0], SLIDE.from, SLIDE.out)), ...RIG.slide.map((x) => cut(prism("z", pane(0.25, 0.25, 0.015, [x, SLIDE.high]), SLIDE.out - 0.05, SLIDE.out), prism("z", pane(0.2, 0.2, 0.01, [x, SLIDE.high]), 1, 2, { edge: 0 })))),
    paint("skid", rod("z", 0.056, -0.74, 1.5, { at: [ram, RIG.ram, 0], inner: 0.044 }), rod("z", 0.05, -0.74, -0.7, { at: [ram, RIG.ram, 0] }), rod("z", 0.066, 1.42, 1.51, { at: [ram, RIG.ram, 0], inner: 0.036 })),
  );
  m.moving("stick", ...stick());
  m.moving("slide", paint("machine", ...RIG.slide.map((x) => tube(x, SLIDE.wide[1], -0.09, 1.685))));
  // Fourteen plates on a carriage: the solver runs them out to balance the pull. Each is 775 kg of steel.
  const [cx, cy] = RIG.plates.at;
  const [w, h] = [RIG.plates.wide / 2, RIG.plates.high / 2];
  const outline = round([[cx - w, cy - h], [cx + w, cy - h], [cx + w, cy + h], [cx + 0.51, cy + h], [cx + 0.51, cy + h - 0.09], [cx + 0.39, cy + h - 0.09], [cx + 0.39, cy + h], [cx - 0.39, cy + h], [cx - 0.39, cy + h - 0.09], [cx - 0.51, cy + h - 0.09], [cx - 0.51, cy + h], [cx - w, cy + h]], 0.02);
  const ties: [number, number][] = [[cx - 0.6, cy + 0.36], [cx + 0.6, cy + 0.36], [cx - 0.6, cy - 0.3], [cx + 0.6, cy - 0.3]];
  const { first, thick, apart, count } = RIG.plates;
  const last = first + apart * (count - 1) + thick;
  m.moving(
    "weight",
    paint("machine", ...Array.from({ length: count }, (_, i) => prism("z", outline, first + i * apart, first + i * apart + thick, { edge: 0.005, holes: ties.map((p) => Array.from({ length: 16 }, (_, k) => [p[0] + 0.036 * Math.cos((k * TAU) / 16), p[1] + 0.036 * Math.sin((k * TAU) / 16)])) }))),
    // The carriage: a frame across the two slides, posts behind the plates and a shelf under them.
    paint("skid", block([RIG.slide[1] - RIG.slide[0] + 0.34, 0.3, 0.05], [cx, SLIDE.high, first - 0.035], { edge: 0.006 }), ...[-0.6, 0.6].map((d) => block([0.16, h * 2, 0.045], [cx + d, cy, first - 0.032], { edge: 0.005 })), block([1.4, 0.045, last - first + 0.12], [cx, cy - h - 0.024, (first + last) / 2], { edge: 0.005 }), ...[-0.6, 0.6].map((d) => prism("x", [[first - 0.05, cy - h - 0.17], [first + 0.04, cy - h - 0.17], [last, cy - h - 0.045], [first - 0.05, cy - h - 0.045]], cx + d - 0.012, cx + d + 0.012))),
    paint("steel", ...ties.map(([x, y]) => rod("z", 0.032, first - 0.075, last + 0.075, { at: [x, y, 0] })), ...RIG.slide.map((x) => tube(x, SLIDE.wide[2], -0.05, first - 0.05)), rod("z", 0.034, -0.62, first - 0.05, { at: [ram, RIG.ram, 0] })),
    paint("skid", block([0.12, 0.26, 0.04], [ram, RIG.ram + 0.06, first - 0.04])),
    paint("zinc", ...ties.flatMap(([x, y]) => [face(nut(0.052), [x, y, last + 0.001], [0, 0, 1]), face(nut(0.052), [x, y, first - 0.056], [0, 0, -1])])),
  );
  lifting(m);
  return m;
}

/** The boom about the line of its feet, standing along +y, and everything the ropes run through. */
function lifting(m: Model) {
  const L = RIG.boom;
  const lean = (a: Vec3, b: Vec3) => (Math.atan2(a[0] - b[0], b[1]) * 180) / Math.PI;
  const leg = (s: 1 | -1) => {
    const [a, b]: [Vec3, Vec3] = [[s * RIG.spread, 0, 0], [s * 0.17, L - 0.25, 0]];
    return fuse(prism("y", pane(0.15, 0.24, 0.02), 0.075, Math.hypot(b[0] - a[0], b[1]) + 0.1, { edge: 0.004 }).rotate([0, 0, lean(a, b)]).translate(a), cut(rod("x", 0.1, a[0] - 0.09, a[0] + 0.09, { edge: 0.004 }), bore("x", 0.053, a[0] - 1, a[0] + 1)));
  };
  const wide = (y: number) => RIG.spread + (0.17 - RIG.spread) * (y / (L - 0.25));
  const cross = [1.6, 3.2, 4.8];
  m.moving(
    "boom",
    paint(
      "machine", leg(1), leg(-1),
      ...cross.map((y) => prism("x", pane(0.16, 0.12, 0.01, [0, y]), -wide(y), wide(y))),
      ...[[1.6, 3.2], [3.2, 4.8]].map(([a, b]) => sweep([[-wide(a!), a!, 0], [wide(b!), b!, 0]], 0.035, { n: 12 })),
      // Gussets where the cross members meet the legs.
      ...cross.flatMap((y) => [-1, 1].flatMap((s) => [-1, 1].map((k) => {
        const [corner, along, up]: [number, number][] = [[s * (wide(y) - 0.06), y + k * 0.055], [s * (wide(y) - 0.26), y + k * 0.055], [s * (wide(y) - 0.06), y + k * 0.255]] as [number, number][];
        return prism("z", s * k > 0 ? [corner!, up!, along!] : [corner!, along!, up!], -0.008, 0.008, { edge: 0 });
      }))),
      ...[-0.21, 0.21].map((x) => prism("x", round([[-0.16, L - 0.55], [0.16, L - 0.55], [0.2, L + 0.02], [0.05, L + 0.2], [-0.05, L + 0.2], [-0.2, L + 0.02]], 0.06), x - 0.015, x + 0.015)),
    ),
    paint("steel", rod("x", 0.045, -0.3, 0.3, { at: [0, L, 0] })),
    paint("zinc", ...[-1, 1].flatMap((s) => [...ring(0.014, 4, 0.075, "x", [s * 0.225, L, 0], s as 1 | -1)])),
  );
  // A sheave about the x axis, and the blocks that hang between the lines.
  const sheave = (r: number) => cut(turn("x", round([[0.05, -0.03], [r * 0.55, -0.03], [r * 0.6, -0.012], [r * 0.82, -0.012], [r * 0.88, -0.026], [r + 0.02, -0.03], [r - 0.012, 0], [r + 0.02, 0.03], [r * 0.88, 0.026], [r * 0.82, 0.012], [r * 0.6, 0.012], [r * 0.55, 0.03], [0.05, 0.03]], 0.002), { n: 40 }), ...Array.from({ length: 6 }, (_, i) => bore("x", r * 0.11, -1, 1, [0, r * 0.71 * Math.cos((TAU * i) / 6), r * 0.71 * Math.sin((TAU * i) / 6)])));
  m.moving("sheave", paint("steel", sheave(RIG.sheave)));
  // The boom line's floating sheaves, about their own pin with the pendants running up +y to the boom's head.
  m.moving("pendant", paint("machine", ...[-0.14, 0.14].map((x) => prism("x", round([[-0.14, -0.14], [0.14, -0.14], [0.08, 0.2], [-0.08, 0.2]], 0.05), x - 0.012, x + 0.012))), paint("steel", rod("x", 0.035, -0.27, 0.27), ...[-0.25, 0.25].map((x) => rod("y", 0.016, 0, RIG.pendant, { at: [x, 0, 0] })), ...[-0.25, 0.25].flatMap((x) => [0, RIG.pendant].map((y) => rod("x", 0.06, x - 0.02, x + 0.02, { at: [0, y, 0] })))));
  const hook = sweep(bend([[0, -0.3, 0], [0, -0.52, 0], [0, -0.62, 0.02], [0, -0.75, 0.13], [0, -0.9, 0.06], [0, -0.92, -0.08], [0, -0.8, -0.17], [0, -0.7, -0.16]], 0.1), (u) => 0.048 - 0.02 * Math.max(0, u - 0.75) * 4, { n: 16 });
  // A sprung latch closes the hook's mouth.
  m.moving("block", paint("machine", ...[-0.17, 0.17].map((x) => prism("x", round([[-0.2, 0.18], [0.2, 0.18], [0.22, -0.05], [0.08, -0.34], [-0.08, -0.34], [-0.22, -0.05]], 0.06), x - 0.014, x + 0.014)), rod("y", 0.075, -0.36, -0.24)), paint("steel", rod("x", 0.04, -0.2, 0.2), hook), paint("zinc", block([0.05, 0.24, 0.008], [0, 0, 0], { edge: 0.002 }).rotate([-33, 0, 0]).translate([0, -0.63, -0.075]), ball(0.02, [0, -0.54, -0.02], 12), ...[-1, 1].flatMap((s) => ring(0.016, 1, 0, "x", [s * 0.2, 0, 0], s as 1 | -1))));
  const drum = (r: number, flange: number, long: number) => [paint("steel", rod("x", flange, -long / 2 - 0.02, -long / 2, { edge: 0.004 }), rod("x", flange, long / 2, long / 2 + 0.02, { edge: 0.004 }), rod("x", r, -long / 2, long / 2)), paint("iron", coil(r + 0.0095, 0.0095, 18, long - 0.012).rotate([0, 0, -90]).translate([-long / 2 + 0.006, 0, 0])), paint("zinc", ...ring(0.016, 8, flange * 0.7, "x", [long / 2 + 0.02, 0, 0], 1))];
  m.moving("hook drum", ...drum(RIG.hookDrum.r, 0.26, RIG.wide));
  m.moving("boom drum", ...drum(RIG.boomDrum.r, 0.254, RIG.wide));
  // A wide belt of nylon round the pipe, hanging from a spreader: about the hook's seat.
  m.moving("sling", paint("yellow", cut(rod("x", 0.3048 + 0.02, -0.15, 0.15, { edge: 0, at: [0, -1.55, 0] }), rod("x", 0.3048 + 0.008, -1, 1, { edge: 0, at: [0, -1.55, 0] }), block([1, 1, 2], [0, -1.05, 0], { edge: 0 })), ...[-1, 1].map((s) => prism("x", [[s * 0.012, -0.03], [s * 0.026, -0.03], [s * 0.325, -1.55], [s * 0.311, -1.55]], -0.15, 0.15, { edge: 0 }))), paint("steel", rod("x", 0.03, -0.18, 0.18, { at: [0, -0.03, 0] })));
}

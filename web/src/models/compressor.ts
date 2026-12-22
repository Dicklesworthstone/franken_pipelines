/**
 * The compressor: a four-throw balanced-opposed frame to the published figures of an Ariel JGC/4, with 314 mm
 * double-acting cylinders. The first throw is laid open from crankshaft to pocket.
 *
 * It stands in the engine's coordinates: x along the shaft (the engine is at the low end), y up from the shaft's
 * centre. A throw is made pointing along +z and turned round for the far side.
 *
 * Published: stroke 165.1 mm, rod 431.8 mm between centres, piston rod 63.5 mm, journals 181 mm, 2,972 mm along the
 * shaft, 4,521 mm across the cylinders, shaft 559 mm over the frame's foot (JGC:D specification sheet, Mechanics Data
 * Book, JGC-D brochure). Castings, valve sizes and wall thicknesses are engineering estimates.
 */
import {
  around, at, bend, blend, block, bore, cast, cut, deg, face, flange, FLANGES, fuse, meet, Model, nut, paint, pane, prism, ring, rod, round, section, sweep, turn,
  type Outline, type Solid, type Vec3,
} from "./shop";
import { CRANK, ENDS, OUT, PLATE_LIFT, ROD, SEAT, SIDES, THROWS, TILT } from "./compressor-plan";

const BORE = 0.15715; // radius
const TOP: Vec3 = [0, 0.53, OUT.middle];

/** The wedge laid open on the first throw, between the axes of its near suction and discharge valves. */
function wedge(from: number, to: number): Solid {
  const r = 1.2;
  const o: Outline = [[0, 0], [-r * Math.sin(deg(TILT)), r * Math.cos(deg(TILT))], [-r * 1.4, 0], [-r * Math.sin(deg(TILT)), -r * Math.cos(deg(TILT))]];
  return prism("z", o, from, to, { edge: 0 });
}

/* ---------- Valves ---------- */

const RINGS = [0.034, 0.054, 0.074];
/** Slots under each ring of a valve's plate, broken by four ribs. */
const slots = (y0: number, y1: number, wide: number, shift = 0) =>
  cut(fuse(...RINGS.map((r) => rod("y", r + shift + wide / 2, y0, y1, { inner: r + shift - wide / 2, edge: 0 }))), ...[0, 45, 90, 135].map((a) => block([0.2, 0.2, 0.009], [0, (y0 + y1) / 2, 0], { edge: 0 }).rotate([0, a, 0])));
/** A ported-plate valve with its seat's face at the origin and gas passing towards +y. */
function valve(): Solid[] {
  const seat = cut(paint("steel", rod("y", 0.092, -0.034, 0, { edge: 0.002 })), paint("steel", slots(-0.05, 0.01, 0.0085)));
  const guard = cut(paint("forged", rod("y", 0.084, 0.0051 + PLATE_LIFT, 0.036, { edge: 0.002 }), rod("y", 0.092, 0.0051 + PLATE_LIFT + 0.004, 0.036, { inner: 0.082 }), rod("y", 0.092, 0, 0.014, { inner: 0.0845, edge: 0.0005 })), paint("steel", slots(0, 0.05, 0.0075, 0.0098)));
  const bolt = paint("zinc", rod("y", 0.009, -0.03, 0.05), nut(0.018, { washer: false }).translate([0, 0.036, 0]));
  return [seat, guard, bolt];
}
/** The moving plate: three rings held together by ribs, resting on the seat. Half of it, since it is seen in section. */
const plate = () => cut(paint("bronze", ...RINGS.map((r) => rod("y", r + 0.0062, 0.0002, 0.005, { inner: r - 0.0062, edge: 0.0006 })), cut(fuse(...[22, 67, 112, 157].map((a) => block([0.15, 0.0044, 0.007], [0, 0.0026, 0], { edge: 0.0005 }).rotate([0, a, 0]))), rod("y", 0.029, -0.1, 0.1, { edge: 0 }))), paint("bronze", block([0.2, 0.1, 0.3], [-0.1, 0, 0], { edge: 0 })));
/** The cage that holds a valve down, and the cap over its pocket. */
function capped(): Solid[] {
  const cage = cut(paint("forged", rod("y", 0.0915, 0.27, 0.372, { inner: 0.077 })), paint("forged", ...[0, 60, 120].map((a) => prism("z", pane(0.052, 0.062, 0.014, [0, 0.322]), -0.2, 0.2, { edge: 0 }).rotate([0, a, 0]))));
  return [
    cage,
    paint("frame", turn("y", [[0, 0.371], [0.094, 0.371], [0.094, 0.386], [0.128, 0.386], [0.128, 0.412], [0.122, 0.418], [0.06, 0.42], [0.05, 0.43], [0, 0.43]])),
    paint("rubber", rod("y", 0.0965, 0.3745, 0.3805, { inner: 0.088 })),
    paint("zinc", at(nut(0.019, { stud: 0.007 }), Array.from({ length: 8 }, (_, i): Vec3 => [0.11 * Math.cos(deg(22.5 + i * 45)), 0.4165, 0.11 * Math.sin(deg(22.5 + i * 45))]))),
  ];
}
/** Stands a part made along +y on the bore's axis at a pocket. */
const stand = (part: Solid, a: number, s: number) => part.rotate([0, 0, -a]).translate([0, 0, s]);
const POCKETS = [-TILT, TILT, 180 - TILT, 180 + TILT].flatMap((a) => ENDS.map((s) => ({ a, s, suction: Math.abs(a) < 90 })));

/* ---------- One throw ---------- */

function cylinderCasting(): Solid {
  const shape = (p: Vec3) => {
    const r = Math.hypot(p[0], p[1]);
    let d = meet(0.02, 0.232 - r, p[2] - 1.2, OUT.head - 0.008 - p[2]);
    // A bolting flange at each end of the barrel.
    d = blend(d, meet(0.014, 0.275 - r, p[2] - 1.14, 1.205 - p[2]), 0.02);
    d = blend(d, meet(0.014, 0.264 - r, p[2] - 1.77, OUT.head + 0.02 - p[2]), 0.02);
    for (const side of [1, -1]) {
      // The gas chest over the two pockets of each duty, narrowing to its nozzle.
      const y = p[1] * side;
      if (y < -0.1) continue;
      const chest = meet(0.03, 0.25 - Math.abs(p[0]), y - 0.05, (0.392 - y - Math.abs(p[0]) * 0.6) / 1.166, p[2] - 1.225, 1.775 - p[2]);
      const neck = meet(0.01, FLANGES[10]!.pipe / 2 + 0.012 - Math.hypot(p[0], p[2] - OUT.middle), y - 0.2, 0.42 - y);
      d = blend(d, blend(chest, neck, 0.06), 0.05);
    }
    for (const { a, s } of POCKETS) {
      const [ux, uy] = [Math.sin(deg(a)), Math.cos(deg(a))];
      const along = p[0] * ux + p[1] * uy;
      d = blend(d, meet(0.014, 0.13 - Math.hypot(p[0] - ux * along, p[1] - uy * along, p[2] - s), along - 0.1, 0.4 - along), 0.03);
    }
    return d;
  };
  const skin = paint("frame", cast(shape, { min: [-0.45, -0.48, 1.13], max: [0.45, 0.48, 1.85] }, 0.0105));
  const faces = paint("steel", ...POCKETS.map(({ a, s }) => stand(rod("y", 0.13, 0.3835, 0.5, { edge: 0 }), a, s)), block([2, 2, 0.4], [0, 0, 1.16 - 0.2], { edge: 0 }), block([2, 2, 0.4], [0, 0, OUT.head + 0.2], { edge: 0 }));
  const machined = paint(
    "steel",
    bore("z", BORE, OUT.near, 1.9),
    // The bore opens out at each end so that gas can reach the valves past the piston.
    rod("z", BORE + 0.006, OUT.near, OUT.near + 0.03, { edge: 0 }), rod("z", BORE + 0.006, OUT.far - 0.02, 1.9, { edge: 0 }),
    bore("z", 0.082, 1.1, 1.4),
    ...POCKETS.map(({ a, s }) => stand(fuse(rod("y", 0.0925, 0.196, 0.6, { edge: 0 }), rod("y", 0.095, 0.37, 0.6, { edge: 0 })), a, s)),
  );
  // The port from bore to pocket is a crescent, since the pocket is wider than the opening past the piston.
  const ports = paint("iron", ...POCKETS.map(({ a, s }) => cut(stand(rod("y", 0.079, 0.1, 0.2, { edge: 0 }), a, s), s < 1.5 ? block([2, 2, 1], [0, 0, OUT.near - 0.5], { edge: 0 }) : block([2, 2, 1], [0, 0, OUT.far + 0.052 + 0.5], { edge: 0 }))));
  // The passage from the nozzle to its two pockets follows the casting's outside, 26 mm within it.
  const chests = paint("iron", ...[1, -1].flatMap((side) => {
    const room = prism("z", round([[-0.15, 0.264], [0.15, 0.264], [0.045, 0.334], [-0.045, 0.334]].map(([x, y]): [number, number] => [x!, y! * side]), 0.016), 1.255, 1.745, { edge: 0.012 });
    return [room, rod("y", 0.115, side * 0.29, side * 0.7, { edge: 0, at: [0, 0, OUT.middle] })];
  }));
  return cut(skin, faces, machined, ports, chests);
}

/** The whole outer end: cylinder, valves, nozzles, packing, head and clearance pocket. */
function cylinder(): Solid[] {
  const out: Solid[] = [cylinderCasting()];
  for (const { a, s, suction } of POCKETS) {
    // Suction passes inwards, so its valve stands the other way up.
    const v = valve().map((part) => (suction ? part.rotate([180, 0, 0]).translate([0, SEAT.suction, 0]) : part.translate([0, SEAT.discharge + 0.0155, 0])));
    out.push(...[...v, ...capped()].map((part) => stand(part, a, s)));
  }
  // Nozzles for the pulsation bottles.
  for (const side of [1, -1] as const) {
    const y = TOP[1] * side;
    const weld = FLANGES[10]!;
    out.push(face(cut(paint("frame", flange(10), rod("y", weld.pipe / 2, -0.16, -weld.long + 0.001, { edge: 0 })), paint("iron", bore("y", 0.115, -0.3, 0.1))), [0, y, OUT.middle], [0, side, 0]));
  }
  // Packing: bronze and carbon rings in steel cups, bolted in from the guide side.
  const cups = Array.from({ length: 7 }, (_, i) => {
    const s = 1.166 + i * 0.0245;
    return [cut(paint("steel", rod("z", 0.0815, s, s + 0.0242, { inner: 0.0335, edge: 0.0006 })), paint("steel", rod("z", 0.062, s + 0.005, s + 0.0245, { inner: 0.02, edge: 0 }))), paint("bronze", rod("z", 0.0545, s + 0.0056, s + 0.014, { inner: 0.0319, edge: 0.0005 })), paint("rubber", rod("z", 0.0545, s + 0.0146, s + 0.0238, { inner: 0.0319, edge: 0.0005 }))];
  });
  out.push(...cups.flat(), paint("steel", rod("z", 0.118, 1.136, 1.166, { inner: 0.034 })), paint("zinc", ring(0.016, 8, 0.1, "z", [0, 0, 1.136], -1)));
  // Outer head, with a pocket whose piston sets the clearance by hand.
  out.push(
    cut(
      paint("frame", turn("z", [[0.05, OUT.head], [0.26, OUT.head], [0.262, OUT.head + 0.004], [0.262, OUT.head + 0.04], [0.258, OUT.head + 0.044], [0.19, OUT.head + 0.048], [0.165, OUT.head + 0.07], [0.165, 2.05], [0.16, 2.056], [0.05, 2.056]])),
      paint("steel", bore("z", 0.13, 1.7, 2.03)),
    ),
    // The head's spigot fills the bore out to the end of the stroke.
    paint("forged", rod("z", BORE - 0.0006, OUT.far, OUT.head + 0.01, { inner: 0.13, edge: 0.001 })),
    paint("zinc", ring(0.0254, 12, 0.232, "z", [0, 0, OUT.head + 0.044], 1, { stud: 0.01 })),
    paint("bronze", rod("z", 0.05, 2.03, 2.075, { inner: 0.0215 })),
    paint("zinc", ring(0.012, 6, 0.09, "z", [0, 0, 2.056], 1)),
  );
  return out;
}

/** The guide the crosshead slides in, with the distance piece that keeps gas out of the frame. */
function guide(): Solid[] {
  const skin = fuse(
    prism("z", round([[-0.175, -0.2], [0.175, -0.2], [0.2, -0.15], [0.2, 0.15], [0.175, 0.2], [-0.175, 0.2], [-0.2, 0.15], [-0.2, -0.15]], 0.04), OUT.wall, OUT.guide, { edge: 0.004 }),
    prism("z", pane(0.52, 0.5, 0.06), OUT.wall, OUT.wall + 0.035, { edge: 0.004 }),
    rod("z", 0.275, OUT.guide - 0.035, OUT.guide, { edge: 0.004 }),
    // The foot that stands on the skid.
    block([0.3, 0.34, 0.05], [0, -0.36, 1.02], { edge: 0.006 }), block([0.34, 0.04, 0.2], [0, -0.54, 1.02], { edge: 0.006 }),
    ...[-0.12, 0.12].map((x) => block([0.03, 0.34, 0.16], [x, -0.36, 1.02], { edge: 0.006 })),
  );
  const windows = [[0.42, 0.68], [0.8, 1.06]].flatMap(([a, b]) => [prism("x", pane(b! - a!, 0.24, 0.05, [(a! + b!) / 2, 0]), -0.4, 0.4, { edge: 0 })]);
  const inside = [rod("z", 0.1305, 0.2, 0.71, { edge: 0 }), prism("z", pane(0.33, 0.32, 0.05), 0.755, OUT.guide - 0.03, { edge: 0 }), rod("z", 0.06, 0.7, 0.8, { edge: 0 }), rod("z", 0.13, 1.1, 1.2, { edge: 0 })];
  const shell = cut(paint("frame", skin), paint("steel", inside[0]!, inside[2]!, inside[3]!), paint("iron", inside[1]!, ...windows));
  // The guide's bore reaches into the frame, as far as the crosshead goes.
  const sleeve = cut(paint("frame", rod("z", 0.16, 0.225, OUT.wall + 0.01, { inner: 0.1305 })), paint("iron", ...[1, -1].map((s) => block([0.13, 0.5, 0.2], [s * 0.13, 0, 0.27], { edge: 0 }))));
  const wiper = [paint("steel", rod("z", 0.095, 0.755, 0.785, { inner: 0.0335 })), paint("bronze", rod("z", 0.058, 0.712, 0.752, { inner: 0.0319 })), paint("zinc", ring(0.012, 6, 0.08, "z", [0, 0, 0.785], 1))];
  const bolts = paint("zinc", ring(0.024, 12, 0.247, "z", [0, 0, OUT.guide - 0.035], -1), ...[[-0.21, -0.2], [0.21, -0.2], [-0.21, 0.2], [0.21, 0.2], [-0.235, 0], [0.235, 0], [0, 0.226]].map(([x, y]) => face(nut(0.024), [x!, y!, OUT.wall + 0.035], [0, 0, 1])));
  return [shell, sleeve, ...wiper, bolts];
}
function windowCovers(): Solid[] {
  return [[0.42, 0.68], [0.8, 1.06]].flatMap(([a, b]) =>
    [1, -1].flatMap((s) => {
      const [c, w] = [(a! + b!) / 2, b! - a!];
      return [
        paint("aluminium", prism("x", pane(w + 0.05, 0.29, 0.06, [c, 0]), s * 0.2, s * 0.212, { edge: 0.003 })),
        paint("zinc", ...[[-1, -1], [0, -1], [1, -1], [-1, 1], [0, 1], [1, 1], [-1, 0], [1, 0]].map(([i, j]) => face(nut(0.01), [s * 0.212, j! * 0.13, c + i! * (w / 2 + 0.01)], [s, 0, 0]))),
      ];
    }),
  );
}

/* ---------- The frame ---------- */

const [FROM, TO] = [4.7, 7.07];
const JOURNALS = [4.84, 5.885, 6.93];
function frame(): Solid[] {
  const skin: Outline = round([[-0.36, 0.38], [-0.36, -0.42], [-0.46, -0.5], [-0.46, -0.559], [0.46, -0.559], [0.46, -0.5], [0.36, -0.42], [0.36, 0.38]], [0.01, 0.05, 0.02, 0.006, 0.006, 0.02, 0.05, 0.01]);
  const bays: [number, number][] = [[4.735, 4.785], [4.895, 5.83], [5.94, 6.875], [6.985, 7.035]];
  const room: Outline = round([[-0.325, 0.5], [-0.325, -0.4], [-0.26, -0.5], [0.26, -0.5], [0.325, -0.4], [0.325, 0.5]], 0.04);
  const shell = cut(
    paint("frame", prism("x", skin, FROM, TO, { edge: 0.006 }), prism("y", pane(TO - FROM, 0.8, 0.03, [(FROM + TO) / 2, 0]), 0.352, 0.38, { edge: 0.003 })),
    paint("iron", ...bays.map(([a, b]) => prism("x", room, a, b, { edge: 0 }))),
    // Crankshaft bearings are open at the top, under their caps.
    paint("steel", bore("x", 0.1015, FROM - 0.1, TO + 0.1), ...JOURNALS.map((x) => block([0.12, 0.6, 0.34], [x, 0.3, 0], { edge: 0 })), ...THROWS.map((x, i) => bore("z", 0.1305, SIDES[i]! * 0.2, SIDES[i]! * 0.5, [x, 0, 0]))),
    ...THROWS.map((x, i) => paint("iron", bore("z", 0.161, SIDES[i]! * 0.2, SIDES[i]! * 0.326, [x, 0, 0]))),
  );
  const caps = JOURNALS.flatMap((x) => [
    cut(paint("forged", prism("x", round([[-0.169, 0.0005], [0.169, 0.0005], [0.169, 0.1], [0.1, 0.165], [-0.1, 0.165], [-0.169, 0.1]], [0, 0, 0.02, 0.03, 0.03, 0.02]), x - 0.05, x + 0.05, { edge: 0.003 })), paint("steel", bore("x", 0.1015, x - 0.1, x + 0.1))),
    paint("bronze", rod("x", 0.101, x - 0.054, x + 0.054, { inner: 0.0908, edge: 0.001 })),
    paint("zinc", ...[-0.135, 0.135].map((z) => nut(0.03, { stud: 0.01 }).translate([x, 0.118, z]))),
  ]);
  const oil = paint("oil", ...bays.slice(1, 3).map(([a, b]) => prism("x", [[-0.3249, -0.38], [-0.26, -0.499], [0.26, -0.499], [0.3249, -0.38]], a + 0.0005, b - 0.0005, { edge: 0 })));
  // A tie across the top holds the frame's walls against the rods' pull.
  const ties = [5.3, 6.47].map((x) => paint("forged", block([0.09, 0.05, 0.66], [x, 0.325, 0], { edge: 0.006 })));
  return [shell, ...caps, oil, ...ties];
}
function frameCovers(): Solid[] {
  const [mid, long] = [(FROM + TO) / 2, TO - FROM];
  const lid = cut(paint("aluminium", prism("y", pane(long, 0.79, 0.04, [mid, 0]), 0.381, 0.4), prism("y", pane(long - 0.1, 0.64, 0.08, [mid, 0]), 0.39, 0.445, { edge: 0.016 })), paint("aluminium", prism("y", pane(long - 0.13, 0.6, 0.06, [mid, 0]), 0.3, 0.432, { edge: 0 })));
  const bolts = paint("zinc", ...Array.from({ length: 13 }, (_, i) => FROM + 0.05 + (i * (long - 0.1)) / 12).flatMap((x) => [-0.372, 0.372].map((z) => nut(0.012).translate([x, 0.4, z]))));
  const breather = [paint("black", rod("y", 0.05, 0.445, 0.56, { at: [6.5, 0, 0.1] }), rod("y", 0.07, 0.54, 0.6, { at: [6.5, 0, 0.1], edge: 0.01 }))];
  // The end away from the engine: a case for the chain that drives the oil pump and the cylinder lubricator.
  const end = [
    paint("frame", prism("x", round([[-0.34, 0.36], [-0.34, -0.45], [0.34, -0.45], [0.34, 0.36]], 0.06), TO, TO + 0.17, { edge: 0.012 })),
    paint("aluminium", prism("x", pane(0.5, 0.62, 0.08, [0, -0.05]), TO + 0.17, TO + 0.19, { edge: 0.004 })),
    paint("zinc", ...Array.from({ length: 16 }, (_, i) => { const a = (2 * Math.PI * i) / 16; return face(nut(0.012), [TO + 0.19, -0.05 + Math.max(-0.285, Math.min(0.285, 0.36 * Math.sin(a))), Math.max(-0.225, Math.min(0.225, 0.32 * Math.cos(a)))], [1, 0, 0]); })),
    // Oil pump, low; lubricator box, high.
    paint("frame", rod("x", 0.075, TO + 0.18, TO + 0.34, { at: [0, -0.26, 0.05], edge: 0.008 }), rod("x", 0.095, TO + 0.185, TO + 0.21, { at: [0, -0.26, 0.05] }), sweep(bend([[TO + 0.27, -0.26, 0.05], [TO + 0.27, -0.26, 0.28], [TO + 0.27, -0.48, 0.28]], 0.05), 0.024), sweep(bend([[TO + 0.3, -0.2, 0.05], [TO + 0.3, 0.02, 0.05], [TO + 0.3, 0.02, 0.42], [TO - 0.4, 0.02, 0.42]], 0.05), 0.019)),
    paint("yellow", block([0.18, 0.17, 0.3], [TO + 0.29, 0.22, -0.05], { edge: 0.008, round: 0.02 })),
    paint("steel", ...[-0.12, -0.05, 0.02].map((z) => rod("y", 0.015, 0.3, 0.37, { at: [TO + 0.29, 0, z] })), ...[-0.12, -0.05, 0.02].map((z) => rod("y", 0.022, 0.34, 0.365, { at: [TO + 0.29, 0, z] }))),
  ];
  return [lid, bolts, ...breather, ...end];
}

/* ---------- Moving parts ---------- */

/** The compressor's crankshaft and its half of the coupling, throw i standing at `throws[i]` round from upright. */
function crankshaft(throws: number[]): Solid[] {
  const [main, pin] = [0.0905, 0.083];
  const spin = (s: Solid, i: number) => s.rotate([(throws[i]! * 180) / Math.PI, 0, 0]);
  const forged: Solid[] = [rod("x", 0.0895, 4.5, TO + 0.12)];
  const bright: Solid[] = JOURNALS.map((x) => rod("x", main, x - 0.06, x + 0.06, { edge: 0 }));
  const bolts: Solid[] = [];
  const web = (x0: number, x1: number, i: number) => {
    const o: Outline = [];
    for (let a = -65; a <= 65; a += 5) o.push([0.19 * Math.sin(deg(a)), -0.19 * Math.cos(deg(a))]);
    for (let a = 100; a >= -100; a -= 10) o.push([0.112 * Math.sin(deg(a)), CRANK * 0.93 + 0.112 * Math.cos(deg(a))]);
    return spin(prism("x", round(o, 0.004), x0, x1, { edge: 0.006 }), i);
  };
  for (const [a, b] of [[0, 1], [2, 3]] as const) {
    const [xa, xb] = [THROWS[a], THROWS[b]];
    forged.push(web(xa - 0.14, xa - 0.057, a), web(xb + 0.057, xb + 0.14, b));
    // One web joins the pair, wide enough to carry both pins.
    forged.push(spin(prism("x", round([[-0.108, -CRANK - 0.02], [0, -CRANK - 0.115], [0.108, -CRANK - 0.02], [0.108, CRANK + 0.02], [0, CRANK + 0.115], [-0.108, CRANK + 0.02]], 0.08), xa + 0.057, xb - 0.057, { edge: 0.006 }), a));
    for (const [x, i] of [[xa, a], [xb, b]] as const) bright.push(spin(rod("x", pin, x - 0.06, x + 0.06, { edge: 0, at: [0, CRANK, 0] }), i));
  }
  const hub = turn("x", [[0, 4.4], [0.16, 4.4], [0.16, 4.43], [0.12, 4.44], [0.12, 4.6], [0, 4.6]]);
  bolts.push(...ring(0.022, 6, 0.136, "x", [4.43, 0, 0], 1));
  return [paint("forged", forged, hub), paint("steel", bright), paint("zinc", bolts)];
}
/** The spacer between the two shafts, with a pack of thin steel discs at each end that lets them sit a hair out of line. */
function coupling(): Solid[] {
  const pack = (x: number) => Array.from({ length: 6 }, (_, i) => rod("x", 0.158, x + i * 0.0022, x + i * 0.0022 + 0.0016, { inner: 0.105, edge: 0 }));
  return [
    paint("yellow", turn("x", [[0.075, 4.145], [0.16, 4.145], [0.16, 4.165], [0.095, 4.18], [0.095, 4.355], [0.16, 4.365], [0.16, 4.385], [0.075, 4.385]])),
    paint("steel", ...pack(4.13), ...pack(4.387)),
    paint("forged", turn("x", [[0, 4.0], [0.2, 4.0], [0.2, 4.035], [0.12, 4.045], [0.12, 4.1], [0.16, 4.108], [0.16, 4.128], [0, 4.128]])),
    paint("zinc", ...ring(0.022, 6, 0.136, "x", [4.108, 0, 0], -1), ...ring(0.02, 10, 0.175, "x", [4.035, 0, 0], 1)),
  ];
}
/** A connecting rod, big end at the origin and small end along +y. */
function connectingRod(): Solid[] {
  const [big, small] = [0.0835, 0.0405];
  const body = fuse(
    prism("x", round([[-0.062, 0.07], [-0.04, 0.34], [0.04, 0.34], [0.062, 0.07]], 0.01), -0.026, 0.026, { edge: 0.005 }),
    rod("x", 0.118, -0.05, 0.05, { edge: 0.004 }),
    rod("x", 0.066, -0.046, 0.046, { edge: 0.004, at: [0, ROD, 0] }),
    ...[-1, 1].map((s) => block([0.092, 0.13, 0.05], [0, 0, s * 0.108], { edge: 0.005, round: 0.014 })),
  );
  const flutes = [-1, 1].map((s) => prism("x", round([[-0.032, 0.15], [-0.021, 0.335], [0.021, 0.335], [0.032, 0.15]], 0.014), s * 0.009, s * 0.05, { edge: 0 }));
  return [
    cut(paint("forged", body), paint("steel", bore("x", big + 0.004, -0.1, 0.1), bore("x", small + 0.003, -0.1, 0.1, [0, ROD, 0])), paint("forged", flutes), paint("black", block([0.2, 0.001, 0.4], [0, 0, 0], { edge: 0 }))),
    paint("bronze", rod("x", big + 0.0042, -0.046, 0.046, { inner: big, edge: 0.0008 }), rod("x", small + 0.0032, -0.043, 0.043, { inner: small, edge: 0.0008, at: [0, ROD, 0] })),
    paint("steel", ...[-1, 1].flatMap((s) => [-0.024, 0.024].flatMap((x) => [nut(0.019, { stud: 0.005 }).rotate([180, 0, 0]).translate([x, -0.064, s * 0.11]), nut(0.019).translate([x, 0.064, s * 0.11])]))),
  ];
}
/** Crosshead, piston rod and piston, which move as one, about the crosshead's pin with the cylinder along +z. */
function slider(): Solid[] {
  const reach = OUT.middle - ROD;
  const body = cut(
    paint("iron", rod("z", 0.1285, -0.14, 0.14, { edge: 0.004 })),
    // Room for the connecting rod, open towards the shaft; lightened at the sides.
    paint("iron", block([0.11, 0.21, 0.24], [0, 0, -0.062], { edge: 0 }), ...[-1, 1].map((s) => prism("x", pane(0.2, 0.15, 0.03), s * 0.1, s * 0.2, { edge: 0 }))),
    paint("steel", bore("x", 0.0402, -0.2, 0.2)),
  );
  const shoes = paint("aluminium", ...[1, -1].map((s) => cut(rod("z", 0.1299, -0.125, 0.125, { inner: 0.1283, edge: 0.001 }), block([0.4, 0.4, 0.4], [0, -s * 0.13, 0], { edge: 0 }))));
  const pin = paint("steel", rod("x", 0.04, -0.104, 0.104, { inner: 0.018 }));
  const nose = [paint("forged", rod("z", 0.062, 0.135, 0.165)), paint("zinc", ring(0.014, 6, 0.05, "z", [0, 0, 0.165], 1))];
  const stem = paint("chrome", rod("z", 0.03175, 0.12, reach + 0.05, { edge: 0.001 }));
  // The slinger that stops oil creeping along the rod.
  const slinger = paint("rubber", rod("z", 0.06, 0.52, 0.528, { inner: 0.0317 }));
  const [w, r] = [0.07, 0.1563];
  const piston = cut(paint("aluminium", turn("z", [[0, -w], [r - 0.006, -w], [r, -w + 0.006], [r, w - 0.006], [r - 0.006, w], [0, w]]).translate([0, 0, reach])), paint("steel", ...[-0.042, 0, 0.042].map((s) => rod("z", 0.17, reach + s - (s ? 0.0056 : 0.0136), reach + s + (s ? 0.0056 : 0.0136), { inner: r - 0.013, edge: 0 })), paint("steel", rod("z", 0.055, reach + w - 0.022, reach + w + 0.01, { edge: 0 }))));
  const rings = [paint("rubber", ...[-0.042, 0.042].map((s) => rod("z", BORE, reach + s - 0.0052, reach + s + 0.0052, { inner: r - 0.0125, edge: 0.0006 }))), paint("bronze", rod("z", BORE - 0.0001, reach - 0.0132, reach + 0.0132, { inner: r - 0.0125, edge: 0.001 }))];
  const end = paint("zinc", nut(0.045, { washer: false }).rotate([90, 0, 0]).translate([0, 0, reach + w - 0.022]));
  return [body, shoes, pin, ...nose, stem, slinger, piston, ...rings, end];
}
/** The pocket's piston with its screw and handwheel, its face at the origin and the wheel along +z. */
function pocket(): Solid[] {
  const wheel = (() => {
    const rim: Vec3[] = Array.from({ length: 48 }, (_, i) => [0.15 * Math.cos((i * Math.PI) / 24), 0.15 * Math.sin((i * Math.PI) / 24), 0.555]);
    return [sweep(rim, 0.0115, { closed: true, n: 12 }), ...around(sweep(bend([[0.02, 0, 0.545], [0.09, 0, 0.535], [0.15, 0, 0.555]], 0.08), 0.0085, { n: 10 }), 5, "z"), rod("z", 0.032, 0.52, 0.57)];
  })();
  return [
    cut(paint("iron", rod("z", 0.1294, 0, 0.09)), paint("steel", ...[0.03, 0.06].map((s) => rod("z", 0.14, s - 0.004, s + 0.004, { inner: 0.12, edge: 0 })))),
    paint("rubber", ...[0.03, 0.06].map((s) => rod("z", 0.1299, s - 0.0037, s + 0.0037, { inner: 0.1205 }))),
    paint("steel", rod("z", 0.021, 0.08, 0.58)),
    paint("red", wheel),
    paint("zinc", nut(0.024).rotate([90, 0, 0]).translate([0, 0, 0.57])),
  ];
}

export function compressor(throws: number[]): Model {
  const m = new Model("compressor", 0.25);
  const lay = (parts: Solid[], i: number) => parts.map((s) => (SIDES[i]! < 0 ? s.rotate([0, 180, 0]) : s).translate([THROWS[i]!, 0, 0]));
  const x0 = THROWS[0];
  const end = cylinder();
  const slide = guide();
  const covers = windowCovers();
  // The first throw's near side is cut away: the frame's corner, half the guide, and a wedge of the cylinder.
  const corner = block([1.2, 1.4, 1.2], [x0 - 0.6, 0.35, 0.6], { edge: 0 });
  const half = block([1, 1.6, OUT.guide - 0.1], [-0.5, 0, (OUT.guide + 0.1) / 2], { edge: 0 });
  const above = block([1.9, 1, 1.2], [4.95, 0.6, 0], { edge: 0 });
  m.still("frame", ...section(frame(), corner), ...section(section(frameCovers(), corner), above));
  m.still("first", ...lay([...section(slide, half), ...section(end, wedge(OUT.guide - 0.02, 2.2))], 0));
  // The other three are alike: one, made at the origin, stands in each place.
  m.still("throw", ...slide, ...covers, ...end);
  m.moving("shaft", crankshaft(throws));
  m.moving("coupling", coupling());
  m.moving("link", connectingRod());
  m.moving("slider", slider());
  m.moving("plate", plate());
  m.moving("pocket", pocket());
  return m;
}

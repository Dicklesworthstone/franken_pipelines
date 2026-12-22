/**
 * A gas-fired combined-cycle power plant: the gas turbine and its generator, the hall over them, the boiler that makes
 * steam from the turbine's exhaust, its stack, the cooling tower, the transformer and the towers that carry the power
 * away. Metres, y up. The gas turbine's shaft lies along x with the gas running towards +x; x = 0 is its first turbine
 * stage and the shaft stands AXLE above the floor.
 *
 * Sizes: the turbine is a generic 60 Hz machine of the F class: 14 compressor stages (GE's 7F.05), some 240 MW, 3600 rpm.
 * Its blades follow from about 520 kg/s of air: annulus areas by continuity from 2.5 m2 at the inlet to 0.41 m2 after
 * eighteen times compression, and 5.3 m2 at the last turbine wheel, whose tips run at 614 m/s. Stack 190 ft, the least
 * Pennsylvania's review of the Homer City units allows, by 20 ft (Florida's F-class permits); cooling-tower cells 48 ft
 * square with 32 ft fans, tip speed held to 60 m/s; 230 kV towers 125 ft (California lists 110 to 200 ft for this class).
 * Those without a source are estimates of the usual size.
 */
import { door, grating, head, ladder, member, opened, pipe, rail, sheet, shift, spin, stair, type Parts, type Shape } from "./kit";
import { AXLE, CELL, COMPRESSOR, corner, FAN, GENERATOR, GSU, INLET, HOUSE, HRSG, LEADS, lattice, STACK, TOWER, WHEELS } from "./power-plan";
import { add, around, bend, block, cross, CrossSection, cut, fuse, hull, Model, nut, paint, prism, ring, rod, round, scale, section, sub, sweep, TAU, turn, unit, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";

/* ---------- The gas turbine ---------- */

/** A blade's section: a NACA four-digit profile bent to a circular camber, its chord along x and its nose at -x. */
function foil(chord: number, camber: number, thick: number, n = 7): Outline {
  const side = (s: 1 | -1, i: number): Vec2 => {
    const x = 0.5 * (1 - Math.cos((Math.PI * i) / n));
    const t = (thick / 0.2) * (0.2969 * Math.sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x ** 3 - 0.1015 * x ** 4);
    return [(x - 0.5) * chord, (camber * 4 * x * (1 - x) + s * t) * chord];
  };
  return [...Array.from({ length: n + 1 }, (_, i) => side(-1, i)), ...Array.from({ length: n - 1 }, (_, i) => side(1, n - 1 - i))];
}
/**
 * A row of blades round the x axis. Gas runs towards +x and the rotor turns from +y to +z, so with a positive lean a
 * blade's nose leads the way round, and with a positive camber its hollow side faces the way round.
 *
 * A compressor blade leads with its nose and drives air on with its hollow side; the vane behind it takes the swirl out.
 * A turbine nozzle bends the gas into the turn, and the blade behind it bends it back, which is what pushes the blade.
 * The row runs from radius r0 to r1, set at `lean` degrees from the axis at the root and `lean + twist` at the
 * tip.
 */
function row(count: number, x: number, r0: number, r1: number, o: { chord: number; camber: number; thick: number; lean: number; twist: number; taper?: number; steps?: number }): Solid[] {
  const one = CrossSection.evenOdd([foil(o.chord, o.camber, o.thick)])
    .rotate(o.lean)
    .extrude(r1 - r0, o.steps ?? 2, o.twist, [o.taper ?? 0.85, o.taper ?? 0.85])
    .rotate([-90, 0, 0])
    .translate([x, r0, 0]);
  return around(one, count, "x");
}

export function gasTurbine(): Model {
  const m = new Model("gas-turbine", 0.12);
  const { stages } = COMPRESSOR;
  /* The rotor: discs held by through bolts, every one with its row of blades. */
  const first = stages[0]!;
  const last = stages[stages.length - 1]!;
  const drum: Outline = [[0, -7.9], [0.42, -7.9], [0.42, -7.74], [0.26, -7.7], [0.26, -6.9], [0.36, -6.8], [0.36, first.x - 0.5]];
  for (const s of stages) drum.push([s.hub, s.x - s.chord * 0.52], [s.hub, s.x + s.chord * 0.52], [s.hub - 0.03, s.x + s.chord * 0.54], [s.hub - 0.03, s.x + s.pitch - s.chord * 0.54]);
  drum.push([0.7, last.x + 0.35], [0.62, last.x + 0.6], [0.62, -0.55], [0.86, -0.3]);
  for (const w of WHEELS) drum.push([w.hub, w.x - w.chord * 0.55], [w.hub, w.x + w.chord * 0.55], [w.hub - 0.12, w.x + w.chord * 0.6], [w.hub - 0.12, w.x + w.chord * 1.3]);
  drum.push([0.5, 1.95], [0.3, 2.1], [0.3, 3.3], [0, 3.3]);
  const blades = stages.flatMap((s) => row(s.blades, s.x, s.hub - 0.01, s.tip, { chord: s.chord, camber: 0.05, thick: 0.075, lean: 34, twist: 24, taper: 0.9 }));
  const buckets = WHEELS.flatMap((w) => row(w.blades, w.x, w.hub - 0.01, w.tip, { chord: w.chord, camber: -0.2, thick: 0.16, lean: 14, twist: 36, taper: 0.62, steps: 4 }));
  const hub = ring(0.04, 12, 0.34, "x", [-7.74, 0, 0], 1, { washer: false });
  m.moving("rotor", paint("steel", turn("x", drum), ...hub), paint("polished", ...blades), paint("hot", ...buckets));

  /* What stands still round it: vanes in the casing, the cans, and the shells, all opened on the near side. */
  const vanes = stages.flatMap((s) => row(s.vanes, s.x + s.pitch * 0.5, s.hub - 0.005, s.tip + 0.02, { chord: s.chord * 0.82, camber: -0.06, thick: 0.08, lean: -22, twist: 0, taper: 1.08, steps: 1 }));
  const guide = row(44, first.x - 0.36, first.hub - 0.02, first.tip + 0.05, { chord: 0.16, camber: 0.02, thick: 0.1, lean: -12, twist: -6, taper: 1.1, steps: 1 });
  const nozzles = WHEELS.flatMap((w) => row(w.vanes, w.x - w.chord * 1.12, w.hub - 0.08, w.tip + 0.04, { chord: w.chord * 0.95, camber: 0.16, thick: 0.2, lean: -36, twist: -6, taper: 1.05, steps: 2 }));
  const tipAt = (x: number) => {
    const k = stages.findIndex((s) => s.x > x);
    if (k < 0) return last.tip;
    if (!k) return first.tip;
    const [a, b] = [stages[k - 1]!, stages[k]!];
    return a.tip + ((b.tip - a.tip) * (x - a.x)) / (b.x - a.x);
  };
  const inner: Outline = [];
  for (let i = 0; i <= 26; i++) {
    const x = first.x - 0.5 + ((last.x + 0.3 - first.x + 0.5) * i) / 26;
    inner.push([tipAt(x) + 0.004, x]);
  }
  const compressorCase = turn("x", [...inner, ...inner.map(([r, x], i): Vec2 => [r + (i < 9 ? 0.075 : 0.11), x]).reverse()]);
  const collar = (x: number, r0: number, r1: number, w = 0.09) => turn("x", [[r0, x - w / 2], [r1, x - w / 2], [r1, x + w / 2], [r0, x + w / 2]]);
  const flanges: [x: number, r: number][] = [[first.x - 0.5, tipAt(first.x) + 0.05], [first.x + 1.05, tipAt(first.x + 1.05) + 0.05], [last.x - 0.62, tipAt(last.x) + 0.08], [last.x + 0.34, 1.02]];
  // The bellmouth that turns air in from the plenum, on eight struts that hold the front bearing.
  const mouth = turn("x", [[first.tip + 0.004, first.x - 0.5], [first.tip + 0.02, first.x - 0.85], [first.tip + 0.14, first.x - 1.15], [first.tip + 0.42, first.x - 1.32], [first.tip + 0.44, first.x - 1.27], [first.tip + 0.2, first.x - 1.08], [first.tip + 0.09, first.x - 0.8], [first.tip + 0.08, first.x - 0.5]]);
  const nose = turn("x", [[0.38, first.x - 0.47], [first.hub - 0.02, first.x - 0.47], [first.hub - 0.03, first.x - 0.8], [0.44, first.x - 1.3], [0.38, first.x - 1.3]]);
  const struts = around(prism("y", foil(0.4, 0, 0.18).map(([a, b]): Vec2 => [a + first.x - 0.78, b]), first.hub - 0.05, first.tip + 0.06, { edge: 0 }), 8, "x", 22.5);
  // Fourteen cans round the rotor, tilted in so that each blows straight at the first row of nozzles.
  const canAt = (s: Solid, i: number) => s.rotate([0, 0, -13]).translate([-0.95, 1.72, 0]).rotate([(360 * (i + 0.5)) / 14, 0, 0]);
  const shell = cut(rod("x", 0.27, -1.35, 0.1, { edge: 0.01 }), rod("x", 0.235, -1.3, 0.2, { edge: 0 }));
  const liner = cut(rod("x", 0.185, -1.12, 0.12, { edge: 0 }), rod("x", 0.177, -1.2, 0.2, { edge: 0 }));
  const cover = fuse(rod("x", 0.34, -1.42, -1.34, { edge: 0.008 }), rod("x", 0.34, -1.32, -1.25, { edge: 0.008 }), rod("x", 0.16, -1.5, -1.42, { edge: 0.01 }));
  const tips = fuse(rod("x", 0.045, -1.34, -0.92), ...around(rod("x", 0.04, -1.34, -0.92, { at: [0, 0.105, 0] }), 5, "x"));
  // Each can's fuel comes from both rings by its own pipe, bent so that it can give as the engine warms.
  const reach = (x: number, r: number, side: number) => {
    const [c, n] = [Math.cos((13 * Math.PI) / 180), Math.sin((13 * Math.PI) / 180)];
    const end = (l: number): Vec3 => [-0.95 + l * c + 0.06 * n, 1.72 - l * n + 0.06 * c, side * 0.07];
    return sweep(bend([[x, r, side * 0.16], [x - 0.2, r, side * 0.16], [x - 0.24, (r + 1.95) / 2, side * 0.2], end(-1.95), end(-1.45)], 0.07), 0.024, { n: 10 });
  };
  const pipes = fuse(reach(-2.72, 2.5, 1), reach(-2.9, 2.36, -1));
  const neck = Array.from({ length: 7 }, (_, k): Vec3[] => {
    // From the round end of a can to its share of the nozzle ring, a curved slot.
    const t = k / 6;
    const e = t * t * (3 - 2 * t);
    const r = 1.72 + (WHEELS[0]!.hub + 0.06 - 1.72) * e;
    const x = -0.92 + 0.72 * t;
    return Array.from({ length: 20 }, (_, i): Vec3 => {
      const a = (TAU * i) / 20;
      const [ry, rz] = [0.185 + (0.075 - 0.185) * e, 0.185 + (0.25 - 0.185) * e];
      const sq = 1 + 0.18 * e * Math.sin(2 * a) ** 2;
      return [x, r + ry * Math.cos(a) * sq, rz * Math.sin(a) * sq];
    });
  });
  const transition = (i: number) => fuse(...neck.slice(0, -1).map((ringOf, k) => hull([...ringOf, ...neck[k + 1]!]))).rotate([(360 * (i + 0.5)) / 14, 0, 0]);
  const near = (i: number) => {
    const a = (360 * (i + 0.5)) / 14;
    return a > 0 && a < 90;
  };
  const cans = Array.from({ length: 14 }, (_, i) => i);
  const wrapper = turn("x", [[1.0, last.x + 0.3], [2.02, -1.72], [2.12, -1.62], [2.12, -0.3], [2.0, -0.2], [WHEELS[0]!.tip + 0.2, -0.16], [WHEELS[0]!.tip + 0.2, -0.22], [1.95, -0.26], [2.05, -0.34], [2.05, -1.58], [1.98, -1.66], [1.0, last.x + 0.37]]);
  const end = WHEELS[2]!;
  const turbineCase = turn("x", [[WHEELS[0]!.tip + 0.1, -0.24], [WHEELS[0]!.tip + 0.1, 0.25], [WHEELS[1]!.tip + 0.09, 0.62], [end.tip + 0.07, 1.4], [end.tip + 0.07, 1.98], [end.tip + 0.2, 1.98], [end.tip + 0.2, 1.4], [WHEELS[1]!.tip + 0.26, 0.55], [WHEELS[0]!.tip + 0.3, 0.2], [WHEELS[0]!.tip + 0.3, -0.24]]);
  // Exhaust slows down through a cone round a centre body before it reaches the boiler.
  const cone = turn("x", [[end.tip + 0.04, 1.98], [2.3, 7.4], [2.36, 7.4], [end.tip + 0.12, 1.98]]);
  const centre = turn("x", [[0.36, 2.02], [end.hub - 0.03, 2.02], [end.hub - 0.1, 4.2], [0.35, 5.6], [0.3, 5.6], [0.7, 4.1], [0.36, 3.4]]);
  const props = around(prism("y", foil(0.7, 0, 0.2).map(([a, b]): Vec2 => [a + 2.9, b]), end.hub - 0.1, 1.86, { edge: 0 }), 6, "x", 30);
  const ribs = [2.1, 3.4, 4.7, 6.0, 7.3].map((x) => collar(x, 1.6 + (x - 1.98) * 0.12, 1.86 + (x - 1.98) * 0.12, 0.06));
  const shells = [
    paint("frame", compressorCase, mouth, ...flanges.map(([x, r]) => collar(x, r - 0.05, r + 0.13)), collar(-1.68, 1.9, 2.22), collar(-0.26, 1.9, 2.24)),
    paint("frame", wrapper), paint("frame", turbineCase, collar(1.98, end.tip + 0.05, end.tip + 0.34)), paint("lagging", cone, ...ribs),
  ];
  // A quarter comes off, upper and towards the viewer, from the bellmouth to the exhaust's first ribs.
  const opening = prism("x", [[0, 0], [4, 0], [4, 4], [0, 4]], first.x - 1.4, 4.0, { edge: 0 });
  const bolts = flanges.flatMap(([x, r]) => ring(0.03, 36, r + 0.09, "x", [x + 0.05, 0, 0], 1, { washer: false }));
  const split = [first.x - 0.5, first.x + 1.05, last.x - 0.62].flatMap((x, k, all) => (k + 1 < all.length ? [[x, all[k + 1]!] as const] : [])).flatMap(([a, b]) => [
    block([b - a - 0.12, 0.14, 0.13], [(a + b) / 2, 0, -(tipAt((a + b) / 2) + 0.13)], { edge: 0.006 }), block([b - a - 0.12, 0.07, 0.13], [(a + b) / 2, -0.036, tipAt((a + b) / 2) + 0.13], { edge: 0.006 }),
  ]);
  m.still(
    "casing", ...section(shells, opening), paint("frame", ...split, nose, ...struts), paint("zinc", cut(fuse(bolts), opening)),
    paint("polished", ...cut3([...vanes, ...guide], opening)), paint("hot", ...cut3(nozzles, opening)), paint("lagging", centre, ...props),
  );
  m.still(
    "cans", paint("frame", ...cans.map((i) => canAt(cover, i)), ...cans.filter((i) => !near(i)).map((i) => canAt(shell, i))), paint("hot", ...cans.map((i) => canAt(liner, i)), ...cans.map(transition)),
    paint("steel", ...cans.map((i) => canAt(tips, i))), paint("zinc", ...cans.flatMap((i) => around(nut(0.028, { washer: false }).rotate([0, 0, 90]).translate([-1.42, 0.3, 0]), 14, "x").map((s) => canAt(s, i)))),
    // Fuel rings run round behind the cans, a whip from each to every nozzle.
    paint("yellow", ...[[-2.72, 2.5], [-2.9, 2.36]].map(([x, r]) => cut(turn("x", disc2(0.045, [r!, x!]))))), paint("steel", ...cans.map((i) => pipes.rotate([(360 * (i + 0.5)) / 14, 0, 0]))),
  );

  /* It stands on stiff legs at the hot end and a plate that can bend at the cold end, where it grows. */
  const legs = [
    ...[-1, 1].flatMap((s) => [block([0.5, AXLE - 1.2, 0.3], [-1.0, -(AXLE + 0.6) / 2 - 0.3, s * 1.75], { edge: 0.01 }), block([0.9, 0.08, 0.8], [-1.0, -AXLE + 0.55, s * 1.75])]),
    block([0.05, AXLE - 1.6, 2.4], [first.x + 0.3, -(AXLE + 1.2) / 2 + 0.05, 0], { edge: 0.004 }), block([0.7, 0.08, 2.7], [first.x + 0.3, -AXLE + 0.55, 0]),
  ];
  const plinth = block([13.6, 1.3, 5.4], [-1.6, -AXLE - 0.12, 0], { edge: 0.03 });
  m.still("stand", paint("skid", ...legs, member("W24", [-7.6, -AXLE + 0.8, -2.2], [4.4, -AXLE + 0.8, -2.2]), member("W24", [-7.6, -AXLE + 0.8, 2.2], [4.4, -AXLE + 0.8, 2.2])), paint("concrete", plinth));
  m.marks.rotor = [-3.4, 1.0, 0.9];
  m.marks.cans = [-2.0, 2.4, 1.0];
  return m;
}
const cut3 = (parts: Solid[], tool: Solid) => [cut(fuse(parts), tool)];
const disc2 = (r: number, [a, b]: Vec2): Outline => Array.from({ length: 14 }, (_, i) => [a + r * Math.cos((TAU * i) / 14), b + r * Math.sin((TAU * i) / 14)]);
/** The generator, cooled with hydrogen: a welded frame bolted shut at both ends, driven from the compressor's cold end. */
export function generator(): Model {
  const m = new Model("generator", 0.15);
  const [a, b, r] = [GENERATOR.from, GENERATOR.to, 1.85];
  const frame = [
    rod("x", r, a, b, { edge: 0.01 }), ...[a, a + 1.1, a + 3.2, a + 5.3, a + 7.4, b - 0.9, b].map((x) => rod("x", r + 0.09, x - 0.03, x + 0.03, { edge: 0.004 })),
    ...[a, b].map((x) => rod("x", r + 0.16, x - 0.07, x + 0.07, { edge: 0.006 })),
    ...[-1, 1].map((s) => block([b - a - 0.4, 0.5, 0.34], [(a + b) / 2, -0.55, s * (r - 0.02)], { edge: 0.01 })),
    // The gas coolers stand in a dome over the turbine end.
    block([2.4, 0.7, 2.9], [b - 1.9, r + 0.12, 0], { edge: 0.02, round: 0.3 }),
  ];
  const shields = [turn("x", [[0.4, a - 0.55], [0.8, a - 0.5], [r - 0.1, a - 0.08], [r + 0.02, a - 0.06], [r + 0.02, a], [0.4, a]]), turn("x", [[0.4, b + 0.55], [0.8, b + 0.5], [r - 0.1, b + 0.08], [r + 0.02, b + 0.06], [r + 0.02, b], [0.4, b]])];
  const bearings = [a - 0.62, b + 0.62].map((x) => fuse(rod("x", 0.52, x - 0.14, x + 0.14, { edge: 0.01 }), block([0.28, 0.4, 1.1], [x, -0.34, 0], { edge: 0.01 })));
  const studs = [a - 0.07, b + 0.07].flatMap((x, k) => ring(0.03, 44, r + 0.1, "x", [x, 0, 0], k ? 1 : -1, { washer: false }));
  // Leads leave through the bottom, each in its own pipe, and run straight out through the back wall to the transformer.
  const low = LEADS.y - AXLE;
  const leads = [-1, 0, 1].flatMap((k) => {
    const x = LEADS.x + k * LEADS.apart;
    return [sweep(bend([[x, -r + 0.35, 0], [x, low, 0], [x, low, LEADS.to]], 0.7), 0.34, { n: 32 }), ...[-4, -8, -12.6, -16, -20, -24, -28, -32, LEADS.to + 0.05].map((q) => rod("z", 0.41, q - 0.04, q + 0.04, { at: [x, low, 0] }))];
  });
  const stands = [-6, -10, -15, -20, -25, -30, -34];
  const hangers = stands.map((z) => block([3.4, 0.16, 0.16], [LEADS.x, low - 0.42, z]));
  const props = stands.flatMap((z) => [-1.6, 1.6].map((x) => block([0.16, LEADS.y - 0.5, 0.16], [LEADS.x + x, (LEADS.y - 0.5) / 2 - AXLE, z])));
  const collector = fuse(block([2.2, 2.2, 1.9], [a - 1.95, -0.4, 0], { edge: 0.02, round: 0.12 }), block([2.5, 0.12, 2.3], [a - 1.95, 0.76, 0], { edge: 0.01 }));
  m.still(
    "generator", paint("enamel", ...frame, ...shields, ...bearings, collector), paint("zinc", ...studs), paint("galvanized", ...leads, ...hangers, ...props), paint("glass", block([0.5, 0.4, 0.02], [a - 1.95, 0.1, 0.956], { edge: 0 })),
    paint("skid", ...[a + 1, b - 1].flatMap((x) => [-1, 1].map((s) => block([1.2, AXLE - 1.4, 0.5], [x, -(AXLE + 0.4) / 2 - 0.05, s * 1.7], { edge: 0.01 })))), paint("concrete", block([b - a + 5.4, 1.3, 4.8], [(a + b) / 2 - 1.0, -AXLE - 0.12, 0], { edge: 0.03 })),
    paint("steel", ...["a", "b"].map((_, i) => sweep(bend([[a + 2 + i * 0.5, r + 0.1, -0.9], [a + 2 + i * 0.5, r + 0.6, -0.9], [a + 2 + i * 0.5, r + 0.6, -3.2], [a + 2 + i * 0.5, -AXLE + 0.5, -3.2]], 0.2), 0.045, { n: 12 }))),
  );
  // The guard over the coupling between the two is a cage, so the shaft can be seen going round in it.
  const guard = fuse(...[-12.2, -11.2, -10.3].map((x) => sweep(Array.from({ length: 22 }, (_, i): Vec3 => [x, 0.72 * Math.sin((Math.PI * i) / 21), 0.72 * Math.cos((Math.PI * i) / 21)]), 0.02, { n: 8 })), ...Array.from({ length: 13 }, (_, i) => rod("x", 0.01, -12.2, -10.3, { n: 6, edge: 0, at: [0, 0.72 * Math.sin((Math.PI * i) / 12), 0.72 * Math.cos((Math.PI * i) / 12)] })));
  m.still("guard", paint("yellow", guard));
  m.moving("shaft", paint("steel", rod("x", 0.24, -12.8, -7.95), rod("x", 0.42, -8.06, -7.905, { edge: 0.006 }), rod("x", 0.46, -11.5, -11.35, { edge: 0.006 }), rod("x", 0.46, -11.33, -11.18, { edge: 0.006 })), paint("zinc", ...ring(0.045, 16, 0.37, "x", [-11.18, 0, 0], 1, { washer: false }), ...ring(0.045, 16, 0.37, "x", [-11.5, 0, 0], -1, { washer: false }), ...ring(0.04, 12, 0.34, "x", [-8.06, 0, 0], -1, { washer: false })), paint("yellow", block([0.2, 0.012, 0.09], [-10.7, 0.24, 0])));
  return m;
}

/* ---------- The hall ---------- */

/** The turbine hall about its own middle, floor at 0; its near wall and roof are pieces of their own, to be left off. */
export function turbineHall(): Model {
  const m = new Model("turbine-hall", 0.4);
  const { half: [hx, hz], eave, ridge, bays, hole } = HOUSE;
  const lines = Array.from({ length: bays + 1 }, (_, i) => -hx + 0.5 + ((2 * hx - 1) * i) / bays);
  const steel: Solid[] = [];
  const slope = (z: number) => ridge - (Math.abs(z) / hz) * (ridge - eave);
  for (const x of lines) {
    for (const s of [-1, 1]) steel.push(member("W36", [x, 0, s * (hz - 0.55)], [x, eave - 0.3, s * (hz - 0.55)], [0, 0, 1]), block([0.7, 0.05, 1.2], [x, 0.025, s * (hz - 0.55)]));
    // Roof trusses: chords and webs.
    const n = 10;
    const top = (i: number): Vec3 => [x, slope(-hz + 0.5 + ((2 * hz - 1) * i) / n) - 0.25, -hz + 0.5 + ((2 * hz - 1) * i) / n];
    const low = (i: number): Vec3 => [x, eave - 1.7, -hz + 0.5 + ((2 * hz - 1) * i) / n];
    for (let i = 0; i < n; i++) steel.push(member("W12", top(i), top(i + 1)), member("W12", low(i), low(i + 1)), member("W6", i % 2 ? top(i) : low(i), i % 2 ? low(i + 1) : top(i + 1)), member("W6", low(i), top(i)));
  }
  for (const s of [-1, 1]) {
    for (let y = 2.4; y < eave; y += 2.4) steel.push(member("C10", [-hx, y, s * (hz - 0.07)], [hx, y, s * (hz - 0.07)], [0, 0, s]));
    for (let k = 0; k < 7; k++) {
      const z = s * (hz - 0.3 - k * ((hz - 0.6) / 6));
      steel.push(member("C10", [-hx, slope(z) - 0.02, z], [hx, slope(z) - 0.02, z]));
    }
    steel.push(member("W36", [-hx + 0.6, eave - 4.2, s * (hz - 1.25)], [hx - 0.6, eave - 4.2, s * (hz - 1.25)]));
    steel.push(...[[0, 1], [bays - 1, bays]].flatMap(([a, b]) => [[0.4, eave - 4.8], [eave - 4.8, 0.4]].map(([p, q]) => member("W6", [lines[a!]!, p!, s * (hz - 0.55)], [lines[b!]!, q!, s * (hz - 0.55)]))));
  }
  // The travelling crane that lifts a turbine's casing off.
  const crane = [-1.4, 1.4].flatMap((dx) => [block([0.6, 1.5, 2 * hz - 2.5], [-hx + 7 + dx, eave - 2.7, 0], { edge: 0.01 })]);
  const trolley = fuse(block([4.0, 0.5, 2.6], [-hx + 7, eave - 1.7, -4], { edge: 0.02 }), rod("x", 0.5, -hx + 5.6, -hx + 8.4, { at: [0, eave - 1.1, -4] }));
  const hook = fuse(block([0.7, 1.1, 0.5], [-hx + 7, eave - 6.2, -4], { edge: 0.05 }), sweep(bend([[-hx + 7, eave - 6.6, -4], [-hx + 7, eave - 7.1, -4], [-hx + 7.4, eave - 7.4, -4], [-hx + 7, eave - 7.9, -4], [-hx + 6.6, eave - 7.4, -4]], 0.25), 0.09, { n: 12 }));
  const ropes = [-0.2, 0.2].flatMap((a) => [-0.15, 0.15].map((b) => rod("y", 0.014, eave - 5.8, eave - 1.6, { edge: 0, n: 6, at: [-hx + 7 + a, 0, -4 + b] })));
  // Walls: the far one has louvres low down and a strip of windows under the eaves; the hot end is holed for the exhaust.
  const face = (w: number, holes: [number, number, number, number][]) => opened(sheet(w, ridge), holes);
  const [c, s] = [Math.cos(Math.atan((ridge - eave) / hz)), Math.sin(Math.atan((ridge - eave) / hz))];
  const gable = (holes: [number, number, number, number][]) => {
    const g = face(2 * hz, holes);
    return { wall: g.wall.trimByPlane([-s, -c, 0], -(hz * s + eave * c)).trimByPlane([s, -c, 0], -(hz * s + eave * c)), trim: g.trim };
  };
  const put = (w: { wall: Solid; trim: Solid }, a: number, p: Vec3) => ({ wall: w.wall.rotate([0, a, 0]).translate(p), trim: w.trim.rotate([0, a, 0]).translate(p) });
  const vents: [number, number, number, number][] = [-12, -4, 4, 12].map((x) => [x, 1.2, 4.2, 2.2]);
  const long = opened(sheet(2 * hx, eave), [...vents, ...Array.from({ length: 10 }, (_, i): [number, number, number, number] => [-hx + 3 + i * ((2 * hx - 6) / 9), eave - 3.6, 2.4, 1.3])]);
  const back = put(long, 180, [0, 0, -hz]);
  const hot = put(gable([[hole[0], hole[1], hole[2], hole[3]]]), 90, [hx, 0, 0]);
  const cold = put(gable([[-6.5, 0, 5.4, 6.2], [5, 0, 1.01, 2.18]]), -90, [-hx, 0, 0]);
  const louvres = vents.flatMap(([x]) => Array.from({ length: 13 }, (_, i) => block([4.2, 0.006, 0.2], [0, 0, 0], { edge: 0 }).rotate([38, 0, 0]).translate([-x, 1.3 + i * 0.165, -hz])));
  const glazing = Array.from({ length: 10 }, (_, i) => block([2.4, 1.3, 0.02], [-hx + 3 + i * ((2 * hx - 6) / 9), eave - 2.95, -hz + 0.02], { edge: 0 }));
  const roller = [rod("z", 0.32, -2.8, 2.8, { at: [-hx + 0.4, 6.5, -6.5] }), ...Array.from({ length: 42 }, (_, i) => block([0.022, 0.138, 5.36], [-hx + 0.12, 0.07 + i * 0.145, -6.5], { edge: 0.004 }))];
  m.still(
    "inside", paint("white", ...steel), paint("yellow", ...crane, trolley, hook), paint("zinc", ...ropes), paint("floor", block([2 * hx + 0.3, 0.6, 2 * hz + 0.3], [0, -0.3, 0], { edge: 0.01 })),
    paint("siding", back.wall, hot.wall, cold.wall), paint("trim", back.trim, hot.trim, cold.trim, ...[-1, 1].flatMap((a) => [-1, 1].map((b) => block([0.2, eave, 0.2], [a * (hx - 0.04), eave / 2, b * (hz - 0.04)])))),
    paint("galvanized", ...louvres, ...roller), paint("glass", ...glazing), ...shift(spin(door(), -90), [-hx, 0, 5]),
    paint("lamp", ...lines.slice(0, -1).flatMap((x, i) => [-6, 6].map((z) => rod("y", 0.26, eave - 2.32, eave - 2.28, { at: [(x + lines[i + 1]!) / 2, 0, z], n: 20 })))),
    paint("black", ...lines.slice(0, -1).flatMap((x, i) => [-6, 6].map((z) => turn("y", [[0, 0], [0.28, 0], [0.29, 0.05], [0.15, 0.2], [0.09, 0.4], [0, 0.4]], { n: 20 }).translate([(x + lines[i + 1]!) / 2, eave - 2.28, z])))),
  );
  const lean = Math.atan((ridge - eave) / hz);
  const pitch = (a: 1 | -1) => sheet(2 * hx + 0.5, hz / Math.cos(lean) + 0.1).transform([a, 0, 0, 0, 0, Math.sin(lean), -a * Math.cos(lean), 0, 0, Math.cos(lean), a * Math.sin(lean), 0, 0, eave, a * hz, 1]);
  m.still("roof", paint("roofing", pitch(1), pitch(-1)), paint("trim", prism("x", [[-0.9, -0.1], [0, 0.06], [0.9, -0.1], [0.9, -0.14], [-0.9, -0.14]], -hx - 0.26, hx + 0.26, { edge: 0 }).translate([0, ridge + 0.06, 0])));
  const front = put(opened(sheet(2 * hx, eave), vents), 0, [0, 0, hz]);
  m.still("front", paint("siding", front.wall), paint("trim", front.trim));
  return m;
}

/** The house that filters the air, up on its legs behind the hall, and the duct that brings it to the compressor. */
export function intake(): Model {
  const m = new Model("intake", 0.35);
  // About the compressor's inlet: x across the duct, z back through the hall's wall, y from the hall's floor.
  const [w, h, d, y0, z0] = [14.6, 11.4, 7.2, 9.6, -25];
  const legs = [-1, 0, 1].flatMap((a) => [-1, 1].map((b) => member("W14", [a * (w / 2 - 0.4), 0, z0 + b * (d / 2 - 0.4)], [a * (w / 2 - 0.4), y0, z0 + b * (d / 2 - 0.4)], [0, 0, 1])));
  const braces = [-1, 1].flatMap((b) => [-1, 1].flatMap((a) => [member("W6", [a * (w / 2 - 0.4), 0.4, z0 + b * (d / 2 - 0.4)], [0, y0 - 0.4, z0 + b * (d / 2 - 0.4)])]));
  const body = block([w, h, d - 1.4], [0, y0 + h / 2, z0 + 0.7], { edge: 0.01 });
  const ribs = [...Array.from({ length: 13 }, (_, i) => block([0.1, h, 0.08], [-w / 2 + 0.1 + (i * (w - 0.2)) / 12, y0 + h / 2, z0 + d / 2 + 0.03])), ...[-1, 1].flatMap((s) => Array.from({ length: 5 }, (_, i) => block([0.08, h, 0.1], [s * (w / 2 + 0.03), y0 + h / 2, z0 - d / 2 + 1.7 + i * 1.32])))];
  // Rain hoods in five rows across the back, each with its mesh.
  const hoods = Array.from({ length: 5 }, (_, i) => prism("x", [[z0 - d / 2 + 1.45, y0 + 0.5 + i * 2.2], [z0 - d / 2 - 0.35, y0 + 0.2 + i * 2.2], [z0 - d / 2 - 0.35, y0 + 0.24 + i * 2.2], [z0 - d / 2 + 1.42, y0 + 2.0 + i * 2.2], [z0 - d / 2 + 1.45, y0 + 2.0 + i * 2.2]].map(([z, y]): Vec2 => [z!, y!]), -w / 2, w / 2, { edge: 0 }));
  const shelf = hoods.length ? Array.from({ length: 5 }, (_, i) => block([w, 0.05, 2.0], [0, y0 + 0.32 + i * 2.2, z0 - d / 2 + 0.55], { edge: 0 }).rotate([0, 0, 0])) : [];
  // The duct narrows, runs forward through the wall with silencers in it, and turns down into the plenum.
  // It passes under the crane's runway.
  const [low, high] = [10.4, 13.9];
  const taper = hull([[-w / 2 + 0.3, y0 + 0.8, z0 + d / 2], [w / 2 - 0.3, y0 + 0.8, z0 + d / 2], [-w / 2 + 0.3, y0 + h - 0.8, z0 + d / 2], [w / 2 - 0.3, y0 + h - 0.8, z0 + d / 2], [-2.6, low, z0 + d / 2 + 4.6], [2.6, low, z0 + d / 2 + 4.6], [-2.6, high, z0 + d / 2 + 4.6], [2.6, high, z0 + d / 2 + 4.6]]);
  const duct = prism("x", round([[z0 + d / 2 + 4.6, low], [-1.9, low], [-1.9, AXLE - 2.3], [1.9, AXLE - 2.3], [1.9, high - 1.7], [0.2, high], [z0 + d / 2 + 4.6, high]], [0, 0.6, 0, 0, 0, 0, 0]), -1.55, 1.55, { edge: 0.01 });
  const wide = block([5.2, high - low, 3.7], [0, (high + low) / 2, -15.2], { edge: 0.01 });
  const bands = [...[-16.6, -15.2, -13.7].map((z) => cut(block([5.44, high - low + 0.24, 0.12], [0, (high + low) / 2, z]), block([5.1, high - low - 0.1, 1], [0, (high + low) / 2, z], { edge: 0 }))), ...[-12.6, -9.8, -7.0, -4.2].map((z) => cut(block([3.34, high - low + 0.24, 0.1], [0, (high + low) / 2, z]), block([3.0, high - low - 0.1, 1], [0, (high + low) / 2, z], { edge: 0 }))), ...[AXLE + 2.6, AXLE + 4.2].map((y) => cut(block([3.3, 0.12, 4.0], [0, y, 0]), block([3, 1, 3.7], [0, y, 0], { edge: 0 })))];
  // The plenum is cut back on the near side to show the bellmouth and shaft within.
  const hollow = prism("x", [[-1.86, AXLE - 2.26], [1.86, AXLE - 2.26], [1.86, low - 0.1], [-1.86, low - 0.1]], -1.51, 1.51, { edge: 0 });
  const near = block([4, 4.7, 2.4], [0.2, AXLE + 0.1, 1.3 + 0.5], { edge: 0 });
  // The bellmouth's neck fills the hole on one side; on the other there is room for the shaft.
  const through = fuse(rod("x", 1.13, 0, 3, { at: [0, AXLE, 0], edge: 0 }), rod("x", 0.5, -3, 0, { at: [0, AXLE, 0], edge: 0 }));
  const box = cut(paint("frame", duct), paint("frame", hollow, through), paint("cut", near));
  m.still("intake", box, paint("frame", body, taper, wide, ...ribs, ...bands), paint("galvanized", ...hoods, ...shelf), paint("skid", ...legs, ...braces, ...[-1, 1].map((b) => member("W18", [-w / 2, y0 - 0.25, z0 + b * (d / 2 - 0.4)], [w / 2, y0 - 0.25, z0 + b * (d / 2 - 0.4)]))),
    paint("grate", grating([w / 2 + 0.05, z0 - d / 2 + 1.4], [w / 2 + 1.1, z0 + d / 2], y0)), paint("yellow", rail([[w / 2 + 0.05, y0, z0 - d / 2 + 1.4], [w / 2 + 1.08, y0, z0 - d / 2 + 1.4], [w / 2 + 1.08, y0, z0 + d / 2], [w / 2 + 0.05, y0, z0 + d / 2]]), ladder(y0, true).rotate([0, -90, 0]).translate([w / 2 + 0.6, 0, z0 + d / 2 + 0.3])), paint("concrete", ...[-1, 0, 1].flatMap((a) => [-1, 1].map((b) => block([1.2, 0.5, 1.2], [a * (w / 2 - 0.4), -0.1, z0 + b * (d / 2 - 0.4)], { edge: 0.02 })))));
  return m;
}

/* ---------- The boiler and its stack ---------- */

export function boiler(): Model {
  const m = new Model("boiler", 0.4);
  // About the exhaust's axis on the ground: x from the turbine's exhaust flange towards the stack.
  const { from, inlet, long, wide, tall, foot } = HRSG;
  const [a, b, W, top] = [from + inlet, from + inlet + long, wide / 2, foot + tall];
  const casing = block([long, tall, wide], [(a + b) / 2, foot + tall / 2, 0], { edge: 0.01 });
  // Exhaust spreads from a round duct to the whole face of the boiler.
  const ringAt = (t: number, grow = 0): Vec3[] =>
    Array.from({ length: 48 }, (_, i) => {
      // A point goes from its place on the circle to the same bearing on the square.
      const q = (TAU * (i + 0.5)) / 48;
      const [c, s] = [Math.cos(q), Math.sin(q)];
      const k = 1 / Math.max(Math.abs(c), Math.abs(s));
      const [y, z] = [AXLE + (foot + tall / 2 - AXLE) * t, 0];
      return [from + inlet * t, y + (2.45 * (1 - t) + (tall / 2) * k * t + grow) * c, z + (2.45 * (1 - t) + W * k * t + grow) * s];
    });
  const steps = Array.from({ length: 9 }, (_, i) => i / 8);
  const spread = fuse(steps.slice(1).map((t, i) => hull([...ringAt(steps[i]!), ...ringAt(t)])));
  const hoops = steps.slice(1, -1).map((t) => hull([...ringAt(t - 0.012, 0.16), ...ringAt(t + 0.012, 0.16)]));
  const round0 = fuse(rod("x", 2.45, 7.5, from + 0.1, { at: [0, AXLE, 0], edge: 0 }), ...[7.5, 10.2, 11.6, from].map((x) => rod("x", 2.62, x - 0.06, x + 0.06, { at: [0, AXLE, 0] })), rod("x", 2.72, 8.5, 8.95, { at: [0, AXLE, 0], edge: 0.1 }));
  // Behind it the casing narrows to the stack.
  const stackAt = STACK.x;
  const tail = hull([[b, foot, -W], [b, foot, W], [b, top, -W], [b, top, W], [stackAt - 0.6, foot + 0.6, -2.7], [stackAt - 0.6, foot + 0.6, 2.7], [stackAt - 0.6, foot + 14, -2.7], [stackAt - 0.6, foot + 14, 2.7]]);
  const buck: Solid[] = [];
  const posts = Array.from({ length: Math.round(long / 2.6) + 1 }, (_, i) => a + (i * long) / Math.round(long / 2.6));
  for (const s of [-1, 1]) {
    for (const x of posts) buck.push(member("W14", [x, 0, s * (W + 0.17)], [x, top, s * (W + 0.17)], [0, 0, 1]));
    for (let y = foot + 1; y < top; y += 3.1) buck.push(member("W12", [a, y, s * (W + 0.17)], [b, y, s * (W + 0.17)]));
  }
  for (const x of posts) buck.push(member("W14", [x, top + 0.18, -W], [x, top + 0.18, W]));
  // A stretch of the near side is taken off to show the tubes the exhaust runs through: finned, and hung from the roof.
  const window0 = block([long * 0.52, tall * 0.62, 4.4], [a + long * 0.37, foot + tall * 0.5, W - 1.2], { edge: 0 });
  const inside = block([long - 0.5, tall - 0.5, wide - 0.5], [(a + b) / 2, foot + tall / 2, 0], { edge: 0 });
  const shell = cut(paint("frame", casing), paint("frame", inside), paint("cut", window0));
  const clearOf = block([long * 0.52 - 0.5, tall * 0.62 - 0.3, 3], [a + long * 0.37, foot + tall * 0.5, W + 0.2], { edge: 0 });
  const tube = rod("y", 0.034, foot + 0.9, top - 0.9, { edge: 0, n: 7 });
  const banks: Solid[] = [];
  const headers: Solid[] = [];
  Array.from({ length: 9 }, (_, k) => a + 2.0 + k * ((long - 4) / 8.4)).forEach((x, k) => {
    for (let r = 0; r < 4; r++) for (let i = 0; i < 24; i++) banks.push(tube.translate([x + r * 0.2, 0, W - 0.45 - (i + (r % 2) / 2) * 0.115]));
    for (const y of [foot + 0.8, top - 0.8]) headers.push(rod("z", k % 3 ? 0.14 : 0.18, -W + 0.4, W - 0.32, { at: [x + 0.3, y, 0], n: 16 }));
    // The rest of each bank, deeper in, is a wall of tubes that cannot be told apart from here.
    banks.push(block([0.62, tall - 1.8, wide - 3.7], [x + 0.3, foot + tall / 2, -1.4], { edge: 0 }));
  });
  m.still("shell", shell, paint("frame", spread, tail), paint("skid", ...hoops), paint("lagging", round0), paint("skid", cut(fuse(buck), clearOf)), paint("steel", ...banks), paint("piping", ...headers), paint("concrete", block([long + inlet + 10, 0.8, wide + 3], [(a + b) / 2 - 1, -0.3, 0], { edge: 0.03 })));

  // Three steam drums across the top, high, middle and low pressure, with the pipes that bring water down and take steam up.
  const drums = [[a + long * 0.22, 1.02, "HP"], [a + long * 0.52, 0.78, "IP"], [a + long * 0.8, 1.25, "LP"]] as const;
  const lagged: Solid[] = [];
  const water: Solid[] = [];
  const silver: Solid[] = [];
  for (const [x, r] of drums) {
    const y = top + 1.6 + r;
    lagged.push(rod("z", r, -W - 0.2, W + 0.2, { at: [x, y, 0], edge: 0 }), head(r, "z", [x, y, W + 0.2], 1), head(r, "z", [x, y, -W - 0.2], -1), ...[-W + 1.4, 0, W - 1.4].map((z) => rod("z", r + 0.02, z - 0.05, z + 0.05, { at: [x, y, 0] })));
    water.push(...[-1, 1].flatMap((s) => [block([0.5, 1.7, 0.7], [x, top + 0.95, s * (W - 2.2)], { edge: 0.01 })]));
    for (const s of [-1, 1]) lagged.push(pipe([[x, y, s * (W + 0.2 - 0.6)], [x, y - r - 0.4, s * (W + 0.2 - 0.6)], [x, y - r - 0.4, s * (W + 0.85)], [x, foot + 0.4, s * (W + 0.85)], [x + 0.9, foot + 0.4, s * (W + 0.85)]], 16, { radius: 0.5, welds: false }));
    for (let i = 0; i < 7; i++) lagged.push(pipe([[x + 1.5, top, -W + 1.5 + i * ((wide - 3) / 6)], [x + 1.5, y + 0.2, -W + 1.5 + i * ((wide - 3) / 6)], [x + r * 0.8, y + 0.2, -W + 1.5 + i * ((wide - 3) / 6)]], 8, { radius: 0.3, welds: false }));
    // Safety valves, each blowing off through a silencer.
    silver.push(rod("y", 0.09, y + r - 0.1, y + r + 1.1, { at: [x, 0, 2.4] }), rod("y", 0.55, y + r + 1.4, y + r + 4.0, { at: [x, 0, 3.4], edge: 0.02 }), pipe([[x, y + r + 0.9, 2.4], [x, y + r + 0.9, 3.4], [x, y + r + 1.5, 3.4]], 8, { radius: 0.25, welds: false }));
  }
  const steam = pipe([[drums[0][0], top + 1.6 + 2 * drums[0][1] - 0.1, -2.6], [drums[0][0], top + 4.6, -2.6], [drums[0][0] - 3.4, top + 4.6, -2.6], [drums[0][0] - 3.4, top + 4.6, -W - 1.6], [drums[0][0] - 3.4, 6.4, -W - 1.6], [drums[0][0] - 3.4, 6.4, -W - 9]], 16, { radius: 0.8, welds: false });
  m.still("drums", paint("lagging", ...lagged, steam), paint("skid", ...water), paint("galvanized", ...silver));

  // Decks round the drums, and a stair tower up the side.
  const deck = [grating([a + 0.2, W - 0.9], [b, W + 1.5], top + 0.5), grating([a + 0.2, -W - 1.5], [b, -W + 0.9], top + 0.5), grating([b - 2.0, -W + 0.9], [b, W - 0.9], top + 0.5)];
  const edge = rail([[a + 0.2, top + 0.5, W - 0.9], [a + 0.2, top + 0.5, W + 1.48], [b, top + 0.5, W + 1.48], [b, top + 0.5, -W - 1.48], [a + 0.2, top + 0.5, -W - 1.48], [a + 0.2, top + 0.5, -W + 0.9]]);
  const flights = Math.ceil((top + 0.5) / 3.4);
  const rise = (top + 0.5) / flights;
  const run = 0.25 * (Math.ceil(rise / 0.19) - 1) + 0.3;
  const tower: Parts = [];
  const sx = b + 0.6;
  for (let i = 0; i < flights; i++) {
    const s = stair(rise, 0.86);
    const back = i % 2 === 1;
    tower.push(...shift(back ? spin(s, 180) : s, [back ? sx + 1.2 + run : sx + 1.2, i * rise, W + 0.75 + (back ? 1.0 : 0)]));
    const end = back ? [sx, sx + 1.2] : [sx + 1.2 + run, sx + 2.4 + run];
    tower.push(paint("grate", grating([end[0]!, W + 0.3], [end[1]!, W + 2.2], (i + 1) * rise)), paint("yellow", rail([[back ? end[1]! : end[0]!, (i + 1) * rise, W + 2.18], [back ? end[0]! : end[1]!, (i + 1) * rise, W + 2.18], [back ? end[0]! : end[1]!, (i + 1) * rise, W + 0.32]])));
  }
  const cage = [sx, sx + 1.2, sx + 1.2 + run, sx + 2.4 + run].flatMap((x) => [W + 0.25, W + 2.25].map((z) => member("W6", [x, 0, z], [x, top + 0.6, z], [0, 0, 1])));
  m.still("walks", paint("grate", ...deck), paint("yellow", edge), paint("skid", ...cage, ...posts.flatMap((x) => [-1, 1].map((s) => member("C8", [x, top + 0.36, s * (W - 0.9)], [x, top + 0.36, s * (W + 1.5)])))), ...tower);

  /* The stack: rolled plate in rings, a gallery where the smoke is sampled, a caged ladder and warning lights. */
  const R = STACK.r;
  const rings = [turn("y", [[R + 0.25, 0], [R + 0.25, 0.12], [R, 0.16], [R, STACK.tall], [R - 0.02, STACK.tall], [R - 0.02, 0]]), ...Array.from({ length: 12 }, (_, i) => rod("y", R + 0.012, 4.6 + i * 4.6, 4.64 + i * 4.6, { edge: 0 })), rod("y", R + 0.14, STACK.tall - 0.5, STACK.tall - 0.3, { inner: R - 0.01 }), rod("y", R + 0.1, STACK.tall * 0.8, STACK.tall * 0.8 + 0.14, { inner: R - 0.01 })];
  const strakes = [0, 120, 240].map((p) => {
    // Fins wound round the top third break up the eddies that would shake it in a wind.
    const n = 40;
    const at0 = (i: number, r: number): Vec3 => {
      const t = (((i / n) * 200 + p) * Math.PI) / 180;
      return [r * Math.cos(t), STACK.tall * 0.64 + (STACK.tall * 0.32 * i) / n, r * Math.sin(t)];
    };
    return fuse(...Array.from({ length: n }, (_, i) => hull([at0(i, R - 0.02), at0(i, R + 0.6), at0(i + 1, R - 0.02), at0(i + 1, R + 0.6)])));
  });
  const gallery = (y: number): Parts => {
    const n = 20;
    const loop = Array.from({ length: n }, (_, i): Vec3 => [(R + 1.25) * Math.cos((TAU * i) / n), y, (R + 1.25) * Math.sin((TAU * i) / n)]);
    return [paint("grate", rod("y", R + 1.28, y - 0.03, y, { inner: R + 0.02, edge: 0 })), paint("yellow", rail(loop, { closed: true })), paint("skid", ...around(member("C8", [R, y - 0.13, 0], [R + 1.25, y - 0.13, 0]), 12, "y"), ...around(member("C6", [R, y - 1.2, 0], [R + 1.1, y - 0.2, 0]), 12, "y"))];
  };
  const climb = ladder(STACK.tall * 0.6 - 0.4, true).rotate([0, 0, 0]).translate([R + 0.22, 0.4, 0]);
  const breech = block([1.4, 13.4, 5.4], [-R + 0.05, foot + 7.3, 0], { edge: 0.01 });
  const place = (p: Solid) => p.translate([stackAt + R, 0, 0]);
  m.still("stack", ...[paint("enamelGrey", ...rings, ...strakes), paint("frame", breech), ...gallery(STACK.tall * 0.6), ...gallery(STACK.tall - 3.2), paint("yellow", climb), paint("red", ...around(rod("y", 0.12, STACK.tall + 0.1, STACK.tall + 0.42, { at: [R - 0.1, 0, 0] }), 3, "y"), ...around(rod("y", 0.12, STACK.tall * 0.6 + 0.6, STACK.tall * 0.6 + 0.9, { at: [R + 1.25, 0, 0] }), 3, "y", 40)), paint("concrete", rod("y", R + 1.1, -0.5, 0.05, { edge: 0.03 }))].map(place));
  m.marks.stack = [stackAt + R, STACK.tall, 0];
  return m;
}

/* ---------- The cooling tower ---------- */

/** One cell; the page sets as many as the plant has side by side along x. Hot water falls through it against the wind its fan pulls. */
export function coolingCell(): Model {
  const m = new Model("cooling-cell", 0.55);
  const { side, inlet, deck, throat, stack } = CELL;
  const S = side / 2;
  const posts = [-3, -2, -1, 0, 1, 2, 3].map((i) => i * ((side - 0.3) / 6));
  const legs = [-S + 0.08, S - 0.08].flatMap((z) => posts.map((x) => block([0.13, deck, 0.13], [x, deck / 2, z], { edge: 0.004 })));
  const deep = [-S / 2, 0, S / 2].flatMap((z) => posts.map((x) => block([0.13, inlet + 0.3, 0.13], [x, (inlet + 0.3) / 2, z], { edge: 0 })));
  const ties = [1.7, 3.4].flatMap((y) => [-S + 0.08, 0, S - 0.08].map((z) => block([side, 0.13, 0.05], [0, y, z], { edge: 0 })));
  const braces = [-S + 0.08, S - 0.08].flatMap((z) => posts.slice(0, -1).flatMap((x, i) => (i % 2 ? [] : [block([0.09, Math.hypot(posts[i + 1]! - x, inlet), 0.05], [0, 0, 0], { edge: 0 }).rotate([0, 0, (-Math.atan2(posts[i + 1]! - x, inlet) * 180) / Math.PI]).translate([(x + posts[i + 1]!) / 2, inlet / 2, z])])));
  // Fluted fibreglass cladding, with slanted louvres over the air inlet below it.
  const flute = sheet(side, deck - inlet + 0.55);
  const clad = [flute.translate([0, inlet, S]), flute.rotate([0, 180, 0]).translate([0, inlet, -S])];
  const louvres = [-1, 1].flatMap((s) => Array.from({ length: 5 }, (_, i) => block([side, 0.02, 0.8], [0, 0, 0], { edge: 0 }).rotate([s * 48, 0, 0]).translate([0, 0.8 + i * ((inlet - 0.9) / 4), s * (S + 0.18)])));
  const floor = cut(block([side, 0.06, side], [0, deck, 0], { edge: 0 }), rod("y", throat + 0.02, deck - 1, deck + 1, { edge: 0 }));
  // The fill the water spreads itself over, seen from below, and the pipe that sprays it.
  const fill = Array.from({ length: 36 }, (_, i) => block([0.012, 1.5, side - 0.5], [-S + 0.3 + (i * (side - 0.6)) / 35, inlet + 0.95, 0], { edge: 0 }));
  const cylinder = turn("y", [[throat + 0.55, deck], [throat + 0.18, deck + 0.7], [throat, deck + 1.5], [throat + 0.04, deck + 2.4], [throat + 0.3, deck + stack], [throat + 0.36, deck + stack], [throat + 0.1, deck + 2.4], [throat + 0.06, deck + 1.5], [throat + 0.24, deck + 0.7], [throat + 0.62, deck]]);
  const staves = around(block([0.07, stack - 0.9, 0.05], [throat + 0.18, deck + stack / 2 + 0.45, 0], { edge: 0 }), 24, "y");
  const hoops = [1.5, 3.0, stack - 0.08].map((y) => rod("y", throat + (y > 3.5 ? 0.42 : y > 2 ? 0.24 : 0.13), deck + y - 0.05, deck + y + 0.05, { inner: throat + 0.05, edge: 0 }));
  // Motor outside, gearbox in the middle, a long shaft between them through the cylinder's wall.
  const drive = [block([1.1, 0.9, 0.9], [0, deck + 0.75, 0], { edge: 0.03, round: 0.1 }), block([2 * throat - 0.6, 0.35, 0.5], [0, deck + 0.14, 0], { edge: 0.01 })];
  const motor = fuse(rod("z", 0.42, throat + 1.0, throat + 2.3, { at: [0, deck + 0.75, 0], edge: 0.02 }), ...Array.from({ length: 18 }, (_, i) => block([0.02, 0.1, 1.0], [0, 0.45, 0], { edge: 0 }).rotate([0, 0, i * 20]).translate([0, deck + 0.75, throat + 1.6])), block([0.9, 0.3, 1.2], [0, deck + 0.2, throat + 1.6]));
  const riser = pipe([[S * 0.55, 0.3, -S - 0.75], [S * 0.55, inlet + 2.6, -S - 0.75], [S * 0.55, inlet + 2.6, -S + 0.4]], 24, { radius: 0.9 });
  const rails = [rail([[-S, deck + 0.03, S - 0.1], [S, deck + 0.03, S - 0.1]]), rail([[-S, deck + 0.03, -S + 0.1], [S, deck + 0.03, -S + 0.1]])];
  m.still(
    "cell", paint("epoxy", ...legs, ...deep, ...ties, ...braces, ...staves), paint("fibreglass", ...clad, floor, cylinder, ...hoops, ...louvres), paint("black", ...fill), paint("skid", ...drive, rod("z", 0.09, 0.4, throat + 1.0, { at: [0, deck + 0.75, 0] })), paint("enamel", motor), paint("piping", riser), paint("yellow", ...rails),
    paint("concrete", cut(block([side + 0.02, 1.0, side + 1.4], [0, 0.0, 0], { edge: 0 }), block([side + 1, 1.0, side + 0.8], [0, 0.3, 0], { edge: 0 }))), paint("water", block([side + 0.02, 0.02, side + 0.8], [0, 0.22, 0], { edge: 0 })),
  );
  m.moving("end", paint("fibreglass", sheet(side, deck + 0.55).rotate([0, 90, 0])), paint("yellow", rail([[-0.1, deck + 0.03, -S + 0.1], [-0.1, deck + 0.03, S - 0.1]])));
  // The fan: eight hollow blades, set steeper at the hub than at the tip, so that they push the air evenly.
  const blade = CrossSection.evenOdd([foil(1.0, 0.045, 0.13, 9).map(([a, b]): Vec2 => [a, -b])]).rotate(26).extrude(FAN.r - 0.75, 10, -17, [0.62, 0.62]).rotate([0, 90, 0]).translate([0.72, 0, 0]);
  m.moving("fan", paint("fibreglass", ...around(blade, 8, "y")), paint("galvanized", ...around(rod("x", 0.09, 0.2, 0.95), 8, "y"), rod("y", 0.42, -0.1, 0.1, { edge: 0.01 }), rod("y", 0.7, 0.1, 0.13, { edge: 0.01 })), paint("zinc", ...ring(0.03, 16, 0.55, "y", [0, 0.13, 0], 1)));
  m.moving("steps", ...stair(deck, 0.9));
  return m;
}

/* ---------- Power leaves ---------- */

/** A post or bushing of glazed porcelain: sheds along its length, from the origin up +y. */
export function bushing(tall: number, r = 0.1, sheds = Math.round(tall / 0.062)): Solid {
  const o: Outline = [[0, 0], [r, 0]];
  for (let i = 0; i < sheds; i++) {
    const [y, w] = [((i + 0.2) / sheds) * tall, i % 2 ? r * 1.62 : r * 1.95];
    o.push([r, y], [w, y + 0.012], [w, y + 0.02], [r, y + (0.6 * tall) / sheds]);
  }
  return turn("y", [...o, [r, tall], [0, tall]], { n: 18 });
}
/** The step-up transformer, 18 kV in and 230 kV out, between its fire walls. */
export function transformer(): Model {
  const m = new Model("transformer", 0.35);
  const { long, wide, tall } = GSU;
  const [L, W] = [long / 2, wide / 2];
  const tank = [block([long, tall, wide], [0, 0.55 + tall / 2, 0], { edge: 0.02 }), block([long + 0.24, 0.12, wide + 0.24], [0, 0.55 + tall, 0], { edge: 0.006 }), ...[-0.33, 0, 0.33].flatMap((k) => [-1, 1].map((s) => block([0.16, tall - 0.2, 0.14], [k * long, 0.55 + tall / 2, s * (W + 0.05)]))), ...[-1, 1].flatMap((s) => [1.2, 2.9].map((y) => block([long, 0.16, 0.14], [0, 0.55 + y, s * (W + 0.05)])))];
  // Radiators: banks of pressed-steel panels on headers, blown on by fans from below.
  const fins = [-1, 1].flatMap((s) => [-2.7, -0.9, 0.9, 2.7].flatMap((x) => Array.from({ length: 15 }, (_, i) => block([0.026, 2.9, 1.0], [x - 0.63 + i * 0.09, 2.35, s * (W + 1.1)], { edge: 0.006 }))));
  const pipes = [-1, 1].flatMap((s) => [-2.7, -0.9, 0.9, 2.7].flatMap((x) => [0.95, 3.72].flatMap((y) => [rod("x", 0.08, x - 0.68, x + 0.68, { at: [0, y, s * (W + 1.1)] }), rod("z", 0.09, s * W, s * (W + 1.1), { at: [x, y, 0] })])));
  const fans = [-1, 1].flatMap((s) => [-2.7, -0.9, 0.9, 2.7].map((x) => cut(rod("z", 0.42, s * (W + 1.66), s * (W + 1.84), { at: [x, 2.3, 0] }), rod("z", 0.39, s * (W + 1.6), s * (W + 1.9), { at: [x, 2.3, 0], edge: 0 }))));
  const grilles = [-1, 1].flatMap((s) => [-2.7, -0.9, 0.9, 2.7].flatMap((x) => [0.1, 0.18, 0.26, 0.34].map((r) => turn("z", [[r, 0], [r + 0.008, 0], [r + 0.008, 0.008], [r, 0.008]], { n: 24 }).translate([x, 2.3, s * (W + 1.84)]))));
  const oil = [rod("x", 0.55, -L - 0.3, 1.2, { at: [0, 0.55 + tall + 1.7, -W + 0.2], edge: 0 }), head(0.55, "x", [-L - 0.3, 0.55 + tall + 1.7, -W + 0.2], -1), head(0.55, "x", [1.2, 0.55 + tall + 1.7, -W + 0.2], 1), ...[-L + 0.6, 0.4].map((x) => block([0.14, 1.3, 0.8], [x, 0.55 + tall + 0.7, -W + 0.2])), pipe([[0.8, 0.55 + tall + 1.3, -W + 0.2], [0.8, 0.55 + tall + 0.7, -W + 0.2], [1.6, 0.55 + tall + 0.7, -W + 0.2], [1.6, 0.55 + tall, -W + 0.2]], 4, { radius: 0.15, welds: false })];
  // Three high bushings out, three pipes with the generator's leads in.
  const high = GSU.high.map((x): Vec3 => [x, 0.55 + tall + 0.75, 0.35]);
  const turrets = high.map((p) => rod("y", 0.36, 0.55 + tall, p[1], { at: [p[0], 0, p[2]], edge: 0.01 }));
  const caps = high.flatMap((p) => [rod("y", 0.13, p[1] + 2.35, p[1] + 2.5, { at: [p[0], 0, p[2]] }), rod("y", 0.022, p[1] + 2.5, p[1] + 2.72, { at: [p[0], 0, p[2]] })]);
  const leads = [-LEADS.apart, 0, LEADS.apart].map((x) => fuse(rod("z", 0.34, -W - GSU.stub, -W + 0.1, { at: [x, LEADS.y, 0], edge: 0.004 }), ...[-GSU.stub, -0.3].map((z) => rod("z", 0.41, -W + z - 0.04, -W + z + 0.04, { at: [x, LEADS.y, 0] }))));
  const cubicle = [block([0.9, 1.7, 0.4], [L + 0.25, 1.7, 0.6], { edge: 0.01 })];
  const walls = [-1, 1].map((s) => block([0.35, 8.2, wide + 7.2], [s * (L + 2.4), 4.1, 0], { edge: 0.02 }));
  m.still(
    "transformer", paint("enamelGrey", ...tank, ...turrets, ...oil, ...cubicle, ...fins, ...pipes), paint("galvanized", ...fans, ...grilles, ...leads), paint("porcelain", ...high.map((p) => bushing(2.35, 0.14).translate(p)), ...[-1.3, 1.3].map((x) => bushing(0.5, 0.07).translate([x, 0.55 + tall, -0.6]))),
    paint("aluminium", ...caps), paint("zinc", ...Array.from({ length: 20 }, (_, i) => nut(0.028).translate([-L + 0.2 + (i * (long - 0.4)) / 19, 0.55 + tall + 0.06, W + 0.06]))), paint("skid", ...[-2.6, 0, 2.6].map((x) => block([0.4, 0.5, wide + 0.4], [x, 0.3, 0]))),
    paint("concrete", block([long + 1.4, 0.5, wide + 1], [0, -0.12, 0], { edge: 0.02 }), ...[-1, 1].map((s) => block([2 * L + 4.4, 0.45, 0.25], [0, 0.1, s * (W + 3.5)], { edge: 0.02 }))),
  );
  m.still("walls", paint("concrete", ...walls));
  m.marks.high = high[1]!;
  return m;
}
/** A steel angle between two points, its heel along the line, opening towards `to`. */
function angle(size: number, a: Vec3, b: Vec3, to: Vec3): Solid {
  const w = unit(sub(b, a));
  const u = unit(sub(to, scale(w, to[0] * w[0] + to[1] * w[1] + to[2] * w[2])));
  const v = cross(w, u);
  const t = size * 0.1;
  const leg: Outline = [[0, 0], [size, 0], [size, t], [t, t], [t, size], [0, size]];
  // Turned an eighth so that both legs lean evenly to the inside.
  const [p, q] = [scale(add(u, scale(v, -1)), Math.SQRT1_2), scale(add(u, v), Math.SQRT1_2)];
  return prism("z", leg, 0, Math.hypot(...sub(b, a)), { edge: 0 }).transform([...p, 0, ...q, 0, ...w, 0, ...a, 1]);
}
/** A lattice tower for two circuits of 230 kV, and the string of insulators that holds each wire. */
export function latticeTower(): Model {
  const m = new Model("lattice-tower", 0.3);
  const plates = TOWER.arms.flatMap((arm) => [-1, 1].map((s) => block([0.02, 0.3, 0.26], [0, arm.y - 0.06, s * arm.out])));
  m.moving("tower", paint("galvanized", ...lattice().map((l) => angle(l.size, l.a, l.b, l.to)), ...plates), paint("concrete", ...[0, 1, 2, 3].map((k) => rod("y", 0.48, -0.8, 0.22, { at: corner(k, 0), edge: 0.02 }))));
  // Fourteen discs to a string, five and three quarter inches apart, hung from its eye, with the clamp the wire lies in.
  const { discs, pitch, first } = TOWER.string;
  const disc = turn("y", [[0, -0.02], [0.03, -0.02], [0.127, 0.0], [0.127, 0.012], [0.05, 0.05], [0.05, 0.1], [0.02, 0.126], [0, 0.126]], { n: 20 });
  const low = -TOWER.string.long;
  m.moving(
    "string", paint("porcelain", ...Array.from({ length: discs }, (_, i) => disc.translate([0, -first - i * pitch, 0]))),
    paint("galvanized", rod("y", 0.018, -first + 0.1, 0, { n: 8 }), rod("y", 0.018, low, -first - (discs - 1) * pitch, { n: 8 }), block([0.34, 0.07, 0.06], [0, low, 0], { edge: 0.01, round: 0.03 })),
  );
  return m;
}
/** What stands in the switchyard: a dead-end frame, a breaker, a switch, and posts for the bus. */
export function switchyard(): Model {
  const m = new Model("switchyard", 0.3);
  const mast0 = (z: number) => {
    const out: Solid[] = [];
    const h = (y: number) => 0.62 - (0.4 * y) / 16;
    const c = (k: number, y: number): Vec3 => [(k === 0 || k === 3 ? 1 : -1) * h(y), y, z + (k < 2 ? 1 : -1) * h(y)];
    for (let k = 0; k < 4; k++) out.push(angle(0.12, c(k, 0), c(k, 16), [-c(k, 0)[0], 0, z - c(k, 0)[2]]));
    for (let i = 0; i < 14; i++) for (let k = 0; k < 4; k++) out.push(angle(0.06, c(i % 2 ? k : (k + 1) % 4, (i * 16) / 14), c(i % 2 ? (k + 1) % 4 : k, ((i + 1) * 16) / 14), [-c(k, 0)[0], 0, z - c(k, 0)[2]]));
    return out;
  };
  const beam: Solid[] = [];
  for (const y of [13.4, 14.4]) for (const x of [-0.42, 0.42]) beam.push(angle(0.1, [x, y, -7], [x, y, 7], [-x, 13.9 - y, 0]));
  for (let i = 0; i < 14; i++) for (const x of [-0.42, 0.42]) beam.push(angle(0.06, [x, i % 2 ? 13.4 : 14.4, -7 + i], [x, i % 2 ? 14.4 : 13.4, -6 + i], [-x, 0, 0]));
  m.moving("gantry", paint("galvanized", ...mast0(-7), ...mast0(7), ...beam, rod("y", 0.03, 16, 20, { at: [0, 0, -7] }), rod("y", 0.03, 16, 20, { at: [0, 0, 7] })), paint("concrete", ...[-7, 7].map((z) => block([2, 0.7, 2], [0, -0.15, z], { edge: 0.03 }))));
  // Three dead tanks, each with two bushings that lean apart.
  const tanks = [-3, 0, 3].flatMap((z) => [rod("x", 0.33, -1.1, 1.1, { at: [0, 2.6, z], edge: 0.02 }), ...[-1, 1].flatMap((s) => [rod("x", 0.4, s * 1.1 - 0.03, s * 1.1 + 0.03, { at: [0, 2.6, z] }), rod("y", 0.24, 0, 0.5).rotate([0, 0, -s * 22]).translate([s * 0.62, 2.8, z])])]);
  const sleeves = [-3, 0, 3].flatMap((z) => [-1, 1].map((s) => bushing(2.1, 0.15).translate([0, 0.5, 0]).rotate([0, 0, -s * 22]).translate([s * 0.62, 2.8, z])));
  const ends = [-3, 0, 3].flatMap((z) => [-1, 1].map((s) => rod("y", 0.1, 2.6, 2.8).rotate([0, 0, -s * 22]).translate([s * 0.62, 2.8, z])));
  m.moving("breaker", paint("enamelGrey", ...tanks, block([1.0, 1.5, 0.8], [0, 1.4, 4.5], { edge: 0.01 })), paint("porcelain", ...sleeves), paint("aluminium", ...ends), paint("galvanized", ...[-3, 0, 3].flatMap((z) => [-0.7, 0.7].flatMap((x) => [member("W6", [x, 0, z], [x, 2.3, z])])), ...[-0.7, 0.7].map((x) => member("W8", [x, 2.2, -3.5], [x, 2.2, 5]))), paint("concrete", block([2.4, 0.5, 10.4], [0, -0.14, 0.6], { edge: 0.03 })));
  // A vertical-break switch: two posts, a hinged tube, its jaw.
  const stands = [-3, 0, 3].flatMap((z) => [-1.4, 1.4].map((x): Vec3 => [x, 4.3, z]));
  m.moving("switch", paint("porcelain", ...stands.map((p) => bushing(2.05, 0.1).translate(p))), paint("aluminium", ...[-3, 0, 3].flatMap((z) => [rod("x", 0.045, -1.5, 1.5, { at: [0, 6.5, z] }), block([0.3, 0.2, 0.16], [-1.4, 6.45, z]), block([0.24, 0.2, 0.2], [1.4, 6.45, z])])), paint("galvanized", ...[-3, 0, 3].flatMap((z) => [member("W8", [-1.6, 4.2, z], [1.6, 4.2, z])]), ...[-1.4, 1.4].flatMap((x) => [member("W8", [x, 4.05, -3.4], [x, 4.05, 3.4]), member("W8", [x, 0, -3], [x, 4, -3]), member("W8", [x, 0, 3], [x, 4, 3])])), paint("concrete", ...[-1.4, 1.4].flatMap((x) => [-3, 3].map((z) => rod("y", 0.4, -0.6, 0.08, { at: [x, 0, z] })))));
  m.moving("post", paint("porcelain", bushing(2.05, 0.1).translate([0, 4.2, 0])), paint("galvanized", member("W8", [0, 0, 0], [0, 4.2, 0], [0, 0, 1])), paint("aluminium", block([0.2, 0.16, 0.2], [0, 6.32, 0])), paint("concrete", rod("y", 0.4, -0.6, 0.08)));
  return m;
}
/** The building for the steam turbine, closed: cladding in two colours, louvres, doors, and fans along its ridge. */
export function steamHall(): Model {
  const m = new Model("steam-hall", 0.4);
  const [hx, hz, H] = [19, 13, 24];
  const wall = (w: number, holes: [number, number, number, number][]) => opened(sheet(w, H), holes);
  const vents = (w: number, n: number): [number, number, number, number][] => Array.from({ length: n }, (_, i) => [-w / 2 + (w * (i + 0.5)) / n, 1.4, 3.2, 2.0]);
  const sides = [
    { ...wall(2 * hx, [...vents(2 * hx, 4), [0, 15, 26, 1.6]]), a: 0, p: [0, 0, hz] as Vec3 }, { ...wall(2 * hx, vents(2 * hx, 4)), a: 180, p: [0, 0, -hz] as Vec3 },
    { ...wall(2 * hz, [[-6, 0, 5.4, 6.2], [5, 0, 1.01, 2.18]]), a: 90, p: [hx, 0, 0] as Vec3 }, { ...wall(2 * hz, []), a: -90, p: [-hx, 0, 0] as Vec3 },
  ];
  const put = (s: Solid, a: number, p: Vec3) => s.rotate([0, a, 0]).translate(p);
  const louvres = [-1, 1].flatMap((s) => vents(2 * hx, 4).flatMap(([x]) => Array.from({ length: 12 }, (_, i) => block([3.2, 0.006, 0.2], [0, 0, 0], { edge: 0 }).rotate([-s * 38, 0, 0]).translate([x, 1.5 + i * 0.165, s * hz]))));
  const fans = Array.from({ length: 5 }, (_, i) => turn("y", [[0, 0], [0.95, 0], [0.95, 0.7], [1.25, 0.8], [1.2, 1.25], [0, 1.5]], { n: 28 }).translate([-14 + i * 7, H + 0.35, 0]));
  m.still(
    "steam-hall", paint("siding", ...sides.map((s) => put(s.wall, s.a, s.p))), paint("trim", ...sides.map((s) => put(s.trim, s.a, s.p)), cut(block([2 * hx + 0.3, 0.9, 2 * hz + 0.3], [0, H - 0.1, 0]), block([2 * hx - 0.3, 3, 2 * hz - 0.3], [0, H + 1.2, 0], { edge: 0 })), ...[-1, 1].flatMap((a) => [-1, 1].map((b) => block([0.22, H, 0.22], [a * hx, H / 2, b * hz])))),
    paint("lagging", block([2 * hx - 0.2, 0.2, 2 * hz - 0.2], [0, H - 0.2, 0], { edge: 0 })), paint("galvanized", ...louvres, ...fans, ...Array.from({ length: 42 }, (_, i) => block([0.022, 0.138, 5.36], [hx - 0.1, 0.07 + i * 0.145, 6], { edge: 0.004 }))), ...shift(spin(door(), 90), [hx, 0, -5]), paint("glass", block([26, 1.6, 0.02], [0, 15.8, hz - 0.02], { edge: 0 })), paint("concrete", block([2 * hx + 0.4, 0.6, 2 * hz + 0.4], [0, -0.18, 0], { edge: 0.02 })),
  );
  return m;
}
/** The rack that carries steam from the boiler to the steam turbine, and water back: one bay, six metres along z. */
export function pipeRack(): Model {
  const m = new Model("pipe-rack", 0.4);
  const frame: Shape = "W10";
  const steel = [...[-2.2, 2.2].map((x) => member(frame, [x, 0, 0], [x, 6.6, 0], [1, 0, 0])), ...[4.4, 6.2].flatMap((y) => [member(frame, [-2.2, y, 0], [2.2, y, 0]), ...[-2.2, 2.2].map((x) => member("W8", [x, y, 0], [x, y, 6]))])];
  const lines: [number, number, number][] = [[-1.5, 4.4, 16], [-0.6, 4.4, 12], [0.4, 4.4, 20], [1.5, 4.4, 8], [-1.4, 6.2, 24], [0.2, 6.2, 12], [1.2, 6.2, 6]];
  m.moving("bay", paint("skid", ...steel), paint("lagging", ...lines.map(([x, y, d]) => rod("z", (d * 0.0254) / 2 + 0.08, 0, 6, { at: [x, y + 0.14 + (d * 0.0254) / 2 + 0.08, 0], edge: 0 }))), paint("galvanized", ...lines.flatMap(([x, y, d]) => [1.5, 4.5].map((z) => rod("z", (d * 0.0254) / 2 + 0.09, z - 0.02, z + 0.02, { at: [x, y + 0.14 + (d * 0.0254) / 2 + 0.08, 0], edge: 0 })))), paint("concrete", ...[-2.2, 2.2].map((x) => block([0.8, 0.5, 0.8], [x, -0.12, 0], { edge: 0.02 }))));
  return m;
}

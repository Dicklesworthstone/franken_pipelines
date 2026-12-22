/**
 * A day-cab tractor and a gasoline trailer. Metres, x forwards, y up from the road, z to the driver's right.
 *
 * The tractor stands about the middle of its drive tandem and the trailer about the middle of its own, as the solver
 * places them (web/machines/src/terminal.rs). Sizes: Freightliner Cascadia 116 day cab (2.97 m bumper to back of cab,
 * 178 in wheelbase); MAC 9,500-gallon DOT 406 trailer (45 ft, compartments of 3,500, 2,000, 1,200 and 2,800 gallons,
 * axles 49 in apart); 295/75R22.5 tyres. Shapes are of the usual kind and no maker's.
 */
import { figure } from "./gears";
import { member, pipe, shift, spin, type Parts } from "./kit";
import { gauge, pedal, seat } from "./seat";
import { CAB } from "./truck-plan";
import { around, ball, bend, block, bore, cast, cut, face, fuse, Manifold, meet, Model, nut, paint, pane, prism, ring, rod, round, skin, sweep, TAU, turn, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";

export const TRUCK = { base: 4.52, fifth: 0.35, pin: 11.0, tandem: 1.3, axles: 1.245, tyre: 0.508, coupler: 1.22 } as const;
/** Where the hoses couple under the trailer: along it from its tandem, height, out to the right. */
export const ADAPTERS = { x: [5.86, 5.56, 5.26, 4.96], y: 0.88, z: 1.1 } as const;

/* ---------- What the law hangs on a tank truck ---------- */

/**
 * The placard for gasoline (49 CFR 172.519 and 172.542): 273 mm square on its point, red, a flame, the number 1203 in
 * figures 88 mm tall on a white panel, and the class in the bottom corner. It faces +z, clipped to its holder.
 */
function placard(): Parts {
  const diamond = (w: number): Outline => round([[0, -w], [w, 0], [0, w], [-w, 0]], 0.006);
  const flame: Outline = [[-0.027, 0.068], [0.027, 0.068], [0.036, 0.083], [0.031, 0.102], [0.021, 0.113], [0.02, 0.099], [0.013, 0.118], [0.005, 0.15], [-0.007, 0.13], [-0.015, 0.117], [-0.02, 0.127], [-0.031, 0.106], [-0.036, 0.086]];
  const print = (k: number, tall: number, x: number, y: number, z: number, weight?: number) => figure(k, tall, weight).extrude(0.0005).translate([x, y, z]);
  return [
    paint("aluminium", prism("z", round([[0.06, -0.2], [0.2, -0.06], [0.2, 0.06], [0.06, 0.2], [-0.06, 0.2], [-0.2, 0.06], [-0.2, -0.06], [-0.06, -0.2]], 0.01), -0.0025, 0, { edge: 0 }), ...[-1, 1].map((s) => block([0.03, 0.26, 0.014], [s * 0.1, 0, -0.009], { edge: 0.001 }))),
    paint("red", prism("z", diamond(0.193), 0, 0.0014, { edge: 0 })),
    paint("white", prism("z", diamond(0.1753), 0, 0.0018, { edge: 0, holes: [diamond(0.1718)] }), block([0.215, 0.1, 0.0018], [0, 0, 0.0009], { edge: 0 }), prism("z", flame, 0, 0.0018, { edge: 0 }), block([0.07, 0.005, 0.0018], [0, 0.0605, 0.0009], { edge: 0 }), print(3, 0.041, 0, -0.118, 0.0014)),
    paint("black", ...[1, 2, 0, 3].map((k, i) => print(k, 0.088, (i - 1.5) * 0.0505, 0, 0.0018, 0.23))),
    paint("zinc", ...[45, 135, 225, 315].map((a) => block([0.018, 0.034, 0.005], [0.14, 0, 0.001], { edge: 0.001 }).rotate([0, 0, a]))),
  ];
}
/** Reflective tape, 49 CFR 393.13: 280 mm of red, then 180 mm of white. Answers each length's middle. */
const taped = (from: number, to: number): { red: number[]; white: number[] } => {
  const n = Math.floor((to - from) / 0.46);
  const at = (add: number) => Array.from({ length: n }, (_, i) => from + ((to - from - n * 0.46) / 2) + i * 0.46 + add);
  return { red: at(0.14), white: at(0.37) };
};

/* ---------- Wheels ---------- */

/** A tyre on a cast aluminium wheel about the z axis, its middle at z = 0 and its dished face towards +z. */
function wheel(dish: number): Parts {
  const [r, half] = [TRUCK.tyre, 0.141];
  const tread = 0.11;
  // Tread with four grooves, square shoulders, bulged sides and beads.
  const side = (s: 1 | -1): Outline => ([[r - 0.004, tread - 0.004], [r - 0.012, tread + 0.004], [r - 0.045, half - 0.012], [r - 0.095, half], [r - 0.15, half - 0.008], [r - 0.195, half - 0.03], [0.292, half - 0.034]] as Vec2[]).map(([a, z]): Vec2 => [a, z * s]);
  const crown: Outline = [];
  for (const g of [-0.066, -0.023, 0.023, 0.066]) crown.push([r, g - 0.0065], [r - 0.014, g - 0.0045], [r - 0.014, g + 0.0045], [r, g + 0.0065]);
  const tyre = turn("z", [...side(-1).reverse(), ...crown, ...side(1)], { n: 56 });
  const sipes = around(block([0.03, 0.0035, 0.3], [r, 0, 0], { edge: 0 }).rotate([0, 0, 0]), 48, "z");
  const rim = turn("z", [[0.292, -0.115], [0.302, -0.113], [0.302, -0.1], [0.272, -0.085], [0.262, -0.03], [0.262, 0.03], [0.272, 0.085], [0.302, 0.1], [0.302, 0.113], [0.292, 0.115], [0.262, 0.088], [0.25, 0.03], [0.25, -0.03], [0.262, -0.088]], { n: 56 });
  const disc = cut(turn("z", round([[0.11, dish - 0.012], [0.19, dish - 0.012], [0.235, dish - 0.05], [0.256, dish - 0.055], [0.256, dish - 0.078], [0.225, dish - 0.074], [0.18, dish - 0.036], [0.11, dish - 0.036]], 0.01), { n: 56 }), ...Array.from({ length: 10 }, (_, i) => bore("z", 0.027, -0.3, 0.3, [0.2175 * Math.cos((TAU * i) / 10), 0.2175 * Math.sin((TAU * i) / 10), 0])));
  const hub = turn("z", [[0, dish - 0.05], [0.115, dish - 0.05], [0.115, dish - 0.006], [0.085, dish + 0.01], [0.078, dish + 0.075], [0.06, dish + 0.092], [0, dish + 0.092]], { n: 32 });
  return [paint("rubber", cut(tyre, ...sipes)), paint("aluminium", rim, disc, hub), paint("chrome", ...ring(0.022, 10, 0.143, "z", [0, 0, dish - 0.012], 1, { washer: false, stud: 0.012 }))];
}
/** Wheels: `steer` alone, and `dual` for a pair on one hub, both facing +z. */
const wheels = (m: Model) => {
  m.moving("steer", ...wheel(0.112));
  // The outer wheel's dish faces in, the inner's out, so that their discs meet back to back.
  const [outer, inner] = [wheel(0.11).map((p) => p.rotate([0, 180, 0]).translate([0, 0, 0.17])), wheel(0.11).map((p) => p.translate([0, 0, -0.17]))];
  m.moving("dual", ...outer, ...inner, paint("aluminium", rod("z", 0.085, 0, 0.26, { n: 32 }), rod("z", 0.11, 0.05, 0.1, { n: 32 })), paint("chrome", ...ring(0.022, 10, 0.143, "z", [0, 0, 0.075], 1, { washer: false, stud: 0.014 })), paint("iron", rod("z", 0.2, -0.36, -0.12, { n: 32 })));
};

/* ---------- Tractor ---------- */

export function tractor(): Model {
  const m = new Model("tractor", 0.35);
  const { base, tandem, fifth } = TRUCK;
  const steer: Vec2 = [base, 0.472];
  // Body panels: planes and swells blended together, then opened for wheels, windows and doors.
  const [ca, sa] = [Math.cos(0.572), Math.sin(0.572)];
  const cab = (p: Vec3) => {
    const [x, y] = [p[0], p[1]];
    const z = Math.abs(p[2]);
    const screen = ca * (4.36 - x) + sa * (1.94 - y) - 0.07 * z * z;
    return meet(0.09, y - 1.02, x - 2.62, 2.9 - y - 0.05 * z * z - 0.03 * (4 - x), screen, 4.42 - x, 1.09 - z - 0.075 * Math.max(0, y - 1.9));
  };
  const hood = (p: Vec3) => {
    const [x, y] = [p[0], p[1]];
    const z = Math.abs(p[2]);
    return meet(0.12, 5.5 - x - 0.16 * z * z, x - 4.2, 0.339 * (4.4 - x) + 0.941 * (2.0 - y) - 0.09 * z * z, 0.98 - 0.13 * (x - 4.3) - z - 0.1 * Math.max(0, y - 1.3), y - 0.72);
  };
  const fender = (p: Vec3) => {
    const z = Math.abs(p[2]);
    return meet(0.08, 0.7 - Math.hypot(p[0] - steer[0], (p[1] - steer[1]) * 0.92), z - 0.5, 1.215 - z, p[1] - 0.62);
  };
  const bumper = (p: Vec3) => meet(0.05, 5.66 - p[0] - 0.1 * p[2] ** 2, p[0] - 5.28, 1.2 - Math.abs(p[2]), p[1] - 0.36, 0.74 - p[1]);
  const fairing = (p: Vec3) => meet(0.12, 0.9 - Math.abs(p[2]), p[0] - 2.72, 3.03 - p[1] - 0.16 * (p[0] - 2.72) ** 2 - 0.08 * p[2] ** 2, p[1] - 2.75, 3.75 - p[0]);
  // The headlamps' housing stands between the hood and the fender, and falls back towards the side.
  const housing = (p: Vec3) => {
    const z = Math.abs(p[2]);
    return meet(0.06, 5.47 - p[0] - 0.55 * Math.max(0, z - 0.6) ** 2, p[0] - 4.75, p[1] - 0.8, 1.2 + 0.12 * (5.47 - p[0]) - p[1], z - 0.36, 1.12 - 0.2 * (p[0] - 4.9) - z);
  };
  const cabin = (p: Vec3) => {
    const [x, y] = [p[0], p[1]];
    const z = Math.abs(p[2]);
    return meet(0.07, y - CAB.seat.floor, x - 2.69, 2.84 - y - 0.05 * z * z - 0.03 * (4 - x), ca * (4.36 - x) + sa * (1.94 - y) - 0.07 * z * z - 0.05, 1.03 - z - 0.075 * Math.max(0, y - 1.9), 4.2 - x);
  };
  const join = (a: number, b: number, r: number) => {
    const h = Math.max(0, Math.min(1, 0.5 + (0.5 * (a - b)) / r));
    return a * h + b * (1 - h) + r * h * (1 - h);
  };
  const body = (p: Vec3) => join(join(join(join(cab(p), hood(p), 0.03), fender(p), 0.09), housing(p), 0.05), fairing(p), 0.05);
  const bounds = { min: [2.5, 0.6, -1.3] as Vec3, max: [5.7, 3.15, 1.3] as Vec3 };
  const whole = cast(body, bounds, 0.022);
  const under = cast((p) => body(p) - 0.014, bounds, 0.022);
  // Glass is 6 mm thick and lies 14 mm behind the skin; what stands on the skin follows it, `proud` of it.
  const pane6 = cut(under, cast((p) => body(p) - 0.02, bounds, 0.022));
  const proud = (by: number, ...on: Solid[]) => Manifold.intersection(cut(cast((p) => body(p) + by, bounds, 0.022), under), fuse(on));
  const sideGlass = (z: 1 | -1) => prism("z", round([[2.98, 1.92], [3.94, 1.92], [4.02, 2.0], [3.78, 2.6], [2.98, 2.64]], [0.05, 0.03, 0.05, 0.07, 0.06]), z * 0.6, z * 1.4, { edge: 0 });
  // The windscreen's opening is a band square to the glass.
  const screen = prism("x", round([[-0.93, -0.4], [0.93, -0.4], [0.84, 0.34], [-0.84, 0.34]], 0.09), -0.35, 0.5, { edge: 0 }).rotate([0, 0, (0.572 * 180) / Math.PI]).translate([4.07, 2.38, 0]);
  const rear = prism("x", pane(1.1, 0.42, 0.06, [0, 2.4]), 2.4, 2.9, { edge: 0 });
  const panes = [sideGlass(1), sideGlass(-1), screen, rear];
  const wells = [1, -1].map((s) => rod("z", 0.6, s * 0.55, s * 1.4, { edge: 0, at: [steer[0], steer[1] + 0.02, 0] }));
  const groove = (path: Vec3[]) => sweep(path, 0.007, { n: 6 });
  const doors = [1, -1].flatMap((s) => {
    const z = s * 1.092;
    const line: Vec3[] = [[2.9, 1.14, z], [2.9, 1.88, z], [2.9, 2.68, s * 1.035], [3.8, 2.68, s * 1.035], [4.09, 1.96, z], [4.1, 1.5, z], [3.98, 1.14, z], [2.9, 1.14, z]];
    return [groove(line)];
  });
  // A seam runs across the cowl and down each side where the hood tips forward.
  const seams = cut(block([0.007, 1.4, 2.6], [4.29, 1.5, 0], { edge: 0 }), cast((p) => body(p) - 0.011, bounds, 0.022));
  // Each headlamp: two chromed bowls, a bulb at the focus of each, and a clear lens that carries on the housing's skin.
  const pocket = (s: number, by = 0) => prism("x", pane(0.4 - by, 0.23 - by, 0.055, [s * 0.76, 1.01]), 5.2, 5.7, { edge: 0 });
  const bowl = turn("x", [[0, 0], [0.03, 0.009], [0.055, 0.0302], [0.075, 0.0563], [0.088, 0.0774], [0.092, 0.0774], [0.079, 0.0555], [0.058, 0.0272], [0.032, 0.0045], [0, -0.004]]);
  const beams = [1, -1].flatMap((s) => [0.665, 0.855].map((z): Vec3 => [5.215, 1.01, s * z]));
  const grille = (by: number) => prism("x", round([[-0.5 - by, 0.85 - by], [0.5 + by, 0.85 - by], [0.44 + by, 1.5 + by], [-0.44 - by, 1.5 + by]], 0.07), 5.1, 5.7, { edge: 0 });
  const mouth = grille(0);
  const skinned = cut(paint("cab", whole), paint("cab", ...panes, ...doors, mouth), paint("black", ...wells, seams, cast(cabin, bounds, 0.022), pocket(1), pocket(-1)));
  const inner = cut(whole, cast((p) => body(p) - 0.05, bounds, 0.022));
  const front = Manifold.intersection(paint("black", under), paint("black", mouth));
  m.moving(
    "tractor",
    skinned,
    ...[...panes, pocket(1), pocket(-1)].map((g) => Manifold.intersection(paint("pane", pane6), paint("pane", g))),
    front,
    // Bars across the grille follow the hood's own curve.
    paint("chrome", ...Array.from({ length: 13 }, (_, i) => Manifold.intersection(inner, meet2(mouth, block([0.6, 0.016, 1.2], [5.4, 0.886 + i * 0.048, 0], { edge: 0 })))), proud(0.012, cut(grille(0.028), mouth)), ...beams.map((at) => bowl.translate(at))),
    paint("frame", ...[-0.3, -0.1, 0.1, 0.3].map((z) => Manifold.intersection(inner, meet2(mouth, block([0.3, 0.8, 0.012], [5.28, 1.18, z], { edge: 0 }))))),
    paint("white", ...beams.flatMap(([x, y, z]) => [ball(0.011, [x + 0.026, y, z], 14), rod("x", 0.006, x, x + 0.024, { at: [0, y, z] })])),
    // Turn signals at the corners, a latch each side of the hood, and the wipers at rest across the glass.
    paint("amber", proud(0.006, ...[1, -1].map((s) => block([0.12, 0.13, 0.12], [5.22, 1.01, s * 1.045], { edge: 0 })))),
    paint("rubber", proud(0.016, ...[1, -1].map((s) => block([0.12, 0.035, 0.3], [4.29, 1.4, s * 1.05], { edge: 0 }))), ...[-0.02, -0.78].flatMap((z) => {
      const on = (up: number, side: number, off: number): Vec3 => [4.36 - sa * up + ca * (off - 0.07 * side * side - 0.014), 1.94 + ca * up + sa * (off - 0.07 * side * side - 0.014), side];
      return [sweep([on(-0.035, z, 0.02), on(0.0, z + 0.06, 0.045), on(0.05, z + 0.24, 0.042), on(0.075, z + 0.34, 0.028)], 0.006, { n: 6 }), sweep(Array.from({ length: 9 }, (_, i) => on(0.085 - 0.004 * i, z + 0.06 + 0.07 * i, 0.014)), 0.0075, { n: 6 })];
    })),
    // The bumper: an air slot, a fog lamp at each end, hooks to tow by, and the plate.
    ...(() => {
      const bar = cast(bumper, { min: [5.2, 0.3, -1.3], max: [5.75, 0.8, 1.3] }, 0.014);
      const slot = prism("x", pane(0.8, 0.09, 0.03, [0, 0.45]), 5.5, 5.8, { edge: 0 });
      const wells = [1, -1].flatMap((s) => [rod("x", 0.062, 5.52, 5.8, { at: [0, 0.55, s * 0.86], edge: 0 }), prism("x", pane(0.07, 0.16, 0.02, [s * 0.56, 0.55]), 5.52, 5.8, { edge: 0 })]);
      return [
        cut(paint("chrome", bar), paint("black", slot, ...wells)),
        paint("chrome", ...[1, -1].map((s) => bowl.scale([0.6, 0.6, 0.6]).translate([5.53, 0.55, s * 0.86]))), paint("pane", ...[1, -1].map((s) => rod("x", 0.06, 5.575, 5.581, { at: [0, 0.55, s * 0.86] }))),
        paint("red", ...[1, -1].map((s) => sweep(bend([[5.5, 0.5, s * 0.56], [5.66, 0.5, s * 0.56], [5.66, 0.6, s * 0.56], [5.5, 0.6, s * 0.56]], 0.04), 0.013, { n: 8 }))),
        paint("white", block([0.004, 0.152, 0.305], [5.665, 0.625, 0], { edge: 0.001 })), paint("zinc", ...[-0.09, 0.09].map((z) => face(nut(0.007, { washer: false }), [5.667, 0.685, z], [1, 0, 0]))),
      ];
    })(),
    ...inside(),
    ...chassis(base, tandem, fifth),
    ...dressing(),
  );
  // The steering wheel, about its own middle with its axis up: a padded rim, four spokes and the horn.
  const { r, rim } = CAB.wheel;
  m.moving(
    "wheel",
    paint("black", turn("y", Array.from({ length: 14 }, (_, i): Vec2 => [r + rim * Math.cos((TAU * i) / 14), rim * Math.sin((TAU * i) / 14)])), turn("y", round([[0, -0.05], [0.05, -0.05], [0.075, -0.03], [0.07, -0.004], [0, 0.002]], 0.004)), rod("y", 0.022, -0.16, -0.04)),
    paint("skid", ...[35, 145, 215, 325].map((a) => sweep([[0.05, -0.03, 0], [0.12, -0.022, 0], [r - 0.004, 0, 0]], 0.0095, { n: 8 }).rotate([0, a, 0]))),
  );
  m.marks.cab = [3.4, 2.3, 1.1];
  return m;
}
const meet2 = (a: Solid, b: Solid) => Manifold.intersection(a, b);

/** Inside the cab: two sprung seats, the dash with its gauges, the column, pedals and mats. */
function inside(): Parts {
  const { at, floor } = CAB.seat;
  const w = CAB.wheel;
  const dash = prism("z", round([[3.86, 1.6], [3.8, 1.84], [3.93, 1.985], [4.17, 2.0], [4.19, 1.6]], 0.03), -0.985, 0.985, { edge: 0.02 });
  const lean: Vec3 = [-0.707, 0.707, 0];
  const post: Vec3 = [w.at[0] + Math.sin(w.tilt) * 0.12, w.at[1] - Math.cos(w.tilt) * 0.12, w.at[2]];
  return [
    ...[at[2], -at[2]].flatMap((z) => shift(seat(floor - at[1], true), [at[0], at[1], z])),
    paint("skid", dash, rod("y", 0.045, 0, 0.3).rotate([0, 0, (w.tilt * 180) / Math.PI]).translate([post[0] + Math.sin(w.tilt) * 0.3, post[1] - Math.cos(w.tilt) * 0.3, post[2]])),
    paint("black", block([0.05, 0.2, 0.66], [3.858, 1.905, at[2]], { edge: 0.01 }).translate([-3.858, -1.905, 0]).rotate([0, 0, 45]).translate([3.868, 1.915, 0]), block([0.03, 0.12, 0.2], [3.845, 1.88, 0.02], { edge: 0.006 }), ...[-0.5, 0.5].map((z) => block([0.7, 0.012, 0.5], [3.45, floor + 0.006, z], { edge: 0.004 }))),
    ...[[-0.23, 0.62, 0.03], [-0.12, 0.18, 0.05], [0.0, 0.0, 0.05], [0.11, 0.45, 0.03], [0.19, 0.6, 0.03], [0.26, 0.52, 0.03]].flatMap(([z, shows, r]) => gauge([3.852, 1.933, at[2] + z!], lean, shows!, r!)),
    ...pedal([3.74, floor + 0.13, at[2] + 0.12], [-0.8, 0.6, 0], [3.9, floor + 0.2, at[2] + 0.12]), ...pedal([3.72, floor + 0.15, at[2] - 0.05], [-0.8, 0.6, 0], [3.9, floor + 0.24, at[2] - 0.05]),
  ];
}

function chassis(base: number, tandem: number, fifth: number): Parts {
  const steel: Solid[] = [
    ...[-0.425, 0.425].map((z) => member("C10", [-1.15, 0.92, z], [base + 0.75, 0.92, z], [0, 1, 0])),
    ...[-0.95, 0.0, 1.5, 2.6].map((x) => member("C8", [x, 0.92, -0.42], [x, 0.92, 0.42])),
    // Axles, their housings, and the shafts between.
    ...[tandem / 2, -tandem / 2].flatMap((x) => [rod("z", 0.075, -0.8, 0.8, { at: [x, 0.472, 0] }), ball(0.2, [x, 0.472, 0.03], 28), rod("x", 0.075, x, x + 0.34, { at: [0, 0.5, 0.03] })]),
    rod("x", 0.05, tandem / 2 + 0.3, 3.0, { at: [0, 0.62, 0.02] }), rod("x", 0.045, -tandem / 2 + 0.3, tandem / 2, { at: [0, 0.5, 0.02] }),
    block([0.11, 0.1, 1.7], [base, 0.44, 0], { edge: 0.01 }),
    ...[-1, 1].flatMap((s) => [-tandem / 2, tandem / 2].map((x) => rod("y", 0.13, 0.55, 0.82, { at: [x - 0.24, 0, s * 0.43], edge: 0.02 }))),
    ...[-1, 1].map((s) => sweep(bend([[base - 0.72, 0.72, s * 0.43], [base, 0.52, s * 0.43], [base + 0.72, 0.72, s * 0.43]], 1.2), 0.03, { n: 8 })),
    // Mudguard hangers and flaps.
    ...[-1, 1].map((s) => rod("z", 0.02, s * 0.44, s * 1.2, { at: [-1.22, 1.0, 0] })),
  ];
  // The fifth wheel: a greased plate with a throat for the kingpin, on its two pivots.
  const plate = cut(prism("y", round([[fifth - 0.52, -0.46], [fifth + 0.3, -0.5], [fifth + 0.42, -0.3], [fifth + 0.42, 0.3], [fifth + 0.3, 0.5], [fifth - 0.52, 0.46], [fifth - 0.34, 0.1], [fifth, 0.052], [fifth, -0.052], [fifth - 0.34, -0.1]], 0.04), 1.17, 1.215, { edge: 0.008 }), bore("y", 0.05, 1, 1.3, [fifth, 0, 0]));
  return [
    paint("black", ...steel, block([0.34, 0.12, 1.0], [fifth, 1.09, 0], { edge: 0.01 }), ...[-1, 1].map((s) => block([0.012, 0.62, 0.6], [-1.23, 0.62, s * 0.92])), ...[-1, 1].map((s) => rod("x", 0.14, base - 1.36, base - 0.96, { at: [0, 0.66, s * 0.62] }))),
    paint("iron", plate),
    paint("red", ...[-1, 1].map((s) => block([0.03, 0.09, 0.28], [-1.17, 0.88, s * 0.7]))),
  ];
}
function dressing(): Parts {
  const right = [1, -1];
  return [
    // Fuel tanks with their straps, a step on each, and the battery box behind.
    paint("aluminium", ...right.map((s) => rod("x", 0.31, 2.05, 3.55, { at: [0, 0.74, s * 0.86], edge: 0.03 })), ...right.flatMap((s) => [2.35, 3.25].map((x) => rod("x", 0.318, x - 0.025, x + 0.025, { at: [0, 0.74, s * 0.86] }))), ...right.flatMap((s) => [[0.49, 1.05], [0.87, 1.13]].map(([y, z]) => block([0.66, 0.028, 1.285 - z!], [2.8, y!, (s * (1.285 + z!)) / 2], { edge: 0.004 }))), ...right.flatMap((s) => [2.475, 3.125].map((x) => prism("x", ([[1.24, 0.47], [1.285, 0.47], [1.285, 0.89], [1.24, 0.89]] as Vec2[]).map(([z, y]): Vec2 => [s * z, y]), x - 0.006, x + 0.006, { edge: 0 }))), block([0.75, 0.006, 1.1], [1.75, 1.08, 0])),
    // Exhaust: one stack behind the cab with its guard and a turned end.
    paint("chrome", rod("y", 0.065, 1.55, 3.3, { at: [2.42, 0, 0.92] }), sweep(bend([[2.42, 3.25, 0.92], [2.42, 3.42, 0.92], [2.28, 3.52, 0.98]], 0.1), 0.065), rod("y", 0.115, 1.35, 2.3, { at: [2.42, 0, 0.92] })),
    // Mirrors on their arms, grab rails, marker lamps on the roof.
    paint("black", ...right.flatMap((s) => [block([0.1, 0.4, 0.2], [4.12, 2.2, s * 1.42], { edge: 0.02, round: 0.04 }), sweep(bend([[4.05, 1.88, s * 1.05], [4.14, 1.98, s * 1.35], [4.12, 2.05, s * 1.42]], 0.06), 0.016, { n: 8 }), sweep(bend([[3.98, 2.46, s * 1.02], [4.12, 2.44, s * 1.3], [4.12, 2.36, s * 1.42]], 0.06), 0.012, { n: 8 })])),
    paint("chrome", ...right.map((s) => block([0.004, 0.35, 0.16], [4.068, 2.2, s * 1.42], { edge: 0 })), ...right.map((s) => sweep(bend([[2.72, 1.4, s * 1.09], [2.72, 1.42, s * 1.15], [2.72, 2.4, s * 1.13], [2.72, 2.42, s * 1.05]], 0.03), 0.014, { n: 8 })), ...right.map((s) => block([0.09, 0.025, 0.03], [3.0, 1.66, s * 1.095]))),
    paint("lamp", ...[-0.66, -0.2, 0, 0.2, 0.66].map((z) => block([0.05, 0.03, 0.08], [3.64, 2.915, z], { edge: 0.005 }))),
    // Air and electric lines coil from the cab to the trailer.
    ...(["red", "black", "yellow"] as const).map((c, i) => paint(c, sweep(Array.from({ length: 60 }, (_, k): Vec3 => {
      const t = k / 59;
      const a = t * TAU * 7;
      return [2.6 - 1.15 * t, 1.55 - 0.55 * Math.sin(Math.PI * t) + 0.05 * Math.cos(a), (i - 1) * 0.12 + 0.05 * Math.sin(a)];
    }), 0.009, { n: 6 }))),
  ];
}

/* ---------- Trailer ---------- */

export function trailer(): Model {
  const m = new Model("trailer", 0.3);
  const { pin, axles, coupler } = TRUCK;
  const [rear, nose] = [-1.72, pin + 0.86];
  const [halfWide, halfTall] = [1.215, 0.83];
  // A flattened round, flatter still on top; the belly steps up over the tractor.
  const ringAt = (x: number, k: number, bulge = 0): Vec3[] => Array.from({ length: 72 }, (_, i) => {
    const a = (TAU * i) / 72;
    const [c, s] = [Math.cos(a), Math.sin(a)];
    const n = 2 / 2.7;
    const belly = x > 7.2 ? 0.1 * Math.min(1, (x - 7.2) / 1.4) : 0;
    const y = halfTall * k * Math.sign(s) * Math.abs(s) ** n;
    return [x + bulge, 2.04 + (y < 0 ? y * (1 - belly) : y), halfWide * k * Math.sign(c) * Math.abs(c) ** n];
  });
  const rings: Vec3[][] = [];
  const bulge = (k: number) => 0.2 * Math.sqrt(1 - k * k);
  for (const k of [0.2, 0.5, 0.75, 0.9, 0.97]) rings.push(ringAt(rear, k, -bulge(k)));
  // What hangs on the shell stands between two rings, never over one: a corner in its shade would smear that along the tank.
  const marked = [[rear + 0.35, 0.1], [4.0, 0.1], [6.2, 0.26], [nose - 0.35, 0.1]] as const;
  const spans = [...Array.from({ length: 27 }, (_, i) => rear + ((nose - rear) * i) / 26).filter((x) => marked.every(([at, half]) => Math.abs(x - at) > half)), ...marked.flatMap(([at, half]) => [at - half, at + half])].sort((a, b) => a - b);
  for (const x of spans) rings.push(ringAt(x, 1));
  for (const k of [0.97, 0.9, 0.75, 0.5, 0.2]) rings.push(ringAt(nose, k, bulge(k)));
  const shell = skin(rings);
  // Bands where the bulkheads between compartments are welded in, and the rolled edge at each end.
  const band = (x: number, w = 0.03) => skin([ringAt(x - w, 0.99), ringAt(x - w, 1.006), ringAt(x + w, 1.006), ringAt(x + w, 0.99)]);
  const divides = [pin - 3.3, pin - 6.4, pin - 7.9];
  const seams = [rear + 0.02, nose - 0.02, ...divides].map((x) => band(x));
  // Overturn rails along the top guard the lids; each compartment has one, on a flanged neck.
  const rails = [-1, 1].map((s) => prism("x", round([[s * 0.42, 2.82], [s * 0.52, 2.8], [s * 0.49, 2.98], [s * 0.44, 2.98]].sort((a, b) => a[1]! - b[1]!) as Outline, 0), rear + 0.5, nose - 0.5, { edge: 0 }));
  const coaming = [rear + 0.5, nose - 0.5].map((x) => block([0.03, 0.16, 0.98], [x, 2.9, 0]));
  const lids = [pin - 1.35, pin - 5.25, pin - 7.55, pin - 10.45].flatMap((x) => [rod("y", 0.27, 2.82, 2.9, { at: [x, 0, 0] }), rod("y", 0.232, 2.9, 2.925, { at: [x, 0, 0] }), rod("y", 0.12, 2.92, 2.95, { at: [x + 0.06, 0, 0] }), sweep(bend([[x - 0.09, 2.94, 0], [x - 0.09, 2.985, 0], [x + 0.2, 2.985, 0], [x + 0.2, 2.93, 0]], 0.02), 0.011, { n: 8 }), rod("y", 0.05, 2.84, 2.97, { at: [x - 0.42, 0, 0.12] })]);
  const hatches = [pin - 1.35, pin - 5.25, pin - 7.55, pin - 10.45];
  // Vapor pushed out by the gasoline leaves each compartment through a line along the top, then down to its own coupler.
  const fall = 4.3;
  const drop = ringAt(fall, 1).slice(0, 72).map(([x, y, z]): Vec3 => [x, 2.04 + (y - 2.04) * 1.05, z * 1.035]);
  const way: Vec3[] = [[fall, 2.935, 0.3], ...drop.slice(0, 14).reverse().filter((v) => v[2] > 0.42), ...drop.slice(60, 72).reverse()];
  const vapor = [sweep([[hatches[3]! - 0.42, 2.935, 0.3], [hatches[0]! - 0.42, 2.935, 0.3]], 0.038, { n: 14 }), ...hatches.map((x) => rod("z", 0.03, 0.12, 0.3, { at: [x - 0.42, 2.935, 0] })), sweep(way, 0.036, { n: 14 }), sweep(bend([way.at(-1)!, [fall, 0.88, way.at(-1)![2]], [fall, 0.88, 1.04]], 0.07), 0.036, { n: 14 })];
  const strip = skin(spans.map((x) => ringAt(x, 1.0028)));
  const tape = taped(rear + 0.25, nose - 0.25);
  const lay = (at: readonly number[], w: number) => [1, -1].map((s) => meet2(strip, fuse(at.map((x) => block([w, 0.05, 0.8], [x, 1.56, s * 1.2], { edge: 0 })))));
  const bar = taped(-1.14, 1.14);
  const cabinet = [block([1.62, 0.5, 0.3], [ADAPTERS.x[1]! - 0.15, 0.86, 0.9], { edge: 0.006 })];
  const [ax, ay, az] = [ADAPTERS.x, ADAPTERS.y, ADAPTERS.z];
  const couplers = ax.map((x) => fuse(rod("z", 0.07, az - 0.12, az - 0.02, { at: [x, ay, 0] }), rod("z", 0.058, az - 0.04, az, { at: [x, ay, 0] })));
  // Each compartment drains through its own four-inch pipe to its adapter.
  const drains = [pin - 1.5, pin - 5.1, pin - 7.5, pin - 9.8].map((x, i) => pipe([[x, 1.28, 0.1 * i - 0.1], [x, 1.02 + i * 0.012, 0.1 * i - 0.1], [ax[i]!, 1.02 + i * 0.012, 0.1 * i - 0.1], [ax[i]!, ay, 0.4], [ax[i]!, ay, az - 0.1]], 4, { radius: 0.15 }));
  // Running gear: sub-frame, axles, springs, guards over the tyres.
  const frame = [
    ...[-0.5, 0.5].map((z) => member("C10", [rear + 0.15, 1.1, z], [3.4, 1.1, z])), ...[-1.6, -0.62, 0.62, 2.0, 3.3].map((x) => member("C8", [x, 1.1, -0.5], [x, 1.1, 0.5])),
    ...[-0.5, 0.5].map((z) => member("C10", [pin - 1.7, 1.36, z], [nose - 0.1, 1.36, z])), block([1.7, 0.012, 1.1], [pin + 0.0, coupler + 0.006, 0]), rod("y", 0.0445, coupler - 0.075, coupler, { at: [pin, 0, 0] }), rod("y", 0.057, coupler - 0.09, coupler - 0.072, { at: [pin, 0, 0] }),
    ...[-axles / 2, axles / 2].flatMap((x) => [rod("z", 0.064, -0.8, 0.8, { at: [x, 0.472, 0] }), ...[-1, 1].flatMap((s) => [rod("y", 0.12, 0.62, 0.98, { at: [x - 0.3, 0, s * 0.5], edge: 0.02 }), block([0.75, 0.05, 0.08], [x + 0.06, 0.56, s * 0.5])])]),
    // Legs to stand on when the tractor is away, and the bar across the back that stops a car.
    ...[-1, 1].flatMap((s) => [block([0.13, 0.72, 0.13], [pin - 2.3, 0.98, s * 0.55]), block([0.1, 0.28, 0.1], [pin - 2.3, 0.5, s * 0.55]), block([0.28, 0.03, 0.25], [pin - 2.3, 0.35, s * 0.55])]), rod("z", 0.022, -0.6, 0.75, { at: [pin - 2.3, 0.85, 0] }),
    block([0.1, 0.12, 2.3], [rear - 0.1, 0.52, 0]), ...[-0.55, 0.55].map((z) => block([0.09, 0.6, 0.09], [rear - 0.08, 0.8, z])),
  ];
  const guard = (s: 1 | -1) => cut(prism("z", round([[-1.28, 0.62], [-1.24, 1.02], [-0.98, 1.16], [0.98, 1.16], [1.24, 1.02], [1.28, 0.62], [1.25, 0.62], [1.21, 0.99], [0.96, 1.13], [-0.96, 1.13], [-1.21, 0.99], [-1.25, 0.62]], 0.03), s * 0.62, s * 1.24, { edge: 0 }));
  const steps = [0.7, 1.0, 1.3, 1.6, 1.9, 2.2, 2.5].map((y) => rod("z", 0.012, 0.38, 0.78, { at: [rear - 0.27, y, 0] }));
  const climb = [0.38, 0.78].map((z) => sweep(bend([[rear - 0.12, 0.62, z], [rear - 0.27, 0.66, z], [rear - 0.27, 2.78, z], [rear + 0.2, 3.12, z], [rear + 0.62, 2.9, z]], 0.12), 0.016, { n: 8 }));
  const lights = [-1, 1].flatMap((s) => [0.62, 0.78, 0.94].map((z) => rod("x", 0.05, rear - 0.176, rear - 0.15, { at: [0, 0.78, s * z], edge: 0.006 })));
  const box = fuse([-1, 1].flatMap((s) => [block([0.03, 0.16, 0.56], [rear - 0.135, 0.78, s * 0.78], { edge: 0.004 }), ...[0.62, 0.78, 0.94].map((z) => rod("x", 0.06, rear - 0.165, rear - 0.14, { at: [0, 0.78, s * z], edge: 0.004 }))]), block([0.04, 0.05, 1.7], [rear - 0.1, 0.84, 0]));
  const markers = (at: readonly number[]) => at.flatMap((x) => [-1, 1].map((s) => block([0.13, 0.045, 0.03], [0, 0, 0], { edge: 0.006 }).rotate([s * 28, 0, 0]).translate([x, 1.44, s * 0.998])));
  const tubes = [rod("x", 0.095, 1.4, 7.4, { at: [0, 0.98, -0.86] }), rod("x", 0.095, 1.4, 7.4, { at: [0, 0.78, -0.86] })];
  m.moving(
    "trailer",
    paint("polished", shell), paint("polished", ...seams), paint("aluminium", ...rails, ...coaming, ...lids, ...tubes, guard(1), guard(-1), ...climb, ...steps, ...cabinet.map((c) => cut(c, block([1.5, 0.4, 0.4], [ADAPTERS.x[1]! - 0.15, 0.86, 1.06], { edge: 0 })))),
    paint("chrome", ...couplers), paint("aluminium", ...drains), paint("black", ...frame, box, ...[-1, 1].map((s) => block([0.012, 0.55, 0.6], [-1.34, 0.62, s * 0.92]))), paint("tailLens", ...lights, ...markers([marked[0][0]])), paint("amber", ...markers([marked[1][0], marked[3][0]])),
    paint("aluminium", ...vapor), paint("chrome", rod("z", 0.05, 1.03, 1.1, { at: [fall, 0.88, 0] })), paint("black", rod("z", 0.058, 1.09, 1.125, { at: [fall, 0.88, 0], edge: 0.004 }), sweep(bend([[pin - 2.3, 0.95, 0.6], [pin - 2.3, 0.95, 0.86], [pin - 2.3, 0.72, 0.86], [pin - 2.3, 0.72, 0.98]], 0.02), 0.012, { n: 8 })),
    paint("zinc", ...hatches.flatMap((x) => ring(0.0127, 16, 0.251, "y", [x, 2.9, 0], 1, { washer: false }))),
    paint("red", ...lay(tape.red, 0.28), ...bar.red.map((z) => block([0.003, 0.05, 0.28], [rear - 0.151, 0.52, z], { edge: 0 }))),
    paint("white", ...lay(tape.white, 0.18), ...bar.white.map((z) => block([0.003, 0.05, 0.18], [rear - 0.151, 0.52, z], { edge: 0 })), block([0.004, 0.152, 0.305], [rear - 0.122, 0.74, 0], { edge: 0.001 })),
    ...shift(placard(), [6.2, 2.04, halfWide + 0.02]), ...shift(spin(placard(), 180), [6.2, 2.04, -halfWide - 0.02]), ...shift(spin(placard(), -90), [rear - 0.206, 2.04, -0.36]), ...shift(spin(placard(), 90), [nose + 0.206, 2.04, -0.3]),
  );
  // The shell's shade is fine round the placards and the lamps, which stand a little off it.
  m.fine = (piece, x, y, z) => {
    if (piece !== "trailer") return undefined;
    if (Math.abs(z) > 1.1 && Math.hypot(x - 6.2, y - 2.04) < 0.42) return 0.03;
    if (x < rear - 0.1 && Math.hypot(y - 2.04, z + 0.36) < 0.42) return 0.03;
    return Math.abs(z) > 0.7 && Math.abs(y - 1.44) < 0.12 && marked.some(([at]) => at !== 6.2 && Math.abs(x - at) < 0.2) ? 0.03 : undefined;
  };
  m.marks.hatch = [pin - 5.25, 3.0, 0];
  wheels(m);
  return m;
}

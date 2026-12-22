/**
 * The gas engine: an inline eight to the published figures of a Caterpillar G3608 A4, with its front four cylinders
 * laid open the way a display engine is.
 *
 * x runs along the crankshaft from cylinder 1 (at 0) to the flywheel, y up from the crankshaft's centre, +z towards the
 * side that is cut open. The camshaft is on the far side.
 *
 * Published: bore and stroke 300 mm, rod 600 mm between centres, compression 9.2 (Gas Engine Basics LEKQ9085; Application
 * and Installation Guide for the diesel 3608), 5,070 x 2,189 x 2,951 mm overall and 255 ring-gear teeth (LEHW21988).
 * Two inlet and two exhaust valves a cylinder, a sectional camshaft with roller lifters, pushrods, rockers and bridges,
 * a rear gear train and a bolted counterweight on every web (3600 guides). Wall thicknesses, valve sizes and everything
 * else a buyer never sees are engineering estimates.
 */
import {
  add, around, at, ball, bend, blend, block, bore, cast, coil, cut, deg, disc, face, fuse, limb, meet, Model, nut, paint, pane, prism, ring, rod, round, section, sub, sweep, turn, unit,
  type Outline, type Solid, type Vec3,
} from "./shop";
import { CAM, COUNT, DECK, LIFTER, LOBES, PITCH, PIVOT, REAR, ROCKER, ROD, SPRING, THROW, VALVE } from "./engine-plan";
import type { Works } from "./works";

const BORE = 0.15; // radius
/** Where the engine is cut: everything nearer than z = 0 ahead of the wall between cylinders 4 and 5. */
const OPEN_TO = 3.5 * PITCH;

const X = Array.from({ length: COUNT }, (_, i) => i * PITCH);
const MAINS = Array.from({ length: COUNT + 1 }, (_, i) => (i - 0.5) * PITCH);
const mirror = (o: Outline): Outline => [...o, ...o.map(([z, y]): [number, number] => [-z, y]).reverse()];

/** Everything the section takes away, a little proud of the plane it is cut on. */
const opening = block([3, 4, 2], [OPEN_TO - 1.5, 1.38, 1], { edge: 0 });

/* ---------- Standing parts ---------- */

function crankcase(): Solid {
  const [from, to] = [-0.3, REAR.wall];
  // Outside: a deep skirt, waisted below the jackets, with the camshaft's gallery cast on the far side.
  const skin: Outline = round(
    [[0.27, DECK], [0.27, 0.5], [0.47, 0.27], [0.47, -0.3], [0.54, -0.3], [0.54, -0.36], [-0.54, -0.36], [-0.54, -0.3], [-0.47, -0.3], [-0.47, 0.27], [-0.63, 0.56], [-0.63, 0.92], [-0.27, 0.92], [-0.27, DECK]],
    [0.012, 0.06, 0.05, 0.03, 0.008, 0.008, 0.008, 0.008, 0.03, 0.05, 0.05, 0.03, 0.03, 0.012],
  );
  const shell = prism("x", skin, from, to, { edge: 0.006 });
  // Ribs between the doors, and a boss on every bulkhead's cross bolt.
  const ribs = MAINS.slice(1, -1).flatMap((x) => [0.476, -0.476].map((z) => block([0.05, 0.5, 0.024], [x, -0.02, z], { edge: 0.006, up: "z", round: 0.012 })));
  const frames = X.flatMap((x) => [0.474, -0.474].map((z) => prism("z", pane(0.37, 0.4, 0.05, [x, -0.03]), z - 0.014, z + 0.014, { edge: 0.004 })));
  const lands = X.map((x) => prism("z", pane(0.4, 0.28, 0.04, [x, 0.735]), -0.642, -0.6, { edge: 0.004 }));
  const outside = paint("enamel", shell, ribs, frames, lands);

  const bay: Outline = round(mirror([[0.225, 0.4], [0.435, 0.235], [0.435, -0.5]]), [0.03, 0.05, 0, 0, 0.05, 0.03]);
  const rooms = X.flatMap((x) => [
    prism("x", bay, x - 0.172, x + 0.172, { edge: 0 }),
    // Water stands between the liner and the block from the lower deck to the top one.
    turn("y", [[0, 0.475], [0.2, 0.475], [0.214, 0.49], [0.214, 0.87], [0.2, 0.885], [0, 0.885]]).translate([x, 0, 0]),
    // The camshaft's gallery, one room for each segment.
    prism("x", round([[-0.29, 0.585], [-0.605, 0.585], [-0.605, 0.872], [-0.29, 0.872]], 0.03), x - 0.195, x + 0.195, { edge: 0 }),
  ]);
  const inside = paint("iron", rooms);

  const machined = paint(
    "steel",
    X.flatMap((x) => [
      bore("y", 0.1755, 0.38, 0.99, [x, 0, 0]),
      bore("y", 0.2005, 0.944, 0.99, [x, 0, 0]),
      ...Object.values(LOBES).map((dx) => bore("y", 0.0365, 0.86, 0.93, [x + dx, 0, CAM[1]])),
    ]),
    bore("x", 0.126, -0.4, 3.6),
    bore("x", 0.052, -0.4, 3.6, [0, ...CAM]),
  );
  const doors = paint("enamel", X.flatMap((x) => [prism("z", pane(0.3, 0.33, 0.04, [x, -0.03]), 0.42, 0.52, { edge: 0 }), prism("z", pane(0.3, 0.33, 0.04, [x, -0.03]), -0.52, -0.42, { edge: 0 }), prism("z", pane(0.33, 0.21, 0.03, [x, 0.735]), -0.7, -0.59, { edge: 0 })]));
  // Each main cap drops out downwards, so its seat is a slot.
  const seats = paint("steel", MAINS.map((x) => block([0.14, 0.6, 0.41], [x, -0.3, 0], { edge: 0 })));
  return cut(outside, inside, machined, doors, seats);
}

/** Main bearing caps with their studs, and the shells the shaft runs in. */
function mains(): Solid[] {
  const out: Solid[] = [];
  for (const x of MAINS) {
    const cap = prism("x", round([[-0.204, -0.001], [-0.204, -0.13], [-0.13, -0.225], [0.13, -0.225], [0.204, -0.13], [0.204, -0.001]], [0.002, 0.02, 0.03, 0.03, 0.02, 0.002]), x - 0.05, x + 0.05, { edge: 0.004 });
    out.push(cut(paint("forged", cap), paint("steel", bore("x", 0.126, x - 0.1, x + 0.1))));
    out.push(paint("bronze", rod("x", 0.1255, x - 0.056, x + 0.056, { inner: 0.1128, edge: 0.001 })));
    out.push(paint("steel", [-0.165, 0.165].map((z) => nut(0.036, { stud: 0.012 }).rotate([180, 0, 0]).translate([x, -0.15, z]))));
  }
  return out;
}

function liners(): Solid[] {
  return X.flatMap((x) =>
    [
      cut(
        paint("forged", turn("y", [
          [0.15, 0.366], [0.1745, 0.366], [0.1745, 0.47], [0.171, 0.478], [0.171, 0.88], [0.1745, 0.888], [0.1745, 0.944], [0.1995, 0.945], [0.1995, 0.9715], [0.152, 0.9715], [0.1502, 0.969],
        ])),
        // Grooves for the seals that keep water out of the crankcase.
        paint("steel", [0.4, 0.42, 0.44].map((y) => rod("y", 0.18, y, y + 0.007, { inner: 0.1705, edge: 0 }))),
        paint("steel", bore("y", BORE + 0.000_2, 0.3, 1)),
      ),
      paint("rubber", [0.4, 0.42, 0.44].map((y) => rod("y", 0.1753, y + 0.0005, y + 0.0065, { inner: 0.1706, edge: 0.001 }))),
    ].map((s) => s.translate([x, 0, 0])),
  );
}

/** One cylinder head, standing on the deck with its cylinder at the origin. */
function head(): Solid {
  const [low, high] = [DECK, 1.272];
  const body = fuse(
    prism("y", pane(0.424, 0.5, 0.05, [0, -0.01]), low, high, { edge: 0.004 }),
    // The seat of the rocker gear reaches back over the pushrods.
    prism("y", pane(0.4, 0.62, 0.04, [0, -0.13]), 1.222, high + 0.006, { edge: 0.004 }),
    // Port faces.
    prism("z", pane(0.17, 0.16, 0.025, [VALVE, 1.13]), -0.292, -0.2, { edge: 0.004 }),
    prism("z", pane(0.17, 0.16, 0.025, [-VALVE, 1.13]), 0.2, 0.262, { edge: 0.004 }),
  );
  const throat = (x: number, z: number, way: 1 | -1) =>
    fuse(
      sweep(bend([[x, 1.13, way * 0.4], [x, 1.13, z], [x, 0.96, z]], 0.055, 10), 0.041),
      turn("y", [[0, 0.966], [0.049, 0.966], [0.049, 0.973], [0.041, 0.985], [0.041, 0.99], [0, 0.99]]).translate([x, 0, z]),
    );
  const ports = fuse(throat(VALVE, -VALVE, -1), throat(VALVE, VALVE, -1), throat(-VALVE, VALVE, 1), throat(-VALVE, -VALVE, 1));
  // Water rooms over the fire deck and round the ports, no nearer than 14 mm to a port, a guide or the igniter.
  const post = (x: number, z: number, r: number) => rod("y", r, 0.9, 1.4, { edge: 0, at: [x, 0, z] });
  const keep = fuse(
    ...[[VALVE, -VALVE, -1], [VALVE, VALVE, -1], [-VALVE, VALVE, 1], [-VALVE, -VALVE, 1]].map(([x, z, way]) => sweep(bend([[x!, 1.13, way! * 0.4], [x!, 1.13, z!], [x!, 0.96, z!]], 0.055, 10), 0.055)),
    post(0, 0, 0.044),
    ...[-VALVE, VALVE].flatMap((x) => [-VALVE, VALVE].map((z) => post(x, z, 0.03))),
    ...[[-0.18, -0.2], [0.18, -0.2], [-0.18, 0.18], [0.18, 0.18]].map(([x, z]) => post(x!, z!, 0.032)),
  );
  const water = cut(
    fuse(
      prism("y", pane(0.33, 0.38, 0.04), 0.996, 1.06, { edge: 0.008 }),
      prism("y", pane(0.36, 0.41, 0.05), 1.075, 1.235, { edge: 0.012 }),
    ),
    keep,
  );
  const drilled = fuse(
    ...[-VALVE, VALVE].flatMap((x) => [-VALVE, VALVE].map((z) => bore("y", 0.019, 1.1, 1.3, [x, 0, z]))),
    // The igniter's well and the prechamber under it.
    turn("y", [[0, 1.0], [0.016, 1.0], [0.022, 1.02], [0.022, 1.05], [0.027, 1.07], [0.027, 1.3], [0, 1.3]]),
    ...Object.values(LOBES).map((x) => bore("y", 0.02, 1.15, 1.35, [x, 0, -0.36])),
    ...[0, 60, 120, 180, 240, 300].map((a) => sweep([[0, 1.006, 0], [0.034 * Math.cos(deg(a)), 0.962, 0.034 * Math.sin(deg(a))]], 0.0032, { n: 8 })),
  );
  return cut(paint("enamel", body), paint("iron", ports), paint("iron", water), paint("steel", drilled));
}
/** What is fitted in a head: seats, guides, the igniter, and the studs that hold it down. */
function fittings(): Solid[] {
  const seat = turn("y", [[0.0425, 0.9715], [0.0525, 0.9715], [0.0525, 0.986], [0.0415, 0.986], [0.0415, 0.9805]]);
  const guide = turn("y", [[0.0112, 1.12], [0.0185, 1.125], [0.0185, 1.262], [0.024, 1.264], [0.024, 1.274], [0.0175, 1.3], [0.0112, 1.3]]);
  const spots: Vec3[] = [-VALVE, VALVE].flatMap((x) => [-VALVE, VALVE].map((z): Vec3 => [x, 0, z]));
  return [
    paint("steel", at(seat, spots)),
    paint("bronze", at(guide, spots)),
    // Prechamber cup with its nozzles, the spark plug over it, and the extension that carries the coil's lead up.
    cut(paint("steel", turn("y", [[0, 0.962], [0.012, 0.963], [0.0175, 0.972], [0.0215, 1.02], [0.0215, 1.05], [0.0265, 1.07], [0.0265, 1.09], [0.012, 1.09], [0.012, 1.0], [0.008, 0.978], [0, 0.976]]))),
    paint("white", turn("y", [[0, 1.085], [0.011, 1.085], [0.011, 1.15], [0.007, 1.16], [0.007, 1.19], [0, 1.19]])),
    paint("black", rod("y", 0.02, 1.18, 1.34, { edge: 0.003 }), rod("y", 0.028, 1.335, 1.39, { edge: 0.005 })),
    paint("steel", [[-0.18, -0.2], [0.18, -0.2], [-0.18, 0.18], [0.18, 0.18]].map(([x, z]) => nut(0.034, { stud: 0.014 }).translate([x!, 1.278, z!]))),
  ];
}
/** The stand and shaft the rockers turn on. */
function rockerStand(): Solid {
  const [y, z] = PIVOT;
  const leg = (x: number) => prism("x", round([[z - 0.045, 1.278], [z + 0.045, 1.278], [z + 0.026, y], [z + 0.02, y + 0.022], [z - 0.02, y + 0.022], [z - 0.026, y]], [0.004, 0.004, 0.01, 0.018, 0.018, 0.01]), x - 0.016, x + 0.016);
  return fuse(
    paint("iron", [-0.135, 0, 0.135].map(leg), prism("y", pane(0.32, 0.1, 0.01, [0, z]), 1.276, 1.3)),
    paint("steel", rod("x", 0.021, -0.158, 0.158, { at: [0, y, z] })),
    paint("zinc", [-0.135, 0, 0.135].map((x) => nut(0.014).translate([x, y + 0.02, z]))),
  );
}
/** The cover over the rocker gear of a cylinder that is still closed. */
function cover(): Solid {
  const plan = pane(0.4, 0.62, 0.05, [0, -0.13]);
  return fuse(
    paint("enamel", prism("y", plan, 1.279, 1.3), prism("y", pane(0.378, 0.598, 0.05, [0, -0.13]), 1.29, 1.565, { edge: 0.03 }), ...[-0.1, 0.1].map((x) => prism("y", pane(0.022, 0.5, 0.01, [x, -0.13]), 1.55, 1.575))),
    paint("zinc", [[-0.183, 0.14], [0.183, 0.14], [-0.183, -0.4], [0.183, -0.4], [-0.183, -0.13], [0.183, -0.13]].map(([x, z]) => nut(0.012).translate([x!, 1.3, z!]))),
  );
}

function pan(): Solid[] {
  const skin: Outline = round([[0.53, -0.361], [0.53, -0.385], [0.43, -0.385], [0.33, -0.74], [-0.33, -0.74], [-0.43, -0.385], [-0.53, -0.385], [-0.53, -0.361]], [0.004, 0.004, 0.02, 0.06, 0.06, 0.02, 0.004, 0.004]);
  const room: Outline = round([[0.42, -0.35], [0.42, -0.39], [0.322, -0.732], [-0.322, -0.732], [-0.42, -0.39], [-0.42, -0.35]], [0, 0.02, 0.055, 0.055, 0.02, 0]);
  return [
    cut(paint("enamel", prism("x", skin, -0.3, REAR.wall, { edge: 0.004 })), paint("iron", prism("x", room, -0.29, REAR.wall - 0.01, { edge: 0 }))),
    // Oil to its running level.
    paint("oil", prism("x", round([[0.3235, -0.62], [0.2945, -0.725], [-0.2945, -0.725], [-0.3235, -0.62]].map(([z, y]) => [z! * 1.075, y!] as [number, number]), [0, 0.04, 0.04, 0]), -0.289, REAR.wall - 0.011, { edge: 0 })),
    paint("zinc", MAINS.flatMap((x) => [0.09, 0.225, 0.36].flatMap((dx) => [0.505, -0.505].map((z) => [x + dx, z] as const))).filter(([x]) => x < REAR.wall - 0.02).map(([x, z]) => nut(0.016).translate([x, -0.299, z]))),
  ];
}

/** Doors over the crankcase and the camshaft. The camshaft's are off at cylinders 5 and 6, to see it turn. */
function doors(): Solid[] {
  const studs = (x: number, y: number, w: number, h: number, z: number, d: number) =>
    [[-1, -1], [0, -1], [1, -1], [-1, 1], [0, 1], [1, 1], [-1, 0], [1, 0]].map(([a, b]) => face(nut(d), [x + (a! * w) / 2, y + (b! * h) / 2, z], [0, 0, Math.sign(z)]));
  const out: Solid[] = [];
  X.forEach((x, i) => {
    for (const z of [0.488, -0.488]) {
      const s = Math.sign(z);
      out.push(paint("enamel", prism("z", pane(0.355, 0.385, 0.045, [x, -0.03]), z, z + s * 0.014, { edge: 0.003 }), prism("z", pane(0.25, 0.27, 0.05, [x, -0.03]), z, z + s * 0.026, { edge: 0.01 })));
      out.push(paint("zinc", studs(x, -0.03, 0.322, 0.352, z + s * 0.014, 0.012)));
      // Every other door carries a relief valve, against a crankcase explosion.
      if (i % 2 && z > 0) out.push(paint("aluminium", turn("z", [[0, 0], [0.085, 0], [0.085, 0.03], [0.1, 0.034], [0.1, 0.05], [0.03, 0.062], [0, 0.062]]).translate([x, -0.03, z + 0.024])));
    }
    if (i === 4 || i === 5) return;
    out.push(paint("enamel", prism("z", pane(0.385, 0.265, 0.035, [x, 0.735]), -0.656, -0.642, { edge: 0.003 })));
    out.push(paint("zinc", studs(x, 0.735, 0.355, 0.235, -0.656, 0.01)));
  });
  return out;
}

/** Exhaust and inlet passages along the engine, with a branch to every head. */
function manifolds(): Solid[] {
  const out: Solid[] = [];
  const [ey, ez] = [1.33, 0.5];
  // Exhaust: one casting a cylinder, joined by bellows so that it can grow as it heats.
  X.forEach((x, i) => {
    if (i < 4) return;
    const px = x - VALVE;
    const shape = (p: Vec3) => blend(limb(p, [px, 1.13, 0.24], [px, 1.2, 0.36], 0.068, 0.072), blend(limb(p, [px, 1.2, 0.36], [px + 0.02, ey, ez], 0.072, 0.09), limb(p, [x - 0.17, ey, ez], [x + 0.13, ey, ez], 0.1), 0.06), 0.05);
    out.push(cut(paint("hot", cast(shape, { min: [x - 0.32, 0.98, 0.14], max: [x + 0.28, 1.48, 0.66] }, 0.013)), paint("hot", block([1, 1, 0.3], [px, 1.1, 0.114], { edge: 0 }), block([0.3, 1, 1], [x - 0.34, 1.3, 0.4], { edge: 0 }), block([0.3, 1, 1], [x + 0.3, 1.3, 0.4], { edge: 0 }))));
    out.push(paint("hot", prism("z", pane(0.17, 0.16, 0.025, [px, 1.13]), 0.264, 0.286, { edge: 0.003 })));
    out.push(paint("zinc", [[-0.066, -0.062], [0.066, -0.062], [-0.066, 0.062], [0.066, 0.062]].map(([a, b]) => face(nut(0.014), [px + a!, 1.13 + b!, 0.286], [0, 0, 1]))));
    const folds: Outline = [[0.085, x + 0.15]];
    for (let k = 0; k < 9; k++) folds.push([0.112, x + 0.162 + k * 0.0135], [0.094, x + 0.169 + k * 0.0135]);
    folds.push([0.085, x + 0.28]);
    if (i < 7) out.push(paint("lagging", turn("x", folds).translate([0, ey, ez])));
    out.push(paint("hot", rod("x", 0.135, x + 0.128, x + 0.15, { edge: 0.003, at: [0, ey, ez] }), i > 4 ? rod("x", 0.135, x - 0.19, x - 0.168, { edge: 0.003, at: [0, ey, ez] }) : rod("x", 0.12, x - 0.215, x - 0.188, { edge: 0.01, at: [0, ey, ez] })));
  });
  // Inlet: a plenum down the camshaft side, over the gallery.
  const [iy, iz] = [1.13, -0.56];
  out.push(paint("enamel", prism("x", round([[iz - 0.13, iy - 0.13], [iz + 0.13, iy - 0.13], [iz + 0.13, iy + 0.13], [iz - 0.13, iy + 0.13]], 0.05), -0.24, 3.38, { edge: 0.03 }), X.map((x) => block([0.03, 0.27, 0.27], [x + 0.225, iy, iz], { edge: 0.006 }))));
  X.forEach((x) => {
    const px = x + VALVE;
    out.push(paint("enamel", rod("z", 0.062, iz + 0.12, -0.31, { at: [px, iy, 0], edge: 0.002 }), prism("z", pane(0.17, 0.16, 0.025, [px, iy]), -0.312, -0.294, { edge: 0.003 }), rod("z", 0.085, iz + 0.12, iz + 0.145, { at: [px, iy, 0] })));
    out.push(paint("zinc", [[-0.066, -0.062], [0.066, -0.062], [-0.066, 0.062], [0.066, 0.062]].map(([a, b]) => face(nut(0.014), [px + a!, iy + b!, -0.312], [0, 0, -1]))));
  });
  // Fuel gas in a yellow line below it, with a branch and a shut-off to every head.
  const gas: Vec3 = [0, 0.985, -0.7];
  out.push(paint("yellow", rod("x", 0.03, -0.3, 3.36, { at: gas }), X.map((x) => sweep(bend([[x + 0.16, gas[1], gas[2]], [x + 0.16, 1.33, gas[2]], [x + 0.16, 1.33, -0.46]], 0.05), 0.0135))));
  out.push(paint("steel", X.map((x) => fuse(ball(0.026, [x + 0.16, 1.15, gas[2]]), rod("x", 0.012, x + 0.16, x + 0.205, { at: [0, 1.15, gas[2]] })))));
  return out;
}

/**
 * The turbocharger and what it feeds: exhaust in from the manifold and up to the stack, air in through the mouth, then
 * down through the aftercooler it stands on and into the plenum.
 */
function turbo(): Solid[] {
  const c: Vec3 = [3.62, 1.8, 0.12];
  /** A volute: a passage that grows as it winds round the wheel, then leaves at a tangent when it faces `end` degrees. */
  const scroll = (centre: Vec3, r0: number, r1: number, tube0: number, tube1: number, end: number, out: number) => {
    const path: [Vec3, number][] = Array.from({ length: 31 }, (_, i) => {
      const t = i / 30;
      const a = deg(end - 300 * (1 - t));
      const r = r0 + (r1 - r0) * t;
      return [add(centre, [0, r * Math.sin(a), r * Math.cos(a)]), tube0 + (tube1 - tube0) * t];
    });
    const last = path[path.length - 1]![0];
    const tip = add(last, [0, out * Math.cos(deg(end)), -out * Math.sin(deg(end))]);
    const inside = (p: Vec3) => {
      let d = -1;
      for (let i = 0; i < path.length - 1; i++) d = Math.max(d, limb(p, path[i]![0], path[i + 1]![0], path[i]![1], path[i + 1]![1]));
      return blend(d, limb(p, last, tip, tube1, tube1 * 1.04), 0.03);
    };
    return { inside, tip, along: unit(sub(tip, last)) };
  };
  const hot = scroll(c, 0.16, 0.2, 0.055, 0.1, 239, 0.24);
  const cold = scroll(add(c, [0.42, 0, 0]), 0.17, 0.225, 0.045, 0.1, 180, 0.22);
  const slab = (p: Vec3, x0: number, x1: number, r: number) => meet(0.02, p[0] - x0, x1 - p[0], r - Math.hypot(p[1] - c[1], p[2] - c[2]));
  const around = (x: number): { min: Vec3; max: Vec3 } => ({ min: [x - 0.18, c[1] - 0.62, c[2] - 0.42], max: [x + 0.18, c[1] + 0.36, c[2] + 0.62] });
  /** Trims a passage square where its flange goes. */
  const square = (at: Vec3, along: Vec3, back: number) => face(block([0.6, 0.6, 0.6], [0, 0.3 - back, 0], { edge: 0 }), at, along);
  const collar = (at: Vec3, along: Vec3, back: number, r: number) => face(rod("y", r, -back - 0.012, -back + 0.012), at, along);
  // From the turbine's inlet round to the end of the manifold, with a bellows to take up the growth.
  const [ey, ez] = [1.33, 0.5];
  const inlet = sweep(bend([add(hot.tip, [0, -0.03 * hot.along[1], -0.03 * hot.along[2]]), [c[0], ey, ez], [3.44, ey, ez]], 0.12), 0.1);
  const folds: Outline = [[0.085, 3.31]];
  for (let k = 0; k < 9; k++) folds.push([0.112, 3.32 + k * 0.0135], [0.094, 3.327 + k * 0.0135]);
  folds.push([0.085, 3.44]);
  // The aftercooler: a steel box with a tube bundle in it, carried on the gear case and two brackets.
  const box = { x0: 3.47, x1: 4.18, y0: 1.03, y1: 1.33, z0: -0.72, z1: 0.36 };
  const [mx, mz] = [(box.x0 + box.x1) / 2, (box.z0 + box.z1) / 2];
  const rows = [-0.09, -0.03, 0.03, 0.09];
  return [
    paint("hot", cut(cast((p) => blend(hot.inside(p), slab(p, c[0] - 0.1, c[0] + 0.09, 0.2), 0.04), around(c[0]), 0.015), square(hot.tip, hot.along, 0.03))),
    paint("aluminium", cut(cast((p) => blend(cold.inside(p), slab(p, c[0] + 0.33, c[0] + 0.5, 0.21), 0.04), around(c[0] + 0.42), 0.015), square(cold.tip, cold.along, 0.03))),
    paint("iron", turn("x", [[0, 0.06], [0.17, 0.06], [0.17, 0.1], [0.105, 0.13], [0.1, 0.29], [0.17, 0.31], [0.17, 0.35], [0, 0.35]]).translate(c), prism("x", round([[c[2] - 0.17, box.y1], [c[2] + 0.17, box.y1], [c[2] + 0.17, box.y1 + 0.03], [c[2] + 0.075, c[1] - 0.02], [c[2] - 0.075, c[1] - 0.02], [c[2] - 0.17, box.y1 + 0.03]], 0.012), c[0] + 0.12, c[0] + 0.3, { edge: 0.006 })),
    paint("aluminium", rod("x", 0.17, c[0] + 0.48, c[0] + 0.6, { inner: 0.15, at: [0, c[1], c[2]] }), rod("x", 0.2, c[0] + 0.585, c[0] + 0.605, { inner: 0.15, at: [0, c[1], c[2]] })),
    paint("zinc", ring(0.012, 12, 0.155, "x", [c[0] + 0.35, c[1], c[2]], -1), ring(0.012, 12, 0.155, "x", [c[0] + 0.1, c[1], c[2]], 1), [-0.13, 0.13].flatMap((z) => [0.145, 0.275].map((x) => nut(0.02).translate([c[0] + x, box.y1 + 0.03, c[2] + z])))),
    paint("hot", inlet, collar(hot.tip, hot.along, 0.03, 0.142), rod("x", 0.135, 3.43, 3.45, { at: [0, ey, ez] }), rod("x", 0.135, 3.302, 3.322, { at: [0, ey, ez] })),
    paint("lagging", turn("x", folds).translate([0, ey, ez])),
    // The stack leaves the turbine and turns straight up through the roof.
    paint("lagging", sweep(bend([[c[0] - 0.12, c[1], c[2]], [3.21, c[1], c[2]], [3.21, 3.1, c[2]]], 0.17), 0.15)),
    paint("hot", rod("x", 0.185, c[0] - 0.14, c[0] - 0.11, { at: [0, c[1], c[2]] }), rod("y", 0.185, 3.08, 3.11, { at: [3.21, 0, c[2]] })),
    // Hot air comes down out of the compressor into the box, and leaves it cooled for the plenum.
    paint("enamel", rod("y", 0.104, box.y1 - 0.01, cold.tip[1] + 0.045, { at: [cold.tip[0], 0, cold.tip[2]] }), rod("y", 0.142, cold.tip[1] + 0.018, cold.tip[1] + 0.042, { at: [cold.tip[0], 0, cold.tip[2]] }), rod("y", 0.142, box.y1, box.y1 + 0.016, { at: [cold.tip[0], 0, cold.tip[2]] })),
    paint("enamel", block([box.x1 - box.x0, box.y1 - box.y0, box.z1 - box.z0], [mx, (box.y0 + box.y1) / 2, mz], { edge: 0.008, round: 0.02 }), ...[-0.45, -0.18, 0.09].map((z) => block([box.x1 - box.x0 + 0.03, box.y1 - box.y0 + 0.03, 0.018], [mx, (box.y0 + box.y1) / 2, z], { edge: 0.003 })), prism("x", round([[-0.69, 1.0], [-0.43, 1.0], [-0.43, 1.26], [-0.69, 1.26]], 0.05), 3.37, 3.5, { edge: 0.002 }), prism("x", round([[-0.72, 0.97], [-0.4, 0.97], [-0.4, 1.29], [-0.72, 1.29]], 0.05), 3.4, 3.424, { edge: 0.002 })),
    paint("enamel", ...[-0.5, 0.14].map((z) => prism("z", [[REAR.cover - 0.005, 0.72], [REAR.cover + 0.02, 0.72], [box.x1 - 0.2, box.y0 - 0.02], [box.x1 - 0.2, box.y0 + 0.004], [REAR.cover - 0.005, box.y0 + 0.004]], z - 0.012, z + 0.012, { edge: 0.002 }))),
    // Header at the open end, where its cooling water goes in and out.
    paint("frame", prism("z", pane(box.x1 - box.x0 + 0.05, box.y1 - box.y0 + 0.05, 0.03, [mx, (box.y0 + box.y1) / 2]), box.z1, box.z1 + 0.03, { edge: 0.003 }), prism("z", pane(box.x1 - box.x0 - 0.06, box.y1 - box.y0 - 0.06, 0.05, [mx, (box.y0 + box.y1) / 2]), box.z1 + 0.02, box.z1 + 0.11, { edge: 0.02 }), ...[-0.2, 0.2].map((x) => rod("z", 0.045, box.z1 + 0.1, box.z1 + 0.2, { at: [mx + x, (box.y0 + box.y1) / 2, 0] })), ...[-0.2, 0.2].map((x) => rod("z", 0.075, box.z1 + 0.18, box.z1 + 0.2, { at: [mx + x, (box.y0 + box.y1) / 2, 0] }))),
    paint("zinc", ...Array.from({ length: 9 }, (_, i) => box.x0 + 0.01 + (i * (box.x1 - box.x0 - 0.02)) / 8).flatMap((x) => [box.y0 - 0.008, box.y1 + 0.008].map((y) => face(nut(0.012), [x, y, box.z1 + 0.03], [0, 0, 1]))), ...rows.flatMap((y) => [box.x0 - 0.008, box.x1 + 0.008].map((x) => face(nut(0.012), [x, (box.y0 + box.y1) / 2 + y, box.z1 + 0.03], [0, 0, 1])))),
  ];
}

/** The gear case at the flywheel end, with a window over the timing gears, and the flywheel's guard. */
function gearCase(works: Works): Solid[] {
  const [a, b] = [REAR.wall, REAR.cover];
  const skin: Outline = round([[0.33, 1.0], [0.52, 0.5], [0.52, -0.36], [-0.54, -0.36], [-0.6, 0.45], [-0.76, 0.6], [-0.76, 0.9], [-0.6, 1.0]], [0.05, 0.1, 0.02, 0.02, 0.06, 0.08, 0.1, 0.05]);
  const shell = paint("enamel", prism("x", skin, a, b, { edge: 0.006 }));
  const room = paint("iron", prism("x", round([[0.27, 0.95], [0.47, 0.48], [0.47, -0.33], [-0.49, -0.33], [-0.55, 0.45], [-0.72, 0.62], [-0.72, 0.88], [-0.57, 0.96]], 0.05), a + 0.025, b - 0.018, { edge: 0 }));
  const holes = paint("steel", bore("x", 0.128, a - 0.1, b + 0.1), bore("x", 0.06, a - 0.1, a + 0.1, [0, ...CAM]));
  // The window follows the train: each gear's own circle, joined.
  const g = works.train;
  const window = paint("steel", prism("x", works.window(-0.02), b - 0.05, b + 0.05, { edge: 0 }));
  const frame = paint("steel", cut(prism("x", works.window(0.03), b - 0.004, b + 0.012, { edge: 0.002 }), prism("x", works.window(0), b - 0.05, b + 0.05, { edge: 0 })));
  const bolts = paint("zinc", at(face(nut(0.01), [0, 0, 0], [1, 0, 0]), works.window(0.016).filter((_, i, all) => i % Math.max(1, Math.round(all.length / 26)) === 0).map(([z, y]): Vec3 => [b + 0.012, y, z])));
  const seal = paint("aluminium", rod("x", 0.19, b - 0.002, b + 0.03, { inner: 0.1135 }), ring(0.01, 10, 0.17, "x", [b + 0.03, 0, 0], 1));
  // Pins and bushes the idling gears turn on.
  const pins = g.slice(1, 3).map(({ y, z }) => paint("steel", rod("x", 0.05, a + 0.02, REAR.gears + 0.045, { at: [0, y, z] }), ring(0.012, 3, 0.03, "x", [REAR.gears + 0.045, y, z], 1)));
  return [cut(shell, room, holes, window), frame, bolts, seal, ...pins];
}

/** Pumps, filters, cooler and starter hung round the outside. */
function dressing(): Solid[] {
  const out: Solid[] = [];
  // Oil filter: two canisters lying along the closed side.
  const canister = turn("x", [[0, 0], [0.09, 0], [0.125, 0.03], [0.125, 0.74], [0.135, 0.745], [0.135, 0.785], [0.125, 0.79], [0, 0.79]]);
  out.push(paint("enamel", canister.translate([0.15, 0.2, -0.72]), canister.translate([1.15, 0.2, -0.72]), block([0.12, 0.36, 0.32], [1.04, 0.2, -0.68], { edge: 0.012, round: 0.03 }), [0.3, 0.75, 1.35, 1.8].map((x) => block([0.05, 0.12, 0.34], [x, 0.09, -0.62], { edge: 0.004 }))));
  out.push(paint("zinc", ring(0.012, 10, 0.128, "x", [0.15 + 0.745, 0.2, -0.72], -1), ring(0.012, 10, 0.128, "x", [1.15 + 0.745, 0.2, -0.72], -1)));
  // Oil cooler, and the pipes from pump to cooler to filter.
  out.push(paint("enamel", rod("x", 0.15, 2.2, 3.1, { edge: 0.01, at: [0, 0.18, -0.74] }), rod("x", 0.185, 2.24, 2.27, { at: [0, 0.18, -0.74] }), rod("x", 0.185, 3.03, 3.06, { at: [0, 0.18, -0.74] })));
  out.push(paint("zinc", ring(0.014, 12, 0.168, "x", [2.27, 0.18, -0.74], 1), ring(0.014, 12, 0.168, "x", [3.03, 0.18, -0.74], -1)));
  out.push(paint("enamel", sweep(bend([[2.16, 0.2, -0.72], [2.04, 0.2, -0.72], [1.96, 0.2, -0.72]], 0.08), 0.045), sweep(bend([[3.1, 0.05, -0.8], [3.24, 0.05, -0.8], [3.24, -0.45, -0.8], [3.24, -0.45, -0.52]], 0.09), 0.045)));
  // Jacket water along the closed side of the heads, with a riser from every one, to the outlet at the front.
  out.push(paint("enamel", rod("x", 0.052, 1.63, 3.3, { inner: 0.046, at: [0, 1.72, -0.2] }), X.slice(4).map((x) => sweep(bend([[x, 1.5, -0.2], [x, 1.72, -0.2]], 0.03), 0.026))));
  // Front: the damper's guard and the water pumps driven from the front gears.
  const guard = cut(paint("enamel", prism("x", round([[0.5, 0.42], [0.5, -0.5], [-0.5, -0.5], [-0.5, 0.42], [-0.3, 0.6], [0.3, 0.6]], 0.1), -0.62, -0.3, { edge: 0.02 })), paint("iron", prism("x", disc(0.47), -0.6, -0.2, { edge: 0 })));
  out.push(guard);
  const pump = (y: number, z: number) => [
    paint("enamel", turn("x", [[0, -0.92], [0.08, -0.92], [0.1, -0.9], [0.17, -0.86], [0.17, -0.78], [0.11, -0.74], [0.1, -0.62], [0, -0.62]]).translate([0, y, z]), sweep(bend([[-0.82, y, z + Math.sign(z) * 0.14], [-0.82, y + 0.32, z + Math.sign(z) * 0.14]], 0.04), 0.05)),
    paint("zinc", ring(0.014, 10, 0.15, "x", [-0.86, y, z], -1)),
  ];
  out.push(...pump(-0.12, -0.36), ...pump(-0.28, 0.32));
  // Air starter, its pinion at the ring gear.
  out.push(paint("enamel", rod("x", 0.085, 3.28, 3.66, { edge: 0.008, at: [0, -0.32, 0.6] }), rod("x", 0.1, 3.62, 3.68, { at: [0, -0.32, 0.6] })), paint("aluminium", rod("x", 0.075, 3.1, 3.28, { edge: 0.02, at: [0, -0.32, 0.6] })));
  // Lifting eyes on the closed heads.
  out.push(paint("steel", X.slice(4).map((x) => fuse(cut(prism("x", disc(0.034), -0.009, 0.009), bore("x", 0.019, -0.02, 0.02)), block([0.018, 0.05, 0.03], [0, -0.045, 0])).translate([x, 1.66, 0.02]))));
  return out;
}

/* ---------- Moving parts ---------- */

/** The crankshaft with its counterweights, damper, timing gear, flywheel and ring gear. Throw i stands at -FIRES[i]. */
function crankshaft(works: Works): Solid[] {
  const [main, pin] = [0.1125, 0.105];
  const parts: Solid[] = [rod("x", main, -0.31, REAR.end - 0.1, { edge: 0.003 })];
  const pins: Solid[] = [];
  const weights: Solid[] = [];
  const bolts: Solid[] = [];
  X.forEach((x, i) => {
    const turnTo = (s: Solid) => s.rotate([(works.fires[i]! * -180) / Math.PI, 0, 0]).translate([x, 0, 0]);
    // Outlines are (z, y) with the pin straight up.
    const web = prism("x", round(works.hull([0.142, [0, 0]], [0.132, [0, THROW]]), 0.01), 0.071, 0.144, { edge: 0.008 });
    const weight: Outline = [];
    for (let a = -58; a <= 58; a += 4) weight.push([0.272 * Math.sin(deg(a)), -0.272 * Math.cos(deg(a))]);
    weight.push([0.15, -0.045], [-0.15, -0.045]);
    const w = prism("x", weight, 0.074, 0.141, { edge: 0.006 });
    parts.push(turnTo(web), turnTo(web.mirror([1, 0, 0])));
    pins.push(turnTo(rod("x", pin, -0.075, 0.075, { edge: 0, at: [0, THROW, 0] })));
    weights.push(turnTo(w), turnTo(w.mirror([1, 0, 0])));
    for (const dx of [0.1075, -0.1075]) for (const z of [-0.07, 0.07]) bolts.push(turnTo(nut(0.026).rotate([180, 0, 0]).translate([dx, -Math.sqrt(0.272 ** 2 - z * z) + 0.012, z])));
  });
  // The journals are ground bright; the webs stay as they were forged.
  const journals = [...MAINS.map((x) => rod("x", main + 0.0002, x - 0.08, x + 0.08, { edge: 0 })), ...pins];
  const gear = cut(prism("x", works.wheel(0), REAR.gears - 0.03, REAR.gears + 0.03, { edge: 0.0015 }));
  const flywheel = turn("x", [
    [0, REAR.flywheel - 0.03], [0.19, REAR.flywheel - 0.03], [0.21, REAR.flywheel - 0.01], [0.21, REAR.flywheel + 0.01], [0.5, REAR.flywheel + 0.01], [0.52, REAR.flywheel - 0.02], [0.612, REAR.flywheel - 0.02],
    [0.612, REAR.end - 0.02], [0.606, REAR.end - 0.014], [0.53, REAR.end - 0.014], [0.5, REAR.end - 0.06], [0.3, REAR.end - 0.06], [0.28, REAR.end - 0.03], [0, REAR.end - 0.03],
  ]);
  const ringGear = cut(prism("x", works.ringGear, REAR.flywheel - 0.012, REAR.flywheel + 0.05, { edge: 0.001 }), bore("x", 0.611, REAR.flywheel - 0.1, REAR.flywheel + 0.1));
  const lightening = around(bore("x", 0.055, REAR.flywheel - 0.1, REAR.end + 0.1, [0, 0.4, 0]), 8, "x");
  return [
    fuse(cut(paint("forged", parts), paint("steel", around(bore("x", 0.012, -0.32, -0.28, [0, 0.07, 0]), 6, "x"))), paint("steel", journals)),
    paint("iron", weights),
    paint("zinc", bolts),
    paint("steel", gear),
    cut(paint("iron", flywheel), paint("steel", lightening)),
    paint("steel", ringGear),
    paint("zinc", ring(0.024, 12, 0.15, "x", [REAR.end - 0.03, 0, 0], 1)),
    // A viscous damper: a sealed ring of steel that lags in silicone oil.
    paint("black", turn("x", [[0.1, -0.52], [0.45, -0.52], [0.455, -0.515], [0.455, -0.395], [0.45, -0.39], [0.1, -0.39]])),
    paint("zinc", ring(0.016, 24, 0.425, "x", [-0.52, 0, 0], -1), ring(0.024, 8, 0.13, "x", [-0.52, 0, 0], -1)),
    paint("forged", rod("x", 0.16, -0.4, -0.3)),
  ];
}

/** A connecting rod, big end at the origin and small end straight up. */
function connectingRod(): Solid[] {
  const [big, small] = [0.1055, 0.0605];
  const shank = prism("x", round([[-0.078, 0.06], [-0.052, 0.46], [-0.06, 0.6], [0.06, 0.6], [0.052, 0.46], [0.078, 0.06]], 0.02), -0.032, 0.032, { edge: 0.006 });
  const flutes = [-1, 1].map((s) => prism("x", round([[-0.036, 0.2], [-0.026, 0.46], [0.026, 0.46], [0.036, 0.2]], 0.02), s * 0.012, s * 0.05, { edge: 0 }));
  const eye = (r: number, y: number, w: number, holes: number) => cut(rod("x", r, -w / 2, w / 2, { edge: 0.005, at: [0, y, 0] }), bore("x", holes, -w, w, [0, y, 0]));
  const bosses = [-1, 1].map((s) => block([0.118, 0.17, 0.062], [0, 0.002, s * 0.134], { edge: 0.006, round: 0.018 }));
  const body = fuse(shank, rod("x", 0.146, -0.064, 0.064, { edge: 0.005 }), eye(0.096, ROD, 0.11, small), bosses);
  // The big end parts across the middle so that it can go round its pin.
  const joint = block([0.2, 0.0012, 0.4], [0, 0, 0], { edge: 0 });
  return [
    cut(paint("forged", body), paint("steel", bore("x", big + 0.006, -0.1, 0.1), bore("x", small + 0.004, -0.1, 0.1, [0, ROD, 0])), paint("forged", flutes), paint("black", joint)),
    paint("bronze", rod("x", big + 0.0062, -0.058, 0.058, { inner: big, edge: 0.001 }), rod("x", small + 0.0042, -0.054, 0.054, { inner: small, edge: 0.001, at: [0, ROD, 0] })),
    paint("steel", [-1, 1].flatMap((s) => [-0.032, 0.032].flatMap((x) => [nut(0.024, { stud: 0.006 }).rotate([180, 0, 0]).translate([x, -0.083, s * 0.136]), nut(0.024).translate([x, 0.087, s * 0.136])]))),
  ];
}

/** A piston with its rings and pin, about the pin's centre. The bowl leaves the clearance a 9.2 ratio asks for. */
function piston(): Solid[] {
  const [r, crown] = [0.1489, 0.21];
  const body = turn("y", [
    [0, crown - 0.042], [0.075, crown - 0.042], [0.112, crown - 0.03], [0.118, crown - 0.004], [0.122, crown], [r - 0.002, crown], [r - 0.0006, crown - 0.003],
    [r, crown - 0.13], [r + 0.0006, crown - 0.16], [r + 0.0008, -0.1], [r - 0.002, -0.135], [r - 0.014, -0.135], [r - 0.016, 0.05], [0.1, 0.115], [0, 0.13],
  ]);
  const grooves = [0.176, 0.151, 0.118];
  const pinBoss = [-1, 1].map((s) => rod("x", 0.086, s * 0.062, s * 0.138, { edge: 0.002 }));
  const holder = cut(fuse(pinBoss), cut(rod("y", 0.3, -0.3, 0.3, { edge: 0 }), rod("y", r - 0.001, -0.4, 0.4, { edge: 0 })));
  const reliefs = [-1, 1].map((s) => prism("x", round([[-0.105, -0.2], [-0.105, 0.02], [0.105, 0.02], [0.105, -0.2]], 0.05), s * 0.128, s * 0.2, { edge: 0 }));
  return [
    cut(
      paint("aluminium", body, holder),
      paint("steel", grooves.map((y, i) => rod("y", 0.17, y - (i === 2 ? 0.0052 : 0.0034), y + (i === 2 ? 0.0052 : 0.0034), { inner: r - 0.011, edge: 0 }))),
      paint("aluminium", reliefs),
      paint("steel", bore("x", 0.0602, -0.2, 0.2)),
    ),
    paint("iron", grooves.map((y, i) => cut(rod("y", BORE, y - (i === 2 ? 0.0048 : 0.003), y + (i === 2 ? 0.0048 : 0.003), { inner: r - 0.0105, edge: 0.0006 }), block([0.002, 0.02, 0.04], [0.15 * Math.sin(i * 2.1), y, 0.15 * Math.cos(i * 2.1)], { edge: 0 })))),
    paint("steel", rod("x", 0.06, -0.128, 0.128, { inner: 0.028, edge: 0.003 })),
  ];
}

/** A valve about the centre of its face, stem up. */
const valve = () => [
  paint("steel", turn("y", [[0, 0], [0.0465, 0], [0.0475, 0.0025], [0.0475, 0.004], [0.0425, 0.009], [0.028, 0.015], [0.016, 0.026], [0.0112, 0.05], [0.0108, 0.44], [0.0095, 0.447], [0, 0.447]])),
  paint("forged", turn("y", [[0.0108, 0.418], [0.02, 0.418], [0.041, 0.424], [0.042, 0.427], [0.042, 0.431], [0.022, 0.436], [0.0108, 0.437]])),
];
/** The bar that lets one rocker open two valves. */
const bridge = () => paint("steel", prism("x", round([[-0.088, 0.0], [-0.088, 0.018], [-0.03, 0.036], [0.03, 0.036], [0.088, 0.018], [0.088, 0.0], [0.05, 0.0], [0.03, 0.01], [-0.03, 0.01], [-0.05, 0.0]], 0.008), -0.014, 0.014), turn("y", [[0, 0.03], [0.012, 0.03], [0.012, 0.043], [0.009, 0.046], [0, 0.046]]));
/** A rocker about its shaft: the bridge end lies along +z, the pushrod end along -z. */
function rocker(): Solid[] {
  const [a, b] = ROCKER;
  const side = round([[-b - 0.02, -0.012], [-b - 0.02, 0.016], [-0.05, 0.04], [0, 0.043], [0.06, 0.036], [a - 0.02, 0.022], [a + 0.018, 0.012], [a + 0.018, -0.006], [a - 0.02, -0.008], [0.05, -0.034], [0, -0.041], [-0.05, -0.034]] as Outline, 0.012);
  return [
    cut(paint("forged", prism("x", side, -0.017, 0.017, { edge: 0.004 }), rod("x", 0.041, -0.031, 0.031)), paint("bronze", bore("x", 0.0213, -0.1, 0.1))),
    // Adjusting screw and locknut over the pushrod; a hard pad over the bridge.
    paint("steel", rod("y", 0.009, -0.03, 0.045, { at: [0, 0, -b] }), ball(0.0115, [0, -0.028, -b]), nut(0.016, { washer: false }).translate([0, 0.016, -b]), turn("y", [[0, -0.018], [0.008, -0.017], [0.012, -0.011], [0.012, 0], [0, 0]]).translate([0, 0, a])),
  ];
}
/** A roller lifter about its roller's centre. */
const lifter = () => [
  paint("steel", rod("x", LIFTER.roller, -LIFTER.wide / 2, LIFTER.wide / 2, { inner: 0.0095, edge: 0.0015 }), rod("x", 0.0094, -0.026, 0.026)),
  cut(paint("forged", rod("y", 0.036, -0.004, 0.15, { edge: 0.002 })), paint("steel", block([0.0355, 0.09, 0.1], [0, 0, 0], { edge: 0 }), ball(0.014, [0, 0.152, 0]))),
];

/** The camshaft: two lobes and a bearing for every cylinder, and the gear that drives it. */
function camshaft(works: Works): Solid[] {
  const wide = LIFTER.wide * 1.15;
  const lobes = X.flatMap((x, i) => (["exhaust", "inlet"] as const).map((which) => prism("x", works.lobe(i, which), x + LOBES[which] - wide / 2, x + LOBES[which] + wide / 2, { edge: 0.0015 })));
  return [
    paint("forged", rod("x", 0.036, -0.28, REAR.gears)),
    paint("steel", lobes, MAINS.map((x) => rod("x", 0.0515, x - 0.022, x + 0.022, { edge: 0.001 }))),
    paint("steel", prism("x", works.wheel(4), REAR.gears - 0.105, REAR.gears - 0.035, { edge: 0.0015, holes: [disc(0.036)] })),
    paint("zinc", ring(0.014, 6, 0.056, "x", [REAR.gears - 0.035, 0, 0], 1)),
  ];
}

export function engine(works: Works): Model {
  const m = new Model("engine", 0.25);
  const front = X.slice(0, 4);
  const back = X.slice(4);
  const whole = [head(), ...fittings()];
  const opened = section(whole, block([1, 2, 1], [0, 1, 0.5 - VALVE], { edge: 0 }));
  m.still("block", ...section([crankcase(), ...mains(), ...liners(), ...pan()], opening));
  m.still("doors", ...section(doors(), opening));
  m.still("heads", front.flatMap((x) => [...opened, rockerStand()].map((s) => s.translate([x, 0, 0]))), back.flatMap((x) => [...whole, rockerStand(), cover()].map((s) => s.translate([x, 0, 0]))));
  m.still("pipes", ...manifolds(), ...section(dressing(), opening));
  m.still("turbo", ...turbo());
  m.still("gearcase", ...gearCase(works));
  m.moving("crank", crankshaft(works));
  m.moving("rod", connectingRod());
  m.moving("piston", piston());
  m.moving("valve", valve());
  m.moving("bridge", bridge());
  m.moving("rocker", rocker());
  m.moving("lifter", lifter());
  m.moving("pushrod", paint("steel", rod("y", 0.0095, 0, 1, { edge: 0 }), ball(0.0118, [0, 0, 0]), ball(0.0118, [0, 1, 0])));
  m.moving("spring", paint("steel", coil(0.0335, 0.0042, 6.5, SPRING.long)));
  m.moving("cam", camshaft(works));
  m.moving("cluster", ...works.cluster(REAR.gears));
  m.moving("idler", ...works.idler(REAR.gears));
  m.marks.cluster = [0, works.train[1]!.y, works.train[1]!.z];
  m.marks.idler = [0, works.train[3]!.y, works.train[3]!.z];
  return m;
}

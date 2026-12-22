/**
 * A 12 in turbine gas meter and the ball valve ahead of it, laid open to show how they work, and the run of pipe they
 * stand in. Metres, y up, gas towards +x, the rotor at x = 0.
 *
 * Sizes: Elster SM-RI-X DN300 (900 mm between faces, 338 mm to the top of the index, 24 blades); Walworth 12 in class
 * 600 trunnion ball valve (838 mm, 303 mm bore); Daniel 3414 four-path ultrasonic meter (660 x 559 x 726 mm); Rosemount
 * 3051C transmitters on three-valve manifolds; AGA 7's ten and five diameters of straight pipe. The insides of the
 * meter are an estimate of the usual arrangement: no maker publishes its drawings.
 */
import { along, driven, drawn, figure, gear, mitre, upright, worm, type Shapes } from "./gears";
import { bead, flanged, handwheel, OD, pipe, shift, spin, support, valve, type Parts } from "./kit";
import { BEARING, BODY, COUNTER, LEVEL, MITRE, MODULES, RUN, shafts, VALVE, WORM, type MeterPlan } from "./meter-plan";
import { ball, bend, block, bore, CrossSection, cut, face, flange, FLANGES, fuse, Model, nut, paint, pane, prism, ring, rod, round, section, sweep, TAU, turn, type Outline, type Solid, type Vec3 } from "./shop";

/** Bearing in a ring: two races and the balls between them, about z = 0 along +z. */
function bearing(r0: number, r1: number, wide: number): Solid[] {
  const m = (r0 + r1) / 2;
  const n = Math.floor((TAU * m) / ((r1 - r0) * 0.72));
  return [
    paint("chrome", rod("z", r1, -wide / 2, wide / 2, { inner: r1 - (r1 - r0) * 0.27, edge: 0.0004 }), rod("z", r0 + (r1 - r0) * 0.27, -wide / 2, wide / 2, { inner: r0, edge: 0.0004 })),
    paint("steel", ...Array.from({ length: n }, (_, i) => ball((r1 - r0) * 0.28, [m * Math.cos((TAU * i) / n), m * Math.sin((TAU * i) / n), 0], 16))),
    paint("bronze", rod("z", m + (r1 - r0) * 0.07, -wide * 0.16, wide * 0.16, { inner: m - (r1 - r0) * 0.07, edge: 0 })),
  ];
}

export function meter(shapes: Shapes, p: MeterPlan): Model {
  const m = new Model("meter", 0.12);
  const { train } = p;
  const at0 = shafts(train);
  const [cx, cz] = [at0.third[0], at0.third[2]];

  /* The body: a cast barrel between two flanges, opened towards the viewer. */
  const f = FLANGES[12]!;
  const { from, to, wall, hub } = BODY;
  const barrel = cut(
    turn("x", round([[0, from + 0.01], [f.neck / 2, from + 0.01], [f.neck / 2, from + f.thick + 0.02], [wall, from + 0.14], [wall, to - 0.14], [f.neck / 2, to - f.thick - 0.02], [f.neck / 2, to - 0.01], [0, to - 0.01]], [0, 0, 0.02, 0.03, 0.03, 0.02, 0, 0])),
  );
  const ends = [face(flange(12), [from, 0, 0], [-1, 0, 0]), face(flange(12), [to, 0, 0], [1, 0, 0])];
  const boss = [rod("y", 0.062, 0.12, 0.222, { at: [cx, 0, cz], edge: 0.003 }), rod("y", 0.088, 0.214, 0.232, { at: [cx, 0, cz], edge: 0.002 })];
  // Pressure taps and a lifting eye.
  const taps = [[-0.12, 0.21], [0.4, 0.21]].map(([x, y]) => rod("y", 0.02, 0.15, y!, { at: [x!, 0, -0.03] }));
  const bored = [bore("x", BODY.bore, from - 0.02, to + 0.02), bore("y", 0.024, 0.1, 0.3, [cx, 0, cz])];
  const shell = cut(paint("frame", barrel, ...ends, ...boss, ...taps), paint("steel", ...bored));
  // The quarter taken out of it, clear of the flanges and of the head's seat.
  const window = prism("z", round([[from + 0.105, -0.045], [to - 0.105, -0.045], [to - 0.105, 0.26], [cx + 0.1, 0.26], [cx + 0.1, 0.202], [cx - 0.1, 0.202], [cx - 0.1, 0.26], [from + 0.105, 0.26]], [0.02, 0.02, 0, 0, 0.012, 0.012, 0, 0]), 0, 0.4, { edge: 0 });

  /* Inside it: a nose with straightening vanes, and the housing that holds the bearings and the train. */
  const nose: Outline = [[0, -0.27]];
  for (let i = 1; i <= 16; i++) nose.push([hub * Math.sin((i / 16) * (Math.PI / 2)), -0.13 - 0.14 * Math.cos((i / 16) * (Math.PI / 2))]);
  const front = cut(turn("x", [...nose, [hub, -0.026], [0, -0.026]]), turn("x", [[0, -0.25], [hub * 0.6, -0.2], [hub - 0.008, -0.12], [hub - 0.008, -0.036], [0, -0.036]]));
  const tail: Outline = [[0, 0.026], [hub, 0.026], [hub, 0.29]];
  for (let i = 1; i <= 24; i++) tail.push([hub * Math.cos((i / 24) * (Math.PI / 2)) ** 0.85, 0.29 + 0.125 * Math.sin((i / 24) * (Math.PI / 2))]);
  const back = cut(turn("x", tail), turn("x", [[0, 0.04], [hub - 0.008, 0.04], [hub - 0.008, 0.29], ...Array.from({ length: 16 }, (_, i): [number, number] => [(hub - 0.008) * Math.cos(((i + 1) / 16) * (Math.PI / 2)) ** 0.85, 0.29 + 0.112 * Math.sin(((i + 1) / 16) * (Math.PI / 2))])]));
  const vanes = (n: number, a: number, b: number, thick: number) => Array.from({ length: n }, (_, i) => prism("z", pane(b - a, BODY.bore - hub + 0.004, 0, [(a + b) / 2, (BODY.bore + hub) / 2]), -thick / 2, thick / 2, { edge: 0 }).rotate([(360 * (i + 0.5)) / n, 0, 0]));
  const shaftR = 0.0075;
  const webs = [
    // Two plates that carry the rotor's bearings, and the floor and bridge that carry the upright shafts.
    ...[0.056, 0.19].map((x) => rod("x", hub - 0.006, x - 0.006, x + 0.006, { edge: 0 }).trimByPlane([0, -1, 0], -0.024)),
    ...[0.056, 0.19].map((x) => rod("x", 0.026, x - 0.009, x + 0.009)),
    block([0.2, 0.008, 0.15], [0.17, -0.028, -0.012]),
    block([0.165, 0.007, 0.05], [0.168, 0.0725, at0.second[2]], { round: 0.02 }), block([0.12, 0.007, 0.04], [0.147, 0.0725, at0.worm[2]], { round: 0.018 }),
    ...[[0.096, at0.worm[2] - 0.004], [0.245, at0.second[2] + 0.006]].map(([x, z]) => rod("y", 0.006, -0.028, 0.073, { at: [x!, 0, z!] })),
  ];
  const carrier = cut(paint("aluminium", front, back, ...vanes(8, -0.235, -0.05, 0.0035), ...vanes(6, 0.27, 0.36, 0.006)), paint("aluminium", bore("x", 0.03, -0.1, 0), bore("y", 0.012, 0.05, 0.13, [cx, 0, cz])));
  const holders = cut(paint("aluminium", ...webs), paint("aluminium", bore("x", 0.0191, 0, 0.24), ...[at0.worm, at0.second, at0.third].map((s) => bore("y", 0.0042, -0.1, 0.1, s))));
  // The upright shaft leaves through a streamlined strut.
  const strut = cut(paint("aluminium", prism("y", round([[cx - 0.035, cz], [cx - 0.005, cz + 0.016], [cx + 0.015, cz + 0.014], [cx + 0.05, cz], [cx + 0.015, cz - 0.014], [cx - 0.005, cz - 0.016]], 0.01), 0.108, 0.16, { edge: 0 })), paint("aluminium", bore("y", 0.009, 0, 0.3, [cx, 0, cz])));
  const races = [0.056, 0.19].flatMap((x) => bearing(shaftR + 0.0005, 0.019, 0.011).map((s) => along(s, x)));
  m.still("body", ...section([shell, carrier], window), strut, holders, ...races);
  m.still("studs", paint("zinc", ...ring(0.012, 8, 0.076, "y", [cx, 0.232, cz], 1, { first: 22.5, stud: 0.004 }), ...[-0.12, 0.4].map((x) => rod("y", 0.013, 0.2, 0.235, { at: [x, 0, -0.03], n: 6 }))), paint("white", block([0.1, 0.05, 0.002], [0.02, -0.09, wall - 0.0145]).rotate([14, 0, 0]).translate([0, 0.024, 0.021])));

  /* The rotor: two dozen blades, each part of one screw thread that would carry it round once in `lead`. */
  const wide = 0.045;
  const helix = -360 / p.lead;
  const blade = CrossSection.evenOdd([pane(BODY.bore - 0.0008 - hub + 0.004, 0.0026, 0.0009, [(BODY.bore - 0.0008 + hub - 0.004) / 2, 0])]).extrude(wide, 6, helix * wide).rotate([0, 0, (-helix * wide) / 2]).translate([0, 0, -wide / 2]);
  const blades = Array.from({ length: 24 }, (_, i) => blade.rotate([0, 0, 15 * i]));
  const disc = cut(rod("z", hub - 0.0004, -0.023, 0.023, { edge: 0.001 }), rod("z", hub - 0.012, -0.03, -0.006, { edge: 0 }), rod("z", hub - 0.012, 0.006, 0.03, { edge: 0 }), ...Array.from({ length: 6 }, (_, i) => bore("z", 0.022, -0.1, 0.1, [0.064 * Math.cos((TAU * i) / 6), 0.064 * Math.sin((TAU * i) / 6), 0])));
  const screw = worm(train[0]![0]!, MODULES.worm, WORM.r, WORM.long);
  m.moving("rotor", paint("aluminium", along(disc), ...blades.map((b) => along(b))), paint("steel", rod("x", shaftR, -0.03, 0.215), rod("x", 0.016, -0.012, 0.012), rod("x", 0.0125, 0.03, 0.045)), paint("zinc", ...ring(0.006, 6, 0.024, "x", [0.006, 0, 0], 1, { washer: false })), paint("steel", along(screw, WORM.x)));

  /* The train. Every shaft is made with its driver standing at its own zero, so the solver's angles need nothing added. */
  const [tw, tp] = [train[0]!, train[1]!];
  const lean = (train[0]![0]! * MODULES.worm) / (2 * WORM.r);
  const wormWheel = drawn(gear(shapes, tw[1]!, MODULES.worm, Math.PI / tw[1]!), 0.013, lean / ((tw[1]! * MODULES.worm) / 2));
  const relief = (r0: number, r1: number, n: number, w: number) => Array.from({ length: n }, (_, i) => bore("z", (r1 - r0) * 0.44, -w, w, [((r0 + r1) / 2) * Math.cos((TAU * i) / n), ((r0 + r1) / 2) * Math.sin((TAU * i) / n), 0]));
  const pinion = (teeth: number, module: number, rest: number, w: number) => drawn(gear(shapes, teeth, module, rest), w);
  const spindle = (r: number, y0: number, y1: number) => rod("y", r, y0, y1, { edge: 0.0005 });
  m.moving("worm", paint("bronze", upright(cut(wormWheel, ...relief(0.009, 0.026, 5, 0.02)), LEVEL.wheel)), paint("steel", spindle(0.004, -0.031, 0.075), spindle(0.008, -0.012, 0.012), upright(pinion(tp[0]!, MODULES.spur, 0, 0.012), LEVEL.first)));
  const rest2 = driven(tp[0]!, 0, BEARING.second, tp[1]!);
  m.moving("second", paint("bronze", upright(cut(pinion(tp[1]!, MODULES.spur, rest2, 0.008), ...relief(0.01, 0.034, 6, 0.02)), LEVEL.first)), paint("steel", spindle(0.004, -0.031, 0.075), spindle(0.008, 0.029, 0.045), upright(pinion(train[2]![0]!, MODULES.spur, 0, 0.012), LEVEL.second)));
  const rest3 = driven(train[2]![0]!, 0, BEARING.third, train[2]![1]!);
  // Magnets carry the turn through a plate, so that no shaft has to pass out of the gas.
  const magnet = (y: number) => [paint("steel", rod("y", 0.016, y - 0.005, y + 0.005)), paint("black", ...Array.from({ length: 6 }, (_, i) => block([0.007, 0.0102, 0.007], [0.0105, y, 0]).rotate([0, i * 60, 0])))];
  m.moving("third", paint("bronze", upright(cut(pinion(train[2]![1]!, MODULES.spur, rest3, 0.008), ...relief(0.01, 0.033, 6, 0.02)), LEVEL.second)), paint("steel", spindle(0.004, -0.02, 0.2), spindle(0.008, 0.046, 0.062), spindle(0.004, 0.21, LEVEL.change + 0.008), upright(pinion(train[3]![0]!, MODULES.change, 0, 0.007), LEVEL.change)), ...magnet(0.196), ...magnet(0.2115));
  const rest4 = driven(train[3]![0]!, 0, BEARING.index, train[3]![1]!);
  const top = LEVEL.counter;
  const mitreR = (MITRE * MODULES.mitre) / 2;
  m.moving("index", paint("bronze", upright(cut(pinion(train[3]![1]!, MODULES.change, rest4, 0.005), ...relief(0.007, 0.022, 5, 0.02)), LEVEL.change)), paint("steel", spindle(0.003, 0.238, top - 0.004), upright(mitre(shapes, MITRE, MODULES.mitre, 0.004), top)));
  // The other mitre gear stands on the counter's shaft on the +x side, its point towards the first.
  const second = mitre(shapes, MITRE, MODULES.mitre, 0.004, Math.PI / MITRE).rotate([0, 180, 0]);
  m.moving("counter", paint("steel", along(second), rod("x", 0.0022, COUNTER.last - COUNTER.pitch * (COUNTER.count - 0.3), 0.017), rod("x", 0.0035, mitreR, mitreR + 0.004)));
  // One wheel of the counter: ten figures round it, each upright when it faces +z.
  const figures = Array.from({ length: 10 }, (_, k) => figure(k, 0.0054).extrude(0.0004).translate([0, 0, COUNTER.r * Math.cos(Math.PI / 10) - 0.0001]).rotate([-36 * k, 0, 0]));
  const decagon: Outline = Array.from({ length: 10 }, (_, i) => [COUNTER.r * Math.cos((TAU * (i + 0.5)) / 10), COUNTER.r * Math.sin((TAU * (i + 0.5)) / 10)]);
  m.moving("digit", paint("black", prism("x", decagon, -0.0036, 0.0036, { edge: 0.0003 })), paint("white", ...figures));

  /* The head: a cover over the change gears and the counter, cut away in front, its window tilted to be read. */
  const seat = 0.232;
  const cover = cut(paint("yellow", turn("y", round([[0, seat + 0.004], [0.084, seat + 0.004], [0.084, 0.31], [0.066, 0.338], [0, 0.338]], [0, 0, 0.012, 0.016, 0])).translate([cx, 0, cz])), paint("black", turn("y", [[0, 0], [0.079, 0], [0.079, 0.308], [0.064, 0.334], [0, 0.334]]).translate([cx, 0, cz])));
  const face0: Vec3 = [at0.index[0] + COUNTER.last - (COUNTER.pitch * (COUNTER.count - 1)) / 2, top, at0.index[2]];
  const tilt = (s: Solid) => s.rotate([-52, 0, 0]).translate(face0);
  const look = tilt(prism("z", pane(COUNTER.pitch * COUNTER.count + 0.014, 0.022, 0.003), 0, 0.09, { edge: 0 }));
  const open = prism("z", round([[cx - 0.074, seat], [cx + 0.074, seat], [cx + 0.074, LEVEL.change + 0.013], [cx - 0.074, LEVEL.change + 0.013]], 0.004), cz + 0.0, cz + 0.2, { edge: 0 });
  const inside = [
    paint("aluminium", block([0.12, 0.004, 0.08], [cx + 0.005, 0.2395, cz], { round: 0.02 })),
    paint("aluminium", ...[-1, 1].map((s) => block([0.0025, 0.034, 0.018], [face0[0] + s * (COUNTER.pitch * COUNTER.count * 0.5 + 0.0035), top - 0.006, at0.index[2]], { edge: 0.0005 }))),
    paint("white", cut(tilt(block([COUNTER.pitch * COUNTER.count + 0.012, 0.016, 0.0012], [0, 0, COUNTER.r + 0.0032])), tilt(block([COUNTER.pitch * COUNTER.count + 0.001, 0.0088, 0.05], [0, 0, COUNTER.r])))),
  ];
  const plate = [paint("steel", rod("y", 0.024, 0.2025, 0.2052, { at: [cx, 0, cz], edge: 0 }))];
  m.still("head", ...cut2(cover, open, look), ...inside, ...plate);
  m.marks.rotor = [0, 0.13, 0.05];
  m.marks.train = [cx - 0.05, 0.04, 0.05];
  m.marks.index = [face0[0], top + 0.03, face0[2] + 0.02];

  // The run beside it is shut in with nothing opened: the same castings whole, the counter behind its window.
  const dial = cut(paint("yellow", turn("y", round([[0, seat + 0.004], [0.084, seat + 0.004], [0.084, 0.31], [0.066, 0.338], [0, 0.338]], [0, 0, 0.012, 0.016, 0])).translate([cx, 0, cz])), paint("black", tilt(prism("z", pane(COUNTER.pitch * COUNTER.count + 0.014, 0.022, 0.003), 0.012, 0.09, { edge: 0 }))));
  const plain = paint("white", ...Array.from({ length: COUNTER.count }, (_, k) => tilt(figure([5, 1, 7, 3, 9, 0, 2, 0][k]!, 0.0054).extrude(0.0008).translate([(k - (COUNTER.count - 1) / 2) * -COUNTER.pitch, 0, 0.012]))));
  m.moving("whole", paint("frame", barrel, ...ends, ...boss, ...taps), dial, plain, ...ballValve(m, shapes, p));
  return m;
}
/** Cuts a painted shell so that the cut faces show their own colour. */
const cut2 = (shell: Solid, ...tools: Solid[]): Solid[] => [cut(shell, paint("cut", ...tools))];

/** The valve: a bored ball on trunnions between sprung seats, turned by a worm gear and a handwheel. It stands about its ball. */
function ballValve(m: Model, shapes: Shapes, p: MeterPlan): Solid[] {
  const { half, shell: R, gear: g, wheel } = VALVE;
  const f = FLANGES[12]!;
  const place = (s: Solid) => s.translate([VALVE.x, 0, 0]);
  const neck = f.neck / 2;
  const body = turn("x", round([[0, -half + 0.01], [neck, -half + 0.01], [neck, -0.3], [R, -0.215], [R, 0.215], [neck, 0.3], [neck, half - 0.01], [0, half - 0.01]], [0, 0, 0.02, 0.03, 0.03, 0.02, 0, 0]));
  const lips = [-1, 1].map((s) => rod("x", R + 0.035, s * 0.125, s * 0.2, { edge: 0.004 }));
  const stem = [rod("y", 0.11, 0, R + 0.03), rod("y", 0.14, R + 0.012, R + 0.045, { edge: 0.003 }), rod("y", 0.075, R, 0.5), rod("y", 0.13, -R - 0.045, -R + 0.03, { edge: 0.003 })];
  const cavity = [bore("x", p.ball.bore, -half - 0.02, half + 0.02), ball(p.ball.r + 0.006, [0, 0, 0], 96), rod("x", 0.198, -0.215, 0.215, { edge: 0 }), bore("y", 0.034, -R, 0.7), bore("y", 0.05, -0.27, 0.27)];
  const cast = cut(paint("frame", body, ...lips, ...stem, face(flange(12), [-half, 0, 0], [-1, 0, 0]), face(flange(12), [half, 0, 0], [1, 0, 0])), paint("steel", ...cavity));
  // The seats press on the ball from both sides, each pushed by springs round its back.
  const seats = [-1, 1].flatMap((s) => {
    const x = s * Math.sqrt(p.ball.r ** 2 - 0.172 ** 2);
    const holder = cut(rod("x", 0.196, x - s * 0.004, s * 0.213, { inner: p.ball.bore }), ball(p.ball.r + 0.0012, [0, 0, 0], 96));
    const lip = cut(rod("x", 0.181, x - s * 0.012, x + s * 0.014, { inner: 0.163, edge: 0 }), ball(p.ball.r, [0, 0, 0], 96));
    return [paint("steel", holder), paint("white", lip)];
  });
  const opening = prism("x", [[0.0, 0], [0.62, -0.72], [0.62, 0.66]], -0.272, 0.272, { edge: 0 });
  const studs = paint("zinc", ...[-1, 1].flatMap((s) => ring(0.0254, 16, R + 0.006, "x", [s * 0.2, 0, 0], s as 1 | -1, { stud: 0.014, first: 11.25 })), ...ring(0.019, 8, 0.122, "y", [0, R + 0.045, 0], 1, { washer: false, first: 22.5 }), ...ring(0.019, 8, 0.112, "y", [0, -R - 0.045, 0], -1, { washer: false, first: 22.5 }));
  m.still("valve", ...section([cast, ...seats], opening).map(place), place(cut(studs, paint("zinc", opening))));

  // The gear box, its lid cut back to show the worm at work.
  const r = (g.teeth * g.module) / 2;
  const wz = r + g.worm;
  const box = cut(
    paint("skid", rod("y", r + 0.028, g.y - 0.04, g.y + 0.042, { edge: 0.004 }), rod("y", 0.105, 0.485, g.y - 0.035, { edge: 0.003 }), rod("x", 0.044, -0.115, 0.13, { at: [0, g.y, wz], edge: 0.003 }), block([0.23, 0.082, 0.07], [0, g.y + 0.001, wz - 0.032], { edge: 0.003 })),
    paint("iron", rod("y", r + 0.012, g.y - 0.024, g.y + 0.026, { edge: 0 }), bore("x", 0.0305, -0.095, 0.1, [0, g.y, wz]), bore("x", 0.0135, 0, 0.2, [0, g.y, wz]), bore("y", 0.034, 0.4, 0.8), block([0.18, 0.05, 0.06], [0, g.y + 0.001, wz - 0.03], { edge: 0 })),
  );
  const lid = fuse(prism("y", pane(0.4, 0.4, 0, [0, 0.185]), g.y + 0.0265, g.y + 0.1, { edge: 0 }), prism("y", round([[-0.14, 0.03], [0.108, 0.03], [0.108, 0.3], [-0.14, 0.3]], [0, 0.01, 0, 0]), g.y + 0.004, g.y + 0.1, { edge: 0 }));
  m.still("gearbox", ...cut2(box, lid).map(place), place(paint("zinc", ...ring(0.01, 12, r + 0.02, "y", [0, g.y + 0.042, 0], 1, { washer: false, first: 15 }).filter((s) => s.boundingBox().max[2]! < -0.004), rod("x", 0.02, 0.13, 0.142, { inner: 0.0135, at: [0, g.y, wz] }))));

  const sphere = cut(ball(p.ball.r, [0, 0, 0], 144), bore("x", p.ball.bore, -0.3, 0.3), block([0.3, 0.05, 0.036], [0, p.ball.r - 0.004, 0], { edge: 0 }));
  const lean = g.module / (2 * g.worm);
  const sector = upright(drawn(gear(shapes, g.teeth, g.module, Math.PI / g.teeth), 0.03, lean / r), g.y);
  m.moving("ball", paint("chrome", sphere), paint("steel", rod("y", 0.0335, p.ball.r - 0.03, 0.655), rod("y", 0.047, -0.285, -p.ball.r + 0.02), rod("y", 0.046, p.ball.r - 0.02, 0.262), block([0.02, 0.012, 0.06], [0, 0.66, 0])), paint("bronze", cut(sector, bore("y", 0.034, 0.4, 0.8), ...[45, 135, 225, 315].map((a) => bore("y", 0.018, 0.4, 0.8, [0.07 * Math.cos((a * Math.PI) / 180), 0, 0.07 * Math.sin((a * Math.PI) / 180)])))), paint("red", block([0.15, 0.004, 0.02], [0, 0.668, 0])));
  m.moving("handwheel", paint("steel", along(worm(1, g.module, g.worm, 0.13)), rod("x", 0.013, -0.09, wheel.x)), paint("yellow", handwheel(wheel.wide).rotate([0, 0, -90]).translate([wheel.x, 0, 0])), paint("zinc", rod("x", 0.022, wheel.x + 0.006, wheel.x + 0.02, { n: 6 })));
  m.marks.wheel = [VALVE.x + wheel.x, g.y + 0.25, wz];
  m.marks.ball = [VALVE.x, 0.1, p.ball.r];
  // The same valve closed up, its pointer across the pipe.
  return [
    paint("frame", body, ...lips, ...stem, face(flange(12), [-half, 0, 0], [-1, 0, 0]), face(flange(12), [half, 0, 0], [1, 0, 0])), studs,
    paint("skid", rod("y", r + 0.028, g.y - 0.04, g.y + 0.042, { edge: 0.004 }), rod("y", 0.105, 0.485, g.y - 0.035, { edge: 0.003 }), rod("x", 0.044, -0.115, 0.13, { at: [0, g.y, wz], edge: 0.003 }), block([0.23, 0.082, 0.07], [0, g.y + 0.001, wz - 0.032], { edge: 0.003 })),
    paint("zinc", ...ring(0.01, 12, r + 0.02, "y", [0, g.y + 0.042, 0], 1, { washer: false, first: 15 })), paint("steel", rod("y", 0.0335, g.y, 0.655)), paint("red", block([0.02, 0.004, 0.15], [0, 0.657, 0])),
  ].map(place);
}

/* ---------- The run ---------- */

/** A 3051 transmitter on its three-valve manifold, standing about the manifold's foot, its face towards +z. */
export function transmitter(): Parts {
  return [
    paint("steel", block([0.12, 0.05, 0.055], [0, 0.03, 0], { edge: 0.003 }), ...[-0.038, 0, 0.038].flatMap((x) => [rod("z", 0.01, 0.025, 0.062, { at: [x, 0.03, 0] }), rod("x", 0.0035, x - 0.022, x + 0.022, { at: [0, 0.03, 0.06] })]), rod("y", 0.044, 0.055, 0.086, { edge: 0.003 })),
    paint("enamel", rod("y", 0.03, 0.084, 0.12), rod("z", 0.056, -0.05, 0.05, { at: [0, 0.155, 0], edge: 0.005 }), rod("z", 0.062, 0.03, 0.056, { at: [0, 0.155, 0] }), rod("z", 0.062, -0.056, -0.03, { at: [0, 0.155, 0] }), rod("x", 0.018, -0.085, 0.085, { at: [0, 0.155, 0] })),
    paint("glass", rod("z", 0.044, 0.05, 0.0572, { at: [0, 0.155, 0] })),
    paint("zinc", rod("x", 0.014, 0.08, 0.1, { at: [0, 0.155, 0], n: 6 })),
  ];
}

/** Everything the meter stands in: straight pipe, conditioner, thermowell, check meter, far valve, risers and posts. */
export function meterRun(): Model {
  const m = new Model("meter-run", 0.35);
  const parts: Parts = [];
  const pipes: Solid[] = [];
  const y0 = -RUN.height;
  const { x: v, half } = VALVE;
  const long = FLANGES[12]!.long;
  const straight = (a: number, b: number, welds: number[] = []) => pipes.push(rod("x", OD[12]! / 2, a, b, { edge: 0 }), ...[a, b, ...welds].map((x) => bead(12, [x, 0, 0], [1, 0, 0])));
  const mate = (x: number, to: 1 | -1) => {
    // The pipe's half of a joint whose other half belongs to the meter or the valve.
    pipes.push(face(flange(12), [x + to * 0.0045, 0, 0], [-to, 0, 0]));
    const f = FLANGES[12]!;
    const studs = Array.from({ length: f.bolts }, (_, i) => {
      const a = TAU * ((i + 0.5) / f.bolts);
      const p: Vec3 = [x, (f.circle / 2) * Math.cos(a), (f.circle / 2) * Math.sin(a)];
      const reach = f.thick + 0.0064;
      return fuse(rod("x", f.bolt / 2, x - reach, x + reach, { edge: 0, at: [0, p[1], p[2]] }), face(nut(f.bolt, { washer: false, stud: 0.012 }), [x + to * (reach + 0.0045), p[1], p[2]], [to, 0, 0]), face(nut(f.bolt, { washer: false, stud: 0.012 }), [x - to * reach, p[1], p[2]], [-to, 0, 0]));
    });
    parts.push(paint("zinc", ...studs), paint("bronze", rod("x", f.raised / 2 + 0.012, x, x + to * 0.0045, { edge: 0 })));
  };
  // From the valve, through a plate of holes that evens the flow, to the meter; and on past the well to the check meter.
  mate(v - half, -1);
  mate(v + half, 1);
  straight(v + half + long, RUN.plate - long - 0.02, [-3.0]);
  parts.push(...flanged(12, [RUN.plate, 0, 0], [1, 0, 0], "piping"));
  parts.push(paint("steel", rod("x", 0.232, RUN.plate - 0.02, RUN.plate + 0.02)));
  straight(RUN.plate + long, BODY.from - long);
  mate(BODY.from, -1);
  mate(BODY.to, 1);
  const check = RUN.check;
  straight(BODY.to + long, check - 0.33 - long, [1.9]);
  mate(check - 0.33, -1);
  mate(check + 0.33, 1);
  straight(check + 0.33 + long, RUN.far - half - long);
  parts.push(...flanged(12, [RUN.far - half, 0, 0], [1, 0, 0], "piping"), ...flanged(12, [RUN.far + half, 0, 0], [1, 0, 0], "piping"), ...shift(valve(12, { operator: "gas", body: "piping" }), [RUN.far, 0, 0]));
  // Risers: down through the gravel at both ends.
  const [a, b] = [v - half - long - 0.9, RUN.far + half + long + 0.9];
  pipes.push(pipe([[v - half - long, 0, 0], [a - 0.46, 0, 0], [a - 0.46, y0 - 0.6, 0]], 12), pipe([[RUN.far + half + long, 0, 0], [b + 0.46, 0, 0], [b + 0.46, y0 - 0.6, 0]], 12));
  parts.push(...[a - 0.46, b + 0.46].map((x) => paint("black", rod("y", OD[12]! / 2 + 0.004, y0 - 0.3, y0 + 0.16, { at: [x, 0, 0] }))));

  // The check meter: four sound paths across the gas, two each way, and the box that times them.
  parts.push(
    paint("piping", cut(rod("x", 0.24, check - 0.25, check + 0.25, { edge: 0.01 }), ...[-1, 1].map((s) => block([0.52, 0.6, 0.1], [check, 0, s * 0.262], { edge: 0 }))), face(flange(12), [check - 0.33, 0, 0], [-1, 0, 0]), face(flange(12), [check + 0.33, 0, 0], [1, 0, 0]), rod("y", 0.045, 0.2, 0.3, { at: [check, 0, 0] })),
    paint("steel", ...[-1, 1].flatMap((s) => [-0.12, -0.04, 0.04, 0.12].map((y, i) => face(fuse(rod("y", 0.024, -0.03, 0.035), rod("y", 0.017, 0.03, 0.085, { n: 6 })), [check + (i % 2 ? 1 : -1) * s * 0.11, y, s * 0.21], [(i % 2 ? 1 : -1) * s * 0.55, 0, s])))),
    paint("enamel", block([0.3, 0.2, 0.22], [check, 0.385, 0], { edge: 0.008, round: 0.03 }), rod("z", 0.075, 0.1, 0.125, { at: [check, 0.385, 0] })),
    paint("black", ...[-1, 1].map((s) => sweep(bend([[check + s * 0.11, 0.12, s * 0.27], [check + s * 0.11, 0.3, s * 0.27], [check + s * 0.11, 0.36, s * 0.1]], 0.05), 0.008, { n: 8 }))),
  );
  // Pressure at the meter, temperature downstream, and the tubing and conduit between.
  const posts = [-0.62, 1.05];
  posts.forEach((x) => {
    parts.push(paint("galvanized", rod("y", 0.03, y0, 0.42, { at: [x, 0, 0.42] }), block([0.2, 0.012, 0.2], [x, y0 + 0.006, 0.42]), block([0.16, 0.1, 0.008], [x, 0.36, 0.4])), ...shift(transmitter(), [x, 0.36, 0.45]));
    parts.push(paint("galvanized", sweep(bend([[x + 0.09, 0.515, 0.45], [x + 0.17, 0.515, 0.45], [x + 0.17, y0 - 0.1, 0.45]], 0.09), 0.0134, { n: 10 })));
  });
  parts.push(
    paint("steel", sweep(bend([[-0.12, 0.225, -0.03], [-0.12, 0.3, -0.03], [-0.62, 0.3, -0.03], [-0.62, 0.3, 0.36], [-0.62, 0.385, 0.42]], 0.04), 0.00635, { n: 10 })),
    paint("steel", rod("y", 0.028, 0.15, 0.24, { at: [RUN.well, 0, 0] }), rod("y", 0.014, 0.24, 0.33, { at: [RUN.well, 0, 0] })),
    paint("enamel", rod("y", 0.05, 0.33, 0.42, { at: [RUN.well, 0, 0] }), rod("y", 0.056, 0.41, 0.44, { at: [RUN.well, 0, 0] })),
    paint("black", sweep(bend([[RUN.well - 0.05, 0.38, 0], [RUN.well - 0.25, 0.38, 0], [RUN.well - 0.25, 0.3, 0.42], [1.05, 0.3, 0.44]], 0.06), 0.009, { n: 8 })),
  );
  // Bleed valves: one on the riser and one past the meter, with their pipes turned up.
  for (const x of [-2.75, 2.0]) parts.push(paint("piping", rod("y", 0.026, 0.12, 0.27, { at: [x, 0, 0] })), ...shift(spin(valve(2, { operator: "lever", body: "piping" }), 90, "z"), [x, 0.42, 0]), paint("piping", rod("y", 0.026, 0.56, 0.95, { at: [x, 0, 0] })));
  for (const x of [v - 0.9, -2.5, -1.2, 1.2, 2.45, 3.95, RUN.far + 0.85]) parts.push(...support(12, [x, 0, 0], y0));
  // Blocks under the heavy pieces, and the bonding cable that ties the run to earth.
  parts.push(paint("concrete", block([0.7, 0.4, 0.6], [v, y0 - 0.16, 0], { edge: 0.02 }), block([0.6, 0.4, 0.6], [0.1, y0 - 0.16, 0], { edge: 0.02 })), paint("frame", ...[v, 0.1].flatMap((x) => [rod("y", 0.057, y0 + 0.04, -0.2 - (x < -1 ? 0.14 : 0), { at: [x, 0, 0] }), block([0.3, 0.02, 0.3], [x, y0 + 0.05, 0])])));
  parts.push(paint("copper", sweep(bend([[-1.35, -0.16, 0.02], [-1.35, -0.3, 0.1], [-1.35, y0 - 0.1, 0.1]], 0.05), 0.006, { n: 8 })));
  m.still("run", paint("piping", ...pipes), ...parts);
  m.marks.pressure = [-0.62, 0.62, 0.45];
  m.marks.check = [check, 0.5, 0];
  return m;
}

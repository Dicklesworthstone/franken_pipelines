/**
 * The products terminal: a floating-roof tank, the loading rack, and the motor-driven gate valve that lets a batch in.
 * Metres, y up. The solver moves the roof, its ladder, the gate and the hoses (web/machines/src/terminal.rs).
 *
 * Sizes: tank 134 x 40 ft in five courses of 96 in, with a single deck in a ring of pontoons, mechanical-shoe seal,
 * 24 in foam dam, 13 m rolling ladder and a stair of 200 mm risers (API 650 Tables 5-17, 5-18 and Appendix C); rack lanes 16 ft
 * wide under a canopy 17 ft clear; Emco E2304 hose loaders (60 in arm, 86 in hose); 12 in class 300 rising-stem gate
 * valve. Pontoon proportions, legs and the valve's insides are estimates of the usual kind.
 */
import { bead, bollard, column, flanged, grating, ladder, mast, member, OD, pipe, rail, shift, spin, support, valve, type Parts } from "./kit";
import { at, bars, bend, block, bore, cut, face, flange, FLANGES, fuse, Model, nut, paint, pane, prism, ring, rod, round, section, sweep, TAU, turn, type Outline, type Solid, type Vec3 } from "./shop";

export const TANK = { r: 20.42, shell: 12.19, ladder: 13.0, rail: 0.45, platform: 13.09, pontoon: 2.5, rim: 0.2 } as const;
const circle = (r: number, y: number, n = 144, from = 0, to = TAU): Vec3[] => Array.from({ length: n + (to - from < TAU - 1e-6 ? 1 : 0) }, (_, i) => {
  const a = from + ((to - from) * i) / n;
  return [r * Math.cos(a), y, r * Math.sin(a)];
});
const hoop = (r: number, y: number, thick: number) => sweep(circle(r, y), thick, { closed: true, n: 8 });
/** Something made at the +x side, facing out, carried round to an angle. */
const round0 = (parts: Parts, a: number): Parts => parts.map((p) => p.rotate([0, (-a * 180) / Math.PI, 0]));

/** Five courses of plate with their welds, and the stair that climbs round them. */
function courses(r: number, H: number, thick: readonly number[]) {
  // Five courses flush inside, each a little thinner than the one under it, on a ring of concrete.
  const outline: Outline = [[r, 0], ...thick.flatMap((t, i): Outline => [[r + t * 1.6, i * 2.438], [r + t * 1.6, (i + 1) * 2.438 - 0.001]]), [r, H]];
  const shell = turn("y", outline, { n: 144 });
  const seams = [...[1, 2, 3, 4].map((i) => hoop(r + thick[i]! * 1.6, i * 2.438, 0.007)), ...thick.flatMap((t, i) => Array.from({ length: 13 }, (_, k) => {
    const a = (TAU * (k + (i % 3) / 3)) / 13;
    return rod("y", 0.007, i * 2.438 + 0.02, (i + 1) * 2.438 - 0.02, { edge: 0, n: 6, at: [(r + t * 1.6 - 0.001) * Math.cos(a), 0, (r + t * 1.6 - 0.001) * Math.sin(a)] });
  }))];
  // The stair climbs round the shell from the ground to the platform, 200 mm at a step.
  const steps = 61;
  const [ri, ro] = [r + 0.1, r + 0.86];
  const turnBy = 0.24 / (r + 0.48);
  const start = -steps * turnBy;
  const up = (k: number): [number, number] => [start + k * turnBy, (k * (H + 0.02)) / steps];
  const treads = Array.from({ length: steps - 1 }, (_, i) => {
    const [a, y] = up(i + 1);
    return grating([ri, -0.13], [ro, 0.13], y, "x").rotate([0, (-a * 180) / Math.PI, 0]);
  });
  const helix = (radius: number, over: number, from = 0): Vec3[] => Array.from({ length: steps + 1 - from }, (_, i) => {
    const [a, y] = up(i + from);
    return [radius * Math.cos(a), y + over, radius * Math.sin(a)];
  });
  const strings = [ri, ro].map((q) => {
    const line = helix(q, 0);
    return fuse(...line.slice(1).map((p, i) => {
      const from = line[i]!;
      return prism("z", pane(0.008, 0.24), 0, Math.hypot(p[0] - from[0], p[2] - from[2]) + 0.01, { edge: 0 }).transform((() => {
        const l = Math.hypot(p[0] - from[0], p[2] - from[2]);
        const [dx, dz, slope] = [(p[0] - from[0]) / l, (p[2] - from[2]) / l, (p[1] - from[1]) / l];
        return [dz, 0, -dx, 0, 0, 1, 0, 0, dx, slope, dz, 0, from[0], from[1] - 0.06, from[2], 1];
      })());
    }));
  });
  const rails = [helix(ro, 0.98, 1), helix(ro, 0.52, 1)].map((line) => sweep(line, 0.0213, { n: 8 }));
  const posts = Array.from({ length: 21 }, (_, i) => {
    const [a, y] = up(1 + i * 3);
    return rod("y", 0.0213, y - 0.1, y + 0.98, { edge: 0, n: 8, at: [ro * Math.cos(a), 0, ro * Math.sin(a)] });
  });
  const hung = Array.from({ length: 11 }, (_, i) => {
    const [a, y] = up(3 + i * 5.5);
    return block([0.86, 0.09, 0.09], [r + 0.43, y - 0.2, 0], { edge: 0 }).rotate([0, (-a * 180) / Math.PI, 0]);
  });
  const base = [paint("concrete", turn("y", [[r - 0.4, -0.6], [r + 0.55, -0.6], [r + 0.55, -0.02], [r + 0.53, 0], [r - 0.4, 0]], { n: 144 })), paint("skid", rod("y", r + 0.05, -0.006, 0.0, { edge: 0, n: 144 }), rod("y", r - 0.001, 0, 0.012, { edge: 0, n: 144 }))];
  return { shell: [paint("tank", shell, ...seams), ...base], stair: [paint("grate", ...treads), paint("galvanized", ...strings, ...hung), paint("yellow", ...rails, ...posts)] };
}

export function tank(): Model {
  const m = new Model("tank", 0.45);
  const { r, shell: H, platform } = TANK;
  const { shell, stair } = courses(r, H, [0.0143, 0.0127, 0.0095, 0.0079, 0.0079]);
  const stiff = [
    // Curb angle at the rim; under it the wind girder, braced, that is also a walk.
    turn("y", [[r, H - 0.09], [r + 0.02, H - 0.09], [r + 0.02, H - 0.012], [r + 0.1, H - 0.012], [r + 0.1, H], [r, H]], { n: 144 }),
    turn("y", [[r + 0.01, H - 1.11], [r + 0.79, H - 1.11], [r + 0.79, H - 1.28], [r + 0.8, H - 1.28], [r + 0.8, H - 1.1], [r + 0.01, H - 1.1]], { n: 144 }),
    ...Array.from({ length: 48 }, (_, i) => prism("z", [[r + 0.01, H - 1.11], [r + 0.01, H - 1.75], [r + 0.07, H - 1.75], [r + 0.72, H - 1.16], [r + 0.72, H - 1.11]], -0.005, 0.005, { edge: 0 }).rotate([0, (360 * i) / 48, 0])),
  ];
  // The gauger's platform over the rim, where the rolling ladder hangs.
  const deck = H + 0.04;
  const stand: Parts = [
    paint("grate", grating([r - 1.0, -1.3], [r + 1.25, 1.3], deck, "z")),
    paint("galvanized", member("C6", [r - 1.0, deck - 0.12, -1.3], [r + 1.25, deck - 0.12, -1.3]), member("C6", [r + 1.25, deck - 0.12, 1.3], [r - 1.0, deck - 0.12, 1.3]), member("C6", [r + 1.2, deck - 0.12, -1.3], [r + 1.2, deck - 0.12, 1.3]), ...[-1.25, 1.25].flatMap((z) => [member("C6", [r + 1.1, deck - 0.2, z], [r + 0.03, deck - 1.5, z]), rod("y", 0.05, deck - 0.1, platform + 0.06, { at: [r - 1.02, 0, Math.sign(z) * 0.5] })]), rod("z", 0.03, -0.56, 0.56, { at: [r - 1.02, platform, 0] })),
    paint("yellow", rail([[r + 1.2, deck, -0.35], [r + 1.2, deck, 1.27], [r - 0.95, deck, 1.27], [r - 0.95, deck, 0.62]]), rail([[r - 0.95, deck, -0.62], [r - 0.95, deck, -1.27], [r + 0.02, deck, -1.27]])),
    // The slotted pole that keeps the roof from turning, and is gauged through.
    paint("galvanized", rod("y", 0.11, 0.3, H + 1.15, { at: [r - 1.35, 0, 0.95] })), paint("skid", rod("y", 0.16, H + 1.13, H + 1.2, { at: [r - 1.35, 0, 0.95] })),
  ];
  // Round the girder a rail for whoever walks it, and foam pourers above the seal, each with its riser.
  const walk = [H - 0.12, H - 0.58].map((y) => sweep(circle(r + 0.78, y, 130, 0.07, TAU - 0.07), 0.019, { n: 6 }));
  const uprights = Array.from({ length: 84 }, (_, i) => {
    const a = 0.07 + ((TAU - 0.14) * i) / 83;
    return rod("y", 0.019, H - 1.1, H - 0.12, { edge: 0, n: 6, at: [(r + 0.78) * Math.cos(a), 0, (r + 0.78) * Math.sin(a)] });
  });
  const foam = Array.from({ length: 6 }, (_, i) => round0([paint("red", block([0.3, 0.6, 0.26], [r + 0.2, H + 0.32, 0]), block([0.36, 0.2, 0.3], [r - 0.05, H + 0.52, 0]), rod("y", 0.057, 1.2, H + 0.1, { edge: 0, at: [r + 0.13, 0, 0] })), paint("galvanized", ...[2.4, 5.2, 8.0].map((y) => block([0.12, 0.05, 0.16], [r + 0.08, y, 0])))], 0.5 + (TAU * i) / 6)).flat();
  const mainRing = paint("red", sweep(circle(r + 0.13, 1.2, 96, 0.5, 0.5 + (TAU * 5) / 6), 0.057, { n: 10 }), pipe([[r + 0.13, 1.2, 0], [r + 0.13, 0.35, 0], [r + 3.6, 0.35, 0]], 4).rotate([0, (-0.5 * 180) / Math.PI, 0]));
  const { manway, nozzle } = openings(r);
  const mixer = round0([paint("white", rod("x", 0.3, r - 0.1, r + 0.2, { at: [0, 0.8, 0] }), rod("x", 0.38, r + 0.18, r + 0.24, { at: [0, 0.8, 0] })), paint("enamel", rod("x", 0.13, r + 0.2, r + 0.7, { at: [0, 0.8, 0] }), rod("x", 0.21, r + 0.68, r + 1.25, { at: [0, 0.8, 0], edge: 0.02 }), block([0.5, 0.3, 0.3], [r + 0.7, 0.8, 0], { edge: 0.02 }))], 2.4);
  m.still("shell", ...shell, paint("tank", ...stiff));
  m.still("stair", ...stair, ...stand, paint("galvanized", ...walk, ...uprights));
  m.still("trim", ...foam, mainRing, ...manway(0.9), ...manway(3.7), ...nozzle(1.45, 16, 7.5), ...nozzle(1.72, 12, 7.5), ...mixer);
  m.moving("roof", ...roof());
  m.moving("ladder", ...rolling());
  // The product itself, seen between the seal and the shell, and level with the floating deck's draught.
  m.moving("product", paint("gasoline", rod("y", r - 0.002, -0.01, 0, { edge: 0, n: 144 })));
  m.marks.roof = [0, 0.8, 0];
  return m;
}

/** Manways, and the fill and draw lines with their valves, at an angle round a shell. */
function openings(r: number) {
  const manway = (a: number) => round0([paint("white", rod("x", 0.32, r - 0.1, r + 0.28, { at: [0, 0.9, 0] }), rod("x", 0.42, r + 0.25, r + 0.275, { at: [0, 0.9, 0] }), rod("x", 0.42, r + 0.28, r + 0.3, { at: [0, 0.9, 0] }), rod("x", 0.5, r - 0.02, r + 0.03, { at: [0, 0.9, 0] })), paint("zinc", ...ring(0.02, 28, 0.375, "x", [r + 0.3, 0.9, 0], 1, { washer: false }))], a);
  const nozzle = (a: number, inches: 12 | 16, far: number) => {
    const v = valve(inches, { operator: "gear", body: "piping" });
    const half = inches === 12 ? 0.419 : 0.4955;
    const y = 0.55;
    const x = r + 0.35 + FLANGES[inches]!.long + half;
    return round0([paint("white", rod("x", OD[inches]! / 2, r - 0.1, r + 0.4, { edge: 0, at: [0, y, 0] }), rod("x", OD[inches]! * 0.95, r - 0.02, r + 0.028, { at: [0, y, 0] })), ...flanged(inches, [x - half, y, 0], [1, 0, 0], "piping"), ...shift(v, [x, y, 0]), ...flanged(inches, [x + half, y, 0], [1, 0, 0], "piping"), paint("piping", rod("x", OD[inches]! / 2, x + half + 0.15, r + far, { edge: 0, at: [0, y, 0] })), ...support(inches, [r + far * 0.78, y, 0], 0)], a);
  };
  return { manway, nozzle };
}

export const CONE = { r: 12.19, shell: 12.19, slope: 1 / 6 } as const;
/** An 80 ft tank with a cone roof, for a product too heavy to need a floating one: API 650, roof plates lapped 1 in 6. */
export function coneTank(): Model {
  const m = new Model("cone-tank", 0.45);
  const { r, shell: H, slope } = CONE;
  const { shell, stair } = courses(r, H, [0.0095, 0.0079, 0.0079, 0.0064, 0.0064]);
  const top = H + slope * r;
  const high = (q: number) => top - slope * q;
  const roof = turn("y", [[0, top], [0, top + 0.005], [r + 0.05, high(r + 0.05) + 0.005], [r + 0.05, high(r + 0.05)]], { n: 144 });
  const curb = turn("y", [[r, H - 0.08], [r + 0.075, H - 0.08], [r + 0.075, H - 0.07], [r + 0.012, H - 0.07], [r + 0.012, H], [r, H]], { n: 144 });
  // Lap seams of the roof plates run straight across it.
  const laps = Array.from({ length: 11 }, (_, i) => {
    const z = -r + ((i + 0.5) * 2 * r) / 11;
    const half = Math.sqrt(r * r - z * z) - 0.06;
    const n = 24;
    return sweep(Array.from({ length: n + 1 }, (_, k): Vec3 => {
      const x = -half + (2 * half * k) / n;
      return [x, high(Math.hypot(x, z)) + 0.006, z];
    }), 0.007, { n: 5 });
  });
  const vent = (x: number, z: number, d: number) => fuse(rod("y", d / 2, high(Math.hypot(x, z)) - 0.05, high(Math.hypot(x, z)) + 0.45, { at: [x, 0, z] }), rod("y", d * 0.95, high(Math.hypot(x, z)) + 0.4, high(Math.hypot(x, z)) + 0.62, { at: [x, 0, z], edge: 0.03 }));
  const walk = [H + 0.14 + 0.98, H + 0.14 + 0.5].map((y) => sweep(circle(r - 0.12, y, 120, 0.1, TAU - 0.05), 0.0213, { n: 8 }));
  const uprights = Array.from({ length: 60 }, (_, i) => {
    const a = 0.1 + ((TAU - 0.15) * i) / 59;
    return rod("y", 0.0213, high(r - 0.12), H + 1.12, { edge: 0, n: 8, at: [(r - 0.12) * Math.cos(a), 0, (r - 0.12) * Math.sin(a)] });
  });
  const { manway, nozzle } = openings(r);
  const deck = H + 0.04;
  m.still("shell", ...shell, paint("tank", roof, curb, ...laps), paint("tank", vent(0, 0, 0.5), vent(4.4, 1.6, 0.25), vent(-6.5, -3, 0.25)));
  m.still(
    "stair", ...stair, paint("yellow", ...walk, ...uprights),
    paint("grate", grating([r - 0.25, -1.0], [r + 1.0, 1.0], deck + 0.14, "z")), paint("yellow", rail([[r + 0.96, deck + 0.14, -0.3], [r + 0.96, deck + 0.14, 0.97], [r - 0.12, deck + 0.14, 0.97]])),
    paint("galvanized", member("C6", [r - 0.2, deck, -0.95], [r + 1.0, deck, -0.95]), member("C6", [r + 1.0, deck, 0.95], [r - 0.2, deck, 0.95]), ...[-0.9, 0.9].map((z) => member("C6", [r + 0.9, deck - 0.1, z], [r + 0.03, deck - 1.2, z]))),
    paint("tank", rod("y", 0.3, high(r - 1.3) - 0.05, high(r - 1.3) + 0.3, { at: [r - 1.3, 0, 0.3] }), rod("y", 0.36, high(r - 1.3) + 0.29, high(r - 1.3) + 0.33, { at: [r - 1.3, 0, 0.3] })),
  );
  m.still("trim", ...manway(0.9), ...manway(3.7), ...nozzle(1.4, 12, 6), ...nozzle(1.78, 12, 6));
  return m;
}

/** The roof, standing about the middle of its deck plate: it floats on the pontoons round it. */
function roof(): Parts {
  const { r, pontoon, rim, rail: height } = TANK;
  const out = r - rim;
  const inner = out - pontoon;
  const cells = 24;
  const deck = turn("y", [[0, 0], [inner, 0], [inner, 0.005], [0, 0.005]], { n: 96 });
  // Plates of the single deck lap one another, which shows as long straight seams.
  const laps = Array.from({ length: 15 }, (_, i) => {
    const z = -inner + ((i + 0.5) * 2 * inner) / 15;
    const half = Math.sqrt(inner * inner - z * z) - 0.05;
    return bars([[[2 * half, 0.006, 0.03], [0, 0.007, z]]]);
  });
  const ringOf = turn("y", [[inner, -0.22], [out, -0.36], [out, 0.39], [inner, 0.24]], { n: 144 });
  const bulk = Array.from({ length: cells }, (_, i) => bars([[[pontoon - 0.1, 0.012, 0.03], [(inner + out) / 2, 0, 0]]]).rotate([0, 0, 3.4]).translate([0.05, 0.315 - 0.0, 0]).translate([0, -((inner + out) / 2) * Math.sin((3.4 * Math.PI) / 180), 0]).rotate([0, (360 * i) / cells, 0]));
  const hatches = Array.from({ length: cells }, (_, i) => fuse(rod("y", 0.26, 0.28, 0.46, { at: [(inner + out) / 2 + 0.4, 0, 0] }), rod("y", 0.3, 0.45, 0.475, { at: [(inner + out) / 2 + 0.4, 0, 0] })).rotate([0, (360 * (i + 0.5)) / cells, 0]));
  // The seal: hanging shoes against the shell, a fabric between, a wiper above; and the dam that holds foam over it.
  const shoes = turn("y", [[r - 0.012, -0.75], [r - 0.004, -0.75], [r - 0.004, 0.45], [r - 0.012, 0.45]], { n: 144 });
  const fabric = turn("y", [[out, 0.33], [r - 0.01, 0.4], [r - 0.01, 0.41], [out, 0.35]], { n: 144 });
  const wiper = turn("y", [[out - 0.02, 0.39], [r - 0.002, 0.82], [r - 0.002, 0.835], [out - 0.03, 0.4]], { n: 144 });
  const dam = turn("y", [[out - 0.62, 0.34], [out - 0.612, 0.34], [out - 0.612, 0.97], [out - 0.62, 0.97]], { n: 144 });
  const knees = Array.from({ length: 48 }, (_, i) => prism("z", [[out - 0.63, 0.35], [out - 0.63, 0.85], [out - 0.66, 0.85], [out - 0.98, 0.34]], -0.004, 0.004, { edge: 0 }).rotate([0, 7.5 * i, 0]));
  const legs = [[inner * 0.32, 6], [inner * 0.66, 12], [(inner + out) / 2 - 0.3, 18]].flatMap(([q, n]) => Array.from({ length: n! }, (_, i) => {
    const a = (TAU * (i + 0.5)) / n!;
    return fuse(rod("y", 0.057, -0.1, 0.75, { edge: 0, n: 12 }), rod("y", 0.0445, 0.7, 1.2, { edge: 0, n: 12 }), rod("z", 0.012, -0.09, 0.09, { at: [0, 0.82, 0], n: 6 }), block([0.3, 0.01, 0.3], [0, 0.011, 0], { edge: 0 })).translate([q! * Math.cos(a), 0, q! * Math.sin(a)]);
  }));
  // Rails for the ladder's foot, the drain in the middle, vents and manways.
  const [a, b] = [r - 1.02 - TANK.ladder, r - 1.02 - Math.sqrt(TANK.ladder ** 2 - 11.0 ** 2)];
  const track = [-0.42, 0.42].flatMap((z) => [member("C6", [a - 0.5, height - 0.1, z], [b + 0.3, height - 0.1, z]), ...Array.from({ length: 5 }, (_, i) => member("C6", [a + ((b - a) * i) / 4, 0.0, z], [a + ((b - a) * i) / 4, height - 0.14, z], [0, 0, 1]))]);
  const ties = Array.from({ length: 8 }, (_, i) => member("C6", [a + ((b - a) * i) / 7, height - 0.1, -0.42], [a + ((b - a) * i) / 7, height - 0.1, 0.42]));
  const fitted = [fuse(rod("y", 0.38, 0, 0.35), rod("y", 0.46, 0.34, 0.37)).translate([-5.5, 0, 4]), fuse(rod("y", 0.38, 0, 0.35), rod("y", 0.46, 0.34, 0.37)).translate([-4, 0, -7]), fuse(rod("y", 0.1, 0, 0.7), rod("y", 0.2, 0.68, 0.8)).translate([3, 0, 5]), fuse(rod("y", 0.1, 0, 0.7), rod("y", 0.2, 0.68, 0.8)).translate([-9, 0, 1])];
  return [
    paint("tank", deck, ringOf, ...laps, ...bulk), paint("tank", dam, ...knees), paint("tank", ...hatches, ...fitted), paint("galvanized", ...legs, ...track, ...ties, shoes),
    paint("rubber", fabric, wiper), paint("grate", block([0.9, 0.04, 0.9], [0, 0.02, 0])), paint("zinc", rod("y", 0.16, 0.36, 0.5, { at: [r - 1.35, 0, 0.95] })),
  ];
}

/** The rolling ladder about its hinge, lying along -x: the solver tips it as the roof falls. */
function rolling(): Parts {
  const L = TANK.ladder;
  const side = [-0.38, 0.38].flatMap((z) => [block([L, 0.16, 0.012], [-L / 2, 0, z], { edge: 0 }), rod("x", 0.019, -L, 0, { edge: 0, n: 8, at: [0, 0.86, z] }), ...Array.from({ length: 9 }, (_, i) => rod("y", 0.016, 0, 0.86, { edge: 0, n: 8, at: [-0.4 - (i * (L - 0.8)) / 8, 0, z] })), ...Array.from({ length: 8 }, (_, i) => {
    const [a, b] = [-0.4 - (i * (L - 0.8)) / 8, -0.4 - ((i + 1) * (L - 0.8)) / 8];
    return sweep(i % 2 ? [[a, 0.05, z], [b, 0.84, z]] : [[a, 0.84, z], [b, 0.05, z]], 0.011, { n: 6 });
  })]);
  const n = 46;
  // Treads stay level because both ends of each ride on a bar that keeps parallel with the ladder.
  const treads = Array.from({ length: n }, (_, i) => block([0.16, 0.03, 0.73], [-0.25 - (i * (L - 0.5)) / (n - 1), 0.02, 0], { edge: 0 }).rotate([0, 0, 0]));
  const foot = [-0.42, 0.42].map((z) => fuse(rod("z", 0.1, z - 0.03, z + 0.03, { at: [-L, 0, 0] }), rod("z", 0.12, z - Math.sign(z) * 0.03, z - Math.sign(z) * 0.045, { at: [-L, 0, 0] })));
  return [paint("galvanized", ...side, rod("z", 0.025, -0.5, 0.5, { at: [-L, 0, 0] }), rod("z", 0.03, -0.45, 0.45)), paint("grate", ...treads), paint("bronze", ...foot)];
}

/* ---------- Loading rack ---------- */

export const RACK = { z: 3.05, half: 0.6, clear: 5.2, long: 13.4, lane: 6.1, arms: [1.45, 0.7, -0.05, -0.8], riser: [2.5, 2.78, 2.5, 2.78], reach: 1.52, hose: 2.18, park: { x: [-0.11, -0.41, -0.71, -1.01], y: 0.88, z: 2.5 } } as const;
/** Two lanes under a canopy, an island between them, and on it the meters, presets and hose arms. x runs with the lane. */
export function rack(): Model {
  const m = new Model("rack", 0.4);
  const { z, half, clear, long } = RACK;
  const [L, W] = [long / 2, 6.2];
  const islands = [z, z + RACK.lane].map((c) => prism("y", round([[-L, c - half], [L, c - half], [L, c + half], [-L, c + half]], half * 0.9), -0.3, 0.16, { edge: 0.02 }));
  const posts = [-L + 1.2, 0, L - 1.2].flatMap((x) => [z, z + RACK.lane].map((c) => column("W10", [x, 0.16, c], clear + 0.25)));
  const beams = [
    ...[z, z + RACK.lane].map((c) => member("W14", [-L + 0.2, clear + 0.42, c], [L - 0.2, clear + 0.42, c])),
    ...[-L + 1.2, -L / 3, 0, L / 3, L - 1.2].map((x) => member("W14", [x, clear + 0.78, z - 4.6], [x, clear + 0.78, z + RACK.lane + 2.2])),
    ...Array.from({ length: 9 }, (_, i) => z - 4.5 + (i * (RACK.lane + 6.6)) / 8).map((c) => member("C8", [-L, clear + 1.08, c], [L, clear + 1.08, c])),
  ];
  const middle = z + (RACK.lane - 2.4) / 2;
  const deep = (RACK.lane + 7.0) / 2;
  const roof = prism("x", Array.from({ length: 84 }, (_, i): [number, number] => {
    const k = i < 42 ? i : 83 - i;
    const c = middle - deep + (k * 2 * deep) / 41;
    return [c, clear + 1.2 + (k % 2 ? 0.035 : 0) + (i < 42 ? 0 : 0.004)];
  }), -L - 0.3, L + 0.3, { edge: 0 });
  const fascia = [
    ...[-1, 1].map((s) => block([2 * L + 0.7, 0.85, 0.05], [0, clear + 0.95, middle + s * (deep + 0.03)], { edge: 0.004 })), ...[-1, 1].map((s) => block([0.05, 0.85, 2 * deep], [s * (L + 0.33), clear + 0.95, middle], { edge: 0.004 })),
  ];
  const stripes = [...[-1, 1].map((s) => block([2 * L + 0.72, 0.14, 0.06], [0, clear + 0.74, middle + s * (deep + 0.03)], { edge: 0 })), ...[-1, 1].map((s) => block([0.06, 0.14, 2 * deep + 0.06], [s * (L + 0.33), clear + 0.74, middle], { edge: 0 }))];
  const lamps = [-L / 2, 0, L / 2].flatMap((x) => [z - 2.4, z + 3.0].map((c): Vec3 => [x + 0.9, clear + 0.93, c]));
  // Four products come up the island, each through a strainer, a meter and a valve that a preset works in two stages.
  const works: Parts = [];
  const metal: Solid[] = [];
  RACK.arms.forEach((x, i) => {
    const c = z + 0.16;
    metal.push(
      pipe([[x - 0.05, -0.2, c + 0.2], [x - 0.05, 0.55, c + 0.2], [x - 0.05, 0.55, c - 0.02]], 4, { radius: 0.15 }), rod("x", 0.11, x - 0.2, x + 0.1, { at: [0, 0.75, c + 0.02], edge: 0.01 }), rod("y", 0.057, 0.55, 0.75, { at: [x - 0.05, 0, c] }),
      pipe([[x, 1.15, c - 0.02], [x, 1.62, c - 0.02], [x, 1.62, z - 0.3], [x, RACK.riser[i]!, z - 0.3]], 4, { radius: 0.13 }),
    );
    works.push(
      paint("enamel", rod("x", 0.165, x - 0.15, x + 0.15, { at: [0, 0.95, c], edge: 0.01 }), rod("x", 0.21, x - 0.02, x + 0.02, { at: [0, 0.95, c] }), rod("y", 0.07, 1.05, 1.2, { at: [x, 0, c] })), paint("zinc", ...ring(0.012, 12, 0.19, "x", [x + 0.02, 0.95, c], 1, { washer: false })),
      paint("skid", rod("y", 0.055, 1.72, 1.94, { at: [x, 0, z - 0.02] }), rod("z", 0.07, z - 0.12, z + 0.1, { at: [x, 1.62, 0] })), paint((["red", "white", "yellow", "enamel"] as const)[i]!, rod("y", 0.0585, 2.05, 2.25, { at: [x, 0, z - 0.3] })),
    );
  });
  const presets = [2.35, -1.75].flatMap((x): Parts => [paint("frame", block([0.46, 0.6, 0.3], [x, 1.5, z - 0.38], { edge: 0.01 }), rod("y", 0.045, 0.16, 1.22, { at: [x, 0, z - 0.38] })), paint("glass", block([0.3, 0.14, 0.01], [x, 1.63, z - 0.531])), paint("black", ...Array.from({ length: 12 }, (_, i) => block([0.03, 0.022, 0.012], [x - 0.07 + (i % 4) * 0.045, 1.47 - Math.floor(i / 4) * 0.036, z - 0.532])))]);
  const extras: Parts = [
    // Ground clamp on its reel, a stop button, an extinguisher, a drain across the lane and posts at the island's ends.
    paint("red", block([0.16, 0.2, 0.1], [-2.85, 1.35, z - 0.45]), rod("y", 0.09, 0.2, 0.78, { at: [-3.6, 0, z], edge: 0.02 })), paint("yellow", rod("z", 0.16, z - 0.5, z - 0.38, { at: [-2.4, 1.75, 0] }), ...[-L - 0.1, L + 0.1].flatMap((x) => [z, z + RACK.lane].map((c) => bollard([x, 0, c])))),
    paint("frame", rod("y", 0.045, 0.16, 1.9, { at: [-2.4, 0, z - 0.3] }), rod("y", 0.045, 0.16, 1.5, { at: [-2.85, 0, z - 0.36] })),
    // Dead couplers on a rail, where the hoses hang between trucks.
    paint("skid", block([1.5, 0.08, 0.06], [-0.56, RACK.park.y, RACK.park.z + 0.17]), ...[0.12, -1.24].map((x) => rod("y", 0.03, 0.16, RACK.park.y, { at: [x, 0, RACK.park.z + 0.17] }))), paint("aluminium", ...RACK.park.x.map((x) => rod("z", 0.05, RACK.park.z, RACK.park.z + 0.15, { at: [x, RACK.park.y, 0] }))),
    ...[z - 2.45, z + 3.05].map((c) => paint("grate", grating([-L + 0.6, c - 0.18], [L - 0.6, c + 0.18], 0.002, "z"))),
  ];
  const vapour = [pipe([[-1.4, -0.2, z + 0.3], [-1.4, 2.9, z + 0.3], [-1.4, 2.9, z - 0.3]], 4, { radius: 0.15 })];
  m.still("rack", paint("concrete", ...islands, ...posts.map((p) => p.concrete)), paint("white", ...posts.map((p) => p.steel), ...beams), paint("zinc", ...posts.map((p) => p.zinc)), paint("roofing", roof), paint("white", ...fascia), paint("trim", ...stripes), paint("skid", ...lamps.map((p) => block([0.6, 0.1, 0.34], [p[0], p[1] - 0.12, p[2]], { edge: 0.01 }))), paint("lamp", ...lamps.map((p) => block([0.5, 0.01, 0.26], [p[0], p[1] - 0.175, p[2]]))), paint("piping", ...metal, ...vapour), ...works, ...presets, ...extras);
  // One arm: it swings about its riser, a sprung cylinder carries it, and the page hangs the hose from its end.
  const e = RACK.reach;
  m.moving("arm", paint("aluminium", rod("y", 0.057, -0.1, 0.1), rod("y", 0.082, 0.06, 0.16), pipe([[0, 0.12, 0], [0, 0.26, 0], [e, 0.26, 0], [e, 0.1, 0]], 4, { radius: 0.13 }), rod("y", 0.07, 0.08, 0.16, { at: [e, 0, 0] })), paint("skid", rod("x", 0.05, 0.15, 0.85, { at: [0, 0.42, 0] }), block([0.05, 0.2, 0.05], [0.18, 0.34, 0]), block([0.05, 0.2, 0.05], [0.95, 0.34, 0])), paint("chrome", rod("x", 0.016, 0.8, 0.98, { at: [0, 0.42, 0] })));
  m.moving("coupler", paint("aluminium", rod("z", 0.062, -0.02, 0.2), rod("z", 0.085, -0.06, 0.02)), paint("bronze", rod("z", 0.066, 0.1, 0.13)), paint("black", sweep(bend([[0.07, 0.02, 0.05], [0.16, 0.08, 0.05], [0.16, 0.08, 0.2]], 0.04), 0.012, { n: 8 }), sweep(bend([[-0.07, 0, 0.12], [-0.13, 0, 0.12], [-0.13, 0, 0.2], [0.13, 0, 0.2], [0.13, 0, 0.12], [0.07, 0, 0.12]], 0.03), 0.01, { n: 8 })));
  return m;
}

/* ---------- The receipt valve ---------- */

export const GATE = { bore: 0.1515, travel: 0.318, half: 0.381, bonnet: 0.62, nut: 1.32, lead: 0.0254, height: 1.0 } as const;
/** A 12 in rising-stem gate valve with a motor on top, a quarter cut away, about the middle of its bore; flow along x. */
export function gateValve(): Model {
  const m = new Model("gate-valve", 0.2);
  const g = GATE;
  const [neck, wall] = [0.2, 0.245];
  const body = fuse(turn("x", round([[0, -g.half + 0.01], [neck, -g.half + 0.01], [neck, -0.24], [wall, -0.16], [wall, 0.16], [neck, 0.24], [neck, g.half - 0.01], [0, g.half - 0.01]], [0, 0, 0.03, 0.05, 0.05, 0.03, 0, 0])), face(flange(12), [-g.half, 0, 0], [-1, 0, 0]), face(flange(12), [g.half, 0, 0], [1, 0, 0]), prism("y", round([[-0.12, -0.245], [0.12, -0.245], [0.12, 0.245], [-0.12, 0.245]], 0.1), 0, g.bonnet - 0.04), prism("y", round([[-0.19, -0.31], [0.19, -0.31], [0.19, 0.31], [-0.19, 0.31]], 0.12), g.bonnet - 0.085, g.bonnet - 0.0015, { edge: 0.003 }));
  const room = [bore("x", g.bore, -0.5, 0.5), prism("y", round([[-0.062, -0.196], [0.062, -0.196], [0.062, 0.196], [-0.062, 0.196]], 0.05), -0.19, g.bonnet + 0.01, { edge: 0 })];
  const bonnet = cut(paint("piping", prism("y", round([[-0.19, -0.31], [0.19, -0.31], [0.19, 0.31], [-0.19, 0.31]], 0.12), g.bonnet + 0.0015, g.bonnet + 0.045, { edge: 0.003 }), rod("y", 0.12, g.bonnet, g.bonnet + 0.1), rod("y", 0.075, g.bonnet + 0.05, g.bonnet + 0.27)), paint("steel", prism("y", round([[-0.062, -0.196], [0.062, -0.196], [0.062, 0.196], [-0.062, 0.196]], 0.05), g.bonnet - 0.1, g.bonnet + 0.03, { edge: 0 }), bore("y", 0.0225, 0, 2)));
  const packing = paint("bronze", rod("y", 0.045, g.bonnet + 0.12, g.bonnet + 0.24, { inner: 0.0222, edge: 0 }));
  const seats = [-1, 1].map((s) => paint("steel", rod("x", 0.178, s * 0.041, s * 0.075, { inner: g.bore, edge: 0.001 }).rotate([0, 0, s * 3])));
  const opening = fuse(prism("y", [[0, 0], [0.7, 0.0], [0.7, 0.8], [-0.7, 0.8], [-0.7, 0]].map(([x, z]): [number, number] => [x! * 0.4, z!]), -0.24, g.bonnet + 0.5, { edge: 0 }));
  const yoke = [-1, 1].map((s) => prism("x", round([[s * 0.07, g.bonnet + 0.26], [s * 0.13, g.bonnet + 0.3], [s * 0.13, g.nut - 0.14], [s * 0.1, g.nut - 0.06], [s * 0.06, g.nut - 0.06], [s * 0.085, g.nut - 0.16], [s * 0.085, g.bonnet + 0.34], [s * 0.055, g.bonnet + 0.3]], 0.015), -0.045, 0.045, { edge: 0.004 }));
  const head = [
    paint("piping", ...yoke, rod("y", 0.16, g.nut - 0.07, g.nut - 0.04)),
    // The actuator: a worm box over the stem, its motor to one side, a wheel for working it by hand, and its own controls.
    paint("cab", cut(fuse(rod("y", 0.155, g.nut - 0.04, g.nut + 0.2, { edge: 0.01 }), block([0.34, 0.2, 0.3], [0, g.nut + 0.09, -0.16], { edge: 0.02, round: 0.04 }), rod("x", 0.1, 0.12, 0.52, { at: [0, g.nut + 0.09, -0.2], edge: 0.02 }), rod("x", 0.12, 0.46, 0.5, { at: [0, g.nut + 0.09, -0.2] }), block([0.24, 0.26, 0.16], [-0.26, g.nut + 0.09, -0.1], { edge: 0.015, round: 0.04 })), bore("y", 0.03, 0, 3))),
    paint("glass", block([0.13, 0.08, 0.01], [-0.26, g.nut + 0.14, -0.017])), paint("red", rod("z", 0.018, -0.02, 0.01, { at: [-0.3, g.nut + 0.03, 0] })), paint("black", rod("z", 0.018, -0.02, 0.01, { at: [-0.22, g.nut + 0.03, 0] })),
    paint("galvanized", rod("y", 0.03, g.nut + 0.2, g.nut + 0.9, { inner: 0.025, at: [0, 0, 0] })),
  ];
  const studs = [...Array.from({ length: 14 }, (_, i) => {
    const a = (TAU * (i + 0.5)) / 14;
    return fuse(nut(0.022, { stud: 0.01 }), nut(0.022).mirror([0, 1, 0]).translate([0, -0.13, 0])).translate([0.155 * Math.sign(Math.cos(a)) * Math.min(1, Math.abs(Math.cos(a)) * 1.25), g.bonnet + 0.045, 0.27 * Math.sin(a)]);
  })];
  m.still("gate-body", ...section([cut(paint("piping", body), paint("steel", ...room)), bonnet, packing, ...seats], opening), ...head, cut(paint("zinc", ...studs), paint("zinc", opening)));
  // The wedge and its stem rise together; the nut that lifts them turns in the actuator, once for each inch.
  const wedge = cut(prism("z", [[-0.056, 0.185], [0.056, 0.185], [0.0385, -0.178], [-0.0385, -0.178]], -0.185, 0.185, { edge: 0.002 }), bore("x", 0.1, 0.02, 0.2), bore("x", 0.1, -0.2, -0.02));
  const shape = cut(wedge, cut(block([0.4, 0.8, 0.8]), rod("x", 0.182, -0.3, 0.3, { edge: 0 }), block([0.4, 0.4, 0.364], [0, 0.2, 0])));
  const thread = Array.from({ length: 30 }, (_, i) => rod("y", 0.0205, 0.78 + i * 0.0254, 0.7905 + i * 0.0254, { edge: 0.0035 }));
  m.moving("gate", paint("steel", shape, block([0.05, 0.05, 0.07], [0, 0.2, 0])), paint("chrome", rod("y", 0.02, 0.19, 0.78), rod("y", 0.0165, 0.77, 1.56), ...thread));
  m.moving("nut", paint("bronze", rod("y", 0.052, g.nut - 0.036, g.nut + 0.18, { inner: 0.021, n: 40 }), rod("y", 0.09, g.nut + 0.05, g.nut + 0.09, { inner: 0.03, n: 40 })));
  m.still(
    "risers",
    ...[-1, 1].flatMap((s): Parts => [
      ...flanged(12, [s * g.half, 0, 0], [s, 0, 0], "piping"), paint("piping", pipe([[s * 0.52, 0, 0], [s * 1.75, 0, 0], [s * 1.75, -1.4, 0]], 12)), ...support(12, [s * 0.98, 0, 0], -g.height),
      paint("skid", rod("y", OD[12]! / 2 + 0.03, -1.02, -0.95, { at: [s * 1.75, 0, 0] })),
    ]),
    paint("concrete", block([4.6, 0.3, 1.3], [0, -1.09, 0], { edge: 0.02 })), paint("frame", ...[-0.09, 0.09].map((z) => rod("y", 0.03, -1, -0.24, { at: [0, 0, z] }))),
  );
  m.marks.gate = [0, 0.1, 0.2];
  return m;
}
/** Around the tank: a stretch of the lines between it and the rack, a pump on its base, and a light. */
export function pumps(): Model {
  const m = new Model("pumps", 0.4);
  const one = (z: number): Parts => {
    const y = 0.95;
    const impeller = fuse(turn("z", round([[0, -0.2], [0.2, -0.2], [0.34, -0.11], [0.36, 0], [0.34, 0.11], [0.2, 0.2], [0, 0.2]], [0, 0.05, 0.05, 0.05, 0.05, 0.05, 0])), rod("y", 0.17, 0, 0.55), rod("x", 0.17, -0.6, 0));
    return [
      paint("concrete", block([2.9, 0.5, 1.1], [0.55, 0.05, z], { edge: 0.02 })), paint("skid", block([2.7, 0.14, 0.85], [0.55, 0.37, z])),
      paint("enamel", impeller.rotate([0, 0, 0]).translate([-0.35, y, z]), rod("x", 0.12, -0.3, 0.35, { at: [0, y, z] }), block([0.3, 0.5, 0.4], [-0.3, 0.65, z]), block([0.24, 0.42, 0.35], [0.25, 0.6, z])),
      paint("yellow", rod("x", 0.16, 0.4, 0.72, { at: [0, y, z] })), paint("cab", rod("x", 0.27, 0.8, 1.6, { at: [0, y, z], edge: 0.015 }), rod("x", 0.25, 1.6, 1.78, { at: [0, y, z], edge: 0.03 }), block([0.3, 0.24, 0.2], [1.15, y + 0.1, z + 0.34]), block([0.7, 0.4, 0.5], [1.2, 0.62, z])),
      ...flanged(12, [-0.95 - 0.001, y, z], [1, 0, 0], "piping"), ...flanged(12, [-0.35, y + 0.55, z], [0, 1, 0], "piping"),
      paint("piping", pipe([[-3.6, y, z], [-1.1, y, z]], 12), pipe([[-0.35, y + 0.7, z], [-0.35, 2.3, z], [-0.35, 2.3, z - 2.0]], 12)), ...support(12, [-2.3, y, z], 0),
      ...shift(spin(valve(12, { operator: "gear", body: "piping" }), 0), [-3.6 - 0.57, y, z]), ...flanged(12, [-3.6 - 0.151, y, z], [1, 0, 0], "piping"),
    ];
  };
  m.still("pumps", ...[0, 2.4, 4.8].flatMap(one), paint("piping", rod("z", OD[16]! / 2, -3.2, 6, { edge: 0, at: [-5.6, 0.95, 0] }), rod("z", OD[16]! / 2, -4.4, 4.8, { edge: 0, at: [-0.35, 2.3, -2.0 + 0] }), bead(16, [-5.6, 0.95, 1.2], [0, 0, 1])), ...[-1.2, 3.6].flatMap((z) => support(16, [0, 0.95, 0], 0, "z").map((p) => p.translate([-5.6, 0, z]))));
  m.moving("light", ...mast(9, 2));
  m.moving("steps", paint("galvanized", ladder(1.6, false)));
  return m;
}

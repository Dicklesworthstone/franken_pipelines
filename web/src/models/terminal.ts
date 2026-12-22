/**
 * The products terminal: a floating-roof tank, the loading rack, and the motor-driven gate valve that lets a batch in.
 * Metres, y up. The solver moves the roof, its ladder, the gate and the hoses (web/machines/src/terminal.rs).
 *
 * Sizes: tank 134 x 40 ft in five courses of 96 in, with a single deck in a ring of pontoons, mechanical-shoe seal,
 * 24 in foam dam, 13 m rolling ladder and a stair of 200 mm risers (API 650 Tables 5-17, 5-18 and Appendix C); rack lanes 16 ft
 * wide under a canopy 17 ft clear; Emco E2304 hose loaders (60 in arm, 86 in hose); 12 in class 300 rising-stem gate
 * valve. Pontoon proportions, legs and the valve's insides are estimates of the usual kind.
 */
import { bead, bollard, column, drain, flanged, grating, head, ladder, mast, member, OD, pipe, rail, shift, spin, support, valve, type Parts } from "./kit";
import { at, ball, bars, bend, block, bore, cast, cut, face, flange, FLANGES, fuse, Manifold, meet, Model, nut, paint, pane, prism, ring, rod, round, section, sweep, TAU, turn, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";
import { LANES } from "./drain-plan";
import { gauge } from "./seat";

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
  const foam = Array.from({ length: 6 }, (_, i) => round0([paint("red", block([0.3, 0.6, 0.26], [r + 0.2, H + 0.32, 0]), block([0.36, 0.2, 0.3], [r - 0.05, H + 0.52, 0]), rod("y", 0.057, 1.55, H + 0.1, { edge: 0, at: [r + 0.13, 0, 0] })), paint("galvanized", ...[2.4, 5.2, 8.0].map((y) => block([0.12, 0.05, 0.16], [r + 0.08, y, 0])))], 0.5 + (TAU * i) / 6)).flat();
  const mainRing = paint("red", sweep(circle(r + 0.13, 1.55, 96, 0.5, 0.5 + (TAU * 5) / 6), 0.057, { n: 10 }), pipe([[r + 0.13, 1.55, 0], [r + 0.13, 0.35, 0], [r + 3.6, 0.35, 0], [r + 3.6, -0.7, 0]], 4).rotate([0, (-0.5 * 180) / Math.PI, 0]));
  const { manway, nozzle, fine } = openings(r);
  const lines = fine([[0.9, 0.9, 1.1], [3.7, 0.9, 1.1], [1.45, 0.55, 0.9], [1.72, 0.55, 0.9]], 1.55);
  m.fine = (piece, x, y, z) => (piece === "shell" || piece === "trim" ? lines(x, y, z) : undefined);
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
  // A plate welded round every opening gives back the strength that the hole took out of the shell.
  const plate = (wide: number, y: number) =>
    cut(meet2(rod("y", r + 0.012, 0, 2.4, { edge: 0, n: 288 }), rod("x", wide, r - 0.6, r + 0.6, { edge: 0, at: [0, y, 0], n: 48 })), rod("y", r - 0.03, -0.1, 2.5, { edge: 0, n: 288 }));
  const manway = (a: number) => round0([paint("white", rod("x", 0.32, r - 0.1, r + 0.28, { at: [0, 0.9, 0] }), rod("x", 0.42, r + 0.25, r + 0.275, { at: [0, 0.9, 0] }), rod("x", 0.42, r + 0.28, r + 0.3, { at: [0, 0.9, 0] }), plate(0.68, 0.9)), paint("zinc", ...ring(0.02, 28, 0.375, "x", [r + 0.3, 0.9, 0], 1, { washer: false }))], a);
  const nozzle = (a: number, inches: 12 | 16, far: number) => {
    const v = valve(inches, { operator: "gear", body: "piping" });
    const half = inches === 12 ? 0.419 : 0.4955;
    const y = 0.55;
    const x = r + 0.35 + FLANGES[inches]!.long + half;
    return round0([paint("white", rod("x", OD[inches]! / 2, r - 0.1, r + 0.4, { edge: 0, at: [0, y, 0] }), plate(OD[inches]! * 1.05, y)), ...flanged(inches, [x - half, y, 0], [1, 0, 0], "piping"), ...shift(v, [x, y, 0]), ...flanged(inches, [x + half, y, 0], [1, 0, 0], "piping"), paint("piping", pipe([[x + half + 0.15, y, 0], [r + far, y, 0], [r + far, -0.7, 0]], inches)), ...support(inches, [r + far * 0.78, y, 0], 0)], a);
  };
  /** The shade's grain near the shell's foot: fine round each opening, middling along a pipe that rings the shell. */
  const fine = (openings: readonly (readonly [angle: number, y: number, reach: number])[], ringed?: number) => (x: number, y: number, z: number) => {
    if (y > 2.6) return undefined;
    const far = Math.hypot(x, z);
    if (far < r - 0.2 || far > r + 0.5) return undefined;
    const a = Math.atan2(z, x);
    for (const [angle, height, reach] of openings) if (Math.hypot(r * Math.atan2(Math.sin(a - angle), Math.cos(a - angle)), y - height) < reach) return 0.07;
    return ringed !== undefined && Math.abs(y - ringed) < 0.4 && far < r + 0.04 ? 0.1 : undefined;
  };
  return { manway, nozzle, fine };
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
  const { manway, nozzle, fine } = openings(r);
  const lines = fine([[0.9, 0.9, 1.1], [3.7, 0.9, 1.1], [1.4, 0.55, 0.9], [1.78, 0.55, 0.9]]);
  m.fine = (piece, x, y, z) => (piece === "shell" || piece === "trim" ? lines(x, y, z) : undefined);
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
const meet2 = (a: Solid, b: Solid) => Manifold.intersection(a, b);

/** Where the canopy's columns stand: the middle one between a meter and a preset, not in the way of either. */
const COLUMNS = [-5.5, 1.88, 5.5] as const;

/** Two 4 in class 150 flanges bolted face to face across `along`: 229 mm over all, eight 5/8 in studs on 190.5 mm. */
function bolted(at: Vec3, along: "y" | "z", body: "piping" | "skid" = "piping"): Parts {
  const half = (s: 1 | -1) => rod("y", 0.1145, s * 0.0015, s * 0.0254, { edge: 0.0015 });
  const steel = fuse(half(1), half(-1), rod("y", 0.078, -0.04, 0.04, { edge: 0.004 }));
  const studs = fuse(ring(0.0159, 8, 0.095_25, "y", [0, 0.0254, 0], 1, { washer: false, stud: 0.006 }), ring(0.0159, 8, 0.095_25, "y", [0, -0.0254, 0], -1, { washer: false, stud: 0.006 }));
  const put = (s: Solid) => (along === "y" ? s : s.rotate([90, 0, 0])).translate(at);
  return [paint(body, put(steel)), paint("zinc", put(studs))];
}

/**
 * One product's run up the island at `x`: a basket strainer, a positive-displacement meter with its pulse transmitter, and
 * a set-stop valve that a preset opens and closes in two stages through a pair of solenoids; then the riser to the arm.
 */
function metered(x: number, top: number, band: "red" | "white" | "yellow" | "enamel"): Parts {
  const [back, front, y] = [RACK.z + 0.42, RACK.z - 0.3, 0.88];
  const meter = RACK.z + 0.08;
  const cap = (s: 1 | -1) =>
    fuse(
      rod("x", 0.182, s * 0.105, s * 0.128, { edge: 0.003 }), turn("x", [[0, s > 0 ? 0.12 : -0.165], [0.1, s > 0 ? 0.12 : -0.165], [0.15, s > 0 ? 0.12 : -0.13], [0.15, s > 0 ? 0.13 : -0.12], [0.1, s > 0 ? 0.165 : -0.12], [0, s > 0 ? 0.165 : -0.12]]),
      ...Array.from({ length: 6 }, (_, i) => block([0.03, 0.13, 0.01], [s * 0.135, 0.085, 0], { edge: 0.002 }).rotate([i * 60, 0, 0])),
    ).translate([x, y, meter]);
  // The valve's piston lies across the flow at half a right angle, its bonnet towards the lane.
  const lean = (s: Solid) => s.rotate([-45, 0, 0]).translate([x, 1.42, front]);
  const coils: Vec3[] = [[x - 0.1, 1.36, front - 0.04], [x + 0.1, 1.36, front - 0.04]];
  return [
    paint(
      "piping",
      rod("y", 0.057, -0.2, 0.36, { at: [x, 0, back], edge: 0 }), turn("y", round([[0, 0.36], [0.075, 0.36], [0.135, 0.42], [0.135, 1.0], [0.165, 1.0], [0.165, 1.022], [0, 1.022]], 0.004)).translate([x, 0, back]),
      rod("z", 0.057, back - 0.2, back - 0.1, { at: [x, y, 0], edge: 0 }), rod("z", 0.057, meter - 0.2, meter - 0.14, { at: [x, y, 0], edge: 0 }),
      pipe([[x, y, meter - 0.19], [x, y, front], [x, 1.2, front]], 4, { radius: 0.13 }), rod("y", 0.057, 1.6, top - 0.09, { at: [x, 0, front], edge: 0 }),
    ),
    ...bolted([x, 0.27, back], "y"), ...bolted([x, y, back - 0.2], "z"), ...bolted([x, y, meter - 0.2], "z"), ...bolted([x, 1.215, front], "y"), ...bolted([x, 1.63, front], "y"),
    // The strainer's cover, held by swing bolts, with a vent and a drain.
    paint("skid", turn("y", round([[0, 1.024], [0.165, 1.024], [0.165, 1.046], [0.11, 1.05], [0, 1.062]], 0.003)).translate([x, 0, back]), sweep(bend([[x - 0.05, 1.05, back], [x - 0.05, 1.11, back], [x + 0.05, 1.11, back], [x + 0.05, 1.05, back]], 0.02), 0.007, { n: 8 })),
    paint("zinc", ...ring(0.016, 8, 0.148, "y", [x, 1.046, back], 1, { stud: 0.012 }), rod("y", 0.012, 0.3, 0.38, { at: [x + 0.09, 0, back + 0.05] }), rod("z", 0.01, back + 0.13, back + 0.17, { at: [x, 0.5, 0] })),
    // The meter: a round case across the flow, ribbed covers, and on top the shaft's gland and the transmitter it drives.
    paint("enamel", rod("x", 0.16, x - 0.11, x + 0.11, { at: [0, y, meter], edge: 0 }), cap(1), cap(-1), rod("z", 0.075, meter - 0.19, meter + 0.19, { at: [x, y, 0], edge: 0.003 }), rod("y", 0.05, y + 0.13, y + 0.215, { at: [x, 0, meter] })),
    paint("zinc", ...([1, -1] as const).flatMap((s) => ring(0.0127, 14, 0.166, "x", [x + s * 0.128, y, meter], s, { washer: false })), ...ring(0.008, 6, 0.058, "y", [x, y + 0.228, meter], 1, { washer: false })),
    paint("skid", rod("y", 0.07, y + 0.21, y + 0.228, { at: [x, 0, meter] }), rod("y", 0.052, y + 0.228, y + 0.35, { at: [x, 0, meter], edge: 0.004 }), rod("y", 0.058, y + 0.335, y + 0.362, { at: [x, 0, meter], n: 8, edge: 0.003 })),
    paint("polished", block([0.09, 0.045, 0.002], [x, y + 0.045, meter - 0.1605], { edge: 0 })),
    // The set-stop valve.
    paint("skid", rod("y", 0.066, 1.24, 1.6, { at: [x, 0, front], edge: 0.003 }), ball(0.108, [x, 1.42, front]), lean(rod("y", 0.088, 0, 0.17, { edge: 0.004 })), lean(rod("y", 0.108, 0.15, 0.172, { edge: 0.003 })), lean(turn("y", round([[0, 0.172], [0.108, 0.172], [0.108, 0.19], [0.06, 0.198], [0.06, 0.225], [0, 0.23]], 0.003)))),
    paint("zinc", ...ring(0.0127, 8, 0.095, "y", [0, 0.19, 0], 1, { washer: false }).map(lean)),
    paint("black", ...coils.flatMap(([a, b, c]) => [rod("y", 0.024, b, b + 0.075, { at: [a, 0, c], edge: 0.004 }), rod("y", 0.014, b - 0.035, b, { at: [a, 0, c], n: 6 })])),
    // Pilot tubing from above and below the piston to each solenoid, and conduit to both and to the transmitter.
    paint("steel", ...coils.flatMap(([a, b, c], i) => [sweep(bend([[a, b - 0.03, c], [a, b - 0.08, c], [x, b - 0.1, c], [x, b - 0.1, front + 0.02]], 0.02), 0.0048, { n: 6 }), sweep(bend([[a + (i ? 0.02 : -0.02), b - 0.015, c], [a + (i ? 0.045 : -0.045), b - 0.015, c], [a + (i ? 0.045 : -0.045), b + 0.2, c - 0.02], [x + (i ? 0.05 : -0.05), b + 0.2, front - 0.09]], 0.02), 0.0048, { n: 6 })])),
    paint("galvanized", sweep(bend([[x - 0.05, y + 0.3, meter], [x - 0.2, y + 0.3, meter], [x - 0.2, y + 0.3, back + 0.1], [x - 0.2, 0.24, back + 0.1]], 0.06), 0.0134, { n: 8 }), ...coils.map(([a, b, c], i) => sweep(bend([[a, b + 0.075, c], [a, b + 0.13 + i * 0.03, c], [x - 0.2, b + 0.13 + i * 0.03, c + 0.02], [x - 0.2, b + 0.13 + i * 0.03, meter + (i ? 0.05 : 0.09)], [x - 0.2, y + 0.3, meter + (i ? 0.05 : 0.09)]], 0.03), 0.007, { n: 6 }))),
    paint(band, rod("y", 0.0585, 2.0, 2.18, { at: [x, 0, front] })),
  ];
}

/** Two lanes under a canopy, an island between them, and on it the meters, presets and hose arms. x runs with the lane. */
export function rack(): Model {
  const m = new Model("rack", 0.4);
  const { z, half, clear, long } = RACK;
  const [L, W] = [long / 2, 6.2];
  const islands = [z, z + RACK.lane].map((c) => prism("y", round([[-L, c - half], [L, c - half], [L, c + half], [-L, c + half]], half * 0.9), -0.3, 0.16, { edge: 0.02 }));
  const posts = COLUMNS.flatMap((x) => [z, z + RACK.lane].map((c) => column("W10", [x, 0.16, c], clear + 0.25)));
  const beams = [
    ...[z, z + RACK.lane].map((c) => member("W14", [-L + 0.2, clear + 0.42, c], [L - 0.2, clear + 0.42, c])),
    ...[COLUMNS[0], -1.81, COLUMNS[1], COLUMNS[2]].map((x) => member("W14", [x, clear + 0.78, z - 4.6], [x, clear + 0.78, z + RACK.lane + 2.2])),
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
  // Four products come up the island, and a conduit along its back gathers their wiring.
  const works: Parts = [...RACK.arms.flatMap((x, i) => metered(x, RACK.riser[i]!, (["red", "white", "yellow", "enamel"] as const)[i]!)), paint("galvanized", rod("x", 0.024, -1.75, 2.35, { at: [0, 0.24, z + 0.52] }), ...[2.35, -1.75].map((x) => sweep(bend([[x, 0.24, z + 0.52], [x, 0.24, z - 0.38], [x, 0.5, z - 0.38]], 0.06), 0.02, { n: 10 }))), paint("skid", ...RACK.arms.map((x) => block([0.09, 0.08, 0.07], [x - 0.2, 0.24, z + 0.52], { edge: 0.006 })))];
  // Presets: a cast housing, its cover held by a bolt every few inches, a two-line display, a keypad and a card slot.
  const presets = [2.35, -1.75].flatMap((x): Parts => {
    const f = z - 0.53;
    const rim = [...Array.from({ length: 5 }, (_, i) => [-0.2 + i * 0.1, 0.275]), ...Array.from({ length: 5 }, (_, i) => [-0.2 + i * 0.1, -0.275]), ...Array.from({ length: 4 }, (_, i) => [-0.215, -0.17 + i * 0.113]), ...Array.from({ length: 4 }, (_, i) => [0.215, -0.17 + i * 0.113])];
    return [
      paint("frame", block([0.46, 0.6, 0.25], [x, 1.5, z - 0.365], { edge: 0.012, round: 0.03, up: "z" }), block([0.47, 0.61, 0.035], [x, 1.5, f + 0.025], { edge: 0.006, round: 0.03, up: "z" }), rod("y", 0.045, 0.16, 1.22, { at: [x, 0, z - 0.38] }), rod("y", 0.11, 0.16, 0.175, { at: [x, 0, z - 0.38] })),
      paint("zinc", ...rim.map(([a, b]) => face(nut(0.008, { washer: false }), [x + a!, 1.5 + b!, f + 0.007], [0, 0, -1])), ...ring(0.0127, 4, 0.085, "y", [x, 0.175, z - 0.38], 1)),
      paint("black", block([0.33, 0.17, 0.012], [x, 1.64, f + 0.004], { edge: 0.003, round: 0.012, up: "z" }), block([0.2, 0.19, 0.01], [x - 0.05, 1.42, f + 0.005], { edge: 0.002, round: 0.01, up: "z" }), block([0.09, 0.012, 0.012], [x + 0.13, 1.36, f + 0.003])),
      paint("glass", block([0.29, 0.13, 0.004], [x, 1.64, f - 0.002], { edge: 0 })),
      paint("white", ...Array.from({ length: 16 }, (_, i) => block([0.036, 0.034, 0.006], [x - 0.119 + (i % 4) * 0.046, 1.489 - Math.floor(i / 4) * 0.046, f - 0.001], { edge: 0.0015 }))),
      paint("red", face(rod("y", 0.016, 0, 0.016), [x + 0.13, 1.47, f + 0.006], [0, 0, -1])),
      paint("steel", block([0.5, 0.012, 0.16], [x, 1.83, f + 0.05], { edge: 0.002 }).rotate([0, 0, 0])),
    ];
  });
  const extras: Parts = [
    // Ground clamp on its reel, a stop button, an extinguisher, a drain along the middle of each lane and posts at the island's ends.
    paint("red", block([0.16, 0.2, 0.1], [-2.85, 1.35, z - 0.45]), rod("y", 0.09, 0.2, 0.78, { at: [-3.6, 0, z], edge: 0.02 })), paint("yellow", rod("z", 0.16, z - 0.5, z - 0.38, { at: [-2.4, 1.75, 0] }), ...[-L - 0.1, L + 0.1].flatMap((x) => [z, z + RACK.lane].map((c) => bollard([x, 0, c])))),
    paint("frame", rod("y", 0.045, 0.16, 1.9, { at: [-2.4, 0, z - 0.3] }), rod("y", 0.045, 0.16, 1.5, { at: [-2.85, 0, z - 0.36] })),
    // Dead couplers on a rail, where the hoses hang between trucks.
    paint("skid", block([1.5, 0.08, 0.06], [-0.56, RACK.park.y, RACK.park.z + 0.17]), ...[0.12, -1.24].map((x) => rod("y", 0.03, 0.16, RACK.park.y, { at: [x, 0, RACK.park.z + 0.17] }))), paint("aluminium", ...RACK.park.x.map((x) => rod("z", 0.05, RACK.park.z, RACK.park.z + 0.15, { at: [x, RACK.park.y, 0] }))),
    ...LANES.drains.flatMap((c) => drain(-LANES.reach, LANES.reach, c)),
  ];
  const vapour = [pipe([[-1.4, -0.2, z + 0.3], [-1.4, 2.9, z + 0.3], [-1.4, 2.9, z - 0.3]], 4, { radius: 0.15 })];
  m.still("rack", paint("concrete", ...islands, ...posts.map((p) => p.concrete)), paint("white", ...posts.map((p) => p.steel), ...beams), paint("zinc", ...posts.map((p) => p.zinc)), paint("roofing", roof), paint("white", ...fascia), paint("trim", ...stripes), paint("skid", ...lamps.map((p) => block([0.6, 0.1, 0.34], [p[0], p[1] - 0.12, p[2]], { edge: 0.01 }))), paint("lamp", ...lamps.map((p) => block([0.5, 0.01, 0.26], [p[0], p[1] - 0.175, p[2]]))), paint("piping", ...vapour), ...works, ...presets, ...extras);
  // One arm: it swings about its riser, a sprung cylinder carries it, and the page hangs the hose from its end.
  const e = RACK.reach;
  const swivel = (at: Vec3): Parts => [
    paint("aluminium", turn("y", round([[0.05, -0.065], [0.07, -0.065], [0.07, -0.05], [0.088, -0.046], [0.088, 0.024], [0.079, 0.028], [0.079, 0.034], [0.088, 0.038], [0.088, 0.052], [0.066, 0.06], [0.05, 0.06]], 0.002)).translate(at)),
    paint("zinc", ...[-0.028, 0.006].map((y) => face(nut(0.01, { washer: false }), [at[0], at[1] + y, at[2] + 0.086], [0, 0, 1])), face(rod("y", 0.004, 0, 0.016), [at[0] + 0.086, at[1] - 0.011, at[2]], [1, 0, 0])),
  ];
  m.moving("arm", ...swivel([0, 0, 0]), ...swivel([e, 0.12, 0]), paint("aluminium", rod("y", 0.057, -0.1, 0.1), pipe([[0, 0.12, 0], [0, 0.26, 0], [e, 0.26, 0], [e, 0.1, 0]], 4, { radius: 0.13 })), paint("skid", rod("x", 0.05, 0.15, 0.85, { at: [0, 0.42, 0] }), block([0.05, 0.2, 0.05], [0.18, 0.34, 0]), block([0.05, 0.2, 0.05], [0.95, 0.34, 0])), paint("chrome", rod("x", 0.016, 0.8, 0.98, { at: [0, 0.42, 0] })));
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
/**
 * The casing of an end-suction pump about its shaft, which runs along x: liquid comes in along the shaft from -x, and a
 * volute that widens all the way round gathers it from the impeller and turns it up through the top nozzle.
 */
function volute(): Solid {
  const join = (a: number, b: number, r: number) => {
    const h = Math.max(0, Math.min(1, 0.5 + (0.5 * (a - b)) / r));
    return a * h + b * (1 - h) + r * h * (1 - h);
  };
  return cast(
    ([x, y, z]) => {
      const far = Math.hypot(y, z);
      // Round from the tongue, just past the nozzle, back up to it.
      const round = ((Math.atan2(z, y) + TAU + 0.25) % TAU) / TAU;
      const tube = 0.045 + 0.062 * round;
      const scroll = tube + 0.014 - Math.hypot(far - 0.225 - tube, x);
      const disc = meet(0.03, 0.27 - far, 0.1 - Math.abs(x));
      const up = meet(0.02, 0.105 + 0.05 * Math.max(0, Math.min(1, (y - 0.24) / 0.2)) - Math.hypot(x, z), y - 0.1, 0.5 - y);
      const eye = meet(0.02, 0.162 + 0.05 * Math.max(0, 1 - Math.abs(x + 0.12) / 0.14) - far, x + 0.5, 0.02 - x);
      return join(join(join(scroll, disc, 0.04), up, 0.07), eye, 0.06);
    },
    { min: [-0.55, -0.42, -0.42], max: [0.16, 0.55, 0.42] },
    0.019,
  );
}

/** A totally enclosed motor on its feet, its shaft along x at the origin's height and pointing to -x: 150 hp, 445T frame. */
function motor(): Parts {
  // Cooling fins run the length of the frame, and the fan at the back blows along them.
  const fins: Outline = Array.from({ length: 46 }, (_, i) => (TAU * i) / 46).flatMap((a, i) => {
    const out = i % 23 === 11 || i % 23 === 12 ? 0.244 : 0.281;
    return ([[0.236, -0.05], [out, -0.022], [out, 0.022], [0.236, 0.05]] as const).map(([r, d]): Vec2 => [-r * Math.sin(a + d), r * Math.cos(a + d)]);
  });
  const slots = Array.from({ length: 20 }, (_, i) => block([0.05, 0.012, 0.1], [0.925, 0, 0.14], { edge: 0 }).rotate([(360 * i) / 20, 0, 0]));
  return [
    paint("cab",
      prism("x", fins, 0.1, 0.66, { edge: 0 }), turn("x", round([[0, -0.03], [0.07, -0.03], [0.09, 0.0], [0.2, 0.03], [0.262, 0.06], [0.262, 0.105], [0, 0.105]], 0.006)), turn("x", round([[0, 0.655], [0.262, 0.655], [0.262, 0.7], [0.2, 0.72], [0, 0.72]], 0.006)),
      cut(turn("x", round([[0, 0.66], [0.292, 0.66], [0.292, 0.88], [0.25, 0.925], [0, 0.93]], [0, 0.002, 0.03, 0.02, 0])), rod("x", 0.286, 0.6, 0.87, { edge: 0 }), ...slots),
      ...[0.17, 0.59].flatMap((x) => [-1, 1].map((s) => block([0.1, 0.2, 0.1], [x, -0.17, s * 0.19], { edge: 0.008 }))), ...[0.17, 0.59].flatMap((x) => [-1, 1].map((s) => block([0.13, 0.03, 0.17], [x, -0.265, s * 0.215], { edge: 0.004 }))),
      block([0.27, 0.26, 0.17], [0.34, 0.06, 0.345], { edge: 0.008, round: 0.02, up: "z" }), block([0.29, 0.28, 0.022], [0.34, 0.06, 0.438], { edge: 0.004, round: 0.02, up: "z" }), rod("z", 0.05, 0.2, 0.3, { at: [0.34, 0.06, 0] }),
    ),
    paint("steel", ring3([0.38, 0.305, 0])),
    paint("zinc", ...ring(0.0127, 8, 0.225, "x", [0.036, 0, 0], -1, { washer: false }), ...[0.17, 0.59].flatMap((x) => [-1, 1].map((s) => nut(0.019, { stud: 0.012 }).translate([x, -0.25, s * 0.262]))), ...[-1, 1].flatMap((i) => [-1, 1].map((k) => face(nut(0.008, { washer: false }), [0.34 + i * 0.122, 0.06 + k * 0.117, 0.449], [0, 0, 1])))),
    paint("polished", block([0.13, 0.08, 0.002], [0, 0, 0], { edge: 0 }).rotate([-32, 0, 0]).translate([0.52, 0.153, 0.243])),
    paint("galvanized", sweep(bend([[0.34, -0.07, 0.36], [0.34, -0.25, 0.36], [0.34, -0.25, 0.68], [0.34, -0.95, 0.68]], 0.1), 0.03, { n: 12 })),
  ];
}
/**
 * All that turns in a pumpset, about the pump's shaft: the shaft with its seal's sleeve and the slinger that keeps product
 * out of the bearings, a spacer coupling that flexes in two packs of thin discs, the motor's shaft, and the fan behind it.
 */
function spindle(): Parts {
  const fan = 1.07 + 0.735;
  const pack = (x: number): Parts => [
    paint("polished", ...[0, 1, 2, 3, 4].map((i) => rod("x", 0.084, x + 0.0012 + i * 0.0028, x + 0.003 + i * 0.0028, { edge: 0 }))),
    // Bolts go through the pack by turns: one holds it to the hub, the next to the spacer.
    paint("zinc", ...ring(0.0095, 3, 0.069, "x", [x - 0.015, 0, 0], -1, { washer: false, first: 0 }), ...ring(0.0095, 3, 0.069, "x", [x + 0.03, 0, 0], 1, { washer: false, first: 60 }), ...Array.from({ length: 6 }, (_, i) => rod("x", 0.0048, x - 0.015, x + 0.03, { edge: 0, at: [0, 0.069 * Math.cos((i * TAU) / 6), 0.069 * Math.sin((i * TAU) / 6)] }))),
  ];
  return [
    paint("steel", rod("x", 0.03, 0.15, 0.7, { edge: 0 }), rod("x", 0.0428, 0.98, 1.1, { edge: 0 }), rod("x", 0.041, 0.232, 0.258, { edge: 0.002 }), rod("x", 0.03, fan - 0.02, fan + 0.06, { edge: 0.002 })),
    paint("zinc", ...[0, 1, 2].map((i) => face(nut(0.005, { washer: false }), [0.245, 0.04 * Math.cos((i * TAU) / 3), 0.04 * Math.sin((i * TAU) / 3)], [0, Math.cos((i * TAU) / 3), Math.sin((i * TAU) / 3)]))),
    paint("black", rod("x", 0.05, 0.282, 0.29, { edge: 0.002 })),
    paint("forged",
      turn("x", round([[0, 0.655], [0.054, 0.655], [0.054, 0.725], [0.088, 0.735], [0.088, 0.75], [0, 0.75]], [0, 0.003, 0.004, 0.002, 0.002, 0])),
      turn("x", round([[0, 0.765], [0.088, 0.765], [0.088, 0.78], [0.05, 0.788], [0.05, 0.902], [0.088, 0.91], [0.088, 0.925], [0, 0.925]], [0, 0.002, 0.002, 0.004, 0.004, 0.002, 0.002, 0])),
      turn("x", round([[0, 0.94], [0.088, 0.94], [0.088, 0.955], [0.066, 0.965], [0.066, 1.04], [0, 1.04]], [0, 0.002, 0.002, 0.004, 0.003, 0])),
    ),
    ...pack(0.75), ...pack(0.925),
    // Straight vanes blow the same whichever way the motor is wired to run.
    paint("black", rod("x", 0.075, fan - 0.01, fan + 0.055, { edge: 0.004 }), rod("x", 0.24, fan, fan + 0.006, { edge: 0.001 }), ...Array.from({ length: 7 }, (_, i) => block([0.055, 0.18, 0.006], [fan + 0.03, 0.155, 0], { edge: 0.002 }).rotate([(360 * i) / 7, 0, 0]))),
  ];
}
/** A lifting eye standing on `at`. */
function ring3([x, y, z]: Vec3): Solid {
  return fuse(sweep(Array.from({ length: 24 }, (_, i): Vec3 => [x + 0.033 * Math.cos((TAU * i) / 24), y + 0.03 + 0.033 * Math.sin((TAU * i) / 24), z]), 0.0095, { closed: true, n: 8 }), rod("y", 0.024, y - 0.05, y - 0.002, { at: [x, 0, z] }));
}

/** Around the tank: a stretch of the lines between it and the rack, a pump on its base, and a light. */
export function pumps(): Model {
  const m = new Model("pumps", 0.4);
  const y = 0.95;
  // One pumpset: casing held at its middle so that heat cannot lift the shaft, bearings in oil, a spacer under its guard.
  const casing = volute();
  const seat12 = 0.2286;
  const set: Parts = [
    paint("enamel", casing, rod("x", 0.305, 0.1, 0.155, { edge: 0.004 }), ...[-1, 1].map((s) => block([0.17, 0.07, 0.16], [0, -0.01, s * 0.36], { edge: 0.01 }))),
    paint("enamel",
      cut(turn("x", round([[0, 0.15], [0.2, 0.15], [0.2, 0.172], [0.135, 0.19], [0.135, 0.31], [0.115, 0.33], [0.13, 0.36], [0.13, 0.6], [0.112, 0.615], [0.06, 0.62], [0, 0.62]], 0.004)), ...[-1, 1].map((s) => prism("z", pane(0.1, 0.15, 0.03, [0.25, 0.0]), s * 0.05, s * 0.3, { edge: 0 }))),
      cast(([x, h, z]) => meet(0.03, x - 0.37, 0.59 - x, 0.1 - Math.abs(z), h + 0.21, -h), { min: [0.34, -0.24, -0.13], max: [0.62, 0.03, 0.13] }, 0.016),
      ...Array.from({ length: 5 }, (_, i) => block([0.012, 0.16, 0.3], [0.39 + i * 0.045, -0.04, 0], { edge: 0.002 })), prism("z", round([[0.5, -0.5], [0.58, -0.5], [0.56, -0.15], [0.48, -0.15]], 0.01), -0.05, 0.05, { edge: 0.004 }), block([0.16, 0.025, 0.2], [0.54, -0.5, 0], { edge: 0.003 }),
    ),
    paint("zinc", ...ring(0.019, 16, 0.282, "x", [0.155, 0, 0], 1, { washer: false, stud: 0.01 }), ...ring(0.0127, 8, 0.178, "x", [0.172, 0, 0], 1, { washer: false }), ...ring(0.0095, 6, 0.09, "x", [0.617, 0, 0], 1, { washer: false }), ...[-1, 1].flatMap((s) => [-0.05, 0.05].map((x) => nut(0.022, { stud: 0.014 }).translate([x, 0.025, s * 0.4]))), ...[-1, 1].map((s) => nut(0.016, { stud: 0.01 }).translate([0.54, -0.487, s * 0.075]))),
    // The seal's gland on the shaft, seen through the bracket's window, flushed from the discharge through a restriction.
    paint("steel", rod("x", 0.082, 0.19, 0.225, { edge: 0.002 }), sweep(bend([[0.0, 0.41, 0.09], [0.0, 0.41, 0.2], [0.12, 0.41, 0.2], [0.12, 0.2, 0.2], [0.207, 0.2, 0.2], [0.207, 0.05, 0.2], [0.207, 0.03, 0.07]], 0.03), 0.0064, { n: 8 }), rod("y", 0.016, 0.285, 0.325, { at: [0.12, 0, 0.2], n: 6 }), rod("z", 0.014, 0.12, 0.15, { at: [0, 0.41, 0], n: 6 })),
    paint("zinc", ...ring(0.0095, 4, 0.066, "x", [0.225, 0, 0], 1, { washer: false })),
    // Oil: a bottle that keeps the level, a sight glass, a breather and a drain.
    paint("pane", rod("y", 0.032, -0.1, 0.0, { at: [0.44, 0, 0.19], edge: 0.008 })), paint("oil", rod("y", 0.028, -0.098, -0.03, { at: [0.44, 0, 0.19] }), rod("z", 0.019, 0.1, 0.104, { at: [0.54, -0.1, 0] })), paint("bronze", rod("y", 0.035, -0.125, -0.098, { at: [0.44, 0, 0.19] }), rod("z", 0.009, 0.09, 0.17, { at: [0.44, -0.112, 0] })), paint("chrome", cut(rod("z", 0.027, 0.095, 0.106, { at: [0.54, -0.1, 0] }), rod("z", 0.019, 0.1, 0.12, { at: [0.54, -0.1, 0], edge: 0 }))), paint("black", rod("y", 0.02, 0.12, 0.165, { at: [0.41, 0, 0], edge: 0.004 }), rod("x", 0.011, 0.585, 0.605, { at: [0, -0.18, 0], n: 6 })),
    // Coupling guard: a sheet rolled over the spacer, split along the middle and bolted down.
    paint("yellow", cut(rod("x", 0.15, 0.635, 1.075, { edge: 0.002 }), rod("x", 0.147, 0.6, 1.1, { edge: 0 }), block([0.6, 0.3, 0.6], [0.85, -0.29, 0], { edge: 0 })), ...[-1, 1].flatMap((s) => [block([0.44, 0.004, 0.05], [0.855, -0.002, s * 0.17], { edge: 0 }), ...[0.68, 1.03].map((x) => block([0.04, 0.5, 0.005], [x, -0.25, s * 0.15], { edge: 0 }))])),
    paint("zinc", ...[-1, 1].flatMap((s) => [0.68, 0.855, 1.03].map((x) => nut(0.008).translate([x, 0, s * 0.18])))),
    ...shift(motor(), [1.07, 0, 0]),
    // The suction and discharge flanges, a spring check valve clamped between the two on top, and a gauge at each.
    ...flanged(12, [-0.6, 0, 0], [1, 0, 0], "piping"),
    paint("piping", face(flange(12), [0, 0.6, 0], [0, 1, 0]), face(flange(12), [0, 0.79, 0], [0, -1, 0])), paint("skid", rod("y", seat12, 0.603, 0.787, { edge: 0.006 })), paint("zinc", ...Array.from({ length: 20 }, (_, i) => rod("y", 0.0159, 0.5, 0.89, { edge: 0, n: 8 }).translate([0.2445 * Math.cos((TAU * (i + 0.5)) / 20), 0, 0.2445 * Math.sin((TAU * (i + 0.5)) / 20)])), ...ring(0.0318, 20, 0.2445, "y", [0, 0.8631, 0], 1, { washer: false, stud: 0.01 }), ...ring(0.0318, 20, 0.2445, "y", [0, 0.5269, 0], -1, { washer: false, stud: 0.01 })),
  ];
  const dial = (at: Vec3, shows: number): Parts => [paint("steel", rod("y", 0.011, at[1] - 0.2, at[1] - 0.045, { at: [at[0], 0, at[2]] }), rod("y", 0.018, at[1] - 0.15, at[1] - 0.11, { at: [at[0], 0, at[2]], n: 6 }), rod("x", 0.006, at[0] - 0.05, at[0], { at: [0, at[1] - 0.13, at[2]] })), paint("black", rod("z", 0.056, at[2] - 0.022, at[2] + 0.012, { at: [at[0], at[1], 0], edge: 0.004 })), ...gauge([at[0], at[1], at[2] + 0.012], [0, 0, 1], shows, 0.05)];
  const one = (z: number): Parts => {
    const c = -0.35;
    const rim = [...[-1, 1].map((s) => block([2.86, 0.05, 0.02], [0.58, 0.455, z + s * 0.49], { edge: 0 })), ...[-1, 1].map((s) => block([0.02, 0.05, 1.0], [0.58 + s * 1.42, 0.455, z], { edge: 0 }))];
    return [
      paint("concrete", block([3.1, 0.5, 1.24], [0.58, 0.05, z], { edge: 0.02 })), paint("concrete", block([2.96, 0.03, 1.1], [0.58, 0.31, z], { edge: 0.012 })),
      paint("skid", block([2.86, 0.03, 1.0], [0.58, 0.425, z], { edge: 0.002 }), ...rim, ...[-1, 1].map((s) => member("C6", [-0.83, 0.37, z + s * 0.44], [1.99, 0.37, z + s * 0.44])), ...[-0.8, 0.1, 1.0, 1.95].map((x) => member("C6", [x, 0.37, z - 0.44], [x, 0.37, z + 0.44])),
        ...[-1, 1].map((s) => block([0.2, 0.465, 0.09], [c, 0.6725, z + s * 0.395], { edge: 0.004 })), block([0.66, 0.23, 0.56], [c + 1.45, 0.555, z], { edge: 0.006 })),
      paint("zinc", ...[-0.7, 0.25, 1.2, 1.88].flatMap((x) => [-1, 1].map((s) => nut(0.022, { stud: 0.03 }).translate([x, 0.44, z + s * 0.45])))),
      paint("piping", sweep(bend([[1.93, 0.46, z + 0.3], [1.93, 0.36, z + 0.3], [2.1, 0.36, z + 0.3], [2.1, 0.0, z + 0.3]], 0.04), 0.024, { n: 10 })),
      ...shift(set, [c, y, z]),
      paint("piping", pipe([[-3.6, y, z], [-1.1, y, z]], 12), rod("y", OD[12]! / 2, 1.88, 2.3, { edge: 0, at: [c, 0, z] })), ...support(12, [-2.3, y, z], 0),
      ...dial([-1.6, y + 0.38, z], 0.22), ...dial([c + 0.0, 2.55, z + 0.02], 0.63),
      ...shift(spin(valve(12, { operator: "gear", body: "piping" }), 0), [-3.6 - 0.57, y, z]), ...flanged(12, [-3.6 - 0.151, y, z], [1, 0, 0], "piping"), ...flanged(12, [-3.6 - 0.989, y, z], [1, 0, 0], "piping"), paint("piping", rod("x", OD[12]! / 2, -5.6, -4.74, { edge: 0, at: [0, y, z] })),
    ];
  };
  m.still("pumps", ...[0, 2.4, 4.8].flatMap(one), paint(
    // Each header is capped at one end and goes underground at the other: one comes from the tanks, one goes to the rack.
    "piping", pipe([[-5.6, 0.95, 5.6], [-5.6, 0.95, -3.0], [-5.6, -0.4, -3.0]], 16), head(OD[16]! / 2, "z", [-5.6, 0.95, 5.6], 1), pipe([[-0.35, 2.3, 5.5], [-0.35, 2.3, -5.8], [-0.35, -0.4, -5.8]], 16), head(OD[16]! / 2, "z", [-0.35, 2.3, 5.5], 1), bead(16, [-5.6, 0.95, 1.2], [0, 0, 1]), bead(16, [-0.35, 2.3, 1.2], [0, 0, 1]),
  ), ...[-1.2, 3.6].flatMap((z) => support(16, [0, 0.95, 0], 0, "z").map((p) => p.translate([-5.6, 0, z]))));
  m.moving("spindle", ...spindle());
  m.moving("light", ...mast(9, 2));
  m.moving("steps", paint("galvanized", ladder(1.6, false)));
  return m;
}

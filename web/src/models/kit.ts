/**
 * Parts every plant is built from: rolled steel, pipe and its fittings, valves, stairs, rails, grating and cladding, at
 * the sizes they are sold in. Metres, y up.
 *
 * Sizes: AISC wide-flange shapes; ASME B16.9 long-radius elbows (1.5 D); API 6D face-to-face lengths for class 600 ball
 * valves (Walworth trunnion catalogue); OSHA 1910.29 rails (42 in top, 21 in middle, 4 in toe board) and 1910.25 stairs;
 * 1-1/4 x 3/16 in bar grating at 1-3/16 in; R-panel cladding, 1-1/4 in ribs every 12 in.
 */
import { TAU, add, at, ball, bars, bend, block, bore, cross, cut, disc, face, flange, FLANGES, fuse, joint, nut, paint, pane, prism, ring, rod, round, scale, sub, sweep, turn, unit, type Axis, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";
import type { Material } from "../scene/material";
import { DRAIN } from "./drain-plan";

/** Painted pieces, still loose, so that a model can group them as it likes. */
export type Parts = Solid[];

/* ---------- Rolled steel ---------- */

/** Depth, flange width, web and flange thickness, metres. */
export const SHAPES = {
  W36: [0.914, 0.305, 0.0159, 0.0239],
  W24: [0.605, 0.229, 0.0112, 0.0171],
  W18: [0.457, 0.191, 0.0091, 0.0145],
  W14: [0.358, 0.254, 0.0094, 0.0164],
  W12: [0.31, 0.203, 0.0076, 0.0132],
  W10: [0.257, 0.204, 0.0089, 0.0157],
  W8: [0.203, 0.203, 0.0072, 0.011],
  W6: [0.157, 0.153, 0.0066, 0.0093],
  C10: [0.254, 0.066, 0.0061, 0.0111],
  C8: [0.203, 0.0574, 0.0056, 0.0099],
  C6: [0.152, 0.0488, 0.0051, 0.0087],
} as const;
export type Shape = keyof typeof SHAPES;
/** Outline of a rolled shape: its depth up the page, centred; a channel's web lies at x = 0. */
export function section(shape: Shape): Outline {
  const [d, b, w, f] = SHAPES[shape];
  const fillet = f * 0.9;
  if (shape.startsWith("C")) return round([[0, -d / 2], [b, -d / 2], [b, -d / 2 + f], [w, -d / 2 + f], [w, d / 2 - f], [b, d / 2 - f], [b, d / 2], [0, d / 2]], [0, 0, f * 0.4, fillet, fillet, f * 0.4, 0, 0], 2);
  return round(
    [[-b / 2, -d / 2], [b / 2, -d / 2], [b / 2, -d / 2 + f], [w / 2, -d / 2 + f], [w / 2, d / 2 - f], [b / 2, d / 2 - f], [b / 2, d / 2], [-b / 2, d / 2], [-b / 2, d / 2 - f], [-w / 2, d / 2 - f], [-w / 2, -d / 2 + f], [-b / 2, -d / 2 + f]],
    [0, 0, 0, fillet, fillet, 0, 0, 0, 0, fillet, fillet, 0], 2,
  );
}
/** A member from one point to another. Its web stands in the plane of the member and `up`. */
export function member(shape: Shape, a: Vec3, b: Vec3, up: Vec3 = [0, 1, 0]): Solid {
  const w = unit(sub(b, a));
  const u = unit(cross(up, w));
  const v = cross(w, u);
  return prism("z", section(shape), 0, Math.hypot(...sub(b, a)), { edge: 0 }).transform([...u, 0, ...v, 0, ...w, 0, ...a, 1]);
}
/** A column on its base plate, grouted to a pier and held by four anchor bolts. */
export function column(shape: Shape, [x, y, z]: Vec3, top: number, turned = false): { steel: Solid; zinc: Solid; concrete: Solid } {
  const [d, b] = SHAPES[shape];
  const [w, l] = [b + 0.12, d + 0.14];
  const spin = (s: Solid) => (turned ? s.rotate([0, 90, 0]) : s).translate([x, 0, z]);
  return {
    steel: spin(fuse(member(shape, [0, y + 0.03, 0], [0, top, 0], [0, 0, 1]), block([w, 0.032, l], [0, y + 0.016, 0]))),
    zinc: spin(fuse(...at(nut(0.025, { stud: 0.03 }), [[-w / 2 + 0.05, y + 0.032, -l / 2 + 0.05], [w / 2 - 0.05, y + 0.032, -l / 2 + 0.05], [-w / 2 + 0.05, y + 0.032, l / 2 - 0.05], [w / 2 - 0.05, y + 0.032, l / 2 - 0.05]]))),
    concrete: spin(block([w + 0.3, 0.34, l + 0.3], [0, y - 0.17, 0], { edge: 0.02 })),
  };
}

/* ---------- Pipe ---------- */

/** Outside diameters by nominal inches, metres. */
export const OD: Record<number, number> = { 0.5: 0.0213, 0.75: 0.0267, 1: 0.0334, 1.5: 0.0483, 2: 0.0603, 3: 0.0889, 4: 0.1143, 6: 0.1683, 8: 0.2191, 10: 0.273, 12: 0.3239, 16: 0.4064, 20: 0.508, 24: 0.6096, 30: 0.762, 36: 0.9144 };
/** Pipe through corner points, with long-radius elbows and the weld beads that join them. */
export function pipe(points: Vec3[], inches: number, o: { radius?: number; welds?: boolean } = {}): Solid {
  const r = OD[inches]! / 2;
  const reach = o.radius ?? 1.5 * inches * 0.0254;
  const run = sweep(bend(points, reach, 7.5), r);
  if (o.welds === false || inches < 2) return run;
  const beads: Solid[] = [];
  for (let i = 1; i < points.length - 1; i++) {
    const [a, p, b] = [points[i - 1]!, points[i]!, points[i + 1]!];
    const [ua, ub] = [unit(sub(a, p)), unit(sub(b, p))];
    const half = Math.acos(Math.max(-1, Math.min(1, ua[0] * ub[0] + ua[1] * ub[1] + ua[2] * ub[2]))) / 2;
    if (half > 1.56) continue;
    const back = reach / Math.tan(half);
    for (const u of [ua, ub]) beads.push(bead(inches, add(p, scale(u, back)), u));
  }
  return fuse(run, beads);
}
/** A weld bead round a pipe. */
export function bead(inches: number, place: Vec3, along: Vec3): Solid {
  const r = OD[inches]! / 2;
  return face(turn("y", [[r - 0.004, -0.009], [r + 0.0008, -0.008], [r + 0.0028, -0.003], [r + 0.0028, 0.003], [r + 0.0008, 0.008], [r - 0.004, 0.009]]), place, along);
}
/** A branch welded into a run: its saddle is where the two pipes meet. */
export const branch = (inches: number, from: Vec3, to: Vec3): Solid => {
  const way = unit(sub(to, from));
  const r = OD[inches]! / 2;
  return fuse(pipe([from, to], inches), face(turn("y", [[0, 0], [r * 1.5, 0], [r * 1.42, r * 0.25], [r * 1.02, r * 0.7], [0, r * 0.7]]), from, way));
};
/** A domed cap or vessel head: a 2:1 ellipse. */
export const head = (r: number, axis: Axis, place: Vec3, to: 1 | -1): Solid => {
  const outline: Outline = [[0, 0]];
  for (let i = 0; i <= 14; i++) outline.push([r * Math.cos((i / 14) * (Math.PI / 2)), (r / 2) * Math.sin((i / 14) * (Math.PI / 2))]);
  const dome = turn("y", outline);
  return face(dome, place, axis === "x" ? [to, 0, 0] : axis === "y" ? [0, to, 0] : [0, 0, to]);
};
/** A pipe rests on a saddle welded to a stub post, on its own small footing. */
export function support(inches: number, [x, y, z]: Vec3, ground: number, along: "x" | "z" = "x"): Parts {
  const r = OD[inches]! / 2;
  const spin = (s: Solid) => (along === "z" ? s.rotate([0, 90, 0]) : s).translate([x, 0, z]);
  const saddle = cut(block([0.16, r * 0.9 + 0.05, r * 1.7], [0, y - r * 0.55 - 0.025, 0], { edge: 0.004 }), bore("x", r + 0.003, -0.2, 0.2, [0, y, 0]));
  const strap = cut(rod("x", r + 0.012, -0.03, 0.03, { edge: 0.001 }), bore("x", r + 0.001, -0.1, 0.1)).trimByPlane([0, 1, 0], -r * 0.2).translate([0, y, 0]);
  const post = Math.max(0.05, y - r - 0.05 - ground - 0.02);
  return [
    paint("frame", spin(fuse(saddle, rod("y", Math.min(0.084, r * 0.7), ground + 0.02, ground + 0.02 + post), block([0.34, 0.02, 0.34], [0, ground + 0.01, 0])))),
    paint("zinc", spin(fuse(strap, ...at(nut(0.016, { stud: 0.012 }), [[-0.13, ground + 0.02, -0.13], [0.13, ground + 0.02, -0.13], [-0.13, ground + 0.02, 0.13], [0.13, ground + 0.02, 0.13]])))),
    paint("concrete", spin(block([0.6, 0.4, 0.6], [0, ground - 0.17, 0], { edge: 0.02 }))),
  ];
}

/* ---------- Valves ---------- */

/** Class 600 ball valves by nominal inches: face to face, ball, centre to the top of the gear housing, handwheel. */
export const VALVES: Record<number, { long: number; ball: number; top: number; wheel: number }> = {
  2: { long: 0.292, ball: 0.085, top: 0.17, wheel: 0 },
  4: { long: 0.432, ball: 0.16, top: 0.3, wheel: 0.3 },
  6: { long: 0.559, ball: 0.24, top: 0.42, wheel: 0.36 },
  8: { long: 0.66, ball: 0.31, top: 0.5, wheel: 0.4 },
  12: { long: 0.838, ball: 0.46, top: 0.7, wheel: 0.5 },
  16: { long: 0.991, ball: 0.61, top: 0.88, wheel: 0.6 },
  20: { long: 1.194, ball: 0.76, top: 1.05, wheel: 0.6 },
  24: { long: 1.397, ball: 0.89, top: 1.2, wheel: 0.6 },
};
/**
 * A trunnion-mounted ball valve lying along x, centred on its ball, with a flange at each end. The operator is a worm
 * gear with a handwheel, or a gas-over-oil vane motor for valves worked from afar.
 */
export function valve(inches: number, o: { operator?: "gear" | "gas" | "lever"; body?: Material; wheel?: boolean } = {}): Parts {
  const v = VALVES[inches]!;
  const f = FLANGES[inches]!;
  const operator = o.operator ?? (v.wheel ? "gear" : "lever");
  const [half, r] = [v.long / 2, v.ball / 2];
  const [shell, neck] = [r * 1.34, f.neck / 2];
  const hub = half - f.thick - 0.0064;
  // Three forged pieces: the middle body and two closures, held by studs all round.
  const barrel = turn("x", [[0, -hub], [neck, -hub], [neck * 1.02, -r * 1.18], [shell * 0.98, -r * 0.98], [shell, -r * 0.9], [shell, r * 0.9], [shell * 0.98, r * 0.98], [neck * 1.02, r * 1.18], [neck, hub], [0, hub]]);
  const lips = [-1, 1].map((s) => rod("x", shell * 1.09, s * r * 0.62, s * (r * 0.62 + r * 0.3), { edge: 0.004 }));
  const ends = [1, -1].map((s) => face(flange(inches), [s * half, 0, 0], [s, 0, 0]));
  const stem = v.top * 0.62;
  const bonnet = fuse(rod("y", shell * 0.52, 0, shell * 1.12), rod("y", shell * 0.62, shell * 1.08, shell * 1.22, { edge: 0.003 }), rod("y", shell * 0.28, 0, stem));
  const trunnion = fuse(rod("y", shell * 0.5, -shell * 1.1, 0), rod("y", shell * 0.58, -shell * 1.18, -shell * 1.06, { edge: 0.003 }));
  const body = fuse(barrel, lips, ends, bonnet, trunnion);
  const bolts = inches >= 6 ? 16 : 10;
  const d = Math.max(0.01, r * 0.075);
  const studs = fuse(
    ...[-1, 1].flatMap((s) => ring(d, bolts, shell * 0.99, "x", [s * r * 0.92, 0, 0], s as 1 | -1, { stud: d * 0.6, washer: false })),
    ...ring(d * 0.8, 8, shell * 0.55, "y", [0, shell * 1.22, 0], 1, { washer: false }),
    ...ring(d * 0.8, 8, shell * 0.52, "y", [0, -shell * 1.18, 0], -1, { washer: false }),
  );
  // Grease fittings for the seats and a drain in the bottom, as pipeline valves have.
  const small = fuse(...[-1, 1].map((s) => rod("z", 0.011, shell * 0.9, shell * 1.0 + 0.045, { at: [s * r * 0.6, r * 0.2, 0] })), rod("y", 0.014, -shell * 1.18 - 0.05, -shell * 1.1, { at: [shell * 0.3, 0, 0] }));
  const parts: Parts = [paint(o.body ?? "frame", body), paint("zinc", studs, small)];
  if (operator === "lever") {
    parts.push(paint("yellow", fuse(rod("y", r * 0.35, stem - 0.01, stem + 0.018), block([Math.max(0.2, inches * 0.09), 0.01, 0.028], [Math.max(0.1, inches * 0.045), stem + 0.014, 0], { edge: 0.002 }))));
  } else if (operator === "gear") {
    const g = r * 0.72;
    const y = v.top - g * 0.35;
    const worm = -g * 1.05;
    parts.push(
      paint("skid", fuse(
        rod("y", g, y - g * 0.38, y + g * 0.3, { edge: 0.006 }),
        rod("y", g * 0.42, y + g * 0.28, y + g * 0.42, { edge: 0.004 }),
        rod("y", shell * 0.5, stem - 0.03, y - g * 0.36, { edge: 0.004 }),
        rod("x", g * 0.36, -g * 1.02, g * 1.02, { at: [0, y - g * 0.04, worm], edge: 0.005 }),
        block([g * 1.7, g * 0.62, g * 0.9], [0, y - g * 0.04, worm * 0.55], { edge: 0.006 }),
      )),
      paint("zinc", ...ring(0.01, 10, g * 0.88, "y", [0, y + g * 0.3, 0], 1, { washer: false }), rod("x", 0.016, g, g + 0.14, { at: [0, y - g * 0.04, worm] })),
    );
    if (o.wheel !== false) parts.push(paint("yellow", handwheel(v.wheel).rotate([0, 0, -90]).translate([g + 0.13, y - g * 0.04, worm])));
  } else {
    const g = r * 1.0;
    const y = v.top + g * 0.35;
    const bottle = (x: number) => fuse(rod("y", g * 0.3, y - g * 0.55, y + g * 1.25, { edge: 0.01, at: [x, 0, -g * 1.32] }), head(g * 0.3, "y", [x, y + g * 1.24, -g * 1.32], 1));
    parts.push(
      paint("white", fuse(rod("y", g, y - g * 0.55, y + g * 0.45, { edge: 0.008 }), rod("y", g * 1.08, y - g * 0.1, y + g * 0.02, { edge: 0.004 }), rod("y", shell * 0.5, stem - 0.03, y - g * 0.5, { edge: 0.004 }), rod("y", g * 0.3, y + g * 0.4, y + g * 0.62), bottle(-g * 0.42), bottle(g * 0.42))),
      paint("skid", block([g * 0.9, g * 0.75, g * 0.35], [0, y + g * 0.2, g * 1.15], { edge: 0.005 })),
      paint("zinc", ...ring(0.014, 16, g * 1.0, "y", [0, y + g * 0.02, 0], 1), sweep(bend([[-g * 0.42, y + g * 1.5, -g * 1.32], [-g * 0.42, y + g * 1.62, -g * 1.32], [-g * 0.42, y + g * 1.62, g * 1.1], [-g * 0.3, y + g * 0.55, g * 1.1]], 0.05), 0.0095, { n: 8 }), sweep(bend([[g * 0.42, y + g * 1.5, -g * 1.32], [g * 0.42, y + g * 1.7, -g * 1.32], [g * 0.42, y + g * 1.7, g * 1.2], [g * 0.3, y + g * 0.55, g * 1.2]], 0.05), 0.0095, { n: 8 })),
    );
  }
  return parts;
}
/** A handwheel lying flat about +y, `wide` across: a round rim, three bent spokes and a hub. */
export function handwheel(wide: number): Solid {
  const r = wide / 2;
  const rim = sweep(Array.from({ length: 48 }, (_, i): Vec3 => [r * Math.cos((TAU * i) / 48), 0, r * Math.sin((TAU * i) / 48)]), wide * 0.028, { closed: true, n: 10 });
  const spokes = Array.from({ length: 3 }, (_, i) => {
    const a = (TAU * i) / 3;
    return sweep(bend([[0, -0.03, 0], [r * 0.45 * Math.cos(a), -0.03, r * 0.45 * Math.sin(a)], [r * Math.cos(a), 0, r * Math.sin(a)]], 0.08), wide * 0.022, { n: 8 });
  });
  return fuse(rim, spokes, rod("y", wide * 0.07, -0.05, 0.012));
}
/** A bolted pair of flanges, painted. */
export const flanged = (inches: number, place: Vec3, along: Vec3, body: Material = "frame"): Parts => {
  const { steel, studs } = joint(inches, place, along);
  return [paint(body, steel), paint("zinc", studs)];
};

/* ---------- Ways to walk ---------- */

/** Bar grating over a rectangle, its bearing bars running along x. */
export function grating([x0, z0]: Vec2, [x1, z1]: Vec2, y: number, along: "x" | "z" = "x"): Solid {
  const [w, d] = [x1 - x0, z1 - z0];
  const [run, over] = along === "x" ? [w, d] : [d, w];
  const n = Math.max(2, Math.round(over / 0.0302));
  const m = Math.max(2, Math.round(run / 0.102));
  const flat = bars([
    ...Array.from({ length: n + 1 }, (_, i): [Vec3, Vec3] => [[run, 0.032, 0.0048], [0, -0.016, -over / 2 + (over * i) / n]]),
    ...Array.from({ length: m + 1 }, (_, i): [Vec3, Vec3] => [[0.006, 0.007, over - 0.001], [-run / 2 + (run * i) / m, -0.0045, 0]]),
    ...[-1, 1].map((s): [Vec3, Vec3] => [[0.005, 0.0325, over + 0.004], [(s * run) / 2, -0.016, 0]]),
  ]);
  return (along === "x" ? flat : flat.rotate([0, 90, 0])).translate([(x0 + x1) / 2, y, (z0 + z1) / 2]);
}
/**
 * A trench drain that trucks cross, along x at z: a channel in a concrete surround, angles cast into its edges, and
 * ductile-iron covers in half-metre lengths, their slots across it. The paving is left open for it (`DRAIN`).
 */
export function drain(x0: number, x1: number, z: number): Parts {
  const [long, mid] = [x1 - x0, (x0 + x1) / 2];
  const n = Math.round(long / 0.5);
  const each = long / n;
  const rim = DRAIN.half + 0.03;
  const surround = cut(block([long + 2 * DRAIN.end + 0.06, 0.4, 2 * rim], [mid, -0.196, z], { edge: 0.004 }), block([long + 0.012, 0.5, 0.312], [mid, 0.05, z], { edge: 0 }));
  const angles = [-1, 1].flatMap((s) => [block([long, 0.006, 0.03], [mid, 0.002, z + s * 0.171], { edge: 0 }), block([long, 0.04, 0.006], [mid, -0.015, z + s * 0.153], { edge: 0 }), block([long, 0.006, 0.02], [mid, -0.036, z + s * 0.14], { edge: 0 })]);
  const covers = Array.from({ length: n }, (_, i) => x0 + each * (i + 0.5)).flatMap((x): [Vec3, Vec3][] => [
    ...[-1, 1].map((s): [Vec3, Vec3] => [[each - 0.006, 0.034, 0.024], [x, -0.016, z + s * 0.135]]),
    [[each - 0.006, 0.03, 0.022], [x, -0.018, z]],
    ...Array.from({ length: 16 }, (_, k): [Vec3, Vec3] => [[0.0145, 0.0335, 0.27], [x + ((k + 0.5) / 16 - 0.5) * (each - 0.02), -0.0165, z]]),
  ]);
  return [paint("concrete", surround), paint("galvanized", ...angles), paint("iron", bars(covers))];
}
/** A guard rail along points at floor height: posts, top and middle rails, and a toe board. */
export function rail(points: Vec3[], o: { toe?: boolean; closed?: boolean } = {}): Solid {
  const out: Solid[] = [];
  const line = o.closed ? [...points, points[0]!] : points;
  const up = (p: Vec3, h: number): Vec3 => [p[0], p[1] + h, p[2]];
  for (const h of [1.067, 0.54]) out.push(sweep(line.map((p) => up(p, h)), 0.0213, { n: 10 }));
  for (let i = 0; i + 1 < line.length; i++) {
    const [a, b] = [line[i]!, line[i + 1]!];
    const d = sub(b, a);
    const l = Math.hypot(...d);
    const n = Math.max(1, Math.ceil(l / 1.5));
    for (let k = i ? 1 : 0; k <= n; k++) {
      const p = add(a, scale(d, k / n));
      out.push(rod("y", 0.0213, p[1], p[1] + 1.067, { edge: 0, n: 10, at: [p[0], 0, p[2]] }));
    }
    if (o.toe !== false && Math.abs(d[1]) < 0.01) {
      const u = unit(d);
      const s: Vec3 = cross([0, 1, 0], u);
      out.push(prism("z", pane(0.006, 0.102, 0, [0, 0.056]), 0, l, { edge: 0 }).transform([...s, 0, 0, 1, 0, 0, ...u, 0, ...a, 1]));
    }
  }
  return fuse(out);
}
/** A flight of steps climbing along +x from the origin: channel stringers, grating treads and a rail each side. */
export function stair(rise: number, wide = 0.9): Parts {
  const n = Math.ceil(rise / 0.19);
  const [step, going] = [rise / n, 0.25];
  const run = going * (n - 1);
  const slope: Vec3 = unit([run, rise - step, 0]);
  const strings = [-1, 1].map((s) => {
    const z = (s * wide) / 2;
    const m = member("C10", [-0.05, step - 0.12, z], [run + going * 0.7, rise + step * 0.7 - 0.12, z], [0, 1, 0]);
    return (s < 0 ? m : m.mirror([0, 0, 1]).translate([0, 0, 2 * z])).trimByPlane([0, 1, 0], 0).trimByPlane([0, -1, 0], -rise);
  });
  const treads = Array.from({ length: n - 1 }, (_, i) => fuse(grating([going * i, -wide / 2], [going * i + 0.27, wide / 2], step * (i + 1), "z"), block([0.004, 0.034, wide], [going * i, step * (i + 1) - 0.017, 0], { edge: 0 })));
  const rails = [-1, 1].map((s) => {
    const z = (s * wide) / 2;
    const [a, b]: [Vec3, Vec3] = [[0, step, z], [run, rise, z]];
    return rail([a, b], { toe: false });
  });
  return [paint("skid", strings), paint("grate", ...treads), paint("yellow", rails), paint("skid", block([0.3, 0.02, 0.12], add(scale(slope, 0), [0, 0.01, -wide / 2])), block([0.3, 0.02, 0.12], [0, 0.01, wide / 2]))];
}
/** A fixed ladder up +y at the origin facing +x, with rungs every foot, and hoops above seven feet if asked. */
export function ladder(tall: number, caged = tall > 6): Solid {
  const out: Solid[] = [-0.23, 0.23].map((z) => block([0.064, tall + 1.07, 0.0095], [0, (tall + 1.07) / 2, z], { edge: 0.001 }));
  for (let y = 0.3; y < tall + 0.05; y += 0.305) out.push(rod("z", 0.0095, -0.23, 0.23, { edge: 0, n: 8, at: [0, y, 0] }));
  for (let y = 0.6; y < tall; y += 2.4) for (const z of [-0.23, 0.23]) out.push(block([0.2, 0.05, 0.0095], [-0.1, y, z], { edge: 0 }));
  if (caged) {
    const hoop = (y: number) => sweep(Array.from({ length: 15 }, (_, i): Vec3 => {
      const a = -Math.PI / 2 + (Math.PI * i) / 14;
      return [0.32 + 0.38 * Math.cos(a) - (i === 0 || i === 14 ? 0.32 : 0), y, 0.36 * Math.sin(a)];
    }), 0.012, { n: 6 });
    for (let y = 2.3; y <= tall + 1.05; y += 1.2) out.push(hoop(y));
    for (let i = 0; i < 7; i++) {
      const a = -Math.PI / 2 + (Math.PI * (i + 0.6)) / 7.2;
      out.push(rod("y", 0.009, 2.3, tall + 1.05, { edge: 0, n: 6, at: [0.32 + 0.38 * Math.cos(a), 0, 0.36 * Math.sin(a)] }));
    }
  }
  return fuse(out);
}

/* ---------- Cladding ---------- */

/** Ribbed sheet `w` wide and `h` tall, standing on y = 0 and facing +z, centred on x = 0. */
export function sheet(w: number, h: number): Solid {
  const outline: Outline = [];
  const n = Math.round(w / 0.3048);
  const p = w / n;
  for (let i = 0; i < n; i++) {
    const x = -w / 2 + i * p;
    outline.push([x, 0.0], [x + p * 0.31, 0.0], [x + p * 0.36, 0.006], [x + p * 0.41, 0], [x + p * 0.59, 0], [x + p * 0.64, 0.006], [x + p * 0.69, 0], [x + p * 0.86, 0], [x + p * 0.92, 0.032], [x + p * 0.97, 0.032]);
  }
  outline.push([w / 2, 0], [w / 2, -0.006], [-w / 2, -0.006]);
  return prism("y", outline.map(([x, z]): Vec2 => [x, z]), 0, h, { edge: 0 });
}
/** Holes for doors and windows cut from a sheet, each with its trim: `[x, y, w, h]` from the foot of the sheet. */
export function opened(wall: Solid, holes: [x: number, y: number, w: number, h: number][]): { wall: Solid; trim: Solid } {
  const tools = holes.map(([x, y, w, h]) => block([w, h, 0.3], [x, y + h / 2, 0], { edge: 0 }));
  const trim = holes.map(([x, y, w, h]) => cut(block([w + 0.18, h + 0.09, 0.05], [x, y + h / 2 + 0.045, 0.02], { edge: 0.002 }), block([w, h + 0.2, 0.3], [x, y + h / 2 - 0.1, 0], { edge: 0 })));
  return { wall: cut(wall, tools), trim: trim.length ? fuse(trim) : block([0.001, 0.001, 0.001]) };
}
/** A steel personnel door in its frame, facing +z, with its lever, hinges, closer and a wired window. */
export function door(wide = 0.91, tall = 2.13): Parts {
  return [
    paint("skid", cut(block([wide + 0.1, tall + 0.05, 0.13], [0, (tall + 0.05) / 2, 0]), block([wide, tall, 0.3], [0, tall / 2, 0], { edge: 0 }))),
    paint("white", cut(block([wide - 0.006, tall - 0.01, 0.045], [0, tall / 2, 0.02], { edge: 0.003 }), block([0.25, 0.6, 0.2], [wide * 0.2, tall * 0.72, 0], { edge: 0 }))),
    paint("glass", block([0.25, 0.6, 0.012], [wide * 0.2, tall * 0.72, 0.02], { edge: 0 })),
    paint("steel", fuse(rod("z", 0.026, 0.04, 0.06, { at: [wide * 0.41, 1.02, 0] }), block([0.12, 0.018, 0.018], [wide * 0.36, 1.02, 0.085]), rod("z", 0.009, 0.05, 0.09, { at: [wide * 0.41, 1.02, 0] }), ...[0.2, tall / 2, tall - 0.2].map((y) => rod("y", 0.009, y - 0.055, y + 0.055, { at: [-wide / 2, 0, 0.05] })), block([0.24, 0.05, 0.05], [-wide * 0.25, tall - 0.06, 0.07]))),
  ];
}
/** Guard post: concrete-filled pipe, yellow, domed on top. */
export const bollard = (place: Vec3): Solid => fuse(rod("y", 0.084, place[1] - 0.4, place[1] + 1.05, { edge: 0, at: [place[0], 0, place[2]] }), ball(0.084, [place[0], place[1] + 1.05, place[2]], 24));
/** A flood or street light on a tapered steel mast `tall` high, its arm along +x. */
export function mast(tall: number, heads = 2): Parts {
  const lamps = Array.from({ length: heads }, (_, i) => (i ? 180 : 0));
  return [
    paint("galvanized", fuse(turn("y", [[0, 0.02], [0.1, 0.02], [0.055, tall], [0, tall]], { n: 20 }), block([0.34, 0.025, 0.34], [0, 0.012, 0]), ...lamps.map((a) => sweep([[0, tall - 0.1, 0], [0.5, tall + 0.02, 0], [0.9, tall + 0.04, 0]], 0.028, { n: 10 }).rotate([0, a, 0])))),
    paint("skid", ...lamps.map((a) => block([0.62, 0.09, 0.3], [1.15, tall + 0.05, 0], { edge: 0.012, round: 0.05 }).rotate([0, a, 0]))),
    paint("white", ...lamps.map((a) => block([0.44, 0.012, 0.22], [1.18, tall, 0]).rotate([0, a, 0]))),
    paint("zinc", ...at(nut(0.022, { stud: 0.03 }), [[-0.13, 0.025, -0.13], [0.13, 0.025, -0.13], [-0.13, 0.025, 0.13], [0.13, 0.025, 0.13]])),
    paint("concrete", rod("y", 0.28, -0.7, 0.0, { edge: 0.02 })),
  ];
}
/** Moves painted parts together. */
export const shift = (parts: Parts, by: Vec3): Parts => parts.map((p) => p.translate(by));
export const spin = (parts: Parts, degrees: number, axis: Axis = "y"): Parts => parts.map((p) => p.rotate([axis === "x" ? degrees : 0, axis === "y" ? degrees : 0, axis === "z" ? degrees : 0]));
export { disc };

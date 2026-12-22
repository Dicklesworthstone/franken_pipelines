/**
 * What the construction spread's machines run on, their tracks, and the pipe and timber the spread works with (the
 * machines are in excavator.ts and pipelayer.ts).
 * Metres; x is the way a machine faces, y up from the ground, z to its driver's right.
 */
import { bead, ladder, rail, shift, type Parts } from "./kit";
import { ball, bars, bend, block, bore, cast, coil, cut, face, fuse, Manifold, meet, Model, paint, pane, prism, ring, rod, round, sweep, TAU, turn, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";
import { pedal, seat, stick } from "./seat";
import { BESIDE, DRIVER, HOLE, scoop, type Linkage } from "./spread-plan";
import { EXCAVATOR, type Track } from "./track";

/* ---------- Tracks ---------- */

/** One shoe with its two links and bushing, its pin at the origin and the next at +x, the ground side down. */
export function shoe(t: Track, grouser: number): Parts {
  const p = t.pitch;
  const plate = [prism("z", round([[-0.02, -t.pin + 0.038], [p - 0.012, -t.pin + 0.038], [p + 0.016, -t.pin + 0.05], [p + 0.012, -t.pin + 0.058], [p - 0.014, -t.pin + 0.05], [0.006, -t.pin + 0.05], [-0.026, -t.pin + 0.044]], 0.002), -t.wide / 2, t.wide / 2, { edge: 0 }), ...(grouser > 0.05 ? [0.02] : [0.008, 0.085, 0.162]).map((x) => prism("z", [[x, -t.pin + 0.04], [x + 0.022, -t.pin + 0.04], [x + 0.016, -t.pin + 0.038 - grouser], [x + 0.006, -t.pin + 0.038 - grouser]], -t.wide / 2, t.wide / 2, { edge: 0 }))];
  const link = [-1, 1].map((s) => cut(prism("z", round([[-0.05, -0.042], [p + 0.045, -0.042], [p + 0.05, 0.02], [p + 0.02, 0.048], [-0.02, 0.048], [-0.055, 0.02]], 0.02), s * 0.062, s * 0.098, { edge: 0 }), bore("z", 0.022, -0.2, 0.2, [p / 2, -0.004, 0])));
  return [paint("iron", ...plate, ...link), paint("steel", rod("z", 0.033, -0.062, 0.062, { edge: 0 }), rod("z", 0.022, -0.104, 0.104, { edge: 0, n: 10 })), paint("zinc", ...[0.05, 0.16].flatMap((x) => [-0.08, 0.08].map((z) => rod("y", 0.013, -t.pin + 0.05, -t.pin + 0.066, { n: 6, at: [x, 0, z], edge: 0 }))))];
}
/** A sprocket whose gaps are cut to the bushing, its first gap on +x. */
export function sprocket(t: Track, wide: number): Solid {
  const { r, teeth } = t.sprocket;
  const blank = rod("z", r + 0.03, -wide / 2, wide / 2, { edge: 0.006 });
  // Pins sit on a polygon, so the seats stand on the pitch circle through its corners.
  const gaps = Array.from({ length: teeth }, (_, i) => {
    const a = (TAU * i) / teeth;
    return prism("z", round([[-0.035, 0], [-0.0355, -0.01], [0, -0.036], [0.0355, -0.01], [0.035, 0], [0.045, 0.06], [-0.045, 0.06]].map(([u, v]): Vec2 => [v! + r, u!]).reverse(), 0.006), -wide, wide, { edge: 0 }).rotate([0, 0, (a * 180) / Math.PI]);
  });
  return cut(blank, ...gaps);
}
/** Frame, idlers and rollers of one track, about its own middle line; the shoes and the sprocket move. */
export function undercarriage(t: Track, colour: "machine" | "skid", highDrive: boolean): Parts {
  const [a, b] = [t.idlers[t.idlers.length - 1]!, t.idlers[0]!];
  const from = highDrive ? a.x : t.sprocket.x;
  const idler = (w: { x: number; y: number; r: number }) => fuse(turn("z", round([[0, -0.1], [w.r * 0.45, -0.1], [w.r * 0.5, -0.03], [w.r * 0.82, -0.03], [w.r * 0.85, -0.085], [w.r - 0.048, -0.085], [w.r - 0.048, -0.045], [w.r - 0.03, -0.04], [w.r - 0.03, 0.04], [w.r - 0.048, 0.045], [w.r - 0.048, 0.085], [w.r * 0.85, 0.085], [w.r * 0.82, 0.03], [w.r * 0.5, 0.03], [w.r * 0.45, 0.1], [0, 0.1]], 0.006), { n: 40 }), rod("z", 0.045, -0.2, 0.2)).translate([w.x, w.y, 0]);
  const roller = (w: { x: number; y: number; r: number }) => fuse(turn("z", [[0, -0.13], [w.r, -0.13], [w.r + 0.025, -0.12], [w.r + 0.025, -0.108], [w.r, -0.1], [w.r, -0.055], [w.r - 0.02, -0.05], [w.r - 0.02, 0.05], [w.r, 0.055], [w.r, 0.1], [w.r + 0.025, 0.108], [w.r + 0.025, 0.12], [w.r, 0.13], [0, 0.13]], { n: 24 }), rod("z", 0.035, -0.19, 0.19)).translate([w.x, w.y, 0]);
  const y0 = t.rollers[0]!.y;
  const top = highDrive ? 0.62 : 0.68;
  const beam = [
    prism("x", round([[-0.21, y0 + 0.02], [0.21, y0 + 0.02], [0.21, y0 + 0.17], [0.13, top], [-0.13, top], [-0.21, y0 + 0.17]], 0.02), from + 0.45, b.x - 0.42, { edge: 0.006 }),
    ...[-0.17, 0.17].map((z) => block([0.5, 0.13, 0.035], [b.x - 0.25, b.y, z], { edge: 0.008 })), ...(highDrive ? [-0.17, 0.17].map((z) => block([0.5, 0.13, 0.035], [a.x + 0.25, a.y, z], { edge: 0.008 })) : []),
    ...t.rollers.flatMap((w) => [-0.17, 0.17].map((z) => block([0.13, 0.12, 0.03], [w.x, w.y + 0.03, z], { edge: 0.004 }))),
    ...t.carriers.map((w) => block([0.1, w.y - top + 0.02, 0.06], [w.x, (w.y + top) / 2, -0.16])),
  ];
  return [paint(colour, ...beam), paint("iron", ...t.idlers.map(idler), ...t.rollers.map(roller), ...t.carriers.map((w) => rod("z", w.r, -0.13, 0.13, { at: [w.x, w.y, 0] })))];
}

/* ---------- Timber and the open pipe ---------- */

export function timber(): Model {
  const m = new Model("timber", 0.6);
  // Cribbed oak skids with a padded saddle, and a stake with its ribbon.
  m.moving("skid", paint("wood", ...[0, 1].flatMap((i) => [-0.42, 0.42].map((d) => (i ? block([0.2, 0.15, 1.2], [d * 0.6, 0.225, 0], { edge: 0.008 }) : block([1.2, 0.15, 0.2], [0, 0.075, d], { edge: 0.008 })))), block([0.24, 0.17, 1.1], [0, 0.385, 0], { edge: 0.008 })), paint("rubber", block([0.26, 0.02, 0.7], [0, 0.478, 0])));
  m.moving("stake", paint("wood", block([0.045, 1.15, 0.015], [0, 0.45, 0])), paint("red", block([0.05, 0.12, 0.02], [0, 0.94, 0])));
  return m;
}

/** The line in service where it lies open: coating cut back to bare steel at a girth weld, cribbing, a ladder and a pump. */
export function bellHole(): Model {
  const m = new Model("bell-hole", 0.35);
  const { od, y } = HOLE.pipe;
  const [floor, reach] = [-HOLE.deep, HOLE.half[0] + HOLE.deep - y - 1.2];
  const r = od / 2;
  const [from, to] = [-0.95, 1.55];
  // Fusion-bonded epoxy, feathered where it was cut back; blasted steel between, with the weld and a ruled inspection grid.
  const coat = (a: number, b: number) => rod("x", r + 0.0006, a, b, { edge: 0, n: 56, at: [0, y, 0] });
  const ruled = [-0.35, 0.1, 0.7, 1.15].map((x) => rod("x", r + 0.0008, x, x + 0.006, { edge: 0, n: 56, at: [0, y, 0] }));
  const lines = Array.from({ length: 12 }, (_, i) => block([1.5, 0.0012, 0.006], [0.4, r + 0.0004, 0], { edge: 0 }).rotate([30 * i, 0, 0]).translate([0, y, 0]));
  m.still(
    "line",
    paint("epoxy", coat(-reach, from), coat(to, reach)),
    paint("primed", rod("x", r + 0.0003, from, from + 0.12, { edge: 0, n: 56, at: [0, y, 0] }), rod("x", r + 0.0003, to - 0.12, to, { edge: 0, n: 56, at: [0, y, 0] })),
    paint("galvanized", rod("x", r, from, to, { edge: 0, n: 56, at: [0, y, 0] })),
    paint("steel", bead(24, [0.4, y, 0], [1, 0, 0])),
    paint("white", ...ruled, ...lines),
  );
  const bag = (x: number, h: number, z: number, turn: number) => block([0.62, 0.17, 0.36], [0, 0, 0], { edge: 0.05, round: 0.12 }).rotate([0, turn, 0]).translate([x, h, z]);
  const under = y - r - floor;
  m.still(
    "cribbing",
    paint("canvas", ...[-3.1, 3.2].flatMap((x) => Array.from({ length: Math.round(under / 0.155) }, (_, i) => [-0.2, 0.2].map((z) => bag(x + (i % 2 ? 0.05 : -0.04), floor + 0.08 + i * 0.155, z * (i % 2 ? 1.1 : 0.95), (i % 2 ? 90 : 84) + z * 20))).flat())),
    // A ladder standing three rungs over the edge, leant at one in four.
    paint("aluminium", ladder(HOLE.deep + 1.25, false).rotate([0, 90, 0]).rotate([14, 0, 0]).translate([-3.9, floor + 0.02, HOLE.half[1] - 0.1])),
  );
  // Orange mesh barrier on driven posts round three sides, one side left open for the ladder.
  const [ex, ez] = [HOLE.half[0] + HOLE.deep + 1.3, HOLE.half[1] + HOLE.deep + 1.2];
  const posts: Vec3[] = [];
  const run = (a: [number, number], b: [number, number]) => {
    const n = Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / 2.4);
    for (let i = 0; i <= n; i++) posts.push([a[0] + ((b[0] - a[0]) * i) / n, 0, a[1] + ((b[1] - a[1]) * i) / n]);
  };
  run([-ex, -ez], [ex, -ez]);
  run([ex, -ez + 2.2], [ex, ez]);
  run([-ex, -ez + 2.2], [-ex, ez]);
  const mesh: [Vec3, Vec3][] = [];
  const span = (a: Vec3, b: Vec3) => {
    const along = Math.abs(b[0] - a[0]) > Math.abs(b[2] - a[2]) ? 0 : 2;
    const long = Math.hypot(b[0] - a[0], b[2] - a[2]);
    const mid: Vec3 = [(a[0] + b[0]) / 2, 0, (a[2] + b[2]) / 2];
    for (let i = 0; i <= 11; i++) mesh.push([along ? [0.003, 0.022, long] : [long, 0.022, 0.003], [mid[0], 0.12 + i * 0.088, mid[2]]]);
    for (let i = 0; i < long / 0.13; i++) mesh.push([along ? [0.003, 0.97, 0.018] : [0.018, 0.97, 0.003], [mid[0] + (along ? 0 : i * 0.13 - long / 2), 0.605, mid[2] + (along ? i * 0.13 - long / 2 : 0)]]);
  };
  for (let i = 0; i + 1 < posts.length; i++) if (Math.hypot(posts[i + 1]![0] - posts[i]![0], posts[i + 1]![2] - posts[i]![2]) < 2.9 && (posts[i + 1]![0] === posts[i]![0] || posts[i + 1]![2] === posts[i]![2])) span(posts[i]!, posts[i + 1]!);
  m.still("barrier", paint("zinc", ...posts.map((p) => rod("y", 0.018, -0.3, 1.2, { edge: 0, n: 8, at: p }))), paint("safety", bars(mesh)));
  // A sump pump with its float in the corner, hose up over the edge.
  m.still("pump", paint("yellow", ...shift([rod("y", 0.13, 0.03, 0.42, { edge: 0.02 }), rod("y", 0.16, 0, 0.07, { edge: 0.01 })], [3.9, floor + 0.02, -1.35])), paint("black", sweep(bend([[3.9, floor + 0.44, -1.35], [3.9, floor + 0.8, -1.5], [4.4, -0.7, -2.9], [4.6, 0.12, -4.0], [5.4, 0.06, -5.6]], 0.35), 0.03, { n: 10 })));
  return m;
}

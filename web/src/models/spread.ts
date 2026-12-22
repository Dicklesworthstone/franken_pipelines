/**
 * The construction spread's machines: a 36-tonne excavator, a pipelayer, and the pipe and timber they work with.
 * Metres; x is the way a machine faces, y up from the ground, z to its driver's right.
 *
 * Sizes: Komatsu PC360LC-11 (boom 6.5 m, arm 3.185 m, cylinders 140, 160 and 140 mm, bucket 1.96 m3 and 1.372 m wide,
 * upper body 3.145 m wide, tail 3.405 m, counterweight 1.185 m clear); Cat PL87 (24 ft boom, 19 mm rope, 267 mm hook
 * drum and 254 mm boom drum with flanges of 521 and 508 mm, fourteen counterweight plates). Pins stand where the
 * solvers put them (web/machines/src/digger.rs and lowering.rs). Panels and brackets are estimates of the usual kind.
 */
import { bead, ladder, rail, shift, type Parts } from "./kit";
import { ball, bars, bend, block, bore, cast, coil, cut, fuse, Manifold, meet, Model, paint, pane, prism, ring, rod, round, sweep, TAU, turn, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";
import { BESIDE, HOLE, RIG, scoop, type Linkage } from "./spread-plan";
import { EXCAVATOR, PIPELAYER, type Track } from "./track";

/* ---------- Tracks ---------- */

/** One shoe with its two links and bushing, its pin at the origin and the next at +x, the ground side down. */
function shoe(t: Track, grouser: number): Parts {
  const p = t.pitch;
  const plate = [prism("z", round([[-0.02, -t.pin + 0.038], [p - 0.012, -t.pin + 0.038], [p + 0.016, -t.pin + 0.05], [p + 0.012, -t.pin + 0.058], [p - 0.014, -t.pin + 0.05], [0.006, -t.pin + 0.05], [-0.026, -t.pin + 0.044]], 0.002), -t.wide / 2, t.wide / 2, { edge: 0 }), ...(grouser > 0.05 ? [0.02] : [0.008, 0.085, 0.162]).map((x) => prism("z", [[x, -t.pin + 0.04], [x + 0.022, -t.pin + 0.04], [x + 0.016, -t.pin + 0.038 - grouser], [x + 0.006, -t.pin + 0.038 - grouser]], -t.wide / 2, t.wide / 2, { edge: 0 }))];
  const link = [-1, 1].map((s) => cut(prism("z", round([[-0.05, -0.042], [p + 0.045, -0.042], [p + 0.05, 0.02], [p + 0.02, 0.048], [-0.02, 0.048], [-0.055, 0.02]], 0.02), s * 0.062, s * 0.098, { edge: 0 }), bore("z", 0.022, -0.2, 0.2, [p / 2, -0.004, 0])));
  return [paint("iron", ...plate, ...link), paint("steel", rod("z", 0.033, -0.062, 0.062, { edge: 0 }), rod("z", 0.022, -0.104, 0.104, { edge: 0, n: 10 })), paint("zinc", ...[0.05, 0.16].flatMap((x) => [-0.08, 0.08].map((z) => rod("y", 0.013, -t.pin + 0.05, -t.pin + 0.066, { n: 6, at: [x, 0, z], edge: 0 }))))];
}
/** A sprocket whose gaps are cut to the bushing, its first gap on +x. */
function sprocket(t: Track, wide: number): Solid {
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
function undercarriage(t: Track, colour: "machine" | "skid", highDrive: boolean): Parts {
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

/* ---------- Cylinders and pins ---------- */

/** A hydraulic cylinder in two pieces about their own pins, lying along +x: the barrel from its foot, the rod back from its eye. */
function cylinder(bored: number, stem: number, shortest: number, stroke: number): { barrel: Parts; rod: Parts } {
  const outer = bored / 2 + 0.016;
  const long = shortest - 0.24;
  const eye = (r: number) => cut(fuse(rod("z", r * 1.05, -r, r, { edge: 0.004 }), block([r * 1.6, r * 1.3, r * 1.7], [r * 0.8, 0, 0])), bore("z", r * 0.55, -1, 1));
  return {
    barrel: [
      paint("machine", eye(outer * 0.95), rod("x", outer, outer * 1.1, long, { edge: 0.004 }), rod("x", outer * 1.16, long - 0.15, long - 0.03, { edge: 0.006 }), rod("x", outer * 1.08, outer * 1.15, outer * 1.15 + 0.06)),
      paint("steel", sweep(bend([[outer * 1.6, outer * 1.0, 0], [outer * 1.6, outer * 1.42, 0], [long - 0.22, outer * 1.42, 0], [long - 0.22, outer * 1.0, 0]], 0.05), 0.016, { n: 10 }), rod("z", 0.052, -outer * 0.98, outer * 0.98, { at: [0, 0, 0] })),
      paint("zinc", ...ring(0.016, 8, outer * 0.98, "x", [long - 0.03, 0, 0], 1, { washer: false })),
      paint("rubber", rod("x", stem / 2 + 0.012, long - 0.03, long - 0.012, { inner: stem / 2 })),
    ],
    rod: [paint("chrome", rod("x", stem / 2, -(shortest - 0.2) + 0.02, -outer * 0.7, { edge: 0.003 })), paint("machine", eye(outer * 0.95).mirror([1, 0, 0])), paint("steel", rod("z", 0.052, -outer * 1.02, outer * 1.02))],
  };
}

/* ---------- Excavator ---------- */

const web = (outline: Outline, half: number, edge = 0.008): Solid => prism("z", outline, -half, half, { edge });
export function excavator(k: Linkage): Model {
  const m = new Model("excavator", 0.7);
  const t = EXCAVATOR;
  // Lower works: two tracks, the frame between them, and the ring the house turns on.
  for (const s of [-1, 1]) m.still(s < 0 ? "left track" : "right track", ...undercarriage(t, "machine", false).map((p) => (s < 0 ? p.mirror([0, 0, 1]) : p).translate([0, 0, (s * t.gauge) / 2])));
  m.still("frame", paint("machine", rod("y", 0.72, 0.55, 0.98, { edge: 0.01 }), ...[[-1, -1], [-1, 1], [1, -1], [1, 1]].map(([a, b]) => prism("y", round([[0.2 * a!, 0.3 * b!], [1.05 * a!, 1.12 * b!], [1.35 * a!, 1.12 * b!], [0.62 * a!, 0.1 * b!]], 0.02), 0.52, 0.86, { edge: 0.008 }))), paint("iron", rod("y", 0.78, 0.97, 1.09, { edge: 0.006 })), paint("zinc", ...ring(0.022, 30, 0.74, "y", [0, 0.98, 0], 1, { washer: false })));
  m.moving("sprocket", paint("iron", sprocket(t, 0.085), rod("z", 0.2, -0.16, 0.12, { edge: 0.01 })), paint("machine", turn("z", round([[0, 0.03], [0.25, 0.03], [0.25, 0.1], [0.215, 0.12], [0.215, 0.165], [0.12, 0.165], [0.1, 0.18], [0, 0.18]], [0, 0, 0.012, 0.01, 0.012, 0.01, 0.008, 0]), { n: 48 })), paint("zinc", ...ring(0.018, 15, 0.28, "z", [0, 0, 0.0425], 1), ...ring(0.012, 12, 0.175, "z", [0, 0, 0.165], 1, { washer: false }), ...[0, 120, 240].map((a) => rod("z", 0.016, 0.16, 0.185, { n: 6, at: [0.06, 0, 0], edge: 0 }).rotate([0, 0, a + 20]))));
  m.moving("shoe", ...shoe(t, 0.036));

  m.moving("house", ...house(k));
  // The boom: a box of welded plate, cranked, thickest over its cylinder's pin.
  const [bx, by] = k.boomPin;
  const boomShape: Outline = round([[-0.17, -0.16], [0.22, -0.24], [bx - 0.35, by - 0.36], [bx + 0.5, by - 0.28], [k.boom - 1.1, 0.02], [k.boom - 0.12, -0.17], [k.boom + 0.15, -0.12], [k.boom + 0.16, 0.12], [k.boom - 0.7, 0.44], [k.armFoot[0] + 0.55, k.armFoot[1] + 0.12], [k.armFoot[0] - 0.5, k.armFoot[1] + 0.16], [bx - 0.75, by + 0.22], [0.5, 0.36], [-0.12, 0.16]], [0.14, 0.4, 0.5, 0.5, 0.6, 0.1, 0.1, 0.12, 0.5, 0.5, 0.6, 0.6, 0.4, 0.14]);
  const boss = (x: number, y: number, r: number, half: number) => rod("z", r, -half, half, { edge: 0.006, at: [x, y, 0] });
  const pin = (x: number, y: number, r: number, half: number) => [rod("z", r, -half, half, { edge: 0.004, at: [x, y, 0] }), rod("z", r * 1.5, half - 0.012, half + 0.008, { at: [x, y, 0] }), rod("z", r * 1.5, -half - 0.008, -half + 0.012, { at: [x, y, 0] })];
  m.moving(
    "boom",
    paint("machine", cut(fuse(web(boomShape, 0.26), boss(0, 0, 0.17, 0.42), boss(bx, by, 0.13, 0.31), boss(k.boom, 0, 0.16, 0.27), ...[-1, 1].map((s) => prism("z", round([[k.armFoot[0] - 0.42, k.armFoot[1] - 0.05], [k.armFoot[0] + 0.4, k.armFoot[1] - 0.05], [k.armFoot[0] + 0.15, k.armFoot[1] + 0.13], [k.armFoot[0] - 0.15, k.armFoot[1] + 0.13]].map(([x, y]): Vec2 => [x!, y! + 0.02]), 0.08), s * 0.115, s * 0.155))), block([0.62, 0.8, 0.28], [k.boom + 0.12, 0, 0], { edge: 0 }))),
    paint("steel", ...pin(k.armFoot[0], k.armFoot[1], 0.05, 0.17), ...pin(k.boom, 0, 0.055, 0.29), ...pin(bx, by, 0.052, BESIDE + 0.12)),
    // Four pressure lines run the length of it, clipped down, and leave in hoses at the elbow.
    paint("steel", ...[-0.17, -0.09, 0.09, 0.17].map((z) => sweep(bend([[0.35, 0.4, z], [bx - 0.75, by + 0.27, z], [k.armFoot[0] - 0.75, k.armFoot[1] + 0.21, z]], 0.8), 0.019, { n: 8 }))),
    paint("black", ...[-0.17, 0.17].map((z) => sweep(bend([[k.armFoot[0] - 0.75, k.armFoot[1] + 0.21, z], [k.armFoot[0] + 0.7, k.armFoot[1] + 0.3, z * 1.4], [k.boom - 0.9, 0.62, z * 1.4], [k.boom - 0.15, 0.42, z]], 0.6), 0.023, { n: 8 }))),
    paint("white", block([0.16, 0.12, 0.2], [bx + 0.9, by - 0.1, 0.33], { edge: 0.015 })),
    paint("iron", ...[1, 2.0].map((x) => block([0.06, 0.05, 0.42], [x, 0.36 + (x - 1) * 0.31, 0]))),
  );
  const [ax, ay] = k.armPin;
  const armShape: Outline = round([[ax - 0.12, ay - 0.14], [-0.25, -0.18], [0.1, -0.2], [k.arm - 0.4, -0.13], [k.arm + 0.02, -0.11], [k.arm + 0.12, 0], [k.arm + 0.02, 0.11], [k.sidePin[0], 0.13], [1.4, 0.24], [k.bucketFoot[0] + 0.3, 0.42], [k.bucketFoot[0] - 0.2, 0.43], [-0.35, 0.36], [ax - 0.05, ay + 0.15]], [0.12, 0.2, 0.2, 0.1, 0.1, 0.1, 0.1, 0.2, 0.6, 0.2, 0.3, 0.2, 0.12]);
  m.moving(
    "arm",
    paint("machine", cut(fuse(web(armShape, 0.17), boss(0, 0, 0.15, 0.135), boss(k.arm, 0, 0.11, 0.2), boss(ax, ay, 0.12, 0.18), ...[-1, 1].map((s) => prism("z", round([[k.bucketFoot[0] - 0.32, 0.36], [k.bucketFoot[0] + 0.32, 0.34], [k.bucketFoot[0] + 0.11, k.bucketFoot[1] + 0.1], [k.bucketFoot[0] - 0.11, k.bucketFoot[1] + 0.1]], [0, 0, 0.09, 0.09]), s * 0.1, s * 0.14))), block([0.36, 0.34, 0.205], [ax - 0.05, ay, 0], { edge: 0 }))),
    paint("steel", ...pin(ax, ay, 0.05, 0.2), ...pin(k.bucketFoot[0], k.bucketFoot[1], 0.048, 0.155), ...pin(k.arm, 0, 0.045, 0.27), ...pin(k.sidePin[0], k.sidePin[1], 0.042, 0.245)),
    paint("black", ...[-0.12, 0.12].map((z) => sweep(bend([[-0.55, 0.5, z], [-0.1, 0.62, z], [k.bucketFoot[0] + 0.1, 0.52, z * 1.4], [k.bucketFoot[0] + 0.4, k.bucketFoot[1] + 0.12, z * 0.5]], 0.25), 0.02, { n: 8 }))),
  );
  // Side links and the H-link that turn the rod's push into the bucket's curl.
  const bar = (long: number, r: number, z: number, thick: number) => prism("z", round([[-r, -r], [long + r, -r], [long + r, r], [-r, r]], r * 0.98), z - thick / 2, z + thick / 2, { edge: 0.004 });
  m.moving("side", paint("machine", ...[-1, 1].map((s) => cut(bar(k.links[0], 0.075, s * 0.215, 0.05), ...[0, k.links[0]].map((x) => bore("z", 0.043, -1, 1, [x, 0, 0]))))), paint("steel", ...pin(k.links[0], 0, 0.045, 0.255)));
  m.moving("link", paint("machine", ...[-1, 1].map((s) => cut(bar(k.links[1], 0.078, s * 0.13, 0.07), ...[0, k.links[1]].map((x) => bore("z", 0.045, -1, 1, [x, 0, 0])))), block([0.14, 0.1, 0.28], [k.links[1] / 2, 0, 0])), paint("steel", ...pin(k.links[1], 0, 0.045, 0.25)));
  m.moving("bucket", ...bucket(k));
  for (const [name, bored, stem, i] of [["boom", 0.14, 0.1, 0], ["arm", 0.16, 0.11, 1], ["bucket", 0.14, 0.1, 2]] as const) {
    const c = cylinder(bored, stem, k.strokes[i]![0], k.strokes[i]![1]);
    m.moving(`${name} barrel`, ...c.barrel);
    m.moving(`${name} rod`, ...c.rod);
  }
  m.marks.cab = [1.2, 2.3, -1.6];
  return m;
}
/** The bucket about its pin, +x to the points of its teeth. */
function bucket(k: Linkage): Parts {
  const w = k.width / 2;
  const T = k.tip;
  const outer = scoop(T);
  const skinOf = (d: number): Outline => outer.map(([x, y], i) => {
    const [a, b] = [outer[Math.max(0, i - 1)]!, outer[Math.min(outer.length - 1, i + 1)]!];
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    return [x - ((b[1] - a[1]) / l) * d * -1, y + ((b[0] - a[0]) / l) * d * -1];
  });
  const plate = prism("z", [...outer, ...skinOf(0.03).reverse()], -w, w, { edge: 0 });
  const cheek = (z: number) => prism("z", round([...outer, [-0.12, 0.05], [T - 0.55, 0.16], [T - 0.3, 0.06]], 0), z - 0.0175, z + 0.0175, { edge: 0.003 });
  const lip = prism("z", [[T - 0.2, 0.012], [T - 0.52, -0.115], [T - 0.55, -0.17], [T - 0.26, -0.035]], -w - 0.02, w + 0.02, { edge: 0.003 });
  const tooth = (z: number) => [
    prism("z", round([[T - 0.42, -0.02], [T - 0.2, 0.045], [T - 0.1, 0.03], [T - 0.1, -0.035], [T - 0.26, -0.075], [T - 0.48, -0.16]], 0.015), z - 0.06, z + 0.06, { edge: 0.008 }),
    prism("z", round([[T - 0.16, 0.052], [T, 0.004], [T, -0.004], [T - 0.16, -0.055]], [0.01, 0.002, 0.002, 0.01]), z - 0.05, z + 0.05, { edge: 0.01 }),
  ];
  const [ex, ey] = [k.links[2] * Math.cos(k.ear), k.links[2] * Math.sin(k.ear)];
  const ears = [-1, 1].map((s) => cut(prism("z", round([[-0.13, -0.1], [0.14, -0.14], [0.5, -0.62], [0.2, -0.66], [-0.2, -0.36], [-0.24, 0.0], [ex - 0.12, ey + 0.02], [ex - 0.03, ey + 0.12], [ex + 0.1, ey + 0.05], [0.13, 0.08]], 0.05), s * 0.205, s * 0.255, { edge: 0.004 }), bore("z", 0.046, -1, 1), bore("z", 0.046, -1, 1, [ex, ey, 0])));
  const wearers = [-0.45, 0, 0.45].map((z) => prism("z", [...skinOf(-0.0).slice(8, 30), ...skinOf(-0.022).slice(8, 30).reverse()], z - 0.05, z + 0.05, { edge: 0 }));
  return [paint("machine", ...ears), paint("weathered", plate, cheek(-w), cheek(w), ...wearers), paint("steel", lip, ...[-0.6, -0.3, 0, 0.3, 0.6].map((q) => q * (w / 0.66)).flatMap(tooth), ...[-1, 1].map((s) => prism("z", round([[T - 0.75, 0.2], [T - 0.42, 0.15], [T - 0.32, 0.02], [T - 0.7, 0.0]], 0.03), s * (w + 0.017), s * (w + 0.045), { edge: 0.004 }))), paint("zinc", ...[-1, 1].flatMap((s) => [T - 0.66, T - 0.5].map((x) => rod("z", 0.022, s * (w + 0.04), s * (w + 0.062), { n: 6, at: [x, 0.09, 0] }))))];
}
/** Everything that swings: about the swing axis, its floor over the ring. */
function house(k: Linkage): Parts {
  const [bx, by] = k.boomFoot;
  const [cx, cy] = k.cylinderFoot;
  // Counterweight: a casting curved about the swing axis so that its tail sweeps one circle.
  const weight = cast((p) => meet(0.09, 3.4 - Math.hypot(p[0], p[2] * 0.72), -2.35 - p[0], p[1] - 1.185, 2.42 - p[1] - 0.12 * Math.max(0, -p[0] - 2.8), 1.56 - Math.abs(p[2])), { min: [-3.5, 1.1, -1.65], max: [-2.25, 2.5, 1.65] }, 0.045);
  const shell = (x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, r = 0.06) => cast((p) => meet(r, p[0] - x0, x1 - p[0], p[1] - y0, y1 - p[1], p[2] - z0, z1 - p[2]), { min: [x0 - 0.05, y0 - 0.05, z0 - 0.05], max: [x1 + 0.05, y1 + 0.05, z1 + 0.05] }, 0.045);
  const deck = [prism("y", round([[-2.4, -1.5], [1.35, -1.5], [1.75, -1.3], [1.75, -0.45], [1.0, -0.42], [1.0, 0.42], [1.55, 0.45], [1.55, 1.5], [-2.4, 1.5]], 0.05), 1.12, 1.3, { edge: 0.008 })];
  const tower = [-1, 1].map((s) => cut(prism("z", round([[-1.15, 1.28], [1.05, 1.28], [cx + 0.22, cy - 0.1], [cx + 0.16, cy + 0.15], [cx - 0.2, cy + 0.12], [bx + 0.24, by - 0.06], [bx + 0.16, by + 0.2], [bx - 0.18, by + 0.2], [bx - 0.4, by - 0.25]], 0.09), s * 0.44, s * 0.49), bore("z", 0.055, -1, 1, [bx, by, 0])));
  const engine = shell(-2.4, -0.72, 1.28, 2.42, -1.5, 1.5, 0.08);
  const hump = shell(-2.15, -1.0, 2.35, 2.62, -0.95, 0.75, 0.08);
  const tanks = [shell(-0.68, 0.32, 1.28, 2.3, 0.56, 1.5, 0.05), shell(0.36, 1.5, 1.28, 2.05, 0.56, 1.5, 0.05)];
  const side = shell(-0.68, -0.15, 1.28, 2.2, -1.5, -0.56, 0.05);
  // The cab: pressed posts and sills with glass all round, a guard over the roof, a seat and two levers inside.
  const c = { x0: 0.0, x1: 1.78, y0: 1.3, y1: 3.12, z0: -1.52, z1: -0.54 };
  const cabIn = (d: number) => (p: Vec3) => meet(0.12, p[0] - c.x0 - d, c.x1 - d - p[0] - 0.28 * Math.max(0, p[1] - 2.35) ** 1.6, p[1] - c.y0 - d, c.y1 - d - p[1], p[2] - c.z0 - d, c.z1 - d - p[2]);
  const bounds = { min: [c.x0 - 0.05, c.y0 - 0.05, c.z0 - 0.05] as Vec3, max: [c.x1 + 0.05, c.y1 + 0.05, c.z1 + 0.05] as Vec3 };
  const [cab, pressed, hollow] = [cast(cabIn(0), bounds, 0.035), cast(cabIn(0.014), bounds, 0.035), cast(cabIn(0.045), bounds, 0.035)];
  const windows = [
    prism("z", round([[0.14, 1.95], [0.86, 1.95], [0.86, 2.96], [0.14, 2.96]], 0.08), -1.7, -1.3, { edge: 0 }), prism("z", round([[0.94, 1.62], [1.56, 1.62], [1.6, 2.3], [1.42, 2.96], [0.94, 2.96]], 0.08), -1.7, -1.3, { edge: 0 }),
    prism("z", round([[0.14, 1.95], [1.55, 1.8], [1.6, 2.3], [1.42, 2.96], [0.14, 2.96]], 0.08), -0.8, -0.4, { edge: 0 }),
    prism("x", round([[-1.42, 1.5], [-0.64, 1.5], [-0.64, 2.98], [-1.42, 2.98]], 0.07), 1.2, 1.9, { edge: 0 }), prism("x", round([[-1.38, 2.1], [-0.68, 2.1], [-0.68, 2.95], [-1.38, 2.95]], 0.07), -0.2, 0.2, { edge: 0 }),
  ];
  const seat = [block([0.5, 0.14, 0.5], [0.62, 1.85, -1.03], { edge: 0.03, round: 0.08 }), block([0.13, 0.66, 0.48], [0.36, 2.2, -1.03], { edge: 0.03, round: 0.04 }), block([0.42, 0.42, 0.42], [0.62, 1.55, -1.03]), ...[-1, 1].flatMap((s) => [block([0.4, 0.07, 0.1], [0.72, 2.06, -1.03 + s * 0.31], { edge: 0.015 }), rod("y", 0.014, 2.08, 2.26, { at: [0.9, 0, -1.03 + s * 0.31] }), ball(0.034, [0.9, 2.28, -1.03 + s * 0.31], 14)])];
  const grilles = [...Array.from({ length: 11 }, (_, i) => block([0.72, 0.018, 0.02], [-1.55, 1.55 + i * 0.06, -1.505], { edge: 0 })), ...Array.from({ length: 11 }, (_, i) => block([0.72, 0.018, 0.02], [-1.5, 1.55 + i * 0.06, 1.505], { edge: 0 }))];
  return [
    paint("skid", ...deck, rod("y", 0.74, 1.09, 1.14, { edge: 0 })), paint("machine", ...tower, engine, hump, ...tanks, side), paint("skid", weight),
    paint("steel", ...[[bx, by, 0.5], [cx, cy, 0.62]].map(([x, y, half]) => rod("z", 0.052, -half!, half!, { at: [x!, y!, 0] }))),
    cut(paint("machine", cab), paint("machine", ...windows), paint("black", hollow)), ...windows.map((o) => Manifold.intersection(paint("pane", cut(pressed, cast(cabIn(0.022), bounds, 0.035))), paint("pane", o))),
    paint("black", ...seat, ...grilles, ...[-1.506, 1.506].flatMap((z) => [-2.12, -0.98].map((x) => block([0.02, 0.95, 0.006], [x, 1.86, z], { edge: 0 }))), block([0.02, 0.8, 0.006], [-0.44, 1.76, -1.506], { edge: 0 })),
    paint("zinc", ...[-1, 1].flatMap((s) => [block([0.12, 0.035, 0.03], [-1.08, 1.78, s * 1.51], { edge: 0.006 }), ...[1.5, 2.2].map((y) => rod("y", 0.014, y - 0.05, y + 0.05, { at: [-2.14, 0, s * 1.51] }))])),
    paint("skid", rod("y", 0.075, 2.55, 3.0, { at: [-1.6, 0, 0.45], edge: 0.01 }), rod("y", 0.11, 2.6, 2.86, { at: [-1.6, 0, -0.45], edge: 0.02 }), block([0.5, 0.1, 0.14], [1.52, 1.78, 1.1])),
    paint("machine", rail([[-2.1, 2.42, 1.42], [-0.72, 2.42, 1.42]], { toe: false }).scale([1, 0.55, 1]).translate([0, 1.09, 0]), sweep(bend([[1.46, 1.3, 1.42], [1.46, 2.75, 1.42], [0.5, 2.75, 1.42], [0.5, 2.25, 1.42]], 0.1), 0.018, { n: 8 })),
    paint("lamp", block([0.03, 0.07, 0.12], [1.775, 1.78, 1.1])), paint("steel", ...[-0.6, 0.6].map((z) => sweep(bend([[-3.0, 2.36, z - 0.08], [-3.0, 2.5, z - 0.08], [-3.0, 2.5, z + 0.08], [-3.0, 2.36, z + 0.08]], 0.05), 0.018, { n: 8 }))),
    paint("black", sweep(bend([[1.6, 2.7, -1.5], [1.82, 2.8, -1.62], [1.86, 2.55, -1.66]], 0.06), 0.012, { n: 6 }), block([0.03, 0.34, 0.2], [1.86, 2.4, -1.68], { edge: 0.008 }), sweep(bend([[1.46, 2.1, 1.46], [1.6, 2.35, 1.6]], 0.05), 0.012, { n: 6 }), block([0.03, 0.3, 0.2], [1.6, 2.48, 1.6], { edge: 0.008 })),
  ];
}

/* ---------- Pipelayer ---------- */

export function pipelayer(): Model {
  const m = new Model("pipelayer", 0.65);
  const t = PIPELAYER;
  for (const s of [-1, 1]) m.still(s < 0 ? "left track" : "right track", ...undercarriage(t, "machine", true).map((p) => (s < 0 ? p.mirror([0, 0, 1]) : p).translate([0, 0, (s * t.gauge) / 2])));
  m.moving("sprocket", paint("iron", sprocket(t, 0.085), rod("z", 0.26, -0.2, 0.12, { edge: 0.01 })), paint("machine", rod("z", 0.3, 0.04, 0.2, { edge: 0.03 })), paint("zinc", ...ring(0.02, 9, 0.35, "z", [0, 0, 0.0425], 1)));
  m.moving("shoe", ...shoe(t, 0.093 * 0.72));
  const shell = (x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, r = 0.06) => cast((p) => meet(r, p[0] - x0, x1 - p[0], p[1] - y0, y1 - p[1], p[2] - z0, z1 - p[2]), { min: [x0 - 0.05, y0 - 0.05, z0 - 0.05], max: [x1 + 0.05, y1 + 0.05, z1 + 0.05] }, 0.045);
  const [f, h] = [RIG.foot, RIG.high];
  const body = [
    paint("machine", shell(0.55, 2.3, 0.95, 2.2, -0.62, 0.62, 0.09), block([4.1, 0.55, 1.5], [0.1, 0.85, 0], { edge: 0.02 }), block([1.3, 0.8, 1.5], [-1.45, 1.4, 0], { edge: 0.02 }), ...[-1, 1].map((s) => block([2.6, 0.08, 0.6], [-0.15, 1.95, s * 0.98], { edge: 0.01 }))),
    // Radiator, stack, engine doors' louvres.
    paint("black", block([0.03, 0.95, 1.0], [2.31, 1.6, 0]), ...[-1, 1].flatMap((s) => Array.from({ length: 9 }, (_, i) => block([0.9, 0.02, 0.012], [1.4, 1.35 + i * 0.07, s * 0.622], { edge: 0 }))), rod("y", 0.07, 2.2, 3.0, { at: [1.55, 0, 0.2] }), rod("y", 0.1, 2.25, 2.6, { at: [1.55, 0, 0.2] })),
    paint("chrome", sweep(bend([[1.55, 2.98, 0.2], [1.55, 3.12, 0.2], [1.45, 3.2, 0.2]], 0.07), 0.07)),
    // Open operator's station under a roll-over canopy.
    paint("black", block([0.55, 0.14, 0.52], [-1.3, 2.18, 0], { edge: 0.03, round: 0.08 }), block([0.14, 0.6, 0.5], [-1.6, 2.5, 0], { edge: 0.03, round: 0.04 }), ...[-0.35, -0.22, 0.24, 0.36].map((z) => rod("y", 0.013, 1.98, 2.5, { at: [-0.75, 0, z] })), ...[-0.35, -0.22, 0.24, 0.36].map((z) => ball(0.032, [-0.75, 2.51, z], 14)), block([0.3, 0.4, 0.9], [-0.43, 2.12, 0], { edge: 0.02 })),
    paint("machine", ...[[-2.0, -0.75], [-2.0, 0.75]].map(([x, z]) => block([0.13, 1.62, 0.13], [x!, 2.7, z!], { edge: 0.01 })), ...[-0.75, 0.75].map((z) => block([0.09, 1.55, 0.09], [-0.23, 2.72, z], { edge: 0.008 })), block([2.1, 0.07, 1.8], [-1.1, 3.5, 0], { edge: 0.02, round: 0.08 })),
    // The side frame that carries the boom's feet and both winches.
    paint("machine", ...[RIG.along - RIG.spread, RIG.along + RIG.spread].map((x) => cut(prism("x", round([[-0.7, 0.6], [-f - 0.16, h - 0.2], [-f - 0.16, h + 0.16], [-f + 0.16, h + 0.16], [-0.7, 1.5]], 0.05), x - 0.17, x + 0.17, { edge: 0.006 }), block([0.17, 0.5, 0.6], [x, h, -f], { edge: 0 }))), ...[-1, 1].map((k) => prism("x", round([[0.6, 0.95], [1.5, 0.95], [1.52, 2.4], [1.14, 3.02], [0.72, 3.12], [0.62, 2.9]], 0.08), RIG.along + k * (RIG.wide / 2 + 0.17) - 0.02, RIG.along + k * (RIG.wide / 2 + 0.17) + 0.02, { edge: 0.004 })), block([RIG.wide + 0.34, 0.1, 0.12], [RIG.along, 2.72, 1.3], { edge: 0.006 })),
    paint("steel", ...[RIG.along - RIG.spread, RIG.along + RIG.spread].map((x) => rod("x", 0.05, x - 0.2, x + 0.2, { at: [0, h, -f] })), rod("x", 0.04, RIG.along - 0.36, RIG.along + 0.36, { at: [0, RIG.gantry[0], RIG.gantry[1]] })),
    paint("skid", ...[RIG.hookDrum, RIG.boomDrum].map((d) => rod("x", 0.17, RIG.along + 0.37, RIG.along + 0.66, { at: [0, d.at[0], d.at[1]], edge: 0.02 }))),
    // Beams the counterweight slides out along.
    paint("steel", ...[-0.9, 0.75].map((x) => block([0.14, 0.2, 1.5], [x, 1.02, 1.35]))),
  ];
  m.still("body", ...body);
  // Fourteen plates on a carriage: the solver runs them out to balance the pull.
  m.moving("weight", paint("machine", ...Array.from({ length: 14 }, (_, i) => block([2.35, 1.72, 0.056], [-0.05, 1.62, 1.72 + i * 0.061], { edge: 0.006 }))), paint("skid", ...[-0.8, 0.65].flatMap((x) => [rod("z", 0.035, 1.66, 2.62, { at: [x, 2.2, 0] }), rod("z", 0.035, 1.66, 2.62, { at: [x, 1.15, 0] })]), ...[-0.9, 0.75].map((x) => block([0.2, 0.26, 0.9], [x, 0.78, 2.1]))), paint("steel", ...[-0.75, 0.6].map((x) => rod("z", 0.045, -0.2, 1.72, { at: [x, 1.35, 0] }))));
  // The boom about the line of its feet, standing along +y, its head at y = 7.3.
  const L = RIG.boom;
  const leg = (s: 1 | -1) => {
    const a: Vec3 = [s * RIG.spread, 0, 0];
    const b: Vec3 = [s * 0.17, L - 0.25, 0];
    const lean = (Math.atan2(a[0] - b[0], b[1]) * 180) / Math.PI;
    return fuse(prism("y", pane(0.15, 0.24, 0.02), 0.05, Math.hypot(b[0] - a[0], b[1]) + 0.1, { edge: 0.004 }).rotate([0, 0, lean]).translate(a), rod("x", 0.1, a[0] - 0.075, a[0] + 0.075, { edge: 0.004 }));
  };
  const wide = (y: number) => RIG.spread + (0.17 - RIG.spread) * (y / (L - 0.25));
  m.moving("boom", paint("machine", leg(1), leg(-1), ...[1.6, 3.2, 4.8].map((y) => prism("x", pane(0.16, 0.12, 0.01, [0, y]), -wide(y), wide(y))), ...[[1.6, 3.2], [3.2, 4.8]].map(([a, b]) => sweep([[-wide(a!), a!, 0], [wide(b!), b!, 0]], 0.035, { n: 8 })), ...[-0.21, 0.21].map((x) => prism("x", round([[-0.16, L - 0.55], [0.16, L - 0.55], [0.2, L + 0.02], [0.05, L + 0.2], [-0.05, L + 0.2], [-0.2, L + 0.02]], 0.06), x - 0.015, x + 0.015))), paint("steel", rod("x", 0.045, -0.3, 0.3, { at: [0, L, 0] })));
  // A sheave about the x axis, and the blocks that hang between the lines.
  const sheave = (r: number) => cut(turn("x", round([[0.05, -0.03], [r * 0.55, -0.03], [r * 0.6, -0.012], [r * 0.82, -0.012], [r * 0.88, -0.026], [r + 0.02, -0.03], [r - 0.012, 0], [r + 0.02, 0.03], [r * 0.88, 0.026], [r * 0.82, 0.012], [r * 0.6, 0.012], [r * 0.55, 0.03], [0.05, 0.03]], 0.002), { n: 40 }), ...Array.from({ length: 6 }, (_, i) => bore("x", r * 0.11, -1, 1, [0, r * 0.71 * Math.cos((TAU * i) / 6), r * 0.71 * Math.sin((TAU * i) / 6)])));
  m.moving("sheave", paint("steel", sheave(RIG.sheave)));
  // The boom line's floating sheaves, about their own pin with the pendants running up +y to the boom's head.
  m.moving("pendant", paint("machine", ...[-0.14, 0.14].map((x) => prism("x", round([[-0.14, -0.14], [0.14, -0.14], [0.08, 0.2], [-0.08, 0.2]], 0.05), x - 0.012, x + 0.012))), paint("steel", rod("x", 0.035, -0.27, 0.27), ...[-0.25, 0.25].map((x) => rod("y", 0.016, 0, RIG.pendant, { at: [x, 0, 0] })), ...[-0.25, 0.25].flatMap((x) => [0, RIG.pendant].map((y) => rod("x", 0.06, x - 0.02, x + 0.02, { at: [0, y, 0] })))));
  const hook = sweep(bend([[0, -0.3, 0], [0, -0.52, 0], [0, -0.62, 0.02], [0, -0.75, 0.13], [0, -0.9, 0.06], [0, -0.92, -0.08], [0, -0.8, -0.17], [0, -0.7, -0.16]], 0.1), (u) => 0.048 - 0.02 * Math.max(0, u - 0.75) * 4, { n: 16 });
  m.moving("block", paint("machine", ...[-0.17, 0.17].map((x) => prism("x", round([[-0.2, 0.18], [0.2, 0.18], [0.22, -0.05], [0.08, -0.34], [-0.08, -0.34], [-0.22, -0.05]], 0.06), x - 0.014, x + 0.014)), rod("y", 0.075, -0.36, -0.24)), paint("steel", rod("x", 0.04, -0.2, 0.2), hook));
  const drum = (r: number, flange: number, long: number) => [paint("steel", rod("x", flange, -long / 2 - 0.02, -long / 2, { edge: 0.004 }), rod("x", flange, long / 2, long / 2 + 0.02, { edge: 0.004 }), rod("x", r, -long / 2, long / 2)), paint("iron", coil(r + 0.0095, 0.0095, 18, long - 0.012).rotate([0, 0, -90]).translate([-long / 2 + 0.006, 0, 0])), paint("zinc", ...ring(0.016, 8, flange * 0.7, "x", [long / 2 + 0.02, 0, 0], 1))];
  m.moving("hook drum", ...drum(0.13335, 0.26, 0.3556));
  m.moving("boom drum", ...drum(0.127, 0.254, 0.3556));
  // A wide belt of nylon round the pipe, hanging from a spreader: about the hook's seat.
  m.moving("sling", paint("yellow", cut(rod("x", 0.3048 + 0.02, -0.15, 0.15, { edge: 0, at: [0, -1.55, 0] }), rod("x", 0.3048 + 0.008, -1, 1, { edge: 0, at: [0, -1.55, 0] }), block([1, 1, 2], [0, -1.05, 0], { edge: 0 })), ...[-1, 1].map((s) => prism("x", [[s * 0.012, -0.03], [s * 0.026, -0.03], [s * 0.325, -1.55], [s * 0.311, -1.55]], -0.15, 0.15, { edge: 0 }))), paint("steel", rod("x", 0.03, -0.18, 0.18, { at: [0, -0.03, 0] })));
  return m;
}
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

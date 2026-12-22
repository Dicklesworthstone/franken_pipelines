/**
 * The construction spread's 36-tonne excavator. Metres; x is the way it faces, y up from the ground, z to its driver's
 * right.
 *
 * Sizes: Komatsu PC360LC-11 (boom 6.5 m, arm 3.185 m, cylinders 140, 160 and 140 mm, bucket 1.96 m3 and 1.372 m wide,
 * upper body 3.145 m wide, tail 3.405 m, counterweight 1.185 m clear). Pins stand where the solver puts them
 * (web/machines/src/digger.rs); they and the outlines of boom, arm, bucket and house are measured from the scale drawing
 * in the maker's brochure. Panels, brackets, valves and pipework are estimates of the usual kind.
 */
import { shift, type Parts } from "./kit";
import { block, bend, bore, cast, cut, face, fuse, Manifold, meet, Model, nut, paint, pane, prism, ring, rod, round, sweep, TAU, turn, type Outline, type Solid, type Vec2, type Vec3 } from "./shop";
import { lamp, pedal, seat, stick } from "./seat";
import { shoe, sprocket, undercarriage } from "./spread";
import { BESIDE, DRIVER, LINES, PORT, scoop, type Linkage } from "./spread-plan";
import { EXCAVATOR } from "./track";

/* ---------- Cylinders and pins ---------- */

/** Radii of the pins that carry the cylinders: in the house or on the arm, and at the rod's end. */
const PINS = { boom: [0.052, 0.052], arm: [0.05, 0.05], bucket: [0.048, 0.045] } as const;
/** Room round a pin in its bush. */
const EASE = 0.001;
/**
 * A hydraulic cylinder in two pieces about their own pins, lying along +x: the barrel from its foot, the rod back from
 * its eye. Oil enters over the foot by two hoses, one of which a pipe carries on to the rod's end.
 */
function cylinder(bored: number, stem: number, shortest: number, [foot, head]: readonly [foot: number, head: number]): { barrel: Parts; rod: Parts } {
  const outer = bored / 2 + 0.016;
  const long = shortest - 0.24;
  const lift = outer + PORT.up;
  const eye = (r: number, pin: number) => cut(fuse(rod("z", r * 1.05, -r, r, { edge: 0.004 }), block([r * 1.6, r * 1.3, r * 1.7], [r * 0.8, 0, 0])), bore("z", pin + EASE, -1, 1));
  return {
    barrel: [
      paint("machine", eye(outer * 0.95, foot), rod("x", outer, outer * 1.1, long, { edge: 0.004 }), rod("x", outer * 1.16, long - 0.15, long - 0.03, { edge: 0.006 }), rod("x", outer * 1.08, outer * 1.15, outer * 1.15 + 0.06), block([0.07, 0.05, 0.1], [PORT.x + 0.075, outer + 0.012, 0], { edge: 0.006 }), block([0.06, 0.05, 0.06], [long - 0.09, outer * 1.16 + 0.006, PORT.apart], { edge: 0.006 })),
      paint("steel", sweep(bend([[PORT.x + 0.02, lift, PORT.apart], [long - 0.09, lift, PORT.apart], [long - 0.09, outer, PORT.apart]], 0.05), 0.014, { n: 10 }), sweep(bend([[PORT.x + 0.02, lift, -PORT.apart], [PORT.x + 0.075, lift, -PORT.apart], [PORT.x + 0.075, outer, -PORT.apart]], 0.03), 0.014, { n: 10 })),
      ...[-1, 1].flatMap((s) => union([PORT.x + 0.03, lift, s * PORT.apart], [-1, 0, 0], 0.019)),
      // Clips hold the pipe to the barrel.
      paint("zinc", ...[0.36, 0.68].map((t) => fuse(rod("x", outer + 0.006, long * t - 0.014, long * t + 0.014, { edge: 0.002 }), block([0.028, 0.045, 0.05], [long * t, outer + 0.028, PORT.apart], { edge: 0.004 }))), ...ring(0.016, 8, outer * 0.98, "x", [long - 0.03, 0, 0], 1, { washer: false })),
      paint("rubber", rod("x", stem / 2 + 0.012, long - 0.03, long - 0.012, { inner: stem / 2 })),
    ],
    rod: [paint("chrome", rod("x", stem / 2, -(shortest - 0.2) + 0.02, -outer * 0.7, { edge: 0.003 })), paint("machine", eye(outer * 0.95, head).mirror([1, 0, 0]))],
  };
}

/* ---------- The machine ---------- */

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
  const boomShape: Outline = round([[-0.16, -0.14], [0.12, -0.19], [1.16, 0.25], [1.88, 0.49], [2.3, 0.585], [2.79, 0.64], [3.28, 0.62], [3.87, 0.53], [4.87, 0.27], [5.78, 0.05], [6.05, -0.07], [6.34, -0.165], [6.56, -0.16], [6.67, 0], [6.56, 0.15], [6.28, 0.19], [5.97, 0.395], [4.88, 0.795], [3.88, 1.14], [3.34, 1.335], [2.9, 1.43], [2.46, 1.395], [2.12, 1.29], [1.03, 0.83], [0, 0.24], [-0.17, 0.12]], [0.14, 0.3, 2, 2, 2, 2, 2, 2, 2, 0.4, 0.3, 0.14, 0.14, 0.14, 0.14, 0.2, 0.3, 2, 2, 2, 2, 2, 2, 2, 0.4, 0.16]);
  const boss = (x: number, y: number, r: number, half: number) => rod("z", r, -half, half, { edge: 0.006, at: [x, y, 0] });
  const pin = (x: number, y: number, r: number, half: number) => [rod("z", r, -half, half, { edge: 0.004, at: [x, y, 0] }), rod("z", r * 1.5, half - 0.012, half + 0.008, { at: [x, y, 0] }), rod("z", r * 1.5, -half - 0.008, -half + 0.012, { at: [x, y, 0] })];
  m.moving(
    "boom",
    paint("machine", cut(fuse(web(boomShape, 0.26), boss(0, 0, 0.17, 0.42), boss(bx, by, 0.25, 0.275), boss(bx, by, 0.16, 0.31), boss(k.boom, 0, 0.16, 0.27), ...[-1, 1].map((s) => prism("z", round([[k.armFoot[0] - 0.44, 1.3], [k.armFoot[0] + 0.46, 1.05], [k.armFoot[0] + 0.17, k.armFoot[1] + 0.01], [k.armFoot[0] + 0.09, k.armFoot[1] + 0.1], [k.armFoot[0] - 0.07, k.armFoot[1] + 0.11], [k.armFoot[0] - 0.3, 1.44]], [0, 0, 0.1, 0.09, 0.09, 0.2]), s * 0.115, s * 0.155))), block([0.94, 0.9, 0.37], [k.boom - 0.05, 0, 0], { edge: 0 }), bore("z", 0.052 + EASE, -1, 1))),
    paint("steel", ...pin(k.armFoot[0], k.armFoot[1], 0.05, 0.17), ...pin(k.boom, 0, 0.055, 0.29), ...pin(bx, by, 0.052, BESIDE + 0.12)),
    // Four pipes run up it, clipped down: the inner two end at the arm's cylinder, the outer two at the elbow. Hoses join
    // them to what moves (the page hangs those).
    paint("steel", ...LINES.boom.map((z) => sweep(bend(Math.abs(z) < 0.1 ? [[...LINES.foot, z], [1.03, 0.89, z], [2.12, 1.35, z], [2.4, 1.5, z], [...LINES.ends, z]] : [[...LINES.foot, z], [1.03, 0.89, z], [2.12, 1.35, z], [2.56, 1.47, Math.sign(z) * LINES.wide], [2.92, 1.49, Math.sign(z) * LINES.wide], [3.88, 1.2, Math.sign(z) * LINES.wide], [...LINES.elbow, Math.sign(z) * LINES.wide]], 0.5), 0.017, { n: 10 }))),
    ...LINES.boom.flatMap((z) => [...union([LINES.foot[0] + 0.01, LINES.foot[1], z], [-0.86, -0.51, 0]), ...(Math.abs(z) < 0.1 ? union([LINES.ends[0] - 0.01, LINES.ends[1], z], [1, 0, 0]) : union([LINES.elbow[0] - 0.01, LINES.elbow[1], Math.sign(z) * LINES.wide], [0.943, -0.333, 0]))]),
    ...lamp([bx + 0.9, by - 0.12, 0.36], [1, -0.45, 0.1], 0.066),
    ...lamp([bx + 0.9, by - 0.12, -0.36], [1, -0.45, -0.1], 0.066),
    paint("machine", ...[0.95, 1.75].map((x) => block([0.05, 0.11, 0.42], [x, 0.83 + (x - 0.95) * 0.43, 0], { edge: 0.006 })), ...[[4.3, 1.03], [5.1, 0.75]].flatMap(([x, y]) => [-1, 1].map((s) => block([0.05, 0.1, 0.06], [x!, y!, s * LINES.wide], { edge: 0.006 })))),
  );
  const [ax, ay] = k.armPin;
  const armShape: Outline = round([[ax - 0.1, ay - 0.1], [-0.86, 0.15], [-0.63, 0.09], [-0.45, -0.02], [-0.16, -0.17], [0.1, -0.17], [0.56, -0.15], [1.76, -0.13], [2.95, -0.11], [k.arm + 0.02, -0.11], [k.arm + 0.12, 0], [k.arm + 0.02, 0.11], [2.95, 0.14], [2.39, 0.23], [1.39, 0.4], [0.6, 0.51], [-0.1, 0.61], [-0.34, 0.655], [-0.95, 0.46], [ax - 0.07, ay + 0.1]], [0.1, 0.2, 0.3, 0.3, 0.2, 0.2, 1, 1, 1, 0.1, 0.1, 0.1, 0.5, 1, 1, 1, 0.8, 0.3, 0.2, 0.1]);
  m.moving(
    "arm",
    // The rod's eye sits between two cheeks, open below for the rod as the arm swings in.
    paint("machine", cut(fuse(web(armShape, 0.17), boss(0, 0, 0.16, 0.18), boss(k.arm, 0, 0.11, 0.185), boss(ax, ay, 0.12, 0.18), ...[-1, 1].map((s) => prism("z", round([[k.bucketFoot[0] - 0.24, 0.5], [k.bucketFoot[0] + 0.4, 0.42], [k.bucketFoot[0] + 0.12, k.bucketFoot[1] + 0.02], [k.bucketFoot[0] + 0.06, k.bucketFoot[1] + 0.1], [k.bucketFoot[0] - 0.06, k.bucketFoot[1] + 0.1], [k.bucketFoot[0] - 0.13, k.bucketFoot[1]]], [0, 0, 0.1, 0.08, 0.08, 0.1]), s * 0.1, s * 0.14))), prism("z", [[ax - 0.3, ay - 0.6], [ax + 0.62, ay - 0.6], [ax + 0.62, ay - 0.42], [ax + 0.1, ay + 0.11], [ax - 0.3, ay + 0.11]], -0.1025, 0.1025, { edge: 0 }), bore("z", 0.055 + EASE, -1, 1))),
    // The bucket's oil comes over the elbow to a plate behind its cylinder's lugs, and on through two short hoses.
    paint("machine", block([0.014, 0.17, LINES.wide * 2 + 0.09], [LINES.plate[0], LINES.plate[1] - 0.03, 0], { edge: 0.004 }), ...[-1, 1].map((s) => prism("z", [[-0.1, 0.55], [0.1, 0.53], [LINES.plate[0] + 0.03, LINES.plate[1] - 0.06], [LINES.plate[0] - 0.02, LINES.plate[1] - 0.06]], s * 0.1, s * 0.14, { edge: 0.004 }))),
    paint("steel", ...[-1, 1].map((s) => sweep(bend([[LINES.plate[0], LINES.plate[1], s * LINES.wide], [LINES.plate[0] + 0.055, LINES.plate[1], s * LINES.wide], [LINES.plate[0] + 0.055, LINES.plate[1], s * LINES.port], [LINES.plate[0] + 0.1, LINES.plate[1], s * LINES.port]], 0.035), 0.015, { n: 10 }))),
    ...[-1, 1].flatMap((s) => [...union([LINES.plate[0] - 0.01, LINES.plate[1], s * LINES.wide], [-1, 0, 0]), ...union([LINES.plate[0] + 0.09, LINES.plate[1], s * LINES.port], [1, 0, 0], 0.019)]),
    paint("steel", ...pin(ax, ay, 0.05, 0.2), ...pin(k.bucketFoot[0], k.bucketFoot[1], 0.048, 0.155), ...pin(k.arm, 0, 0.045, 0.27), ...pin(k.sidePin[0], k.sidePin[1], 0.042, 0.254)),
  );
  // Side links and the H-link that turn the rod's push into the bucket's curl.
  const bar = (long: number, r: number, z: number, thick: number) => prism("z", round([[-r, -r], [long + r, -r], [long + r, r], [-r, r]], r * 0.98), z - thick / 2, z + thick / 2, { edge: 0.004 });
  m.moving("side", paint("machine", ...[-1, 1].map((s) => cut(bar(k.links[0], 0.075, s * 0.215, 0.05), ...[0, k.links[0]].map((x) => bore("z", 0.043, -1, 1, [x, 0, 0]))))), paint("steel", ...pin(k.links[0], 0, 0.045, 0.255)));
  m.moving("link", paint("machine", ...[-1, 1].map((s) => cut(bar(k.links[1], 0.078, s * 0.13, 0.07), ...[0, k.links[1]].map((x) => bore("z", 0.045 + EASE, -1, 1, [x, 0, 0])))), block([0.14, 0.1, 0.28], [k.links[1] / 2, 0, 0])), paint("steel", ...pin(k.links[1], 0, 0.045, 0.268)));
  m.moving("bucket", ...bucket(k));
  for (const [name, bored, stem, i] of [["boom", 0.14, 0.1, 0], ["arm", 0.16, 0.11, 1], ["bucket", 0.14, 0.1, 2]] as const) {
    const c = cylinder(bored, stem, k.strokes[i]![0], PINS[name]);
    m.moving(`${name} barrel`, ...c.barrel);
    m.moving(`${name} rod`, ...c.rod);
  }
  m.marks.cab = [1.2 + BACK, 2.3, -1.6];
  // Its broad panels need corners enough for their shade to lie on.
  m.fine = (piece) => ({ house: 0.06, boom: 0.09, arm: 0.09 })[piece];
  m.moving("stick", ...stick());
  return m;
}
/** The bucket about its pin, +x to the points of its teeth and +y to its back, where the linkage takes hold. */
function bucket(k: Linkage): Parts {
  const w = k.width / 2;
  const T = k.tip;
  const outer = scoop(T);
  /** The bucket's back, moved in by `d`. */
  const within = (d: number): Outline => outer.map(([x, y], i) => {
    const [a, b] = [outer[Math.max(0, i - 1)]!, outer[Math.min(outer.length - 1, i + 1)]!];
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    return [x - ((b[1] - a[1]) / l) * d, y + ((b[0] - a[0]) / l) * d];
  });
  const band = (from: number, to: number, out: number, in_: number, z0: number, z1: number, edge = 0.002) => prism("z", [...within(-out).slice(from, to), ...within(in_).slice(from, to).reverse()], z0, z1, { edge });
  const last = outer.length;
  const cheek = (z: number) => prism("z", [...outer, [-0.03, 0.3], [0.02, -0.02], [0.3, -0.02], [T - 0.6, 0.1], [T - 0.36, 0.2]], z - 0.0175, z + 0.0175, { edge: 0.003 });
  // Teeth lie along the lip, their points at T; each is a wedge pinned on an adapter that grips the lip.
  const [lx, ly] = outer[0]!;
  const lean = (Math.atan2(-ly, T - lx) * 180) / Math.PI;
  const laid = (s: Solid) => s.rotate([0, 0, lean]).translate([T, 0, 0]);
  const tooth = (z: number) => [
    laid(prism("z", round([[-0.55, -0.045], [-0.3, -0.065], [-0.12, -0.036], [-0.12, 0.036], [-0.3, 0.065], [-0.52, 0.055]], 0.015), z - 0.056, z + 0.056, { edge: 0.008 })),
    laid(prism("z", round([[-0.18, -0.056], [0, -0.005], [0, 0.005], [-0.18, 0.056]], [0.01, 0.002, 0.002, 0.01]), z - 0.047, z + 0.047, { edge: 0.01 })),
    laid(rod("z", 0.016, z - 0.062, z + 0.062, { at: [-0.215, 0, 0], n: 12 })),
  ];
  const [ex, ey] = [k.links[2] * Math.cos(k.ear), k.links[2] * Math.sin(k.ear)];
  const ears = [-1, 1].map((s) => cut(prism("z", round([[-0.09, -0.1], [0.12, -0.11], [0.45, 0.05], [0.78, 0.5], [0.66, 0.93], [0.38, 0.86], [0.21, 0.72], [ex + 0.13, ey + 0.13], [ex - 0.05, ey + 0.12], [ex - 0.12, ey - 0.01], [-0.06, 0.25], [-0.13, 0.02]], [0.09, 0.1, 0.2, 0.2, 0.05, 0.3, 0.3, 0.08, 0.1, 0.1, 0.2, 0.1]), s * 0.205, s * 0.255, { edge: 0.004 }), bore("z", 0.046, -1, 1), bore("z", 0.046, -1, 1, [ex, ey, 0])));
  return [
    paint("machine", ...ears, prism("z", round([[0.06, 0.6], [0.38, 0.84], [0.36, 0.9], [0.02, 0.655]], 0.01), -0.21, 0.21, { edge: 0.004 })),
    paint("weathered", band(0, last, 0, 0.03, -w, w, 0), cheek(-w), cheek(w), ...[-0.45, -0.15, 0.15, 0.45].map((z) => band(8, 34, 0.02, 0, z - 0.045, z + 0.045))),
    paint(
      "steel",
      band(0, 9, 0.012, 0.045, -w - 0.02, w + 0.02),
      ...[-0.6, -0.36, -0.12, 0.12, 0.36, 0.6].map((q) => q * (w / 0.66)).flatMap(tooth),
      // Cutters bolted to the front of each side plate.
      ...[-1, 1].map((s) => prism("z", round([[T - 0.72, 0.06], [T - 0.42, 0.13], [T - 0.3, 0.24], [T - 0.42, 0.42], [T - 0.74, 0.24]], 0.03), s * (w + 0.017), s * (w + 0.045), { edge: 0.004 })),
    ),
    paint("zinc", ...[-1, 1].flatMap((s) => [[T - 0.63, 0.17], [T - 0.5, 0.24]].map(([x, y]) => rod("z", 0.022, s * (w + 0.04), s * (w + 0.062), { n: 6, at: [x!, y!, 0] })))),
  ];
}

/* ---------- The house ---------- */

/** Mirrors parts made on the driver's right to the left as well. */
const both = (parts: Parts): Parts => [...parts, ...parts.map((p) => p.mirror([0, 0, 1]))];

/** A sheet-metal door in a wall facing +z at `z`: a pressed field, a bank of louvres, two hinges on its rear edge and a paddle latch. */
function door(x0: number, x1: number, y0: number, y1: number, z: number, louvres = 0): Parts {
  const [mid, middle, long, tall] = [(x0 + x1) / 2, (y0 + y1) / 2, x1 - x0, y1 - y0];
  const slats = Array.from({ length: louvres }, (_, i) => y1 - 0.13 - i * 0.062);
  const wide = long - 0.2;
  return [
    paint("black", block([long + 0.014, tall + 0.014, 0.01], [mid, middle, z], { edge: 0, round: 0.045, up: "z" })),
    paint(
      "machine",
      block([long, tall, 0.02], [mid, middle, z + 0.008], { edge: 0.005, round: 0.04, up: "z" }),
      ...(louvres ? [] : [block([long - 0.13, tall - 0.15, 0.012], [mid, middle, z + 0.02], { edge: 0.005, round: 0.035, up: "z" })]),
      ...slats.map((y) => prism("x", [[z + 0.016, y - 0.036], [z + 0.044, y - 0.036], [z + 0.016, y]], mid - wide / 2, mid + wide / 2, { edge: 0.002 })),
    ),
    paint("black", ...slats.map((y) => block([wide - 0.02, 0.01, 0.014], [mid, y - 0.041, z + 0.021], { edge: 0 }))),
    paint(
      "zinc",
      ...[y0 + 0.14, y1 - 0.14].flatMap((y) => [rod("y", 0.011, y - 0.045, y + 0.045, { at: [x0 - 0.003, 0, z + 0.024] }), block([0.07, 0.06, 0.005], [x0 + 0.038, y, z + 0.02], { edge: 0.001 })]),
      block([0.05, 0.12, 0.01], [x1 - 0.055, middle - 0.02, z + 0.022], { edge: 0.004, round: 0.012, up: "z" }),
      block([0.03, 0.07, 0.014], [x1 - 0.055, middle - 0.012, z + 0.03], { edge: 0.004 }),
    ),
  ];
}
/** A grab rail bent from tube between two feet, each bolted down through a small plate; `up` is the way it stands. */
function grab(points: Vec3[], r = 0.017, colour: "machine" | "skid" = "machine"): Parts {
  const [a, b] = [points[0]!, points[points.length - 1]!];
  return [
    paint(colour, sweep(bend(points, 0.07), r, { n: 12 }), ...[a, b].map((p) => block([0.09, 0.01, 0.07], [p[0], p[1] + 0.004, p[2]], { edge: 0.002, round: 0.012 }))),
    paint("zinc", ...[a, b].flatMap((p) => [-0.032, 0.032].map((d) => nut(0.01).translate([p[0] + d, p[1] + 0.009, p[2]])))),
  ];
}
/** A tread to stand on: a rubber mat with rows of raised studs. */
function tread(w: number, d: number, [x, y, z]: Vec3): Parts {
  const [n, m] = [Math.max(2, Math.floor(w / 0.075)), Math.max(2, Math.floor(d / 0.075))];
  return [paint("rubber", block([w, 0.006, d], [x, y + 0.003, z], { edge: 0.001, round: 0.02 }), ...Array.from({ length: n * m }, (_, i) => rod("y", 0.014, 0.004, 0.0095, { n: 8, edge: 0.0015, at: [x + ((i % n) - (n - 1) / 2) * 0.075, y, z + (Math.floor(i / n) - (m - 1) / 2) * 0.075] })))];
}
/** A screwed hose end: a hexagon on the fitting and the crimped sleeve over the hose, pointing along `to`. */
export const union = (at: Vec3, to: Vec3, r = 0.022): Parts => [paint("zinc", face(fuse(rod("y", r * 1.15, -0.035, 0, { n: 6, edge: 0.002 }), rod("y", r, 0, 0.06, { edge: 0.003 })), at, to))];

/** Engine room: walls with their doors, the hood over the engine, stack, pre-cleaner, and the walkway with its rails. */
function engineRoom(): Parts {
  const [x0, x1, top, wall] = [-2.81, -0.74, 2.4, 1.47];
  // The hood stands 0.72 m over the walkway, whose own height is `top`.
  const [crown, side] = [top + 0.72, 1.3];
  const at: Vec3 = [-1.8, 0, 0.7];
  const slots = [-0.82, -0.34, 0.34].flatMap((z) => Array.from({ length: z > 0 ? 6 : 13 }, (_, i): [number, number] => [-2.56 + i * 0.066, z]));
  return [
    paint("machine", prism("x", round([[-wall, 1.3], [wall, 1.3], [wall, top], [-wall, top]], [0, 0, 0.07, 0.07]), x0, x1, { edge: 0.014 })),
    ...door(-2.75, -2.12, 1.36, 2.3, wall, 12),
    ...door(-2.08, -1.45, 1.36, 2.3, wall),
    ...door(-1.41, -0.8, 1.36, 2.3, wall),
    ...[...door(-2.75, -2.12, 1.36, 2.3, wall, 12), ...door(-2.08, -1.45, 1.36, 2.3, wall, 12), ...door(-1.41, -0.8, 1.36, 2.3, wall, 4)].map((p) => p.mirror([0, 0, 1])),
    ...both(door(-2.62, -1.6, top + 0.07, top + 0.43, side, 4)),
    // The hood lifts on hinges at its rear edge; louvres over the engine let its heat out.
    paint("black", block([1.25, 0.03, side * 2 - 0.02], [-2.115, top + 0.012, 0], { edge: 0, round: 0.05 })),
    paint("machine", prism("x", round([[-side, top + 0.022], [side, top + 0.022], [side, top + 0.48], [side - 0.24, crown], [-side + 0.24, crown], [-side, top + 0.48]], [0, 0, 0.07, 0.08, 0.08, 0.07]), -2.75, -1.48, { edge: 0.02 }), ...slots.map(([x, z]) => prism("z", [[x, crown - 0.002], [x + 0.036, crown - 0.002], [x, crown + 0.022]], z - 0.22, z + 0.22, { edge: 0.002 }))),
    paint("black", ...slots.map(([x, z]) => block([0.01, 0.014, 0.5], [x + 0.041, crown - 0.003, z], { edge: 0 }))),
    paint("zinc", ...[-0.8, 0.8].flatMap((z) => [rod("z", 0.013, z - 0.06, z + 0.06, { at: [-2.756, top + 0.05, 0] }), block([0.02, 0.07, 0.05], [-1.472, top + 0.06, z], { edge: 0.004 })]), sweep(bend([[-1.485, top + 0.3, -0.24], [-1.42, top + 0.3, -0.24], [-1.42, top + 0.3, 0.24], [-1.485, top + 0.3, 0.24]], 0.04), 0.011, { n: 10 })),
    // The stack rises through the hood in a slotted guard, its mouth cut back so that rain runs off.
    paint("black", rod("y", 0.062, crown - 0.02, crown + 0.46, { at }), rod("y", 0.12, crown - 0.008, crown + 0.015, { at }), cut(rod("y", 0.1, crown + 0.01, crown + 0.32, { inner: 0.094, at }), ...Array.from({ length: 2 }, (_, i) => Array.from({ length: 10 }, (_, k) => block([0.34, 0.085, 0.016], [0.1, crown + 0.1 + i * 0.125, 0], { edge: 0 }).rotate([0, k * 36 + (i % 2) * 18, 0]).translate(at)).flat()))),
    paint("chrome", cut(sweep(bend([[at[0], crown + 0.44, at[2]], [at[0], crown + 0.57, at[2]], [at[0] - 0.15, crown + 0.68, at[2]]], 0.09), 0.065), sweep(bend([[at[0], crown + 0.43, at[2]], [at[0], crown + 0.57, at[2]], [at[0] - 0.17, crown + 0.695, at[2]]], 0.09), 0.058))),
    // Air for the engine is spun clear of dust in the pre-cleaner's bowl.
    paint("skid", turn("y", round([[0, crown - 0.01], [0.075, crown - 0.01], [0.075, crown + 0.12], [0.15, crown + 0.15], [0.15, crown + 0.29], [0.12, crown + 0.35], [0, crown + 0.36]], 0.01)).translate([-1.8, 0, -0.7])),
    paint("zinc", cut(rod("y", 0.084, crown + 0.04, crown + 0.058, { at: [-1.8, 0, -0.7] }), rod("y", 0.076, crown - 1, crown + 1, { at: [-1.8, 0, -0.7], edge: 0 })), nut(0.016).translate([-1.8, crown + 0.358, -0.7])),
    ...tread(0.56, 2.56, [-1.12, top, 0]),
    ...both([
      ...grab([[-1.4, top, 1.39], [-1.4, top + 0.83, 1.39], [-0.83, top + 0.83, 1.39], [-0.83, top, 1.39]], 0.019),
      paint("machine", sweep([[-1.4, top + 0.42, 1.39], [-0.83, top + 0.42, 1.39]], 0.015, { n: 10 })),
    ]),
  ];
}

/** Oil and fuel on the driver's right, the toolbox that is also the step up, and the locker behind the cab. */
function tanks(): Parts {
  const [in_, out] = [0.59, 1.475];
  const [mid, wide] = [(in_ + out) / 2, out - in_];
  const vessel = (x0: number, x1: number, top: number) => prism("y", pane(x1 - x0, wide, 0.075, [(x0 + x1) / 2, mid]), 1.3, top, { edge: 0.014 });
  /** A sight glass between two fittings on a tank's side. */
  const sight = (x: number, y0: number, y1: number): Parts => [paint("pane", rod("y", 0.011, y0, y1, { at: [x, 0, out + 0.026] })), paint("zinc", ...[y0, y1].flatMap((y) => [rod("y", 0.016, y - 0.02, y + 0.02, { at: [x, 0, out + 0.026], n: 6 }), rod("z", 0.011, out - 0.01, out + 0.026, { at: [x, y, 0] })]), ...[-0.02, 0.02].map((d) => rod("y", 0.003, y0, y1, { at: [x + d, 0, out + 0.03], n: 8 })))];
  const cover = (x: number, y: number, z: number, r: number): Parts => [paint("machine", rod("y", r, y - 0.004, y + 0.02, { at: [x, 0, z], edge: 0.004 })), paint("zinc", ...ring(0.012, 6, r * 0.78, "y", [x, y + 0.02, z], 1))];
  return [
    // Hydraulic oil: return filter and strainer under bolted covers, and a breather.
    paint("machine", vessel(-0.71, -0.05, 2.26)),
    ...cover(-0.52, 2.26, mid - 0.2, 0.12),
    ...cover(-0.22, 2.26, mid - 0.2, 0.12),
    paint("black", turn("y", round([[0, 2.25], [0.035, 2.25], [0.035, 2.3], [0.06, 2.31], [0.06, 2.37], [0, 2.38]], 0.004)).translate([-0.37, 0, mid + 0.22])),
    ...sight(-0.16, 1.72, 2.02),
    // Diesel: filler with its cap and hasp, and a drain cock at the bottom.
    paint("machine", vessel(-0.02, 0.8, 2.08)),
    paint("zinc", rod("y", 0.075, 2.07, 2.125, { at: [0.2, 0, mid + 0.18] }), block([0.05, 0.03, 0.02], [0.2, 2.14, mid + 0.27], { edge: 0.004 })),
    paint("black", turn("y", round([[0, 2.12], [0.085, 2.12], [0.085, 2.165], [0.07, 2.18], [0, 2.18]], 0.004)).translate([0.2, 0, mid + 0.18]), ...Array.from({ length: 12 }, (_, i) => block([0.012, 0.04, 0.02], [0.084, 2.144, 0], { edge: 0.002 }).rotate([0, i * 30, 0]).translate([0.2, 0, mid + 0.18]))),
    ...sight(0.66, 1.44, 1.9),
    ...tread(0.36, 0.6, [0.56, 2.08, mid]),
    // Toolbox: a lid that overhangs, and its catch.
    paint("machine", vessel(0.83, 1.37, 1.7), prism("y", pane(0.56, wide + 0.02, 0.07, [1.1, mid]), 1.712, 1.745, { edge: 0.006 })),
    paint("black", prism("y", pane(0.525, wide - 0.012, 0.07, [1.1, mid]), 1.69, 1.713, { edge: 0 })),
    ...tread(0.4, 0.68, [1.1, 1.745, mid]),
    paint("zinc", block([0.012, 0.1, 0.05], [1.38, 1.69, mid], { edge: 0.003 }), rod("z", 0.01, mid - 0.03, mid + 0.03, { at: [1.392, 1.66, 0] })),
    ...lamp([1.445, 1.52, mid + 0.24], [1, -0.12, 0], 0.066),
    // The rail from the step to the tank's top, with a middle bar.
    ...grab([[1.3, 1.745, 1.41], [1.3, 2.72, 1.41], [0.12, 2.72, 1.41], [0.12, 2.08, 1.41]], 0.019),
    paint("machine", sweep([[1.3, 2.3, 1.41], [0.12, 2.4, 1.41]], 0.015, { n: 10 }), rod("y", 0.017, 2.08, 2.72, { at: [0.76, 0, 1.41] })),
    // The narrow panel between the engine room and the cab, with a rail to climb round by.
    paint("machine", prism("y", pane(0.235, 0.9, 0.05, [-0.61, -1.02]), 1.3, 2.4, { edge: 0.012 })),
    paint("black", sweep(bend([[-0.61, 1.62, -1.465], [-0.61, 1.62, -1.53], [-0.61, 2.2, -1.53], [-0.61, 2.2, -1.465]], 0.04), 0.013, { n: 10 })),
  ];
}

/** Behind the boom's foot: the valve block that feeds every cylinder, the swing motor on its gearbox, and the swivel that passes oil to the tracks. */
function works(): Parts {
  const spools = Array.from({ length: 7 }, (_, i) => -0.255 + i * 0.085);
  const deep = [
    paint("iron", block([0.3, 0.27, 0.66], [-0.36, 1.46, 0], { edge: 0.012 }), ...spools.flatMap((z) => [1.4, 1.52].map((y) => rod("x", 0.03, -0.57, -0.15, { at: [0, y, z], edge: 0.004 })))),
    paint("zinc", ...spools.flatMap((z) => [1.4, 1.52].flatMap((y) => [-0.572, -0.148].map((x) => rod("x", 0.017, x - 0.012, x + 0.012, { n: 6, at: [0, y, z], edge: 0.001 }))))),
    // The pumps' two big hoses come forward from the engine room.
    paint("rubber", ...[0.12, 0.2].map((d) => sweep(bend([[-0.8, 1.5 + d, 0.42], [-0.62, 1.5 + d, 0.42], [-0.45, 1.36 + d, 0.42], [-0.36, 1.3 + d, 0.3]], 0.09), 0.026, { n: 12 }))),
    paint("skid", turn("y", round([[0, 1.28], [0.205, 1.28], [0.205, 1.335], [0.165, 1.36], [0.165, 1.58], [0.12, 1.63], [0.12, 1.74], [0.095, 1.79], [0, 1.79]], [0, 0, 0.006, 0.01, 0.012, 0.012, 0.01, 0.02, 0])).translate([0.3, 0, 0]), block([0.12, 0.11, 0.17], [0.19, 1.7, 0], { edge: 0.01 }), rod("y", 0.072, 1.28, 1.44)),
    paint("zinc", ...ring(0.018, 12, 0.185, "y", [0.3, 1.335, 0], 1), ...[-1, 1].map((s) => rod("z", 0.02, s * 0.06, s * 0.1, { n: 6, at: [0, 1.38, 0] }))),
  ];
  return [
    ...shift(deep, [0, -0.1, 0]),
    ...LINES.boom.flatMap((z) => union([LINES.valve[0], LINES.valve[1], z], [0, 1, 0])),
    // Each boom cylinder's two hoses leave the deck side by side.
    paint("skid", ...[-1, 1].map((s) => block([0.08, 0.22, 0.13], [LINES.deck[0] - 0.07, 1.29, s * 0.41], { edge: 0.008 }))),
    ...[-1, 1].flatMap((s) => LINES.ram.flatMap((z) => union([LINES.deck[0], LINES.deck[1], s * z], [1, 0, 0]))),
  ];
}

/** How far back the cab stands from the place it is drawn in below. */
const BACK = -0.47;
/** The cab: pressed posts and sills with glass all round; a door on the left, wiper, hatch, lamps and beacon. */
function cab(): Parts {
  const c = { x0: 0.0, x1: 1.78, y0: 1.3, y1: 3.12, z0: -1.52, z1: -0.555 };
  const within = (d: number) => (p: Vec3) => meet(0.11, p[0] - c.x0 - d, c.x1 - d - p[0] - 0.28 * Math.max(0, p[1] - 2.35) ** 1.6, p[1] - c.y0 - d, c.y1 - d - p[1], p[2] - c.z0 - d, c.z1 - d - p[2]);
  const bounds = { min: [c.x0 - 0.05, c.y0 - 0.05, c.z0 - 0.05] as Vec3, max: [c.x1 + 0.05, c.y1 + 0.05, c.z1 + 0.05] as Vec3 };
  const [shell, pressed, behind, hollow] = [0, 0.014, 0.022, 0.045].map((d) => cast(within(d), bounds, 0.032)) as [Solid, Solid, Solid, Solid];
  const windows = [
    prism("z", round([[0.15, 1.95], [0.85, 1.95], [0.85, 2.95], [0.15, 2.95]], 0.08), -1.7, -1.3, { edge: 0 }),
    prism("z", round([[0.96, 1.62], [1.56, 1.62], [1.6, 2.3], [1.42, 2.95], [0.96, 2.95]], 0.08), -1.7, -1.3, { edge: 0 }),
    prism("z", round([[0.14, 1.95], [1.55, 1.8], [1.6, 2.3], [1.42, 2.95], [0.14, 2.95]], 0.08), -0.8, -0.4, { edge: 0 }),
    prism("x", round([[-1.43, 1.86], [-0.64, 1.86], [-0.64, 2.97], [-1.43, 2.97]], 0.07), 1.2, 1.9, { edge: 0 }),
    prism("x", round([[-1.43, 1.44], [-0.64, 1.44], [-0.64, 1.81], [-1.43, 1.81]], 0.06), 1.2, 1.9, { edge: 0 }),
    prism("x", round([[-1.39, 2.1], [-0.68, 2.1], [-0.68, 2.94], [-1.39, 2.94]], 0.07), -0.2, 0.2, { edge: 0 }),
  ];
  const leaf = (d: number) => round([[0.075 + d, 1.38 + d], [0.915 - d, 1.38 + d], [0.915 - d, 3.03 - d], [0.075 + d, 3.03 - d]], 0.1 - d);
  const seam = prism("z", leaf(0), -1.56, -1.508, { edge: 0, holes: [leaf(0.008)] });
  const [, sy, sz] = DRIVER.excavator.at;
  const sx = DRIVER.excavator.at[0] - BACK;
  const screen: [Vec3, Vec3] = [[1.4, 2.12, -0.68], [-0.9, 0.3, -0.35]];
  // The front glass leans with its posts, so the wiper lies along it.
  const glass = (y: number) => c.x1 - 0.012 - 0.28 * Math.max(0, y - 2.35) ** 1.6;
  return [
    cut(paint("machine", shell), paint("machine", ...windows), paint("black", hollow, seam)),
    ...windows.map((o) => Manifold.intersection(paint("pane", cut(pressed, behind)), paint("pane", o))),
    // The door's hinges, lever and lower pressing, and a rail to climb in by.
    paint("machine", block([0.66, 0.4, 0.012], [0.495, 1.65, -1.522], { edge: 0.005, round: 0.04, up: "z" })),
    paint("zinc", ...[1.6, 2.7].map((y) => rod("y", 0.013, y - 0.05, y + 0.05, { at: [0.068, 0, -1.53] }))),
    paint("black", block([0.15, 0.045, 0.02], [0.8, 1.9, -1.528], { edge: 0.006, round: 0.012, up: "z" }), sweep(bend([[0.935, 1.7, -1.515], [0.935, 1.7, -1.58], [0.935, 2.66, -1.58], [0.935, 2.66, -1.515]], 0.04), 0.013, { n: 10 })),
    // Drip rail, roof hatch, two lamps, and the amber beacon.
    paint("machine", ...[-1, 1].map((s) => block([1.2, 0.014, 0.02], [0.66, 3.055, (c.z0 + c.z1) / 2 + s * 0.486], { edge: 0.003 })), block([0.62, 0.035, 0.56], [0.7, 3.128, sz], { edge: 0.01, round: 0.07 })),
    ...lamp([1.52, 3.12, -1.34], [1, -0.2, 0], 0.056),
    ...lamp([1.52, 3.12, -0.74], [1, -0.2, 0], 0.056),
    paint("black", rod("y", 0.058, 3.1, 3.155, { at: [0.16, 0, -1.3] }), rod("y", 0.003, 3.1, 3.72, { at: [0.12, 0, -0.68], n: 8 })),
    paint("amber", turn("y", round([[0, 3.15], [0.05, 3.15], [0.046, 3.25], [0.03, 3.268], [0, 3.27]], 0.006)).translate([0.16, 0, -1.3])),
    // The wiper, on its motor under the front glass.
    paint("black", rod("x", 0.028, 1.75, 1.8, { at: [0, 1.835, -0.74] }), sweep([[1.795, 1.835, -0.74], [glass(2.15) + 0.02, 2.15, -0.83], [glass(2.45) + 0.02, 2.45, -0.93]], 0.007, { n: 8 }), sweep([[glass(2.1) + 0.012, 2.1, -0.9], [glass(2.45) + 0.012, 2.45, -0.93], [glass(2.8) + 0.012, 2.8, -0.96]], 0.006, { n: 6 })),
    // Travel pedals with their levers, and the screen on the front right post.
    paint("rubber", block([1.5, 0.012, 0.84], [0.88, 1.352, sz], { round: 0.05 })),
    ...[-0.1, 0.1].flatMap((d) => [...pedal([1.33, 1.46, sz + d], [-0.62, 0.78, 0], [1.5, 1.36, sz + d]), paint("black", sweep(bend([[1.36, 1.42, sz + d], [1.3, 1.95, sz + d], [1.18, 2.02, sz + d]], 0.08), 0.011, { n: 10 }), sweep([[1.23, 1.99, sz + d], [1.16, 2.03, sz + d]], 0.02, { n: 12 }))]),
    paint("skid", rod("y", 0.018, 1.75, 2.06, { at: [1.42, 0, -0.66] })),
    paint("black", face(block([0.24, 0.035, 0.17], [0, 0, 0], { edge: 0.008, round: 0.014 }), ...screen)),
    paint("glass", face(block([0.21, 0.003, 0.135], [0, 0.0185, 0], { edge: 0 }), ...screen)),
    ...shift(seat(DRIVER.excavator.floor - sy), [sx, sy, sz]),
  ];
}

/** A mirror on a bent arm, its glass facing the driver. */
const mirror = (from: Vec3, elbow: Vec3, at: Vec3): Parts => [
  paint("black", sweep(bend([from, elbow, [at[0], at[1] + 0.12, at[2]]], 0.06), 0.012, { n: 8 }), block([0.045, 0.34, 0.2], at, { edge: 0.012, round: 0.03, up: "x" })),
  paint("polished", block([0.004, 0.31, 0.175], [at[0] - 0.0235, at[1], at[2]], { edge: 0.001, round: 0.022, up: "x" })),
];

/** Everything that swings: about the swing axis, its floor over the ring. */
function house(k: Linkage): Parts {
  const [bx, by] = k.boomFoot;
  const [cx, cy] = k.cylinderFoot;
  // Counterweight: a casting curved about the swing axis so that its tail sweeps one circle.
  const casting = (d: number) => cast((p) => meet(0.09, 3.4 + d - Math.hypot(p[0], p[2] * 0.72), -2.83 - p[0], p[1] - 1.185 + d, 2.4 + d - p[1] - 0.12 * Math.max(0, -p[0] - 2.8), 1.56 + d - Math.abs(p[2])), { min: [-3.5, 1.1, -1.65], max: [-2.75, 2.5, 1.65] }, 0.04);
  // The deck is a tenth lower between the towers, and stops short in front where the boom's cylinders swing down.
  const deck = [
    prism("y", round([[-2.85, -1.5], [1.0, -1.5], [1.0, 1.5], [-2.85, 1.5]], 0.05), 1.12, 1.2, { edge: 0.008 }),
    prism("y", round([[-2.85, -1.5], [-0.72, -1.5], [-0.72, 1.5], [-2.85, 1.5]], 0.05), 1.12, 1.3, { edge: 0.008 }),
    ...[[-1.5, -0.56, 1.33], [0.56, 1.5, 1.42]].map(([a, b, x]) => prism("y", round([[-0.8, a!], [x!, a!], [x!, b!], [-0.8, b!]], 0.05), 1.12, 1.3, { edge: 0.008 })),
  ];
  // Two plates carry the boom's foot. Each boom cylinder stands between two lugs of its own, clear of them.
  const tower = [-1, 1].map((s) => cut(fuse(prism("z", round([[-0.72, 1.16], [0.56, 1.16], [0.47, 1.56], [bx + 0.25, by - 0.08], [bx + 0.18, by + 0.19], [bx - 0.18, by + 0.19], [bx - 0.42, by - 0.24], [-0.66, 1.5]], [0, 0, 0.2, 0.3, 0.14, 0.14, 0.4, 0.2]), s * 0.44, s * 0.49), rod("z", 0.13, s * 0.43, s * 0.51, { at: [bx, by, 0], edge: 0.006 })), bore("z", 0.055, -1, 1, [bx, by, 0])));
  const lugs = [-1, 1].flatMap((s) => [[0.285, 0.32], [0.5, 0.535]].map(([a, b]) => cut(prism("z", round([[cx - 0.32, 1.16], [cx + 0.13, 1.16], [cx + 0.13, cy], [cx + 0.09, cy + 0.12], [cx - 0.09, cy + 0.12], [cx - 0.17, cy - 0.04]], [0, 0, 0.1, 0.08, 0.08, 0.14]), s * a!, s * b!, { edge: 0.005 }), bore("z", 0.055, -1, 1, [cx, cy, 0]))));
  const keeper = (x: number, y: number, z: number, s: 1 | -1): Parts => [paint("steel", rod("z", 0.085, z, z + s * 0.012, { at: [x, y, 0], edge: 0.003 })), paint("zinc", ...ring(0.014, 3, 0.055, "z", [x, y, z + s * 0.012], s))];
  const tape = casting(0.0015);
  return [
    paint("skid", ...deck, rod("y", 0.74, 1.09, 1.14, { edge: 0 }), casting(0)),
    paint("machine", ...tower, ...lugs, block([0.05, 0.42, 0.88], [-0.665, 1.49, 0], { edge: 0.008 })),
    paint("steel", rod("z", 0.052, -0.51, 0.51, { at: [bx, by, 0] }), ...[-1, 1].map((s) => rod("z", 0.052, s * 0.285, s * 0.54, { at: [cx, cy, 0] }))),
    ...([-1, 1] as const).flatMap((s) => [...keeper(bx, by, s * 0.51, s)]),
    ...engineRoom(),
    ...tanks(),
    ...works(),
    ...shift(cab(), [BACK, 0, 0]),
    // Red and white tape across the tail, two eyes to lift the weight by, and the camera that watches behind.
    ...(["red", "white"] as const).map((colour, c) => Manifold.intersection(paint(colour, tape), paint(colour, ...Array.from({ length: 7 }, (_, i) => block([0.9, 0.05, 0.15], [-3.3, 1.52, -0.975 + (i * 2 + c) * 0.15], { edge: 0 }))))),
    paint("steel", ...[-0.6, 0.6].map((z) => sweep(bend([[-3.02, 2.33, z - 0.08], [-3.02, 2.49, z - 0.08], [-3.02, 2.49, z + 0.08], [-3.02, 2.33, z + 0.08]], 0.05), 0.018, { n: 10 }))),
    paint("black", block([0.09, 0.07, 0.1], [-3.12, 2.39, 0], { edge: 0.01, round: 0.02 }), rod("x", 0.02, -3.175, -3.15, { at: [0, 2.39, 0] })),
    ...mirror([1.6 + BACK, 2.72, -1.49], [1.84 + BACK, 2.8, -1.64], [1.88 + BACK, 2.42, -1.7]),
    ...mirror([1.3, 2.4, 1.41], [1.49, 2.5, 1.58], [1.51, 2.24, 1.62]),
  ];
}

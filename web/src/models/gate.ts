/**
 * What stands round the meters at a town's gate: the analyzer building that samples the gas, the cabinet that reports the
 * meters by radio, and the posts that mark the buried line. Metres, y up, ground at 0.
 *
 * Sizes: analyzer shelter 3.0 x 6.0 x 2.8 m, wall-mount air conditioner of 2 tons, carrier gas in size K cylinders (230 mm
 * across, 1.4 m tall), 80 W solar panel at the latitude's tilt, six-element 900 MHz yagi, flat marker post of 100 mm by
 * 1.2 m (49 CFR 192.707 asks for the marker). Fittings are estimates of the usual kind.
 */
import { door, opened, sheet, shift, spin, type Parts } from "./kit";
import { bars, bend, block, fuse, Model, paint, pane, prism, rod, round, sweep, turn, type Vec3 } from "./shop";

export function gateYard(): Model {
  const m = new Model("gate-yard", 0.35);
  const [W, L, H, F] = [3.0, 6.0, 2.8, 0.2];
  const wall = (w: number, holes: [number, number, number, number][] = []) => opened(sheet(w, H), holes);
  const faces = [
    { ...wall(L, [[-1.9, 0, 1.01, 2.18], [1.0, 1.1, 1.2, 0.9]]), a: 90, p: [W / 2, F, 0] as Vec3 },
    { ...wall(L), a: -90, p: [-W / 2, F, 0] as Vec3 }, { ...wall(W), a: 0, p: [0, F, L / 2] as Vec3 }, { ...wall(W), a: 180, p: [0, F, -L / 2] as Vec3 },
  ].map((s) => ({ wall: s.wall.rotate([0, s.a, 0]).translate(s.p), trim: s.trim.rotate([0, s.a, 0]).translate(s.p) }));
  const roof = prism("z", [[-W / 2 - 0.15, F + H], [-W / 2 - 0.15, F + H + 0.07], [W / 2 + 0.15, F + H + 0.24], [W / 2 + 0.15, F + H + 0.17]], -L / 2 - 0.15, L / 2 + 0.15, { edge: 0.004 });
  const pitch = Math.atan2(0.17, W + 0.3);
  const ribs = Array.from({ length: 21 }, (_, i) => block([(W + 0.28) / Math.cos(pitch), 0.032, 0.018], [0, 0, 0], { edge: 0.003 }).rotate([0, 0, (pitch * 180) / Math.PI]).translate([0, F + H + 0.165, -3.1 + i * 0.31]));
  const under = [prism("z", [[-W / 2, F + H], [W / 2, F + H], [W / 2, F + H + 0.17]], -L / 2, L / 2, { edge: 0 })];
  // The air conditioner on the end wall, grilles and all, and an explosion-proof fan beside the door.
  const cooler: Parts = [
    paint("frame", block([0.95, 1.75, 0.5], [-0.4, F + 1.2, L / 2 + 0.25], { edge: 0.012 })), paint("grate", ...Array.from({ length: 12 }, (_, i) => block([0.8, 0.012, 0.03], [-0.4, F + 0.5 + i * 0.045, L / 2 + 0.51], { edge: 0 }))), paint("black", rod("z", 0.29, L / 2 + 0.49, L / 2 + 0.505, { at: [-0.4, F + 1.55, 0] })),
    paint("galvanized", ...[0.1, 0.17, 0.24].map((r) => turn("z", [[r, L / 2 + 0.507], [r + 0.006, L / 2 + 0.507], [r + 0.006, L / 2 + 0.514], [r, L / 2 + 0.514]]).translate([-0.4, F + 1.55, 0]))),
  ];
  const hood = paint("galvanized", prism("z", [[W / 2, F + 2.5], [W / 2 + 0.36, F + 2.25], [W / 2 + 0.36, F + 1.95], [W / 2, F + 1.95]], -2.65, -2.15, { edge: 0.003 }));
  const lamp: Parts = [paint("skid", rod("y", 0.07, F + 2.5, F + 2.62, { at: [W / 2 + 0.16, 0, 1.9] }), rod("x", 0.018, W / 2, W / 2 + 0.16, { at: [0, F + 2.6, 1.9] })), paint("lamp", rod("y", 0.055, F + 2.42, F + 2.5, { at: [W / 2 + 0.16, 0, 1.9], edge: 0.02 }))];
  // Carrier and calibration gas along the back wall under a rail, each with its regulator; vents carry over the roof.
  const bottles: Parts = Array.from({ length: 5 }, (_, i): Parts => {
    const z = -2.2 + i * 0.36;
    return [
      paint((["white", "yellow", "yellow", "enamel", "red"] as const)[i]!, turn("y", [[0, F - 0.02], [0.112, F - 0.02], [0.115, F], [0.115, F + 1.22], [0.085, F + 1.34], [0.035, F + 1.4], [0, F + 1.4]]).translate([-W / 2 - 0.19, 0, z])),
      paint("bronze", rod("y", 0.022, F + 1.38, F + 1.5, { at: [-W / 2 - 0.19, 0, z] }), rod("z", 0.03, z + 0.03, z + 0.12, { at: [-W / 2 - 0.19, F + 1.46, 0] })), paint("chrome", rod("x", 0.028, -W / 2 - 0.3, -W / 2 - 0.27, { at: [0, F + 1.48, z + 0.08] })),
      paint("steel", sweep(bend([[-W / 2 - 0.19, F + 1.47, z + 0.12], [-W / 2 - 0.12, F + 1.7, z + 0.12], [-W / 2 - 0.03, F + 1.75, z + 0.12]], 0.05), 0.004, { n: 6 })),
    ];
  }).flat();
  const rack = [paint("galvanized", ...[0.5, 1.05].map((y) => block([0.03, 0.06, 2.0], [-W / 2 - 0.33, F + y, -1.48])), ...[-2.45, -0.51].flatMap((z) => [0.5, 1.05].map((y) => block([0.32, 0.05, 0.03], [-W / 2 - 0.17, F + y, z])))), paint("steel", ...[0.6, 0.85, 1.1].map((z) => sweep(bend([[-W / 2 - 0.03, F + 2.0, z], [-W / 2 - 0.12, F + 2.0, z], [-W / 2 - 0.12, F + H + 1.0, z], [-W / 2 + 0.06, F + H + 1.1, z]], 0.06), 0.0095, { n: 8 })))];
  m.still(
    "building", paint("siding", ...faces.map((s) => s.wall), ...under), paint("trim", ...faces.map((s) => s.trim), ...[-1, 1].flatMap((a) => [-1, 1].map((b) => block([0.09, H, 0.09], [(a * W) / 2, F + H / 2, (b * L) / 2], { edge: 0.002 })))), paint("roofing", roof, ...ribs),
    ...shift(spin(door(), 90), [W / 2, F, 1.9]), paint("glass", block([0.02, 0.88, 1.18], [W / 2 - 0.02, F + 1.55, -1.0], { edge: 0 })), paint("concrete", block([W + 1.4, 0.4, L + 1.0], [0.25, F - 0.2 - 0.005, 0], { edge: 0.02 })), ...cooler, hood, ...lamp, ...bottles, ...rack,
    paint("yellow", block([0.004, 0.28, 0.38], [W / 2 + 0.006, F + 1.75, 0.85])), paint("red", block([0.004, 0.1, 0.38], [W / 2 + 0.008, F + 1.84, 0.85])),
  );

  // The cabinet that polls the meters: a panel facing south over it, batteries in it, an antenna on top.
  const mastTop = 4.6;
  const panel = fuse(block([1.0, 0.035, 0.68], [0, 0, 0], { edge: 0.004 }));
  const cells = Array.from({ length: 36 }, (_, i) => block([0.104, 0.004, 0.156], [-0.44 + (i % 9) * 0.11, 0.019, -0.245 + Math.floor(i / 9) * 0.163], { edge: 0 }));
  const tilt = (p: ReturnType<typeof block>) => p.rotate([52, 0, 0]).translate([0, 3.3, 0.24]);
  const yagi = [rod("x", 0.012, -0.1, 0.95, { at: [0, mastTop - 0.15, 0] }), ...[0.0, 0.16, 0.32, 0.5, 0.7, 0.9].map((x, i) => rod("z", 0.005, -0.085 + i * 0.004, 0.085 - i * 0.004, { at: [x, mastTop - 0.15, 0], edge: 0 }))];
  m.moving(
    "cabinet",
    paint("galvanized", rod("y", 0.057, -0.3, mastTop, { edge: 0 }), ...yagi, ...[-0.3, 0.3].map((x) => sweep([[x * 0.3, 2.9, 0.04], [x, 3.25, 0.2]], 0.012, { n: 6 })), rod("x", 0.02, -0.4, 0.4, { at: [0, 3.27, 0.2] })),
    paint("frame", block([0.76, 1.0, 0.32], [0, 1.45, 0.24], { edge: 0.008 }), block([0.82, 0.02, 0.4], [0, 1.965, 0.25], { edge: 0.002 }), ...[1.12, 1.78].map((y) => block([0.5, 0.05, 0.04], [0, y, 0.06]))),
    paint("chrome", block([0.02, 0.12, 0.02], [0.32, 1.45, 0.41])), paint("aluminium", tilt(panel)), paint("glass", ...cells.map(tilt)),
    paint("galvanized", ...[-0.2, -0.1, 0.05].map((x) => rod("y", 0.0134, -0.2, 0.96, { at: [x, 0, 0.24], edge: 0 }))), paint("concrete", rod("y", 0.2, -0.6, 0.03, { edge: 0.02 })),
    paint("black", sweep(bend([[0.03, 1.98, 0.12], [0.075, 2.3, 0.05], [0.075, 4.3, 0.04], [0.0, 4.45, 0.0]], 0.05), 0.006, { n: 6 })),
  );
  // Marker posts: a flat one with its label, and the domed tube over a test lead.
  m.moving("marker", paint("yellow", prism("y", round(pane(0.1, 0.018), 0.008), -0.45, 1.35, { edge: 0.002 })), paint("white", block([0.092, 0.5, 0.001], [0, 0.85, 0.0095])), paint("red", block([0.092, 0.06, 0.0012], [0, 1.07, 0.0097])), paint("black", ...Array.from({ length: 7 }, (_, i) => block([0.07 - (i % 3) * 0.012, 0.014, 0.0013], [0, 1.0 - i * 0.055, 0.0098]))));
  m.moving("test post", paint("white", rod("y", 0.045, -0.4, 1.1, { edge: 0.002 })), paint("yellow", rod("y", 0.05, 1.08, 1.42, { edge: 0.03 })));
  // A vented barrier of removable posts for the road side, and a sign panel for the gate.
  m.moving("sign", paint("galvanized", rod("y", 0.024, -0.4, 2.0, { edge: 0 })), paint("white", block([0.61, 0.46, 0.003], [0, 1.7, 0.026], { edge: 0 })), paint("trim", block([0.61, 0.1, 0.004], [0, 1.88, 0.0265], { edge: 0 })), paint("black", bars(Array.from({ length: 5 }, (_, i): [Vec3, Vec3] => [[0.46 - (i % 2) * 0.1, 0.022, 0.004], [0, 1.77 - i * 0.055, 0.0265]]))));
  m.marks.door = [W / 2 + 0.2, 1.6, 1.9];
  return m;
}

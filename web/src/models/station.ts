/**
 * The compressor station round the engines: hall, the skid and gas piping of one unit, air coolers, filter separator,
 * switchgear building and the big valves at the yard's edge. Metres, y up.
 *
 * The hall stands about its own middle with its floor at y = 0; the engine's shaft (src/models/engine.ts) lies along x.
 * One unit's skid and piping are drawn in the engine's own frame, whose floor is at -1.9 and whose yard is at -2.05.
 *
 * Sizes: hall 65.6 x 100 ft on 25 ft bays, 28 ft eaves (Perulack station's, FERC CP21-31, is 95 x 105 x 35 ft); exhaust
 * stack 20 in (Oklahoma DEQ permit for a G3608 of this power); pulsation bottles 24 in, about ten times what a cylinder
 * sweeps; scrubber 48 in x 12 ft; class 600 piping sized for 25 m/s; cooler bays 12 x 30 ft with 11 ft fans. Those
 * without a source are estimates of the usual size.
 */
import { SIDES, THROWS } from "./compressor-plan";
import { bead, bollard, branch, column, door, flanged, grating, head, ladder, mast, member, OD, opened, pipe, rail, sheet, shift, spin, stair, support, valve, type Parts } from "./kit";
import { add, at, belt, bend, block, bore, CrossSection, cut, face, fuse, Model, nut, paint, pane, prism, ring, rod, round, sweep, TAU, turn, type Outline, type Solid, type Vec3 } from "./shop";

export const HALL = { half: [10, 15.24], eave: 8.5, ridge: 10.2, bay: 7.62 } as const;
const [HX, HZ] = HALL.half;
const LEAN = Math.atan((HALL.ridge - HALL.eave) / HX);

/** Lays a sheet made standing up onto one slope of the roof: `side` is +1 for the slope that falls towards +x. */
const onRoof = (s: Solid, side: 1 | -1, lift = 0): Solid => {
  const [c, n] = [Math.cos(LEAN), Math.sin(LEAN)];
  return s.transform([0, 0, -side, 0, -side * c, n, 0, 0, side * n, c, 0, 0, side * (HX + n * lift), HALL.eave + c * lift, 0, 1]);
};

export function hall(): Model {
  const m = new Model("hall", 0.45);
  const lines = [-2, -1, 0, 1, 2].map((i) => i * HALL.bay);
  const steel: Solid[] = [];
  const zinc: Solid[] = [];
  const concrete: Solid[] = [];
  const slope = (x: number) => HALL.ridge - (Math.abs(x) / HX) * (HALL.ridge - HALL.eave);
  // Rigid frames: tapered columns and rafters, deepest at the knee.
  for (const z of lines) {
    const inset = Math.sign(z) * (Math.abs(z) > HZ - 1 ? 0.22 : 0);
    for (const s of [-1, 1]) {
      const x = s * (HX - 0.28);
      const web: Outline = [[s * (HX - 0.24), 0.02], [s * (HX - 0.24), HALL.eave - 0.24], [s * 0.0, HALL.ridge - 0.24], [s * 0.0, HALL.ridge - 0.86], [s * 5.4, slope(5.4) - 0.86], [s * (HX - 1.15), HALL.eave - 0.62 - 0.2], [s * (HX - 0.62), 0.02]];
      steel.push(prism("z", web, z - inset - 0.004, z - inset + 0.004, { edge: 0 }));
      web.forEach((p, i) => {
        const q = web[(i + 1) % web.length]!;
        if (i === 2) return;
        const l = Math.hypot(q[0] - p[0], q[1] - p[1]);
        const a = (Math.atan2(q[1] - p[1], q[0] - p[0]) * 180) / Math.PI;
        steel.push(block([l, 0.0127, 0.2], [l / 2, 0, 0], { edge: 0 }).rotate([0, 0, a]).translate([p[0], p[1], z - inset]));
      });
      steel.push(block([0.62, 0.025, 0.3], [s * (HX - 0.43), 0.0125, z - inset], { edge: 0.002 }));
      zinc.push(...at(nut(0.028, { stud: 0.03 }), [[x + s * 0.02, 0.025, z - inset - 0.1], [x + s * 0.02, 0.025, z - inset + 0.1], [x - s * 0.3, 0.025, z - inset - 0.1], [x - s * 0.3, 0.025, z - inset + 0.1]]));
    }
  }
  // Girts along the long walls, purlins up the roof, and rods that brace the second bay against wind.
  for (const s of [-1, 1]) {
    for (const y of [2.25, 4.4, 6.5]) steel.push(member("C8", [s * (HX - 0.24), y, -HZ], [s * (HX - 0.24), y, HZ], [s, 0, 0]));
    for (let k = 0; k < 7; k++) {
      const x = s * (HX - 0.35 - k * 1.55);
      steel.push(member("C8", [x, slope(x) - 0.13, -HZ], [x, slope(x) - 0.13, HZ], [Math.sin(LEAN) * s, Math.cos(LEAN), 0]));
    }
    for (const z of [-HALL.bay, HALL.bay]) for (const [a, b] of [[0.6, 7.7], [7.7, 0.6]] as const) zinc.push(sweep([[s * (HX - 0.4), a, z], [s * (HX - 0.4), b, z + (z < 0 ? 1 : -1) * HALL.bay]], 0.0127, { n: 8 }));
    for (const x of [-5.6, -1.2, 4.2, 7.4]) steel.push(member("W8", [x, 0, s * (HZ - 0.12)], [x, slope(x) - 0.3, s * (HZ - 0.12)], [0, 0, 1]));
    for (const y of [2.25, 6.5]) for (const [a, b] of [[-9.6, -6.6], [-1.2, 9.6]] as const) steel.push(member("C6", [a, y, s * (HZ - 0.05)], [b, y, s * (HZ - 0.05)], [0, 0, s]));
  }
  // A five-ton travelling crane on its runway.
  for (const s of [-1, 1]) {
    steel.push(member("W14", [s * 8.55, 6.35, -HZ + 0.5], [s * 8.55, 6.35, HZ - 0.5]));
    for (const z of lines) steel.push(block([0.62, 0.3, 0.16], [s * 8.86, 6.02, z * 0.985], { edge: 0.004 }));
  }
  const crane: Solid[] = [];
  for (const dz of [-0.75, 0.75]) crane.push(member("W18", [-8.5, 6.86, -6.2 + dz], [8.5, 6.86, -6.2 + dz]));
  for (const s of [-1, 1]) crane.push(block([0.3, 0.34, 2.3], [s * 8.55, 6.72, -6.2], { edge: 0.01 }));
  crane.push(block([0.9, 0.34, 1.7], [-1.6, 7.27, -6.2], { edge: 0.01 }), rod("x", 0.21, -2.0, -1.2, { at: [0, 7.62, -6.2], edge: 0.01 }), block([0.42, 0.36, 0.4], [-0.95, 7.6, -6.2], { edge: 0.01 }));
  const hook = fuse(block([0.24, 0.34, 0.16], [-1.6, 5.25, -6.2], { edge: 0.02 }), sweep(bend([[-1.6, 5.1, -6.2], [-1.6, 4.96, -6.2], [-1.5, 4.88, -6.2], [-1.6, 4.76, -6.2], [-1.72, 4.88, -6.2]], 0.06), 0.022, { n: 10 }));
  zinc.push(...[-0.07, 0.07].flatMap((dx) => [-0.05, 0.05].map((dz) => rod("y", 0.006, 5.3, 7.4, { edge: 0, n: 6, at: [-1.6 + dx, 0, -6.2 + dz] }))));

  // Walls. The gable ends are cut to the roof's slope and carry the big doors.
  const long = [1, -1].map((s) => {
    const vents: [number, number, number, number][] = s < 0 ? [-9.9, 0, 9.9].map((z) => [z, 0.9, 3.0, 1.5]) : [];
    const { wall, trim } = opened(sheet(2 * HZ, HALL.eave), vents);
    return { wall: wall.rotate([0, s * 90, 0]).translate([s * HX, 0, 0]), trim: trim.rotate([0, s * 90, 0]).translate([s * HX, 0, 0]) };
  });
  const gable = [1, -1].map((s) => {
    const { wall, trim } = opened(sheet(2 * HX, HALL.ridge), [[s * -4.0, 0, 4.9, 5.4], [s * 6.0, 0, 1.01, 2.18]]);
    const [c, n] = [Math.cos(LEAN), Math.sin(LEAN)];
    const shaped = wall.trimByPlane([-n, -c, 0], -(HX * n + HALL.eave * c)).trimByPlane([n, -c, 0], -(HX * n + HALL.eave * c));
    const turnIt = (x: Solid) => (s < 0 ? x.rotate([0, 180, 0]) : x).translate([0, 0, s * HZ]);
    return { wall: turnIt(shaped), trim: turnIt(trim) };
  });
  const louvres = [-9.9, 0, 9.9].flatMap((z) => Array.from({ length: 12 }, (_, i) => block([0.12, 0.006, 3.0], [0, 0, 0], { edge: 0 }).rotate([0, 0, 38]).translate([-HX, 1.0 + i * 0.122, z])));
  const doors = [1, -1].flatMap((s) => {
    // The door is run up onto its barrel, with a metre of curtain left hanging.
    const parts: Parts = [
      paint("galvanized", rod("x", 0.27, -2.5, 2.5, { at: [0, 5.75, -0.36] }), ...Array.from({ length: 9 }, (_, i) => block([4.86, 0.094, 0.02], [0, 5.35 - i * 0.1, -0.12], { edge: 0.004 })), ...[-2.47, 2.47].map((x) => block([0.06, 5.5, 0.12], [x, 2.75, -0.1]))),
      paint("skid", block([4.86, 0.08, 0.05], [0, 4.44, -0.12])),
    ];
    const placed = shift(parts, [-4.0 * s, 0, 0]);
    return [...placed, ...shift(door(), [6.0 * s, 0, 0.02])].map((p) => (s < 0 ? p.rotate([0, 180, 0]) : p).translate([0, 0, s * HZ]));
  });
  const roof = ([1, -1] as const).map((s) => onRoof(sheet(2 * HZ + 0.5, HX / Math.cos(LEAN) + 0.05), s, 0.01));
  const ridge = fuse(
    prism("z", round([[-0.62, 0], [-0.62, 0.5], [0, 0.72], [0.62, 0.5], [0.62, 0]], 0.02), -HZ + 2, HZ - 2, { edge: 0.002 }).translate([0, HALL.ridge - 0.12, 0]),
    prism("z", [[-0.95, -0.16], [-0.7, 0.08], [0.7, 0.08], [0.95, -0.16], [0.95, -0.2], [-0.95, -0.2]], -HZ - 0.24, HZ + 0.24, { edge: 0 }).translate([0, HALL.ridge + 0.06, 0]),
  );
  const gutters = [1, -1].flatMap((s) => [
    prism("z", [[0, 0], [0.13, 0], [0.16, 0.14], [0.152, 0.14], [0.122, 0.008], [0.008, 0.008], [0.008, 0.16], [0, 0.16]], -HZ - 0.2, HZ + 0.2, { edge: 0 }).translate([HX + 0.03, HALL.eave - 0.14, 0]),
    ...[-HZ + 0.25, 0, HZ - 0.25].map((z) => sweep(bend([[HX + 0.1, HALL.eave - 0.13, z], [HX + 0.1, HALL.eave - 0.4, z], [HX + 0.08, HALL.eave - 0.6, z], [HX + 0.08, 0.15, z], [HX + 0.3, 0.05, z]], 0.08), 0.045, { n: 10 })),
  ].map((x) => (s < 0 ? x.rotate([0, 180, 0]) : x)));
  const corners = [1, -1].flatMap((a) => [1, -1].map((b) => block([0.16, HALL.eave, 0.16], [a * (HX - 0.03), HALL.eave / 2, b * (HZ - 0.03)], { edge: 0.002 })));

  // Lights hang from the rafters in three rows; the floor has a drain down each side of the engines.
  const lamps: Vec3[] = [-6.4, 0, 6.4].flatMap((x) => [-11.4, -3.8, 3.8, 11.4].map((z): Vec3 => [x, slope(x) - 1.35, z]));
  const housing = lamps.map((p) => turn("y", [[0, 0.02], [0.19, 0.02], [0.2, 0.05], [0.12, 0.12], [0.07, 0.24], [0, 0.24]], { n: 24 }).translate(p));
  const lens = lamps.map((p) => rod("y", 0.18, p[1], p[1] + 0.022, { n: 24, at: [p[0], 0, p[2]] }));
  const hangers = lamps.map((p) => rod("y", 0.006, p[1] + 0.2, p[1] + 1.0, { edge: 0, n: 6, at: [p[0], 0, p[2]] }));
  const drains = [-5.9, 4.9].map((x) => grating([x - 0.15, -HZ + 0.8], [x + 0.15, HZ - 0.8], 0.001, "x"));
  const slab = cut(block([2 * HX + 0.24, 0.5, 2 * HZ + 0.24], [0, -0.25, 0], { edge: 0.01 }), ...[-5.9, 4.9].map((x) => block([0.31, 0.16, 2 * HZ - 1.58], [x, -0.07, 0], { edge: 0 })));
  // A cable tray runs the length of the hall over the engines' free ends, with drops to each.
  const tray = fuse(...[-0.22, 0.22].map((d) => block([0.02, 0.1, 2 * HZ - 1], [-7.6 + d, 5.2, 0], { edge: 0 })), ...at(block([0.44, 0.012, 0.03], [-7.6, 5.16, 0], { edge: 0 }), Array.from({ length: 98 }, (_, i): Vec3 => [0, 0, -14.6 + i * 0.3])));
  const cables = Array.from({ length: 9 }, (_, i) => sweep([[-7.77 + i * 0.042, 5.18, -HZ + 0.6], [-7.77 + i * 0.042, 5.18, HZ - 0.6]], 0.012 + (i % 3) * 0.004, { n: 8 }));
  const drops = [-9.9, 0, 9.9].map((z) => sweep(bend([[-7.6, 5.12, z + 1.6], [-7.6, 0.1, z + 1.6]], 0.1), 0.045, { n: 12 }));
  m.still("inside", paint("white", steel), paint("yellow", ...crane, hook), paint("zinc", ...zinc, ...hangers), paint("lamp", ...lens), paint("black", ...housing, ...cables), paint("galvanized", tray, ...drops), paint("grate", ...drains), paint("floor", slab, ...concrete));
  m.still("walls", paint("siding", ...long.map((l) => l.wall), ...gable.map((g) => g.wall)), paint("trim", ...long.map((l) => l.trim), ...gable.map((g) => g.trim), ...corners, ...gutters), paint("galvanized", ...louvres), ...doors);
  m.still("roof", paint("roofing", ...roof), paint("trim", ridge));
  return m;
}

/* ---------- One unit's skid and gas piping, in the engine's frame ---------- */

export const FLOOR = -1.9;
export const YARD = -2.05;
/** Where the hall's east wall stands, and the runs of the station's two headers. */
export const EAST = 14;
export const HEADERS = { suction: 23.2, discharge: 26.4, y: -0.85, pitch: 9.9 } as const;

export function unitYard(): Model {
  const m = new Model("unit-yard", 0.4);
  const deck = -1.56;
  // The skid: two main beams and cross members under a checkered deck, on a grouted concrete block.
  const beams = [
    ...[-2.0, -0.56, 0.56, 2.0].map((z) => member("W12", [-0.95, FLOOR + 0.17, z], [7.6, FLOOR + 0.17, z])),
    ...[-0.95, 0.9, 2.6, 4.35, 5.9, 7.6].map((x) => member("W12", [x, FLOOR + 0.17, -2.0], [x, FLOOR + 0.17, 2.0])),
  ];
  const plate = block([8.75, 0.0095, 4.2], [3.325, deck - 0.005, 0], { edge: 0.001 });
  const rails = [-0.56, 0.56].flatMap((z) => [
    block([4.7, 1.13, 0.024], [1.72, deck + 0.575, z], { edge: 0.002 }),
    block([4.7, 0.04, 0.3], [1.72, deck + 1.155, z], { edge: 0.003 }),
    block([4.7, 0.03, 0.34], [1.72, deck + 0.015, z], { edge: 0.003 }),
    ...Array.from({ length: 9 }, (_, i) => block([0.016, 1.1, 0.28], [-0.45 + i * 0.543, deck + 0.58, z], { edge: 0 })),
  ]);
  const pier = [
    cut(block([2.75, 0.97, 1.0], [5.885, deck + 0.485, 0], { edge: 0.01 }), block([2.55, 0.8, 1.2], [5.885, deck + 0.47, 0], { edge: 0 }), block([3, 0.8, 0.8], [5.885, deck + 0.47, 0], { edge: 0 })),
    ...[4.62, 5.45, 6.32, 7.15].map((x) => block([0.03, 0.95, 0.98], [x, deck + 0.48, 0], { edge: 0 })),
    block([2.75, 0.03, 1.1], [5.885, deck + 0.985, 0], { edge: 0.004 }),
  ];
  const posts = THROWS.map((x, i) => fuse(member("W8", [x, deck, SIDES[i]! * 1.02], [x, -0.575, SIDES[i]! * 1.02], [0, 0, 1]), block([0.4, 0.02, 0.3], [x, -0.571, SIDES[i]! * 1.02])));
  const anchors = [-0.75, 1.5, 3.6, 5.2, 7.4].flatMap((x) => [-2.09, 2.09].map((z): Vec3 => [x, FLOOR + 0.015, z]));

  // Pulsation bottles: suction over each pair of cylinders, discharge under.
  const gas: Solid[] = [];
  const studs: Solid[] = [];
  const put = (parts: Parts) => {
    const [body, bolts] = parts;
    gas.push(body!);
    if (bolts) studs.push(bolts);
    return parts.slice(2);
  };
  const extra: Parts = [];
  const place = (parts: Parts, by: Vec3) => extra.push(...put(shift(parts, by)));
  const R = 0.305;
  const LEVEL = 0.53 + 0.1524 + 0.13 + R;
  for (const side of [1, -1]) {
    const own = THROWS.filter((_, i) => SIDES[i] === side);
    for (const up of [1, -1]) {
      const y = up * LEVEL;
      const [a, b] = [own[0]! - 0.55, own[1]! + 0.62];
      gas.push(
        rod("x", R, a, b, { edge: 0, at: [0, y, side * 1.5] }), head(R, "x", [a, y, side * 1.5], -1), head(R, "x", [b, y, side * 1.5], 1),
        ...[a, b, (a + b) / 2].map((x) => turn("x", [[R - 0.01, -0.012], [R + 0.004, -0.006], [R + 0.004, 0.006], [R - 0.01, 0.012]]).translate([x, y, side * 1.5])),
      );
      for (const x of own) {
        const f = flanged(10, [x, up * 0.532, side * 1.5], [0, up, 0]);
        // The lower half belongs to the cylinder, which has its own.
        gas.push(f[0]!.trimByPlane([0, up, 0], 0.533), rod("y", OD[10]! / 2, up * 0.68, up * (LEVEL - R * 0.9), { edge: 0, at: [x, 0, side * 1.5] }), face(turn("y", [[0, 0], [0.21, 0], [0.2, 0.03], [0.14, 0.1], [0, 0.1]]), [x, y - up * (R - 0.02), side * 1.5], [0, -up, 0]));
        studs.push(f[1]!);
      }
      // Small bore: a drain, a vent and a gauge on each.
      gas.push(rod("y", 0.03, y + up * R * 0.9, y + up * (R + 0.09), { at: [a + 0.3, 0, side * 1.5] }), rod("y", 0.045, y + up * (R + 0.08), y + up * (R + 0.105), { at: [a + 0.3, 0, side * 1.5] }));
      if (up < 0) gas.push(...[a + 0.35, b - 0.35].map((x) => fuse(block([0.14, 0.2, 0.5], [x, deck + 0.1, side * 1.5]), block([0.3, 0.015, 0.6], [x, deck + 0.008, side * 1.5]))));
    }
    // From each bottle's outer end to the line that both sides share.
    const end = own[1]! + 0.62 + R * 0.42;
    gas.push(pipe([[end, LEVEL, side * 1.5], [8.7, LEVEL, side * 1.5], [8.7, LEVEL, 0]], 12), pipe([[end, -LEVEL, side * 1.5], [9.5, -LEVEL, side * 1.5], [9.5, -LEVEL, 2.7]], 12));
  }
  const suctionY = LEVEL;
  const scrub: Vec3 = [17.4, YARD, 0];
  const top = YARD + 0.95 + 3.66;
  gas.push(
    branch(16, [8.62, suctionY, 0], [EAST - 0.2, suctionY, 0]),
    pipe([[EAST - 0.25, suctionY, 0], [15.6, suctionY, 0], [15.6, top + 0.95, 0], [scrub[0], top + 0.95, 0], [scrub[0], top + 0.25, 0]], 16),
    pipe([[9.5, -LEVEL, 1.45], [9.5, -LEVEL, 2.7], [22.0, -LEVEL, 2.7]], 12),
  );
  for (const x of [11.4, 13.2]) extra.push(...shift(support(16, [x, suctionY, 0], FLOOR), [0, 0, 0]));
  for (const x of [11.6, 16.2, 19.2]) extra.push(...support(12, [x, -LEVEL, 2.7], x < EAST ? FLOOR : YARD));

  // The scrubber drops out liquid before the gas reaches the cylinders.
  gas.push(
    rod("y", 0.62, YARD + 0.95, top, { edge: 0, at: [scrub[0], 0, 0] }), head(0.62, "y", [scrub[0], top, 0], 1), head(0.62, "y", [scrub[0], YARD + 0.95, 0], -1),
    cut(rod("y", 0.63, YARD + 0.02, YARD + 0.95, { at: [scrub[0], 0, 0] }), rod("y", 0.612, YARD - 0.1, YARD + 1, { edge: 0, at: [scrub[0], 0, 0] }), prism("x", round([[-0.24, YARD + 0.1], [0.24, YARD + 0.1], [0.24, YARD + 0.75], [-0.24, YARD + 0.75]], 0.2), 16, 17.4)),
    rod("y", 0.74, YARD, YARD + 0.03, { at: [scrub[0], 0, 0] }),
    ...[YARD + 0.95, YARD + 2.2, YARD + 3.4, top].map((y) => turn("y", [[0.61, -0.012], [0.624, -0.006], [0.624, 0.006], [0.61, 0.012]]).translate([scrub[0], y, 0])),
    // A manway, and the level bridle.
    rod("z", 0.26, -0.9, -0.55, { at: [scrub[0], YARD + 1.75, 0] }), rod("z", 0.36, -0.93, -0.88, { at: [scrub[0], YARD + 1.75, 0] }), rod("z", 0.36, -0.985, -0.935, { at: [scrub[0], YARD + 1.75, 0] }),
    pipe([[scrub[0] - 0.4, YARD + 1.35, 0.45], [scrub[0] - 0.4, YARD + 1.35, 0.85], [scrub[0] - 0.4, YARD + 2.65, 0.85], [scrub[0] - 0.4, YARD + 2.65, 0.45]], 2, { radius: 0.08 }),
    pipe([[scrub[0], YARD + 0.72, 0], [scrub[0], YARD + 0.3, 0], [scrub[0] + 1.3, YARD + 0.3, 0], [scrub[0] + 1.3, YARD - 0.5, 0]], 2, { radius: 0.08 }),
  );
  studs.push(...ring(0.028, 16, 0.31, "z", [scrub[0], YARD + 1.75, -0.985], -1, { stud: 0.02 }), ...ring(0.03, 12, 0.69, "y", [scrub[0], YARD + 0.03, 0], 1, { stud: 0.03 }));
  extra.push(paint("white", block([0.09, 1.05, 0.05], [scrub[0] - 0.4, YARD + 2.0, 0.92])), paint("glass", block([0.03, 0.95, 0.052], [scrub[0] - 0.4, YARD + 2.0, 0.922])));
  // Suction: header, valve with a gas motor, scrubber.
  const inY = YARD + 2.4;
  gas.push(branch(16, [HEADERS.suction, HEADERS.y, 0], [HEADERS.suction, inY - 0.6, 0]), pipe([[HEADERS.suction, HEADERS.y + 0.4, 0], [HEADERS.suction, inY, 0], [21.9 + 0.17, inY, 0]], 16), pipe([[20.9 - 0.18, inY, 0], [18.0, inY, 0]], 16));
  place(valve(16, { operator: "gas" }), [21.4, inY, 0]);
  for (const x of [20.72, 22.08]) for (const p of put(flanged(16, [x + (x < 21 ? 0.185 : -0.185), inY, 0], [1, 0, 0]))) extra.push(p);
  extra.push(...support(16, [19.6, inY, 0], YARD), ...support(16, [22.45, inY, 0], YARD));
  // Discharge: valve, check valve, header; and the bypass between the two that lets a unit start unloaded.
  place(valve(12, { operator: "gas" }), [23.0, -LEVEL, 2.7]);
  gas.push(pipe([[22.0, -LEVEL, 2.7], [22.6, -LEVEL, 2.7]], 12), pipe([[23.4, -LEVEL, 2.7], [HEADERS.discharge, -LEVEL, 2.7], [HEADERS.discharge, HEADERS.y - 0.2, 2.7]], 12), turn("x", [[0, -0.42], [0.2, -0.42], [0.2, -0.36], [0.3, -0.2], [0.33, 0], [0.3, 0.2], [0.2, 0.36], [0.2, 0.42], [0, 0.42]]).translate([24.5, -LEVEL, 2.7]), rod("y", 0.22, -LEVEL, -LEVEL + 0.42, { at: [24.5, 0, 2.7] }), rod("y", 0.28, -LEVEL + 0.4, -LEVEL + 0.45, { at: [24.5, 0, 2.7] }));
  studs.push(...ring(0.026, 12, 0.24, "y", [24.5, -LEVEL + 0.45, 2.7], 1));
  gas.push(pipe([[20.1, -LEVEL, 2.7], [20.1, inY, 2.7], [20.1, inY, 1.35 + 0.33]], 8, { radius: 0.3 }), pipe([[20.1, inY, 1.35 - 0.33], [20.1, inY, 0.05]], 8));
  extra.push(...put(spin(valve(8, { operator: "gear" }), 90).map((p) => p.translate([20.1, inY, 1.35]))));
  // The headers' own stretch, which the next unit's carries on.
  for (const x of [HEADERS.suction, HEADERS.discharge]) {
    gas.push(rod("z", OD[24]! / 2, -HEADERS.pitch / 2, HEADERS.pitch / 2, { edge: 0, at: [x, HEADERS.y, 0] }), bead(24, [x, HEADERS.y, -3.2], [0, 0, 1]), bead(24, [x, HEADERS.y, 3.4], [0, 0, 1]));
    for (const z of [-2.6, 4.2]) extra.push(...support(24, [0, HEADERS.y, 0], YARD, "z").map((p) => p.translate([x, 0, z])));
  }
  // Boots where the two lines pass the wall.
  const boots = [turn("x", [[0, -0.02], [0.42, -0.02], [0.42, 0.03], [0.24, 0.14], [0, 0.14]]).translate([EAST + 0.03, suctionY, 0]), turn("x", [[0, -0.02], [0.36, -0.02], [0.36, 0.03], [0.19, 0.13], [0, 0.13]]).translate([EAST + 0.03, -LEVEL, 2.7])];

  // Exhaust: up through the roof into a silencer, and out of a stack.
  const [ex, ez] = [3.21, 0.12];
  const roofAt = HALL.ridge - 1.9 - 0.13;
  const lagged = [
    rod("y", 0.27, 3.32, roofAt + 0.9, { at: [ex, 0, ez] }), turn("y", [[0, 0], [0.27, 0], [0.62, 0.32], [0.62, 3.5], [0.29, 3.84], [0, 3.84]]).translate([ex, roofAt + 0.85, ez]),
    ...[1.25, 2.2, 3.15, 4.1].map((y) => rod("y", 0.628, roofAt + y, roofAt + y + 0.03, { at: [ex, 0, ez] })),
    turn("y", [[0.16, 3.11], [0.2, 3.11], [0.27, 3.34], [0.16, 3.34]]).translate([ex, 0, ez]),
  ];
  const stack = cut(rod("y", 0.254, roofAt + 4.6, roofAt + 6.6, { at: [ex, 0, ez] }), rod("y", 0.244, roofAt + 5, roofAt + 7, { edge: 0, at: [ex, 0, ez] }));
  const flashing = fuse(turn("y", [[0.29, 0.0], [0.62, -0.1], [0.62, -0.13], [0.28, -0.13]]).translate([ex, roofAt + 0.42, ez]), ...[0, 120, 240].map((a) => sweep([[0.62, roofAt + 2.4, 0], [2.6, roofAt - 0.25, 0]], 0.02, { n: 8 }).rotate([0, a, 0]).translate([ex, 0, ez])));

  // The operator's side of the skid: a panel, a day tank of oil, steps up to the deck and rails round the driven end.
  const panel = [
    paint("frame", block([1.15, 1.85, 0.42], [1.6, deck + 1.05, -1.78], { edge: 0.008, round: 0.02 }), block([1.1, 0.12, 0.4], [1.6, deck + 0.06, -1.78])),
    paint("glass", block([0.4, 0.26, 0.012], [1.38, deck + 1.55, -1.994])),
    paint("black", ...[0, 1, 2, 3, 4].map((i) => rod("z", 0.016, -2.01, -1.98, { at: [1.75 + (i % 3) * 0.09, deck + 1.6 - Math.floor(i / 3) * 0.1, 0] })), block([0.05, 0.16, 0.03], [1.98, deck + 1.05, -2.0])),
    paint("red", rod("z", 0.032, -2.03, -1.985, { at: [1.98, deck + 1.32, 0] })),
    paint("skid", rod("x", 0.3, 5.0, 6.2, { at: [0, deck + 0.42, 0], edge: 0.01 }).translate([-5.2, 0, 1.55]), ...[-0.0, 0.8].map((x) => block([0.06, 0.24, 0.5], [x, deck + 0.12, 1.55]))),
  ];
  const steps = shift(spin(stair(0.34 + 0.0, 0.9), 90), [2.6, FLOOR, 2.7]);
  const guard = paint("yellow", rail([[7.62, deck, -2.05], [7.62, deck, 2.05]]), rail([[-0.98, deck, -2.05], [-0.98, deck, 2.05]]));
  m.still(
    "skid", paint("skid", ...beams, plate, ...rails, ...pier, ...posts), paint("zinc", ...at(nut(0.032, { stud: 0.03 }), anchors)), paint("concrete", block([9.1, 0.12, 4.6], [3.32, FLOOR + 0.01, 0], { edge: 0.02 })), ...panel, ...steps, guard,
  );
  m.still("gas", paint("piping", ...gas), paint("zinc", ...studs), ...extra, paint("black", ...boots));
  m.still("exhaust", paint("lagging", ...lagged), paint("hot", stack), paint("galvanized", flashing));
  return m;
}

/* ---------- Air coolers ---------- */

/** One bay of an induced-draft cooler: gas in finned tubes, and two fans that pull air up through them. */
export const COOLER = { long: 9.14, wide: 3.66, legs: 2.5, fan: 1.62, at: 2.25, disc: 4.42 } as const;
export function cooler(): Model {
  const m = new Model("cooler", 0.5);
  const { long, wide, legs, fan } = COOLER;
  const [L, W] = [long / 2, wide / 2];
  const frameUp = [-L + 0.25, 0, L - 0.25].flatMap((z) => [-W, W].map((x) => column("W6", [x, 0, z], legs + 0.45)));
  const braces = [-W, W].flatMap((x) => [[-L + 0.25, 0], [0, L - 0.25]].flatMap(([a, b]) => [member("C6", [x, 0.4, a!], [x, legs - 0.1, b!], [1, 0, 0])]));
  const box = [
    ...[-W, W].map((x) => block([0.008, 0.46, long - 0.5], [x, legs + 0.23, 0], { edge: 0 })),
    ...[-W, W].flatMap((x) => [0, 0.46].map((y) => block([0.09, 0.008, long - 0.5], [x, legs + y, 0], { edge: 0 }))),
  ];
  // Four rows of tubes, each wound with aluminium fin to two and a quarter inches.
  const tubes: Vec3[] = [];
  for (let r = 0; r < 4; r++) for (let i = 0; i < 56; i++) tubes.push([-W + 0.08 + ((i + (r % 2) / 2) * (wide - 0.16)) / 56.5, legs + 0.09 + r * 0.095, 0]);
  const fin = rod("z", 0.0285, -L + 0.32, L - 0.32, { edge: 0, n: 7 });
  const headers = [-1, 1].flatMap((s) => [block([wide - 0.04, 0.44, 0.17], [0, legs + 0.23, s * (L - 0.17)], { edge: 0.004 })]);
  const plugs = [-1, 1].flatMap((s) => tubes.filter((_, i) => i % 2 === 0).map((t): Solid => rod("z", 0.014, s * (L - 0.085), s * (L - 0.07), { edge: 0, n: 6, at: [t[0], t[1], 0] })));
  // The plenum gathers the air of half a bay each into a fan ring.
  const plenum = [-1, 1].flatMap((s) => {
    const z = s * COOLER.at;
    const [a, b] = [[-W, W], [Math.min(0, s * L), Math.max(0, s * L)]];
    const low = [[a![0]!, b![0]!], [a![1]!, b![0]!], [a![1]!, b![1]!], [a![0]!, b![1]!]] as const;
    const skirt = low.map(([x, zz], i) => {
      const [x2, z2] = low[(i + 1) % 4]!;
      return prism("z", pane(0.006, 0.95), 0, Math.hypot(x2 - x, z2 - zz), { edge: 0 }).transform([...(x === x2 ? [1, 0, 0] : [0, 0, 1]) as Vec3, 0, 0, 1, 0, 0, ...(x === x2 ? [0, 0, Math.sign(z2 - zz)] : [Math.sign(x2 - x), 0, 0]) as Vec3, 0, x, legs + 0.93, zz, 1].map(Number) as never);
    });
    const deck = cut(block([wide, 0.008, L], [0, legs + 1.405, (s * L) / 2], { edge: 0 }), rod("y", fan + 0.03, legs, legs + 3, { edge: 0, at: [0, 0, z] }));
    const ringOf = cut(turn("y", [[fan + 0.02, 0], [fan + 0.14, 0], [fan + 0.05, 0.12], [fan + 0.03, 0.62], [fan + 0.06, 0.63], [fan + 0.06, 0.66], [fan + 0.02, 0.66]]).translate([0, legs + 1.38, z]));
    return [...skirt, deck, ringOf];
  });
  // Guards over the fans, and the beam that carries each shaft, with its belt and motor.
  const guards = [-1, 1].flatMap((s) => {
    const z = s * COOLER.at;
    const y = COOLER.disc + 0.02;
    return [
      ...[0.35, 0.65, 0.95, 1.25, 1.55].map((r) => sweep(Array.from({ length: 40 }, (_, i): Vec3 => [r * Math.cos((TAU * i) / 40), y + 0.16, z + r * Math.sin((TAU * i) / 40)]), 0.005, { closed: true, n: 5 })),
      ...Array.from({ length: 12 }, (_, i) => sweep([[0.3, y + 0.16, 0], [fan + 0.03, y + 0.15, 0]], 0.006, { n: 5 }).rotate([0, i * 30, 0]).translate([0, 0, z])),
    ];
  });
  const drives = [-1, 1].flatMap((s) => {
    const z = s * COOLER.at;
    return [
      member("C8", [-W + 0.05, legs + 0.62, z - 0.16], [W - 0.05, legs + 0.62, z - 0.16]), member("C8", [-W + 0.05, legs + 0.62, z + 0.16], [W - 0.05, legs + 0.62, z + 0.16]),
      rod("y", 0.09, legs + 0.5, legs + 0.95, { at: [0, 0, z] }),
    ];
  });
  const motors = [-1, 1].map((s) => fuse(rod("y", 0.17, legs + 0.55, legs + 1.12, { at: [W + 0.32, 0, s * COOLER.at], edge: 0.01 }), ...Array.from({ length: 16 }, (_, i) => block([0.02, 0.44, 0.006], [0.18, legs + 0.83, 0], { edge: 0 }).rotate([0, i * 22.5, 0]).translate([W + 0.32, 0, s * COOLER.at])), block([0.5, 0.03, 0.5], [W + 0.27, legs + 0.53, s * COOLER.at])));
  const belts = [-1, 1].map((s) => {
    const z = s * COOLER.at;
    return prism("y", belt([0.36, [0, z]], [0.1, [W + 0.32, z]]), legs + 0.4, legs + 0.46, { edge: 0.004 });
  });
  const walk = grating([W + 0.05, -L + 0.3], [W + 0.95, L - 0.3], legs - 0.1, "z");
  const walkSteel = [-L + 0.3, -1.5, 1.5, L - 0.3].flatMap((z) => [member("C6", [W, legs - 0.22, z], [W + 0.95, legs - 0.22, z]), member("C6", [W, legs - 1.0, z], [W + 0.9, legs - 0.26, z])]);
  const rails = rail([[W + 0.93, legs - 0.1, -L + 0.3], [W + 0.93, legs - 0.1, L - 0.95]]);
  // Nozzles at one end for the lines in and out.
  const nozzles = [...[-0.9, 0.9].map((x) => rod("y", OD[8]! / 2, legs + 0.4, legs + 0.86, { edge: 0, at: [x, 0, L - 0.17] })), ...[-0.9, 0.9].flatMap((x) => shift(flanged(8, [x, legs + 0.98, L - 0.17], [0, 1, 0], "piping"), [0, 0, 0]))];
  m.still("cooler", paint("galvanized", ...frameUp.map((c) => c.steel), ...braces, ...box, ...plenum, ...drives, ...walkSteel, ...guards), paint("zinc", ...frameUp.map((c) => c.zinc), ...plugs), paint("concrete", ...frameUp.map((c) => c.concrete)), paint("aluminium", ...at(fin, tubes)), paint("piping", ...headers, ...nozzles.slice(0, 2)), ...nozzles.slice(2), paint("enamel", ...motors), paint("black", ...belts), paint("grate", walk), paint("yellow", rails, ladder(legs - 0.1, false).rotate([0, 90, 0]).translate([W + 0.5, 0, L - 0.25])));
  // The fan: six cast blades of a NACA four-digit section, 5% camber and 12% thick. A blade meets the air faster the
  // further out it is, so its pitch falls from 24 degrees at the hub to 11 at the tip. The hollow side faces up, the way
  // it drives the air, which makes the leading edge point along +z on the blade that lies along +x: it turns by -y.
  const chord = 0.46;
  const wing = [1, -1].flatMap((side): Outline => Array.from({ length: 24 }, (_, i) => {
    const x = 0.5 * (1 - Math.cos((Math.PI * (side > 0 ? i : 24 - i)) / 24));
    const thick = 0.6 * (0.2969 * Math.sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x ** 3 - 0.1036 * x ** 4);
    return [(x - 0.4) * chord, (side * thick - 0.05 * Math.sin(Math.PI * x)) * chord];
  }));
  const blade = CrossSection.evenOdd([wing]).extrude(fan - 0.33, 14, -13, [0.72, 0.6]).rotate([0, 0, 24]).rotate([0, 90, 0]).translate([0.3, 0, 0]);
  const neck = rod("x", 0.035, 0.1, 0.42, { edge: 0.004 });
  m.moving("fan", paint("aluminium", ...Array.from({ length: 6 }, (_, i) => fuse(blade, neck).rotate([0, i * 60, 0]))), paint("skid", rod("y", 0.2, -0.07, 0.07, { edge: 0.008 }), rod("y", 0.045, -1.6, 0.12)), paint("zinc", ...ring(0.016, 6, 0.13, "y", [0, 0.07, 0], 1)));
  return m;
}

/* ---------- The yard ---------- */

/** The inlet's filter separator: a horizontal vessel over its sump, with a door at one end that swings to change filters. */
export function separator(): Model {
  const m = new Model("separator", 0.45);
  const [r, y, half] = [0.61, 1.95, 2.6];
  const piping = [
    rod("x", r, -half, half - 0.3, { edge: 0, at: [0, y, 0] }), head(r, "x", [-half, y, 0], -1),
    rod("x", 0.3, -half + 0.3, half - 0.6, { edge: 0, at: [0, 0.86, 0] }), head(0.3, "x", [-half + 0.3, 0.86, 0], -1), head(0.3, "x", [half - 0.6, 0.86, 0], 1),
    ...[-1.7, 1.3].map((x) => rod("y", 0.12, 0.9, y - 0.4, { edge: 0, at: [x, 0, 0] })),
    // The closure: a clamp ring, a domed door on a davit, and its handle.
    rod("x", r * 1.16, half - 0.34, half - 0.16, { at: [0, y, 0], edge: 0.008 }), rod("x", r * 1.1, half - 0.17, half - 0.05, { at: [0, y, 0], edge: 0.008 }), head(r * 0.98, "x", [half - 0.06, y, 0], 1),
    rod("y", 0.045, y - 0.5, y + 0.5, { at: [half - 0.12, 0, r * 1.2] }), sweep(bend([[half + 0.27, y, 0], [half + 0.34, y, 0], [half + 0.34, y, r * 0.9], [half - 0.12, y, r * 1.2]], 0.1), 0.035),
    pipe([[-1.9, y + 0.5, 0], [-1.9, y + 1.25, 0], [-3.9, y + 1.25, 0], [-3.9, -0.8, 0]], 16), pipe([[0.6, y + 0.5, 0], [0.6, y + 1.25, 0], [0.6, y + 1.25, -2.4], [0.6, -0.8, -2.4]], 16),
    pipe([[-0.7, y + 0.55, 0], [-0.7, y + 1.0, 0]], 3), ...[-1.9, 0.6].map((x) => face(turn("y", [[0, 0], [0.34, 0], [0.32, 0.05], [0.21, 0.16], [0, 0.16]]), [x, y + r - 0.03, 0], [0, 1, 0])),
    ...[-half, -0.8, 0.9].map((x) => turn("x", [[r - 0.01, -0.012], [r + 0.004, -0.006], [r + 0.004, 0.006], [r - 0.01, 0.012]]).translate([x, y, 0])),
  ];
  const saddles = [-1.95, 1.75].flatMap((x) => [cut(block([0.24, y - 0.05, 1.05], [x, (y - 0.05) / 2, 0], { edge: 0.006 }), rod("x", r + 0.002, -4, 4, { edge: 0, at: [0, y, 0] }), block([0.4, 1.0, 0.72], [x, 0.72, 0], { edge: 0 })), block([0.4, 0.024, 1.3], [x, 0.012, 0])]);
  const relief = shift(valve(2, { operator: "lever" }).map((p) => p.rotate([0, 0, 90])), [-0.7, y + 1.15, 0]);
  const dome = [paint("red", rod("y", 0.075, y + 1.3, y + 1.62, { at: [-0.7, 0, 0] }), rod("y", 0.045, y + 1.6, y + 1.74, { at: [-0.7, 0, 0] })), paint("galvanized", sweep(bend([[-0.62, y + 1.38, 0], [-0.4, y + 1.38, 0], [-0.4, y + 3.1, 0]], 0.08), 0.045))];
  const stand = [paint("skid", member("C8", [1.9, 0.78, -1.3], [3.7, 0.78, -1.3]), member("C8", [1.9, 0.78, 1.3], [3.7, 0.78, 1.3]), ...[[1.95, -1.25], [3.65, -1.25], [1.95, 1.25], [3.65, 1.25]].map(([x, z]) => member("W6", [x!, 0, z!], [x!, 0.8, z!], [0, 0, 1]))), paint("grate", grating([2.9, -1.3], [3.8, 1.3], 0.9, "z")), paint("yellow", rail([[2.95, 0.9, -1.28], [3.78, 0.9, -1.28], [3.78, 0.9, 0.35]]), rail([[2.95, 0.9, 1.28], [3.78, 0.9, 1.28]])), ...shift(spin(stair(0.9, 0.85), 180), [5.0, 0, 0.82])];
  m.still("separator", paint("piping", ...piping), paint("skid", ...saddles), paint("zinc", ...ring(0.03, 12, r * 1.13, "x", [half - 0.05, y, 0], 1, { stud: 0.01 })), paint("concrete", ...[-1.95, 1.75].map((x) => block([0.8, 0.5, 1.7], [x, -0.24, 0], { edge: 0.02 }))), ...relief, ...dome, ...stand, paint("white", block([0.09, 0.8, 0.05], [-0.9, 1.0, 0.42])), paint("glass", block([0.03, 0.7, 0.052], [-0.9, 1.0, 0.422])));
  return m;
}

/** Switchgear and controls in a steel building brought in on a truck, on piers clear of the ground. */
export function switchgear(): Model {
  const m = new Model("switchgear", 0.4);
  const [L, W, H, F] = [13.4, 3.96, 3.05, 0.9];
  const wall = (w: number, holes: [number, number, number, number][]) => opened(sheet(w, H), holes);
  const sides = [
    { ...wall(L, [[-5.2, 0, 1.01, 2.18], [4.6, 0, 1.92, 2.18]]), a: 0, p: [0, F, W / 2] as Vec3 }, { ...wall(L, []), a: 180, p: [0, F, -W / 2] as Vec3 },
    { ...wall(W, []), a: 90, p: [L / 2, F, 0] as Vec3 }, { ...wall(W, []), a: -90, p: [-L / 2, F, 0] as Vec3 },
  ];
  const doors = [...shift(door(), [-5.2, F, W / 2]), ...shift(door(), [4.14, F, W / 2]), ...shift(spin(door(), 0), [5.06, F, W / 2])];
  const units = [-3.0, 0.4].flatMap((x) => [
    paint("frame", block([0.92, 2.1, 0.52], [x, F + 1.45, -W / 2 - 0.3], { edge: 0.01 })), paint("grate", ...Array.from({ length: 14 }, (_, i) => block([0.8, 0.012, 0.03], [x, F + 0.62 + i * 0.045, -W / 2 - 0.57], { edge: 0 })), ...Array.from({ length: 10 }, (_, i) => block([0.8, 0.012, 0.03], [x, F + 1.85 + i * 0.045, -W / 2 - 0.57], { edge: 0 }))),
  ]);
  const piers = [-5.8, -1.9, 1.9, 5.8].flatMap((x) => [-1.6, 1.6].map((z) => block([0.6, F, 0.6], [x, F / 2 - 0.16, z], { edge: 0.015 })));
  const base = [member("W12", [-L / 2, F - 0.17, -1.7], [L / 2, F - 0.17, -1.7]), member("W12", [-L / 2, F - 0.17, 1.7], [L / 2, F - 0.17, 1.7]), ...[-6.6, -3.3, 0, 3.3, 6.6].map((x) => member("W12", [x, F - 0.17, -1.7], [x, F - 0.17, 1.7])), block([L, 0.03, W], [0, F, 0], { edge: 0 })];
  const landing = [-5.2, 4.6].flatMap((x) => [paint("grate", grating([x - 0.75, W / 2 + 0.05], [x + 0.75, W / 2 + 1.35], F - 0.02)), paint("skid", member("C8", [x - 0.75, F - 0.14, W / 2 + 0.08], [x - 0.75, F - 0.14, W / 2 + 1.35]), member("C8", [x + 0.75, F - 0.14, W / 2 + 1.35], [x + 0.75, F - 0.14, W / 2 + 0.08]), ...[-0.7, 0.7].map((d) => member("W6", [x + d, 0, W / 2 + 1.25], [x + d, F - 0.24, W / 2 + 1.25]))), paint("yellow", rail([[x - 0.73, F - 0.02, W / 2 + 0.1], [x - 0.73, F - 0.02, W / 2 + 1.33], [x + 0.73, F - 0.02, W / 2 + 1.33]])), ...shift(spin(stair(F - 0.02, 1.1), 180), [x + 1.75 + 0.35, 0, W / 2 + 0.7])]);
  const roof = prism("x", [[-W / 2 - 0.12, H + F], [-W / 2 - 0.12, H + F + 0.09], [0, H + F + 0.22], [W / 2 + 0.12, H + F + 0.09], [W / 2 + 0.12, H + F]], -L / 2 - 0.12, L / 2 + 0.12, { edge: 0.004 });
  // Cable tray to the hall leaves by the end wall; a satellite dish and radio mast stand on the roof.
  const tray = fuse(...[-0.28, 0.28].map((d) => block([4.5, 0.1, 0.02], [L / 2 + 2.25, F + 2.6, d], { edge: 0 })), ...at(block([0.03, 0.012, 0.56], [L / 2, F + 2.56, 0], { edge: 0 }), Array.from({ length: 15 }, (_, i): Vec3 => [0.15 + i * 0.3, 0, 0])));
  const cables = Array.from({ length: 11 }, (_, i) => sweep([[L / 2 - 0.1, F + 2.58, -0.22 + i * 0.044], [L / 2 + 4.5, F + 2.58, -0.22 + i * 0.044]], 0.014 + (i % 3) * 0.004, { n: 8 }));
  const aerial = [rod("y", 0.038, H + F, H + F + 6.5, { at: [-6.2, 0, -1.2] }), ...[4.4, 5.2, 6.0].map((y) => block([0.02, 0.02, 0.9], [-6.2, H + F + y, -1.2], { edge: 0 })), turn("y", [[0, 0], [0.3, 0.05], [0.46, 0.13], [0.45, 0.14], [0.29, 0.06], [0, 0.01]]).rotate([0, 0, 0]).rotate([48, 0, 0]).translate([5.6, H + F + 0.85, 0.3]), rod("y", 0.03, H + F, H + F + 0.9, { at: [5.6, 0, 0.3] })];
  const spun = sides.map((s) => ({ wall: s.wall.rotate([0, s.a, 0]).translate(s.p), trim: s.trim.rotate([0, s.a, 0]).translate(s.p) }));
  m.still("switchgear", paint("siding", ...spun.map((s) => s.wall)), paint("trim", ...spun.map((s) => s.trim), ...[-1, 1].flatMap((a) => [-1, 1].map((b) => block([0.1, H, 0.1], [(a * L) / 2, F + H / 2, (b * W) / 2], { edge: 0.002 })))), paint("roofing", roof), ...doors, ...units, paint("skid", ...base), paint("concrete", ...piers), ...landing, paint("galvanized", tray, ...aerial), paint("black", ...cables));
  return m;
}

/** Where a header meets the buried main: a 24 in valve worked by gas, its bypass, and a blowdown stack. */
export function sideGate(): Model {
  const m = new Model("side-gate", 0.5);
  const y = 1.2;
  const piping = [
    pipe([[-6.6, -1.3, 0], [-4.4, -1.3, 0], [-2.7, y, 0], [-0.9 + 0.2, y, 0]], 24, { radius: 1.6 }), pipe([[0.7, y, 0], [3.6, y, 0]], 24),
    pipe([[-1.9, y + 0.2, 0], [-1.9, y + 0.75, 0], [-1.9, y + 0.75, -1.5], [-0.34, y + 0.75, -1.5]], 6), pipe([[0.34, y + 0.75, -1.5], [1.9, y + 0.75, -1.5], [1.9, y + 0.75, 0], [1.9, y + 0.2, 0]], 6),
    pipe([[2.7, y + 0.2, 0], [2.7, y + 0.62, 0]], 8), pipe([[2.7, y + 1.28, 0], [2.7, y + 3.9, 0]], 8), turn("y", [[0, 0], [0.18, 0], [0.24, 0.1], [0.24, 0.45], [0, 0.45]]).translate([2.7, y + 3.88, 0]),
  ];
  const main = valve(24, { operator: "gas", body: "piping" });
  const by = shift(valve(6, { operator: "gear", body: "piping" }), [0, y + 0.75, -1.5]);
  const vent = valve(8, { operator: "gear", body: "piping" }).map((p) => p.rotate([0, 0, 90]).rotate([0, 90, 0]).translate([2.7, y + 0.95, 0]));
  m.still("side-gate", paint("piping", ...piping), ...shift(main, [0, y, 0]), ...by, ...vent, ...flanged(24, [-0.6985, y, 0], [1, 0, 0], "piping"), ...flanged(24, [0.6985, y, 0], [1, 0, 0], "piping"), ...support(24, [-1.35, y, 0], 0), ...support(24, [1.6, y, 0], 0), paint("concrete", block([1.6, 0.5, 1.5], [0, -0.22, 0], { edge: 0.02 })), paint("skid", block([0.7, y - 0.62, 0.5], [0, (y - 0.62) / 2, 0])));
  // Closes a header at its far end.
  m.moving("cap", paint("piping", head(OD[24]! / 2, "z", [0, 0, 0], 1), bead(24, [0, 0, 0], [0, 0, 1])));
  m.moving("light", ...mast(9, 2));
  m.moving("post", paint("yellow", bollard([0, 0, 0])));
  return m;
}

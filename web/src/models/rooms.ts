/**
 * The control room: carpet tiles on a raised floor, painted board walls, an acoustic ceiling with slot lights over the
 * consoles, a wall of ten displays, and a glazed partition with the equipment racks behind it.
 */
import { chair, console_, consoleEnd, desk, display, keyboard, monitor, mouse, mug, rack, telephone } from "./furniture";
import { BAYS, CONSOLE, DESK, DISPLAY, from, MONITORS, OWN, RACKS, ROOM, THINGS, type Stood } from "./room-plan";
import { bollard, pipe } from "./kit";
import { bars, block, cut, fuse, Model, paint, prism, rod, sweep, TAU, turn, type Solid, type Vec3 } from "./shop";

const stood = (parts: Solid[], s: Stood): Solid[] => parts.map((p) => (s.lean ? p.translate([0, -0.36, 0]).rotate([(s.lean * 180) / Math.PI, 0, 0]).translate([0, 0.36, 0]) : p).rotate([0, (s.turn * 180) / Math.PI, 0]).translate(s.at));

export function controlRoom(): Model {
  const m = new Model("control-room", 0.04);
  const { wide: w, deep: d, high: h, front } = ROOM;
  const back = front + d;
  const side = w / 2;
  /* The floor: 610 mm carpet tiles, laid quarter turned. */
  const tiles: [Solid[], Solid[]] = [[], []];
  const list: [[Vec3, Vec3][], [Vec3, Vec3][]] = [[], []];
  for (let i = 0; i < Math.ceil((w + 3.4) / 0.61); i++)
    for (let j = 0; j < Math.ceil(d / 0.61); j++) {
      const [x, z] = [-side + (i + 0.5) * 0.61, front + (j + 0.5) * 0.61];
      if (z + 0.3 > back + 0.3) continue;
      list[(i * 7 + j * 3 + ((i * j) % 5)) % 2]!.push([[0.6085, 0.008, 0.6085], [x, -0.004, z]]);
    }
  tiles[0].push(paint("carpet", bars(list[0]!)));
  tiles[1].push(paint("carpetTwo", bars(list[1]!)));
  m.still("floor", ...tiles.flat(), paint("black", block([w + 3.6, 0.02, d], [1.7, -0.016, (front + back) / 2], { edge: 0 })));

  /* The walls, with the partition's opening on the right and a door at the back. */
  const thick = 0.14;
  const glassFrom = -4.2;
  const glassTo = 1.4;
  const wall: Solid[] = [
    paint("plaster", block([w + 2 * thick, h, thick], [0, h / 2, back + thick / 2], { edge: 0 })),
    paint("plaster", block([thick, h, glassFrom - front], [side + thick / 2, h / 2, (front + glassFrom) / 2], { edge: 0 }), block([thick, h, back - glassTo], [side + thick / 2, h / 2, (back + glassTo) / 2], { edge: 0 })),
    paint("plaster", block([thick, h - 2.45, glassTo - glassFrom], [side + thick / 2, (h + 2.45) / 2, (glassFrom + glassTo) / 2], { edge: 0 })),
  ];
  // The displays hang in a dark surround that stands out from the front wall.
  const [dw, dh] = [DISPLAY.across * (DISPLAY.wide + 2 * DISPLAY.bezel), DISPLAY.down * (DISPLAY.high + 2 * DISPLAY.bezel)];
  const surround = cut(block([dw + 0.5, dh + 0.44, 0.3], [0, DISPLAY.middle, front + 0.15], { edge: 0.004 }), block([dw + 0.012, dh + 0.012, 0.4], [0, DISPLAY.middle, front + 0.28], { edge: 0 }));
  // Felt panels take the echo out of the room, on the left wall and either side of the displays.
  const felt = (x: number, z: number, wide: number, along: "x" | "z") => block(along === "x" ? [wide - 0.012, 2.1, 0.035] : [0.035, 2.1, wide - 0.012], [x, 1.62, z], { edge: 0.004 });
  const panels: Solid[] = [];
  for (let i = 0; i < 6; i++) panels.push(felt(-side + 0.018, front + 1.2 + i * 1.22, 1.22, "z"));
  for (const s of [-1, 1]) for (let i = 0; i < 2; i++) panels.push(felt(s * (dw / 2 + 0.95 + i * 1.22), front + 0.018, 1.22, "x"));
  wall.push(paint("felt", ...panels));
  // The walls are let in where these hang, so that their light ends at an edge and not behind it.
  const behind = (x: number, z: number, wide: number, along: "x" | "z") => block(along === "x" ? [wide - 0.012, 2.1, 0.03] : [0.03, 2.1, wide - 0.012], [x, 1.62, z], { edge: 0 });
  const [left, ahead] = [
    Array.from({ length: 6 }, (_, i) => behind(-side - 0.0145, front + 1.2 + i * 1.22, 1.22, "z")),
    [-1, 1].flatMap((s) => [0, 1].map((i) => behind(s * (dw / 2 + 0.95 + i * 1.22), front - 0.0145, 1.22, "x"))),
  ];
  wall.push(paint("plaster", cut(block([thick, h, d], [-side - thick / 2, h / 2, (front + back) / 2], { edge: 0 }), ...left)));
  wall.push(paint("skid", surround), paint("plaster", cut(block([w, h, thick], [0, h / 2, front - thick / 2], { edge: 0 }), ...ahead, block([dw + 0.5, dh + 0.44, 0.04], [0, DISPLAY.middle, front - 0.0195], { edge: 0 }))));
  wall.push(paint("black", block([0.012, 0.1, d], [-side + 0.006, 0.05, (front + back) / 2]), block([w, 0.1, 0.012], [0, 0.05, back - 0.006]), block([w, 0.1, 0.012], [0, 0.05, front + 0.006])));
  // The partition: aluminium frame, three lights and a door.
  const posts: Solid[] = [];
  const run = glassTo - glassFrom;
  for (const t of [0, 0.29, 0.58, 0.8, 1]) posts.push(block([0.1, 2.45, 0.05], [side + thick / 2, 1.225, glassFrom + 0.025 + t * (run - 0.05)], { edge: 0.002 }));
  posts.push(block([0.1, 0.06, run], [side + thick / 2, 2.42, (glassFrom + glassTo) / 2], { edge: 0.002 }), block([0.1, 0.1, run * 0.8], [side + thick / 2, 0.05, glassFrom + run * 0.4], { edge: 0.002 }));
  const leaf = glassFrom + run * 0.9;
  posts.push(...[-1, 1].map((s) => block([0.045, 2.3, 0.07], [side + thick / 2, 1.17, leaf + s * (run * 0.1 - 0.07)], { edge: 0.002 })), block([0.045, 0.2, run * 0.2 - 0.08], [side + thick / 2, 0.12, leaf], { edge: 0.002 }));
  wall.push(paint("aluminium", ...posts), paint("chrome", rod("y", 0.012, 0.75, 1.45, { at: [side + 0.01, 0, leaf - run * 0.1 + 0.12] })));
  // Behind the glass, the equipment room.
  wall.push(paint("white", block([3.4, h, 0.1], [side + 1.8, h / 2, glassFrom - 0.75], { edge: 0 }), block([3.4, h, 0.1], [side + 1.8, h / 2, glassTo + 0.7], { edge: 0 }), block([0.1, h, run + 1.6], [side + 3.45, h / 2, (glassFrom + glassTo) / 2], { edge: 0 })));
  // A door in the back wall, a card reader, and a clock.
  wall.push(paint("wood", block([0.95, 2.13, 0.045], [3.4, 1.07, back - 0.025], { edge: 0.002 })), paint("trim", block([0.06, 2.2, 0.03], [2.895, 1.1, back - 0.015]), block([0.06, 2.2, 0.03], [3.905, 1.1, back - 0.015]), block([1.07, 0.06, 0.03], [3.4, 2.19, back - 0.015])), paint("chrome", rod("x", 0.011, 2.98, 3.1, { at: [0, 1.0, back - 0.1] })), paint("black", block([0.075, 0.12, 0.022], [2.72, 1.15, back - 0.011], { edge: 0.004 })));
  m.still("walls", ...wall);
  m.still("glass", paint("pane", block([0.01, 2.3, run * 0.8 - 0.05], [side + thick / 2, 1.24, glassFrom + run * 0.4], { edge: 0 }), block([0.01, 2.05, run * 0.2 - 0.2], [side + thick / 2, 1.25, leaf], { edge: 0 })));

  /* The ceiling: 610 mm tiles in a T-bar grid, with slot lights in two of its rows, and diffusers. */
  const [cols, rows] = [Math.floor((w + 3.4) / 0.61), Math.floor(d / 0.61)];
  const cloud: [Vec3, Vec3][] = [];
  const lamps: Solid[] = [];
  const grille: Solid[] = [];
  const lit = (i: number, j: number) => (j === 5 || j === 10 || j === 14) && i % 7 !== 6;
  const vent = (i: number, j: number) => (i % 6 === 2 && j % 6 === 2) as boolean;
  for (let i = 0; i <= cols; i++)
    for (let j = 0; j <= rows; j++) {
      const [x, z] = [-side + (i + 0.5) * 0.61, front + (j + 0.5) * 0.61];
      if (vent(i, j)) grille.push(...[0.56, 0.42, 0.28, 0.14].map((s, k) => cut(block([s, 0.012, s], [x, h - 0.004 - k * 0.006, z], { edge: 0.001 }), block([s - 0.05, 0.05, s - 0.05], [x, h, z], { edge: 0 }))));
      else if (lit(i, j)) {
        lamps.push(block([0.612, 0.01, 0.1], [x, h + 0.004, z], { edge: 0 }));
        for (const s of [-1, 1]) cloud.push([[0.594, 0.02, 0.238], [x, h + 0.014, z + s * 0.178]]);
      } else cloud.push([[0.594, 0.02, 0.594], [x, h + 0.014, z]]);
    }
  const grid: [Vec3, Vec3][] = [];
  for (let i = 0; i <= cols + 1; i++) grid.push([[0.015, 0.012, (rows + 1) * 0.61], [-side + i * 0.61, h + 0.002, front + ((rows + 1) * 0.61) / 2]]);
  for (let j = 0; j <= rows + 1; j++) grid.push([[(cols + 1) * 0.61, 0.012, 0.015], [-side + ((cols + 1) * 0.61) / 2, h + 0.0021, front + j * 0.61]]);
  m.still("ceiling", paint("acoustic", bars(cloud)), paint("white", bars(grid), ...grille), paint("lamp", ...lamps));

  /* What stands on the floor, in one piece so that each shades the next. */
  const things: Solid[] = BAYS.flatMap((bay, i) => stood(console_([i > 0, i < BAYS.length - 1]), bay));
  for (const s of [-1, 1]) things.push(...stood(consoleEnd(), { at: from(BAYS[s < 0 ? 0 : 3]!, s * (CONSOLE.wide / 2 + 0.017), 0, 0), turn: BAYS[s < 0 ? 0 : 3]!.turn }));
  things.push(...MONITORS.flatMap((one) => stood(monitor(false), one)), ...stood(desk(), DESK));
  things.push(...OWN.flatMap((one) => stood(monitor(true), one)));
  const make = { keyboard, mouse, telephone, mug, chair };
  for (const [name, spots] of Object.entries(THINGS)) for (const spot of spots) things.push(...stood(make[name as keyof typeof make](), spot));
  m.still("consoles", ...things);
  m.still("racks", ...RACKS.flatMap((r) => stood(rack(), r)));
  const wallOf: Solid[] = [];
  for (let i = 0; i < DISPLAY.across; i++) for (let j = 0; j < DISPLAY.down; j++) wallOf.push(...display().map((p) => p.translate([(i - (DISPLAY.across - 1) / 2) * (DISPLAY.wide + 2 * DISPLAY.bezel), DISPLAY.middle + (j - 0.5) * (DISPLAY.high + 2 * DISPLAY.bezel), front + 0.27])));
  m.still("displays", fuse(...wallOf));
  return m;
}

/**
 * What stands on and beside an office building: a packaged air unit for its roof, the gas service at its wall, and the
 * transformer on its pad. Each stands at its own origin.
 */
export function officeYard(): Model {
  const m = new Model("office-yard", 0.25);
  /* A ten-ton rooftop unit on its curb: coil at one end, two fans over it, the gas heater and filters in the middle. */
  const [w, d, h, lift] = [3.5, 2.15, 1.35, 0.36];
  const unit: Solid[] = [paint("galvanized", cut(block([w - 0.3, lift, d - 0.16], [0, lift / 2, 0], { edge: 0.002 }), block([w - 0.4, 1, d - 0.26], [0, lift / 2, 0], { edge: 0 })))];
  const case_ = cut(block([w, h, d], [0, lift + h / 2, 0], { edge: 0.004 }), block([1.2, h - 0.2, d + 1], [w / 2 - 0.66, lift + h / 2, 0], { edge: 0 }), block([1.2, h - 0.2, 1.7], [w / 2 - 0.4, lift + h / 2, 0], { edge: 0 }), ...[-0.5, 0.5].map((z) => rod("y", 0.36, lift + h - 0.2, lift + h + 0.2, { edge: 0, at: [w / 2 - 0.66, 0, z] })));
  unit.push(paint("enamelGrey", case_));
  // The coils behind their guards.
  const fins: [Vec3, Vec3][] = [];
  for (const s of [-1, 1]) for (let i = 0; i < 46; i++) fins.push([[0.004, h - 0.22, 0.02], [w / 2 - 1.24 + i * 0.0256, lift + h / 2, s * (d / 2 - 0.03)]]);
  for (let i = 0; i < 60; i++) fins.push([[0.02, h - 0.22, 0.004], [w / 2 - 0.03, lift + h / 2, -0.82 + i * 0.0278]]);
  unit.push(paint("skid", bars(fins), ...[-1, 1].map((s) => block([1.18, h - 0.22, 0.02], [w / 2 - 0.66, lift + h / 2, s * (d / 2 - 0.07)])), block([0.02, h - 0.22, 1.66], [w / 2 - 0.07, lift + h / 2, 0])));
  for (const z of [-0.5, 0.5]) {
    const rings = [0.1, 0.18, 0.26, 0.34].map((r) => sweep(Array.from({ length: 40 }, (_, i): Vec3 => [w / 2 - 0.66 + r * Math.cos((i / 40) * TAU), lift + h + 0.05 - r * r * 0.3, z + r * Math.sin((i / 40) * TAU)]), 0.003, { closed: true, n: 6 }));
    unit.push(paint("black", ...rings, ...[0, 60, 120].map((a) => rod("x", 0.004, -0.36, 0.36).rotate([0, a, 0]).translate([w / 2 - 0.66, lift + h + 0.03, z])), rod("y", 0.07, lift + h - 0.14, lift + h - 0.02, { at: [w / 2 - 0.66, 0, z] })));
    unit.push(paint("aluminium", ...[0, 120, 240].map((a) => prism("y", [[0.05, -0.05], [0.33, -0.13], [0.34, 0.06], [0.05, 0.05]], -0.002, 0.002).rotate([18, 0, 0]).rotate([0, a, 0]).translate([w / 2 - 0.66, lift + h - 0.1, z]))));
  }
  // Doors, their handles, the hood that takes in fresh air, and the flue of the heater.
  unit.push(paint("black", ...[-1.72, -0.95, -0.1, 0.44].map((x) => block([0.005, h - 0.1, 0.003], [x, lift + h / 2, d / 2 + 0.0005], { edge: 0 })), ...[-1.05, -0.2, 0.34].map((x) => block([0.03, 0.11, 0.02], [x, lift + h * 0.5, d / 2 + 0.008], { edge: 0.003 }))));
  unit.push(paint("enamelGrey", prism("z", [[-w / 2, lift + 0.55], [-w / 2 - 0.55, lift + 0.55], [-w / 2 - 0.55, lift + 0.75], [-w / 2, lift + h - 0.05]], -0.85, 0.85)));
  unit.push(paint("galvanized", block([0.16, 0.3, 0.2], [0.15, lift + 0.95, d / 2 + 0.09], { edge: 0.003 })), paint("skid", block([0.2, 0.3, 0.1], [-0.55, lift + 0.75, d / 2 + 0.05], { edge: 0.004 })), paint("yellow", pipe([[-0.1, lift + 0.25, d / 2], [-0.1, lift + 0.25, d / 2 + 0.24], [-0.1, 0.12, d / 2 + 0.24], [-0.1, 0.12, d / 2 + 1.2]], 1, { welds: false })));
  m.moving("air unit", ...unit);
  /* The gas service: riser, shutoff, regulator with its vent, a rotary meter between unions, and the run into the wall. */
  const gas: Solid[] = [];
  gas.push(paint("piping", pipe([[-0.9, -0.4, 0.45], [-0.9, 1.05, 0.45], [-0.42, 1.05, 0.45]], 2, { welds: false }), pipe([[-0.18, 1.05, 0.45], [0.2, 1.05, 0.45], [0.2, 0.86, 0.45]], 2, { welds: false }), pipe([[0.2, 0.44, 0.45], [0.2, 0.26, 0.45], [0.72, 0.26, 0.45], [0.72, 1.5, 0.45], [0.72, 1.5, -0.1]], 2, { welds: false })));
  gas.push(paint("bronze", rod("y", 0.045, 0.62, 0.78, { at: [-0.9, 0, 0.45], n: 8 }), rod("z", 0.018, 0.45, 0.53, { at: [-0.9, 0.7, 0] }), block([0.02, 0.05, 0.012], [-0.9, 0.7, 0.535])));
  gas.push(paint("enamelGrey", rod("z", 0.15, 0.36, 0.39, { edge: 0.006, at: [-0.3, 1.18, 0] }), turn("z", [[0, 0.24], [0.06, 0.25], [0.13, 0.36], [0.13, 0.39], [0.06, 0.47], [0.04, 0.58], [0, 0.585]]).translate([-0.3, 1.18, 0]), rod("x", 0.05, -0.43, -0.17, { edge: 0.006, at: [0, 1.05, 0.45] }), rod("y", 0.045, 1.05, 1.1, { at: [-0.3, 0, 0.45] })));
  gas.push(paint("aluminium", rod("z", 0.115, 0.3, 0.62, { edge: 0.01, at: [0.2, 0.65, 0] }), block([0.2, 0.42, 0.24], [0.2, 0.65, 0.44], { edge: 0.012 })), paint("black", rod("z", 0.06, 0.62, 0.7, { edge: 0.006, at: [0.2, 0.65, 0] })), paint("white", rod("z", 0.05, 0.7, 0.703, { edge: 0, at: [0.2, 0.65, 0] })));
  const nutted = (x: number, y: number, axis: "x" | "y") => rod(axis, 0.047, (axis === "x" ? x : y) - 0.022, (axis === "x" ? x : y) + 0.022, { n: 8, edge: 0.003, at: axis === "x" ? [0, y, 0.45] : [x, 0, 0.45] });
  gas.push(paint("zinc", nutted(-0.46, 1.05, "x"), nutted(-0.14, 1.05, "x"), nutted(0.2, 0.89, "y"), nutted(0.2, 0.41, "y")));
  gas.push(paint("concrete", block([2.3, 0.1, 0.9], [-0.05, 0.02, 0.5], { edge: 0.01 })), paint("yellow", bollard([-1.35, 0, 1.1]), bollard([1.2, 0, 1.1])));
  m.moving("gas service", ...gas);
  m.moving("transformer pad", paint("concrete", block([2.1, 0.2, 1.9], [0, 0.05, 0], { edge: 0.015 })), paint("trim", block([1.7, 1.45, 0.95], [0, 0.875, -0.3], { edge: 0.006 }), prism("x", [[0, 0], [0.75, 0], [0.75, 1.25], [0, 1.42]], -0.85, 0.85).translate([0, 0.15, 0.17])), paint("black", block([0.006, 1.2, 0.004], [0, 0.8, 0.921], { edge: 0 }), block([0.05, 0.12, 0.03], [0.07, 0.8, 0.93], { edge: 0.003 })), paint("yellow", block([0.18, 0.13, 0.002], [-0.4, 1.0, 0.9205], { edge: 0 })), paint("skid", bars(Array.from({ length: 26 }, (_, i): [Vec3, Vec3] => [[0.02, 1.0, 0.09], [-0.72 + i * 0.0576, 0.85, -0.82]]))));
  return m;
}

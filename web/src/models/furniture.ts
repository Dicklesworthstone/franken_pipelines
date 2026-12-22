/**
 * What stands in a control room and an office: consoles, task chairs, displays, keyboards, telephones and equipment racks.
 * Sizes are those of ordinary makes: work surfaces 737 mm up, a 27-inch monitor's picture 598 by 336 mm, a 55-inch wall
 * display's 1210 by 680 mm, racks 600 by 1070 by 2000 mm. Every piece stands on the floor at its own origin, facing +z.
 */
import { BEND, CONSOLE, DISPLAY, MONITOR } from "./room-plan";
import { bars, bend, block, bore, cut, fuse, hull, Model, paint, pane, prism, rod, skin, sweep, TAU, type Solid, type Vec3 } from "./shop";

const spow = (x: number, p: number) => Math.sign(x) * Math.abs(x) ** p;
/** An upholstered cushion: rings of rounded section from one end to the other, bent by `lift`. */
function cushion(wide: (t: number) => number, deep: number, thick: (t: number) => number, lift: (x: number, t: number) => Vec3): Solid {
  const [rows, n] = [16, 40];
  return skin(
    Array.from({ length: rows + 1 }, (_, j) => {
      // The ends round off as the sides do.
      const a = (j / rows) * Math.PI;
      const t = (1 - Math.cos(a)) / 2;
      const end = Math.max(0.12, Math.sin(a) ** 0.35);
      return Array.from({ length: n }, (_, i): Vec3 => {
        const b = (i / n) * TAU;
        const x = (wide(t) / 2) * (0.82 + 0.18 * end) * spow(Math.cos(b), 0.34);
        const y = (thick(t) / 2) * end * spow(Math.sin(b), 0.62);
        const o = lift(x, t);
        return [x + o[0], y + o[1], (t - 0.5) * deep + o[2]];
      });
    }),
  );
}

/** A task chair: five-armed base on twin casters, gas lift, tilt mechanism, waterfall seat, meshed back and height-set arms. */
export function chair(): Solid[] {
  const parts: Solid[] = [];
  for (let i = 0; i < 5; i++) {
    const turned = (s: Solid) => s.rotate([0, 72 * i + 18, 0]);
    parts.push(turned(paint("black", hull([[0.03, 0.075, -0.03], [0.03, 0.075, 0.03], [0.03, 0.125, -0.026], [0.03, 0.125, 0.026], [0.31, 0.07, -0.016], [0.31, 0.07, 0.016], [0.31, 0.094, -0.013], [0.31, 0.094, 0.013]]))));
    const wheel = (z: number) => rod("z", 0.029, z - 0.009, z + 0.009, { edge: 0.004, at: [0.322, 0.029, 0] });
    parts.push(turned(paint("rubber", wheel(-0.014), wheel(0.014))), turned(paint("black", block([0.05, 0.03, 0.05], [0.312, 0.054, 0], { edge: 0.006 }), rod("y", 0.006, 0.05, 0.08, { at: [0.305, 0, 0] }))));
  }
  parts.push(paint("black", rod("y", 0.026, 0.07, 0.26, { edge: 0.002 }), rod("y", 0.04, 0.075, 0.13, { edge: 0.006 })), paint("chrome", rod("y", 0.014, 0.25, 0.4)));
  parts.push(paint("black", block([0.17, 0.05, 0.24], [0, 0.4, -0.02], { edge: 0.012, round: 0.03 }), sweep([[0.08, 0.41, 0.03], [0.2, 0.405, 0.04], [0.235, 0.4, 0.04]], 0.006)));
  // The seat falls away at its front edge and dishes a little in the middle.
  const seat = cushion((t) => 0.47 + 0.035 * Math.sin(Math.PI * t), 0.48, () => 0.075, (x, t) => [0, 0.462 + 0.9 * x * x * (0.4 + 0.6 * (1 - t)) - 0.045 * Math.max(0, (t - 0.72) / 0.28) ** 2, 0.02]);
  parts.push(paint("fabric", seat), paint("black", block([0.4, 0.018, 0.38], [0, 0.424, 0], { edge: 0.006, round: 0.06 })));
  // The back: a frame that follows the spine, with mesh stretched across it.
  const spine = (y: number): number => -0.225 - 0.03 * Math.sin(((y - 0.55) / 0.5) * Math.PI) * -1 - 0.16 * Math.max(0, y - 0.72) * (y - 0.52);
  const at = (u: number, v: number): Vec3 => {
    const y = 0.56 + 0.54 * v;
    const half = 0.225 - 0.05 * v * v;
    return [u * half, y, spine(y) + 0.055 * u * u];
  };
  const loop: Vec3[] = [];
  for (let i = 0; i < 48; i++) {
    const a = (i / 48) * TAU;
    loop.push(at(spow(Math.cos(a), 0.5), 0.5 + 0.5 * spow(Math.sin(a), 0.5)));
  }
  parts.push(paint("black", sweep(loop, 0.0105, { closed: true, n: 10 })));
  const weave: Vec3[][] = Array.from({ length: 13 }, (_, j) => Array.from({ length: 13 }, (_, i) => at((i / 6 - 1) * 0.97, 0.02 + (j / 12) * 0.96)));
  parts.push(paint("fabric", ...sheet(weave, 0.002)));
  parts.push(paint("black", sweep(bend([[0, 0.4, -0.12], [0, 0.4, -0.31], [0, 0.62, -0.3], [0, 0.72, -0.262]], 0.06), 0.017), block([0.2, 0.035, 0.02], [0, 0.7, -0.262], { edge: 0.006 })));
  for (const s of [-1, 1]) {
    parts.push(paint("black", sweep(bend([[s * 0.1, 0.415, -0.02], [s * 0.3, 0.415, -0.02], [s * 0.305, 0.63, -0.02]], 0.05), 0.013), block([0.03, 0.16, 0.05], [s * 0.305, 0.57, -0.02], { edge: 0.008 })));
    parts.push(paint("rubber", block([0.085, 0.026, 0.25], [s * 0.295, 0.655, 0.02], { edge: 0.009, round: 0.035 })));
  }
  return parts;
}
/** A thin sheet through a grid of points. */
function sheet(grid: Vec3[][], thick: number): Solid[] {
  const [rows, cols] = [grid.length, grid[0]!.length];
  return Array.from({ length: rows - 1 }, (_, j) => skin(Array.from({ length: cols }, (_, i): Vec3[] => {
    const [a, b] = [grid[j]![i]!, grid[j + 1]![i]!];
    return [[a[0], a[1], a[2] - thick / 2], [a[0], a[1], a[2] + thick / 2], [b[0], b[1], b[2] + thick / 2], [b[0], b[1], b[2] - thick / 2]];
  })));
}

/** One bay of a control console: cabinet, knee space, work surface with a soft nose, and a slotted wall for monitor arms.
 * Its ends are cut to the angle of the joint, so that bays in an arc meet along their whole depth; `ends` says which of
 * them, left and right, meet a neighbour. */
export function console_(ends: [boolean, boolean]): Solid[] {
  const { deep, top } = CONSOLE;
  // Everything is made too long and then cut.
  const w = CONSOLE.wide + 0.2;
  const mitred = (solid: Solid) =>
    ends.reduce((made, meets, i) => {
      const lean = meets ? BEND / 2 : 0;
      return made.trimByPlane([(i ? -1 : 1) * Math.cos(lean), 0, -Math.sin(lean)], 0.0015 - (CONSOLE.wide / 2) * Math.cos(lean));
    }, solid);
  const parts: Solid[] = [];
  parts.push(paint("laminate", mitred(block([w, 0.032, deep - 0.19], [0, top - 0.016, 0.045], { edge: 0.0015 }))));
  parts.push(paint("rubber", mitred(hull([[-w / 2, top, deep / 2 - 0.05], [w / 2, top, deep / 2 - 0.05], [-w / 2, top - 0.032, deep / 2 - 0.05], [w / 2, top - 0.032, deep / 2 - 0.05], [-w / 2, top - 0.004, deep / 2 - 0.012], [w / 2, top - 0.004, deep / 2 - 0.012], [-w / 2, top - 0.022, deep / 2 - 0.004], [w / 2, top - 0.022, deep / 2 - 0.004]]))));
  // The cabinet behind the knees, with vented doors, on a dark plinth.
  parts.push(paint("black", mitred(block([w, 0.09, 0.4], [0, 0.045, -deep / 2 + 0.28]))));
  const vents = bars(Array.from({ length: 22 }, (_, i): [Vec3, Vec3] => [[0.3, 0.006, 0.05], [(i < 11 ? -1 : 1) * CONSOLE.wide * 0.25, 0.16 + (i % 11) * 0.014, -0.5 * deep + 0.51]]));
  parts.push(paint("enamelGrey", cut(mitred(block([w, top - 0.125, 0.46], [0, 0.09 + (top - 0.125) / 2, -deep / 2 + 0.27], { edge: 0.002 })), vents)));
  parts.push(paint("black", ...[-1, 1].map((s) => block([0.004, top - 0.17, 0.004], [s * 0.004, 0.09 + (top - 0.125) / 2, -deep / 2 + 0.501], { edge: 0 })), ...[-1, 1].map((s) => block([0.012, 0.12, 0.014], [s * 0.04, 0.45, -deep / 2 + 0.507], { edge: 0.004 }))));
  // The wall that carries the monitors, with its slots.
  const tall = 0.52;
  parts.push(paint("frame", mitred(block([w, tall, 0.05], [0, top + tall / 2 - 0.05, -deep / 2 + 0.16], { edge: 0.003 }))));
  for (const y of [0.09, 0.33]) parts.push(paint("aluminium", mitred(block([w, 0.05, 0.012], [0, top + y, -deep / 2 + 0.19], { edge: 0.002 }))), paint("black", mitred(block([w, 0.012, 0.003], [0, top + y, -deep / 2 + 0.1968], { edge: 0 }))));
  parts.push(paint("aluminium", mitred(block([w, 0.018, 0.075], [0, top + tall - 0.045, -deep / 2 + 0.16], { edge: 0.004 }))));
  return parts;
}
/** The panel that closes a console's end. */
export function consoleEnd(): Solid[] {
  const { deep, top } = CONSOLE;
  const side = prism("x", pane(deep - 0.02, top + 0.012, 0.05, [0, 0]), -0.016, 0.016, { edge: 0.003 });
  const b = side.boundingBox();
  // Stand it upright whichever way the outline's axes fell.
  const upright = b.max[1] - b.min[1] > b.max[2] - b.min[2] ? side.rotate([90, 0, 0]) : side;
  return [paint("skid", upright.translate([0, (top + 0.012) / 2 + 0.002, 0]))];
}

/** A 27-inch monitor on an arm; its picture is drawn by the page, at `MONITOR.middle` above the arm's foot. */
export function monitor(stand: boolean): Solid[] {
  const { wide, high, middle } = MONITOR;
  const parts = [
    paint("black", cut(block([wide + 0.014, high + 0.02, 0.022], [0, middle - 0.003, 0], { edge: 0.002 }), block([wide, high, 0.02], [0, middle, 0.0195], { edge: 0 })), block([wide * 0.62, high * 0.66, 0.026], [0, middle - 0.01, -0.02], { edge: 0.008, round: 0.02, up: "z" })),
  ];
  if (stand) parts.push(paint("aluminium", block([0.24, 0.008, 0.19], [0, 0.004, -0.05], { edge: 0.002, round: 0.03 }), block([0.05, middle - 0.02, 0.014], [0, (middle - 0.02) / 2 + 0.005, -0.055], { edge: 0.003 }), block([0.09, 0.09, 0.03], [0, middle - 0.02, -0.042], { edge: 0.004 })));
  else parts.push(paint("aluminium", rod("z", 0.018, -0.12, -0.03, { at: [0, middle, 0] }), block([0.1, 0.1, 0.008], [0, middle, -0.036], { edge: 0.001 }), block([0.06, 0.09, 0.02], [0, middle, -0.128], { edge: 0.004 })));
  return parts;
}
export function display(): Solid[] {
  const { wide, high, bezel } = DISPLAY;
  return [paint("black", cut(block([wide + 2 * bezel - 0.0008, high + 2 * bezel - 0.0008, 0.09], [0, 0, -0.045], { edge: 0.0006 }), block([wide, high, 0.004], [0, 0, 0], { edge: 0 })))];
}

/** A full keyboard: six rows of keys, their tops dished by nothing but their own bevel. */
export function keyboard(): Solid[] {
  const parts: Solid[] = [paint("black", block([0.44, 0.012, 0.135], [0, 0.009, 0], { edge: 0.003, round: 0.008 }).rotate([4, 0, 0]))];
  const keys: Solid[] = [];
  const pitch = 0.0191;
  const key = (x: number, z: number, w = 1) => keys.push(hull([[-1, -1], [1, -1], [1, 1], [-1, 1]].flatMap(([p, q]): Vec3[] => [[x + p! * (pitch * w - 0.0014) * 0.5, 0.0145, z + q! * 0.0088], [x + p! * ((pitch * w) / 2 - 0.0026), 0.0215, z + q! * 0.0068 - 0.0006]])));
  const rows: [number, number[]][] = [
    [-2.5, [1, ...Array<number>(12).fill(1.13)]],
    [-1.4, [...Array<number>(13).fill(1), 2]],
    [-0.4, [1.5, ...Array<number>(12).fill(1), 1.5]],
    [0.6, [1.8, ...Array<number>(11).fill(1), 2.2]],
    [1.6, [2.3, ...Array<number>(10).fill(1), 2.7]],
    [2.6, [1.3, 1.3, 1.3, 6.2, 1.3, 1.3, 1.3, 1]],
  ];
  for (const [row, widths] of rows) {
    let x = -0.212;
    for (const w of widths) {
      key(x + (w * pitch) / 2, row * pitch, w);
      x += w * pitch;
    }
    for (let i = 0; i < (row > -2 && row !== 0.6 ? 3 : row < -2 ? 3 : 0); i++) key(0.08 + (i + 0.5) * pitch, row * pitch);
    if (row > -2) for (let i = 0; i < 4; i++) key(0.1435 + (i + 0.5) * pitch, row * pitch);
  }
  parts.push(paint("rubber", ...keys.map((k) => k.rotate([4, 0, 0]))));
  return parts;
}
export const mouse = (): Solid[] => [
  paint(
    "black",
    skin(
      Array.from({ length: 9 }, (_, j) => {
        const t = j / 8;
        const end = Math.max(0.2, Math.sin(Math.PI * Math.min(0.97, Math.max(0.03, t))) ** 0.45);
        return Array.from({ length: 20 }, (_, i): Vec3 => {
          const a = (i / 20) * TAU;
          return [0.031 * end * spow(Math.cos(a), 0.8), Math.max(0, 0.034 * end * (0.75 + 0.25 * Math.sin(Math.PI * t)) * Math.max(-0.02, Math.sin(a))) + (Math.sin(a) < 0 ? 0 : 0.002), (t - 0.5) * 0.112];
        });
      }),
    ),
  ),
  paint("rubber", rod("x", 0.011, -0.003, 0.003, { at: [0, 0.028, 0.026] })),
];
/** A desk telephone, its handset in the cradle. */
export function telephone(): Solid[] {
  const wedge = hull([[-0.1, 0.002, -0.09], [0.1, 0.002, -0.09], [-0.1, 0.002, 0.09], [0.1, 0.002, 0.09], [-0.1, 0.09, -0.08], [0.1, 0.09, -0.08], [-0.1, 0.018, 0.09], [0.1, 0.018, 0.09]]);
  const lean = Math.atan2(0.072, 0.17);
  const on = (s: Solid, x: number, along: number) => s.rotate([(lean * 180) / Math.PI, 0, 0]).translate([x, 0.054 - Math.sin(lean) * along + 0.002, Math.cos(lean) * along + 0.005]);
  const keys: Solid[] = [];
  for (let r = 0; r < 4; r++) for (let c = 0; c < 3; c++) keys.push(on(block([0.014, 0.004, 0.01], [0, 0, 0], { edge: 0.001 }), 0.012 + c * 0.021, 0.012 + r * 0.016));
  const set = on(fuse(block([0.045, 0.02, 0.05], [0, 0.018, -0.075], { edge: 0.006 }), block([0.045, 0.02, 0.05], [0, 0.018, 0.075], { edge: 0.006 }), block([0.034, 0.018, 0.16], [0, 0.026, 0], { edge: 0.006 })), -0.062, 0);
  const wire = Array.from({ length: 90 }, (_, i): Vec3 => {
    const t = i / 89;
    return [-0.075 - 0.06 * Math.sin(Math.PI * t) + 0.005 * Math.cos(t * 90), 0.007 + 0.004 * (1 + Math.sin(t * 90)) * 0.6, 0.07 - 0.15 * t];
  });
  return [paint("black", wedge, set, sweep(wire, 0.0016, { n: 5 })), paint("enamelGrey", ...keys), paint("glass", on(block([0.07, 0.003, 0.038], [0, 0, 0], { edge: 0.0005 }), 0.034, -0.045))];
}
export const mug = (): Solid[] => [paint("white", cut(rod("y", 0.041, 0, 0.095, { edge: 0.002 }), bore("y", 0.037, 0.006, 0.1)), sweep(bend([[0.038, 0.076, 0], [0.068, 0.076, 0], [0.068, 0.026, 0], [0.037, 0.022, 0]], 0.02), 0.0045)), paint("cocoa", rod("y", 0.0368, 0.05, 0.078, { edge: 0 }))];

/** An equipment rack with a perforated door: servers, a switch and its patch cords behind it. */
export function rack(): Solid[] {
  const [w, d, h] = [0.6, 1.07, 2.0];
  const parts: Solid[] = [paint("black", cut(block([w, h, d], [0, h / 2 + 0.04, 0], { edge: 0.003 }), block([w - 0.05, h - 0.09, d - 0.1], [0, h / 2 + 0.04, 0.09], { edge: 0 })), block([w - 0.04, 0.04, d - 0.04], [0, 0.02, 0]))];
  // Everything in the frame is a whole number of 44.45 mm units.
  const u = 0.04445;
  let at = 0.13;
  const face = 0.44;
  const list = [4, 2, 2, 2, 1, 1, 2, 2, 1, 1, 1, 2, 2, 4, 1, 2, 2, 2];
  list.forEach((n, i) => {
    const tall = n * u;
    parts.push(paint(i % 4 === 1 ? "enamelGrey" : "skid", block([0.445, tall - 0.002, 0.6], [0, at + tall / 2, face - 0.3], { edge: 0.001 })));
    if (n > 1) parts.push(paint("black", bars(Array.from({ length: 14 }, (_, k): [Vec3, Vec3] => [[0.004, tall * 0.7, 0.004], [-0.18 + k * 0.0277, at + tall / 2, face + 0.001]]))));
    else parts.push(paint("rubber", bars(Array.from({ length: 24 }, (_, k): [Vec3, Vec3] => [[0.012, 0.011, 0.004], [-0.195 + k * 0.017, at + tall / 2, face + 0.001]]))));
    at += tall;
  });
  // A frame round the door; its mesh is too fine to cut and is drawn as a pattern on a sheet of its own.
  parts.push(paint("black", cut(block([w - 0.01, h - 0.06, 0.02], [0, h / 2 + 0.04, d / 2 + 0.012], { edge: 0.003 }), block([w - 0.09, h - 0.15, 0.05], [0, h / 2 + 0.04, d / 2 + 0.012], { edge: 0 })), block([0.018, 0.2, 0.02], [w / 2 - 0.045, 1.05, d / 2 + 0.03], { edge: 0.004 })));
  return parts;
}
/** A plain desk with a privacy panel, 1524 by 762 mm. */
export function desk(): Solid[] {
  const [w, d, top] = [1.524, 0.762, 0.737];
  return [
    paint("laminate", block([w, 0.028, d], [0, top - 0.014, 0], { edge: 0.002, round: 0.01 })),
    paint("frame", ...[-1, 1].flatMap((s) => [block([0.05, top - 0.05, 0.08], [s * (w / 2 - 0.12), (top - 0.05) / 2 + 0.02, 0], { edge: 0.003 }), block([0.06, 0.025, d - 0.1], [s * (w / 2 - 0.12), 0.0125, 0], { edge: 0.004 }), block([0.05, 0.03, d - 0.16], [s * (w / 2 - 0.12), top - 0.045, 0], { edge: 0.002 })]), block([w - 0.3, 0.04, 0.03], [0, top - 0.05, 0])),
    paint("fabric", block([w - 0.02, 0.42, 0.022], [0, top + 0.12, -d / 2 + 0.02], { edge: 0.005 })),
    paint("frame", block([0.39, 0.56, 0.5], [w / 2 - 0.36, 0.3, 0.04], { edge: 0.003 })),
    paint("black", ...[0.42, 0.24].map((y) => block([0.36, 0.004, 0.003], [w / 2 - 0.36, y, 0.291], { edge: 0 }))),
  ];
}

export function furniture(): Model {
  const m = new Model("furniture", 0.05);
  m.moving("chair", ...chair());
  m.moving("desk monitor", ...monitor(true));
  m.moving("keyboard", ...keyboard());
  m.moving("mouse", ...mouse());
  m.moving("telephone", ...telephone());
  m.moving("mug", ...mug());
  m.moving("desk", ...desk());
  return m;
}

/**
 * What an operator sits in and holds: a sprung seat with its consoles, the control sticks, gauges, pedals and lamps.
 * Metres, facing +x with z to the operator's right. The seat stands about the middle of its cushion's top.
 */
import { SEAT } from "./spread-plan";
import { block, cast, face, meet, paint, prism, rod, round, sweep, turn, type Solid, type Vec3 } from "./shop";
import type { Parts } from "./kit";

/** The seat over a floor `floor` metres below its cushion: bellows over the suspension, and unless `plain` a console at each hand. */
export function seat(floor: number, plain = false): Parts {
  const cushion = cast(
    ([x, y, z]) => meet(0.04, x + 0.25, 0.27 - x, 0.255 - Math.abs(z), y + 0.13, 0.03 * Math.min(1, Math.abs(z) / 0.25) ** 3 - 0.045 * Math.max(0, (x - 0.12) / 0.15) ** 2 - y),
    { min: [-0.29, -0.17, -0.29], max: [0.31, 0.07, 0.29] },
    0.02,
  );
  // The back is padded at the loins and at each side, and narrows to the shoulders.
  const wide = (y: number) => 0.25 - 0.06 * Math.max(0, (y - 0.32) / 0.32) ** 2;
  const back = cast(
    ([x, y, z]) => meet(0.035, x + 0.1, 0.028 * Math.exp(-(((y - 0.2) / 0.13) ** 2)) + 0.04 * Math.min(1, Math.abs(z) / 0.25) ** 3 - x, wide(y) - Math.abs(z), y + 0.02, 0.64 - y),
    { min: [-0.14, -0.06, -0.29], max: [0.1, 0.68, 0.29] },
    0.02,
  );
  const rest = cast(([x, y, z]) => meet(0.035, x + 0.085, 0.012 - x, 0.14 - Math.abs(z), y - 0.69, 0.86 - y), { min: [-0.12, 0.65, -0.18], max: [0.05, 0.9, 0.18] }, 0.02);
  const lean = (s: Solid) => s.rotate([0, 0, 11]).translate([-0.23, 0.02, 0]);
  const [low, high] = [floor + 0.06, -0.14];
  const ribs = Array.from({ length: 6 }, (_, i) => block([i % 2 ? 0.33 : 0.39, (high - low) / 6 + 0.002, i % 2 ? 0.31 : 0.37], [0, low + ((i + 0.5) * (high - low)) / 6, 0], { edge: 0.01, round: 0.05 }));
  const [sx, sy, sz] = SEAT.stick;
  const sides = [-1, 1].flatMap((s) => [
    paint("black", block([0.32, 0.05, 0.085], [0.05, 0.2, s * sz], { edge: 0.014, round: 0.035 })),
    paint("skid", block([0.19, 0.1, 0.13], [sx, sy - 0.05, s * sz], { edge: 0.012, round: 0.03 }), block([0.055, 0.3, 0.035], [-0.03, 0.03, s * (sz - 0.022)], { edge: 0.006 }), block([0.34, 0.045, 0.04], [0.13, 0.13, s * sz], { edge: 0.006 })),
    // A rubber boot round the foot of the stick, and a row of switches ahead of it.
    paint("rubber", turn("y", [[0, 0], [0.046, 0], [0.038, 0.01], [0.041, 0.018], [0.03, 0.028], [0.033, 0.036], [0.015, 0.05], [0, 0.05]]).translate([sx, sy, s * sz])),
    paint("black", ...[-0.04, -0.013, 0.014, 0.041].map((z) => block([0.024, 0.009, 0.018], [sx + 0.072, sy + 0.003, s * sz + z], { edge: 0.002 }))),
  ]);
  return [
    paint("black", cushion, lean(back), lean(rest)),
    paint("chrome", ...[-0.07, 0.07].map((z) => lean(rod("y", 0.006, 0.6, 0.74, { at: [-0.035, 0, z] })))),
    paint("rubber", ...ribs),
    paint("skid", block([0.46, 0.06, 0.44], [0, floor + 0.03, 0], { edge: 0.008 }), block([0.44, 0.03, 0.42], [0, -0.135, 0], { edge: 0.006 })),
    ...(plain ? [] : sides),
    // Belt reels at the hips.
    paint("black", ...[-1, 1].map((s) => block([0.09, 0.08, 0.035], [-0.2, -0.03, s * 0.275], { edge: 0.006 }))),
  ];
}

/** A control stick about its pivot, standing along +y: its grip is moulded to the palm, with two buttons under the thumb. */
export function stick(): Parts {
  const g = SEAT.grip;
  return [
    paint("chrome", rod("y", 0.008, 0, g - 0.03)),
    paint("black", sweep([[0, g - 0.06, 0], [0, g - 0.045, 0], [0, g - 0.02, 0], [0.002, g + 0.01, 0], [0.004, g + 0.04, 0], [0.004, g + 0.062, 0], [0.004, g + 0.07, 0]], (t) => 0.0195 + 0.003 * Math.sin(t * Math.PI * 2.2) + (t > 0.7 ? 0.004 : 0) - (t > 0.97 ? 0.006 : 0), { n: 20 })),
    paint("red", rod("y", 0.005, 0, 0.004).translate([-0.006, g + 0.07, 0.006])),
    paint("yellow", rod("y", 0.005, 0, 0.004).translate([-0.006, g + 0.07, -0.007])),
  ];
}

/** A round gauge set in a panel at `at`, facing `to`: `shows` is how far round its needle stands, 0 to 1. */
export function gauge(at: Vec3, to: Vec3, shows: number, r = 0.034): Parts {
  const put = (s: Solid) => face(s, at, to);
  const marks = Array.from({ length: 9 }, (_, i) => block([0.0016, 0.0006, r * 0.22], [0, 0.0012, -r * 0.8], { edge: 0 }).rotate([0, 135 - (270 * i) / 8, 0]));
  return [
    paint("chrome", put(turn("y", round([[r, -0.02], [r + 0.007, -0.02], [r + 0.007, 0.005], [r, 0.005]], 0.002)))),
    paint("black", put(rod("y", r, -0.01, 0.001, { edge: 0 }))),
    paint("white", ...marks.map(put)),
    paint("red", put(block([0.002, 0.0008, r * 0.95], [0, 0.0022, -r * 0.33], { edge: 0 }).rotate([0, 135 - 270 * shows, 0]))),
  ];
}

/** A ribbed foot pedal at `at`, its face turned `to`, on an arm hung from `from`. */
export const pedal = (at: Vec3, to: Vec3, from: Vec3): Parts => [
  paint("rubber", face(prism("y", round([[-0.045, -0.07], [0.045, -0.07], [0.045, 0.07], [-0.045, 0.07]], 0.014), -0.004, 0.006), at, to), ...[-0.045, -0.015, 0.015, 0.045].map((z) => face(block([0.076, 0.004, 0.008], [0, 0.008, z], { edge: 0.001 }), at, to))),
  paint("steel", sweep([from, [from[0] + (at[0] - from[0]) * 0.2, (from[1] + at[1]) / 2, at[2]], [at[0] + 0.01, at[1] - 0.008, at[2]]], 0.009, { n: 8 })),
];

/** A work lamp on its bracket, unlit in daylight. */
export function lamp(at: Vec3, to: Vec3, r = 0.07): Parts {
  const put = (s: Solid) => face(s, at, to);
  return [
    paint("black", put(turn("y", round([[0, -0.075], [r * 0.55, -0.07], [r * 0.95, -0.02], [r * 1.08, 0], [r * 1.08, 0.014], [r * 0.96, 0.014], [r * 0.96, 0.002], [0, 0.002]], 0.002))), put(block([0.03, 0.02, 0.03], [0, -0.08, 0]))),
    paint("polished", put(rod("y", r * 0.94, 0, 0.004, { edge: 0 }))),
    paint("pane", put(rod("y", r * 0.95, 0.007, 0.011, { edge: 0 }))),
  ];
}

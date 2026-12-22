/** Gears made from the solver's own tooth outline (web/machines/src/gear.rs), and the angles that set tooth to gap. */
import { CrossSection, prism, TAU, type Outline, type Solid, type Vec2 } from "./shop";

/** Asks the solver for the numbers of a shape. */
export type Shapes = (kind: "tooth", teeth: number, module: number, angle: number, shift: number, backlash: number) => number[];
const ANGLE = (20 * Math.PI) / 180;

/** A whole spur gear, a tooth centred on +x at angle zero, turned on by `rest`. */
export function gear(shapes: Shapes, teeth: number, module: number, rest = 0, backlash = module * 0.02): Outline {
  const flat = shapes("tooth", teeth, module, ANGLE, 0, backlash);
  const out: Outline = [];
  for (let t = 0; t < teeth; t++) {
    const a = (TAU * t) / teeth + rest;
    const [c, s] = [Math.cos(a), Math.sin(a)];
    for (let i = 0; i < flat.length; i += 2) out.push([flat[i]! * c - flat[i + 1]! * s, flat[i]! * s + flat[i + 1]! * c]);
  }
  return out;
}
/** The angle at which a driven gear of `z2` teeth meets a driver of `z1` standing at `angle`; `bearing` points from driver to driven. */
export const driven = (z1: number, angle: number, bearing: number, z2: number) => bearing + Math.PI + (Math.PI - z1 * (angle - bearing)) / z2;

/** Stands something made along +z upright, so that a turn about +z becomes the same turn about +y. */
export const upright = (s: Solid, y = 0): Solid => s.rotate([-90, 0, 0]).translate([0, y, 0]);
/** Lays something made along +z along +x, turning the same way: its +x then points to -z, and its +y stays up. */
export const along = (s: Solid, x = 0): Solid => s.rotate([0, 90, 0]).translate([x, 0, 0]);

/** A gear of this width about z = 0, its teeth slanted by `helix` radians a metre. */
export const drawn = (outline: Outline, wide: number, helix = 0): Solid =>
  helix ? CrossSection.evenOdd([outline]).extrude(wide, 6, (helix * wide * 360) / TAU).rotate([0, 0, (-helix * wide * 180) / TAU]).translate([0, 0, -wide / 2]) : prism("z", outline, -wide / 2, wide / 2, { edge: 0.0003 });

/** A mitre gear: teeth on a cone of 45 degrees whose point is at the origin, its big end at z = -r. */
export function mitre(shapes: Shapes, teeth: number, module: number, face: number, rest = 0): Solid {
  const r = (teeth * module) / 2;
  const small = (r - face) / r;
  return CrossSection.evenOdd([gear(shapes, teeth, module, rest)]).extrude(face, 0, 0, [small, small]).translate([0, 0, -r]);
}

/**
 * A right-handed worm along +z about its middle: `starts` threads whose section along the axis is the rack of the
 * wheel's module. A thread stands on +x where z = 0.
 */
export function worm(starts: number, module: number, r: number, long: number): Solid {
  const pitch = Math.PI * module;
  const lead = starts * pitch;
  const outline: Outline = [];
  const n = 36 * starts;
  for (let i = 0; i < n; i++) {
    const a = (TAU * i) / n;
    // How far along the axis from the middle of the nearest thread this side of the worm stands.
    const off = Math.abs((((a / TAU) * lead + pitch / 2) % pitch) - pitch / 2);
    const h = Math.max(-1.25 * module, Math.min(module, (pitch / 4 - off) / Math.tan(ANGLE)));
    outline.push([(r + h) * Math.cos(a), (r + h) * Math.sin(a)]);
  }
  const turns = long / lead;
  // The section turns with the thread: a right-hand screw turns on as it goes along.
  return CrossSection.evenOdd([outline]).extrude(long, Math.ceil(turns * 26), turns * 360).rotate([0, 0, (-turns * 360) / 2]).translate([0, 0, -long / 2]);
}

/* ---------- Figures ---------- */

const bow = (cx: number, cy: number, rx: number, ry: number, from: number, to: number, n = 16): Vec2[] =>
  Array.from({ length: n + 1 }, (_, i) => {
    const a = ((from + ((to - from) * i) / n) * Math.PI) / 180;
    return [cx + rx * Math.cos(a), cy + ry * Math.sin(a)];
  });
/** The strokes of the ten figures in a box one wide and 1.6 high. */
const STROKES: Vec2[][][] = [
  [bow(0.5, 0.8, 0.38, 0.72, 0, 360, 28)],
  [[[0.22, 1.24], [0.56, 1.52], [0.56, 0.08]]],
  [[...bow(0.5, 1.12, 0.38, 0.4, 170, -32), [0.12, 0.08], [0.9, 0.08]]],
  [bow(0.46, 1.16, 0.36, 0.36, 150, -88), bow(0.46, 0.45, 0.4, 0.37, 90, -150)],
  [[[0.7, 0.08], [0.7, 1.52], [0.1, 0.5], [0.93, 0.5]]],
  [[[0.84, 1.52], [0.24, 1.52], [0.17, 0.88]], bow(0.47, 0.54, 0.41, 0.46, 135, -148)],
  [bow(0.5, 0.52, 0.38, 0.44, 0, 360, 24), [[0.12, 0.56], [0.2, 1.02], [0.42, 1.36], [0.74, 1.53]]],
  [[[0.1, 1.52], [0.9, 1.52], [0.4, 0.08]]],
  [bow(0.5, 1.17, 0.32, 0.35, 0, 360, 24), bow(0.5, 0.45, 0.39, 0.37, 0, 360, 24)],
  [bow(0.5, 1.08, 0.38, 0.44, 0, 360, 24), [[0.88, 1.04], [0.8, 0.58], [0.58, 0.24], [0.26, 0.07]]],
];
/** A figure `tall` high standing about the origin, as a flat shape. */
export function figure(k: number, tall: number, weight = 0.17) {
  const s = tall / 1.6;
  const dot = (r: number, [x, y]: Vec2): Vec2[] => Array.from({ length: 10 }, (_, i) => [x + r * Math.cos((TAU * i) / 10), y + r * Math.sin((TAU * i) / 10)]);
  const links = STROKES[k]!.flatMap((line) => line.slice(1).map((p, i) => CrossSection.hull([[dot(weight / 2, line[i]!)], [dot(weight / 2, p)]])));
  return CrossSection.union(links).translate([-0.5, -0.8]).scale([s, s]);
}

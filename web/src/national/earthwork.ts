/**
 * The dig a pipe lies open in: a pit with walls laid back by a bucket and a lip that crumbles, the heap that came out of it,
 * and the clods that rolled about. The shapes are plain numbers here; `earthworks` puts the site's own worked earth on them.
 *
 * Everything is in the dig's own frame: x along the pipe, z across it with the visitor on the +z side, y up.
 */
import * as THREE from "three";
import { crumb, lumpy, scatter, Sheet } from "../scene/earth";

/** Metres the wall leans back for each metre it is deep, and how far the lip stands inside the hole taken out of the ground. */
const LEAN = 0.3, INSET = 0.3;
/** Metres of loose soil thrown out past that hole. */
const THROWN = 0.65;
/** Points from the middle of the floor out to the thrown soil. */
const FLOOR = 9, WALL = 16, LIP = 10;
export const OUT = FLOOR + WALL + LIP + 1;
/** Metres across for each metre up on a heap of loose soil, and how much more room soil takes once it is dug. */
const REST = 0.67, SWELL = 1.25;

export interface Pit {
  /** Half the length and half the width of the hole taken out of the ground, and the radius of its corners. */
  half: [number, number];
  round: number;
  /** Metres from the ground to the floor where the ground is level. */
  deep: number;
  /** Heights of the ground and of the floor. */
  top(x: number, z: number): number;
  bottom(x: number): number;
}
export interface Point { x: number; y: number; z: number; shade: number; cut: number; deep: number }

/** The corners' radius that leaves the floor of a hole this deep a corner of its own. */
export const rounded = (deep: number) => LEAN * deep + INSET + 0.15;
/** How far the floor's edge stands inside the hole. */
export const inside = (deep: number) => LEAN * deep + INSET;

/** Metres from the edge of the hole to a place: less than nothing inside it. */
export function beyond({ half, round }: Pick<Pit, "half" | "round">, x: number, z: number): number {
  const a = Math.abs(x) - half[0] + round, b = Math.abs(z) - half[1] + round;
  return Math.hypot(Math.max(0, a), Math.max(0, b)) + Math.min(0, Math.max(a, b)) - round;
}

/** The hole's edge walked round once: `n` places with the way out of it. It starts behind the visitor, where the seam is hid. */
export function edge({ half, round }: Pick<Pit, "half" | "round">, n: number): { x: number; z: number; out: [number, number]; gone: number }[] {
  const [a, b] = [half[0] - round, half[1] - round], arc = (Math.PI / 2) * round;
  // Along the near side towards +x, round the end, back along the far side, and home.
  const legs: [long: number, at: (s: number) => [number, number, number, number]][] = [
    [a, (s) => [s, half[1], 0, 1]],
    [arc, (s) => [a + round * Math.sin(s / round), b + round * Math.cos(s / round), Math.sin(s / round), Math.cos(s / round)]],
    [2 * b, (s) => [half[0], b - s, 1, 0]],
    [arc, (s) => [a + round * Math.cos(s / round), -b - round * Math.sin(s / round), Math.cos(s / round), -Math.sin(s / round)]],
    [2 * a, (s) => [a - s, -half[1], 0, -1]],
    [arc, (s) => [-a - round * Math.sin(s / round), -b - round * Math.cos(s / round), -Math.sin(s / round), -Math.cos(s / round)]],
    [2 * b, (s) => [-half[0], -b + s, -1, 0]],
    [arc, (s) => [-a - round * Math.cos(s / round), b + round * Math.sin(s / round), -Math.cos(s / round), Math.sin(s / round)]],
    [a, (s) => [-a + s, half[1], 0, 1]],
  ];
  const whole = legs.reduce((sum, [long]) => sum + long, 0);
  return Array.from({ length: n + 1 }, (_, i) => {
    let s = (whole * i) / n, k = 0;
    while (k < legs.length - 1 && s > legs[k]![0]) s -= legs[k++]![0];
    const [x, z, u, v] = legs[k]![1](Math.min(s, legs[k]![0]));
    return { x, z, out: [u, v], gone: i === n ? 0 : (whole * i) / n };
  });
}

/** Point `k` of OUT on the way from the middle of the floor to the thrown soil, by way of one place on the edge. */
export function dug(pit: Pit, at: ReturnType<typeof edge>[number], k: number): Point {
  const { half, deep, top, bottom } = pit, { x: ex, z: ez, out: [u, v], gone: s } = at, wide = half[1] * 2 + 0.3;
  const go = (d: number): [number, number] => [ex + u * d, ez + v * d];
  const floor = go(-inside(deep));
  if (k <= FLOOR) {
    // From a spine down the middle of the floor out to the foot of the wall, grooved by the bucket's teeth, with crumbs there.
    const out = k / FLOOR, spine = Math.max(0, half[0] - half[1]), x0 = Math.max(-spine, Math.min(spine, floor[0]));
    const x = x0 + (floor[0] - x0) * out, z = floor[1] * out;
    const groove = 0.012 * Math.cos(z * 21) * (0.5 + crumb(x / 1.7, 5)), crumbs = out ** 5 * (0.05 + 0.13 * crumb(s / 0.4, 11));
    return { x, z, y: bottom(x) + groove + 0.012 * lumpy(x, z + 40) + crumbs, shade: Math.min(0.6, (deep / wide) * 0.55), cut: 0.85 - 0.5 * out ** 5, deep };
  }
  // A lump gone from the lip here and there, a hand or two deep, and never as far as the ground that is left standing.
  const lost = Math.max(0, crumb(s / 0.62, 90) - 0.5) * 0.42;
  if (k <= FLOOR + WALL) {
    const up = ((k - FLOOR) / WALL) ** 0.85, broken = Math.max(0, (up - 0.6) / 0.4) ** 2;
    // The bucket's side cutters score the wall in shallow arcs, one to a pass.
    const score = 0.011 * Math.sin((s * 0.9 + (1 - up) * deep * 0.55 + 0.25 * crumb(s / 2.1, 90)) * (Math.PI * 2 / 0.34));
    const [x, z] = go(-inside(deep) + LEAN * deep * up + score * (1 - broken) + 0.026 * lumpy(s, up * deep * 1.2 + 90) * (1 - broken) + broken * (lost + 0.05 * crumb(s / 0.17, 93)));
    const ground = top(x, z), low = bottom(x), y = low + (ground - low) * up - broken * (0.03 + 0.05 * crumb(s / 0.21, 98)) + (up < 0.1 ? (1 - up * 10) * (0.05 + 0.13 * crumb(s / 0.4, 11)) : 0);
    return { x, z, y, shade: Math.min(0.6, (Math.max(0, ground - y) / wide) * 0.55), cut: 1 - broken * 0.85, deep: ground - y };
  }
  // Thrown soil lies over the rim of the ground and thins out past it, ragged, until it goes under.
  const start = -INSET + lost + 0.05, way = (k - FLOOR - WALL) / LIP, d = start + (THROWN - start) * way ** 1.15, [x, z] = go(d);
  const past = Math.max(0, d) / THROWN, rough = lumpy(x + 11, z + 7);
  return { x, z, y: top(x, z) + (0.03 + 0.045 * (rough + 1)) * (1 - past) - (k === OUT - 1 ? 0.12 : 0.05 * past), shade: 0.1 * Math.max(0, -rough), cut: 0, deep: 0 };
}

export interface Heap {
  /** The middle of the heap across the dig, and its half length and half width at the foot. */
  z: number;
  half: [number, number];
  high: number;
  /** Metres of soil over the ground: nothing or less where there is none. */
  over(x: number, z: number): number;
}
/** What came out of the pit, less what the pipes take up, each so many metres across, lying on the far side at its slope of rest. */
export function heap({ half, deep }: Pick<Pit, "half" | "deep">, pipes: readonly number[]): Heap {
  const across = deep * (2 * (half[1] - INSET) - LEAN * deep), area = Math.max(0.4, across - pipes.reduce((sum, od) => sum + (Math.PI * od * od) / 4, 0)) * SWELL;
  // A heap higher than a man would hide the country, and a crew would lay the rest further along.
  const high = Math.min(1.7, Math.sqrt(area * REST)), foot = high / REST, long = half[0] - 1.2 - foot * 0.5, z = -(half[1] + 2.3 + foot);
  return {
    z,
    high,
    half: [long + foot * 1.2, foot * 1.2],
    over(x, at) {
      const ridge = 0.35 * (crumb(x / 2.6 + 9, 25) - 0.5), off = Math.hypot(Math.max(0, Math.abs(x) - long), at - z - ridge);
      const top = high * (0.82 + 0.2 * crumb(x / 3.1 + 5, 5) + 0.12 * crumb(x / 1.3 + 5, 15));
      return Math.min(top - REST * off * (0.93 + 0.14 * crumb(x / 0.9 + 5, at > z ? 35 : 45)), top * 0.93);
    },
  };
}

/** The pit, the heap and the loose clods, to be put where the dig's frame lies. */
export function earthworks(pit: Pit, spoil: Heap): THREE.Group {
  const group = new THREE.Group(), { half, top } = pit;
  const round = edge(pit, Math.ceil((4 * (half[0] + half[1])) / 0.09)), hole = new Sheet(round.length, OUT);
  round.forEach((at, i) => {
    for (let k = 0; k < OUT; k++) {
      const p = dug(pit, at, k);
      hole.put(i, k, p.x, p.y, p.z, p.shade, p.cut, p.deep);
    }
  });
  hole.done();

  const [long, wide] = spoil.half.map((h) => h + 0.15) as [number, number], [p, q] = [Math.round((long * 2) / 0.11) + 1, Math.round((wide * 2) / 0.11) + 1], pile = new Sheet(p, q);
  for (let i = 0; i < p; i++)
    for (let k = 0; k < q; k++) {
      const x = ((i / (p - 1)) * 2 - 1) * long, z = spoil.z + ((k / (q - 1)) * 2 - 1) * wide, y = spoil.over(x, z), rough = lumpy(x + 20, z);
      pile.put(i, k, x, top(x, z) + (y > 0.02 ? y + rough * Math.min(0.07, y * 0.3) : -0.1), z, y > 0.02 ? 0.12 * Math.max(0, -rough) : 0);
    }
  pile.done();

  // Clods that rolled to the heap's foot or lie on it, sit along the lip, or fell back in and reached the floor.
  const loose = scatter(900, 47, (next, size) => {
    const pick = next();
    if (pick < 0.6) {
      const x = (next() * 2 - 1) * (long + 0.5), z = spoil.z + (next() + next() - 1) * (wide + 0.7);
      return new THREE.Vector3(x, top(x, z) + Math.max(0, spoil.over(x, z)) + 0.02 + size * 0.25, z);
    }
    const at = round[Math.floor(next() * (round.length - 1))]!;
    if (pick < 0.85) {
      const d = next() ** 1.6 * 1.1 - 0.1, x = at.x + at.out[0] * d, z = at.z + at.out[1] * d;
      return new THREE.Vector3(x, top(x, z) + (d < THROWN ? 0.05 * (1 - Math.max(0, d) / THROWN) : 0) + size * 0.3, z);
    }
    const p = dug(pit, at, 5 + Math.floor(next() * (FLOOR - 4)));
    return new THREE.Vector3(p.x, p.y + size * 0.3, p.z);
  });
  group.add(hole.mesh, pile.mesh, loose);
  return group;
}

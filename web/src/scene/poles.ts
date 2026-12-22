/**
 * Utility poles along a town's streets and all that hangs between them: the power company's wires on top, the
 * transformers that feed the houses, telephone and cable below, a drop to every home, and the street lamps. Each span
 * hangs as deep as its weight and the pull it was strung to make it.
 */
import * as THREE from "three";
import { claddingMaterial, Copies, Frame, Sheet, tint, type Cover, type Tint } from "./cladding";
import type { Built, TownScene } from "./town";
import { slack, strands, type Strand } from "./wires";

/** Forty-foot poles of class 4, set six feet in the ground. */
const POLE = { tall: 10.36, foot: 0.155, head: 0.085, apart: 38 };
/** Each line's radius, its weight in newtons a metre and the pull it is strung to. */
const LINES = {
  /** 1/0 ACSR, 0.398 in through. */
  primary: { r: 0.005, weight: 2.12, pull: 2600 },
  /** Two insulated wires twisted round a bare one. */
  secondary: { r: 0.015, weight: 6.1, pull: 3100 },
  /** Cables lashed to a steel strand. */
  telephone: { r: 0.021, weight: 8.8, pull: 4400 },
  drop: { r: 0.008, weight: 2.8, pull: 480 },
} as const;
/** Heights up the pole. */
const UP = { arm: POLE.tall - 0.28, top: POLE.tall + 0.2, neutral: POLE.tall - 1.5, secondary: POLE.tall - 2.0, can: POLE.tall - 2.55, lamp: 7.6, cable: 6.35, telephone: 6.0 };
const [WOOD, STEEL, CAN, BROWN, GLASS] = ["#6b5b49", "#9a9d9a", "#a4a8a6", "#4a3027", "#d8dcd6"].map(tint) as [Tint, Tint, Tint, Tint, Tint];

/** A round post or can between two heights, with a lid. */
function round(f: Frame, cover: Cover, colour: Tint, x: number, z: number, y0: number, y1: number, r0: number, r1: number, n = 12) {
  const at = (i: number, r: number, y: number) => [x + r * Math.cos((i / n) * 6.2832), y, z - r * Math.sin((i / n) * 6.2832)] as const;
  for (let i = 0; i < n; i++) f.poly(cover, colour, [at(i, r0, y0), at(i + 1, r0, y0), at(i + 1, r1, y1), at(i, r1, y1)]);
  f.poly(cover, colour, Array.from({ length: n }, (_, i) => at(i, r1, y1)));
}
/** The frame's x runs along the crossarm, away from the street. */
const made = (draw: (f: Frame) => void) => {
  const f = new Frame(new Sheet(), [0, 0, 0], 0);
  draw(f);
  return f.sheet.geometry();
};
const radius = (y: number) => POLE.foot + ((POLE.head - POLE.foot) * y) / POLE.tall;
const insulator = (f: Frame, x: number, y: number) => {
  round(f, "paint", STEEL, x, 0, y - 0.16, y - 0.06, 0.012, 0.012, 6);
  round(f, "paint", BROWN, x, 0, y - 0.08, y - 0.04, 0.062, 0.07, 10);
  round(f, "paint", BROWN, x, 0, y - 0.04, y + 0.03, 0.045, 0.032, 10);
};
const post = () =>
  made((f) => {
    round(f, "paint", WOOD, 0, 0, -0.4, POLE.tall, radius(-0.4), POLE.head, 14);
    insulator(f, 0, UP.top);
    // Clevises that carry the neutral and the secondary, and the bolts of the cables below.
    for (const y of [UP.neutral, UP.secondary, UP.cable, UP.telephone]) f.box("paint", STEEL, -radius(y) - 0.05, -radius(y) + 0.02, y - 0.04, y + 0.04, -0.03, 0.03, "");
    // The ground wire under its moulding.
    f.box("paint", STEEL, -0.02, 0.02, -0.2, 2.6, radius(1) - 0.01, radius(1) + 0.025, "yz");
  });
const arm = () =>
  made((f) => {
    f.box("paint", WOOD, -1.22, 1.22, UP.arm - 0.06, UP.arm + 0.06, POLE.head, POLE.head + 0.095, "");
    for (const s of [-1, 1]) {
      f.poly("paint", STEEL, [[s * 0.03, UP.arm - 0.62, POLE.head + 0.1], [s * 0.07, UP.arm - 0.62, POLE.head + 0.1], [s * 0.68, UP.arm, POLE.head + 0.1], [s * 0.64, UP.arm, POLE.head + 0.1]]);
      insulator(f, s * 1.08, UP.arm + 0.22);
    }
  });
const can = () =>
  made((f) => {
    const x = radius(UP.can) + 0.3;
    f.box("paint", STEEL, 0.05, x, UP.can + 0.1, UP.can + 0.16, -0.05, 0.05, "").box("paint", STEEL, 0.05, x, UP.can + 0.66, UP.can + 0.72, -0.05, 0.05, "");
    round(f, "paint", CAN, x, 0, UP.can, UP.can + 0.82, 0.225, 0.225, 18);
    round(f, "paint", CAN, x, 0, UP.can + 0.82, UP.can + 0.87, 0.24, 0.2, 18);
    round(f, "paint", BROWN, x, 0, UP.can + 0.87, UP.can + 1.1, 0.05, 0.03, 8);
    for (const z of [-0.1, 0, 0.1]) f.box("paint", STEEL, x + 0.21, x + 0.3, UP.can + 0.6, UP.can + 0.64, z - 0.015, z + 0.015, "");
    // Its fused cutout, on the arm's side of the pole.
    f.box("paint", BROWN, x - 0.18, x - 0.12, UP.can + 1.3, UP.can + 1.65, -0.03, 0.03, "");
  });
const lamp = () =>
  made((f) => {
    const n = 7;
    const at = (t: number): [number, number] => [-0.1 - 1.9 * t, UP.lamp + 0.55 * Math.sin((t * Math.PI) / 2)];
    for (let i = 0; i < n; i++) {
      const [[x0, y0], [x1, y1]] = [at(i / n), at((i + 1) / n)];
      for (const z of [-0.03, 0.03]) f.poly("paint", STEEL, [[x0, y0 - 0.03, z], [x1, y1 - 0.03, z], [x1, y1 + 0.03, z], [x0, y0 + 0.03, z]]);
      f.poly("paint", STEEL, [[x0, y0 + 0.03, 0.03], [x0, y0 + 0.03, -0.03], [x1, y1 + 0.03, -0.03], [x1, y1 + 0.03, 0.03]]).poly("paint", STEEL, [[x0, y0 - 0.03, 0.03], [x1, y1 - 0.03, 0.03], [x1, y1 - 0.03, -0.03], [x0, y0 - 0.03, -0.03]]);
    }
    const y = UP.lamp + 0.55;
    f.box("paint", STEEL, -2.6, -1.95, y - 0.05, y + 0.06, -0.13, 0.13, "y").box("paint", GLASS, -2.55, -2.1, y - 0.075, y - 0.05, -0.1, 0.1, "Y");
  });

interface Pole {
  x: number;
  y: number;
  z: number;
  /** Bearing of its crossarm, away from the street; and the way the street runs. */
  turn: number;
  way: readonly [number, number];
  three: boolean;
  road: number;
}
/** `clear` says whether a pole may stand somewhere; `reach` is how far from `eye` any are drawn. */
export function poles(town: Pick<TownScene, "roads" | "blocks">, o: { height(x: number, z: number): number; clear(x: number, z: number): boolean; level: number; eye: readonly [number, number]; reach: number }): THREE.Group {
  const group = new THREE.Group();
  const lines: Pole[][] = [];
  town.roads.forEach(({ width, line }, road) => {
    if (width < 5 || width > 20) return;
    const marks = [0];
    for (let i = 1; i < line.length; i++) marks.push(marks[i - 1]! + Math.hypot(line[i]![0] - line[i - 1]![0], line[i]![1] - line[i - 1]![1]));
    const long = marks.at(-1)!;
    if (long < 45) return;
    const side = (Math.round(line[0]![0] * 7 + line[0]![1] * 13) & 1) * 2 - 1;
    const count = Math.max(1, Math.round((long - 14) / POLE.apart));
    const row: Pole[] = [];
    for (let k = 0; k <= count; k++) {
      // A pole that would stand in a drive or a doorway goes a few steps along.
      for (const shift of [0, 3, -3, 6, -6, 9]) {
        const s = Math.min(long - 1, Math.max(1, 7 + (k * (long - 14)) / count + shift));
        const i = Math.max(1, marks.findIndex((m) => m >= s));
        const [a, b] = [line[i - 1]!, line[i]!];
        const t = (s - marks[i - 1]!) / (marks[i]! - marks[i - 1]! || 1);
        const way = [(b[0] - a[0]) / (marks[i]! - marks[i - 1]!), (b[1] - a[1]) / (marks[i]! - marks[i - 1]!)] as const;
        const off = side * (width / 2 + 0.85);
        const [x, z] = [a[0] + (b[0] - a[0]) * t - way[1] * off, a[1] + (b[1] - a[1]) * t + way[0] * off];
        if (Math.hypot(x - o.eye[0], z - o.eye[1]) > o.reach || !o.clear(x, z)) continue;
        row.push({ x, y: o.height(x, z), z, turn: Math.atan2(side * way[0], -side * way[1]), way, three: long > 500, road });
        break;
      }
    }
    if (row.length) lines.push(row);
  });

  const [posts, arms, cans, lamps] = [new Copies(), new Copies(), new Copies(), new Copies()];
  const all = lines.flat();
  all.forEach((p, i) => {
    const f = new Frame(new Sheet(), [p.x, p.y, p.z], p.turn);
    posts.add(f, 0, 0, 0, 1, 1);
    if (p.three) arms.add(f, 0, 0, 0, 1, 1);
    if (i % 3 === 1) cans.add(f, 0, 0, 0, 1, 1);
    if (i % 2 === 0) lamps.add(f, 0, 0, 0, 1, 1);
  });
  for (const [copies, shape] of [[posts, post], [arms, arm], [cans, can], [lamps, lamp]] as const) {
    const mesh = copies.mesh(shape(), claddingMaterial());
    mesh.castShadow = true;
    group.add(mesh);
  }

  const bare: Strand[] = [];
  const black: Strand[] = [];
  const spot = (p: Pole, x: number, y: number) => new THREE.Vector3(p.x + x * Math.cos(p.turn), p.y + y, p.z + x * Math.sin(p.turn));
  const string = (to: Strand[], a: THREE.Vector3, b: THREE.Vector3, { r, weight, pull }: (typeof LINES)[keyof typeof LINES], n = 12) => to.push(slack(a, b, (weight * a.distanceToSquared(b)) / (8 * pull), r, n));
  const span = (a: Pole, b: Pole) => {
    // Arms of two rows may face opposite ways; the outer wires keep to their own sides.
    const same = Math.cos(a.turn - b.turn) > 0 ? 1 : -1;
    string(bare, spot(a, 0, UP.top), spot(b, 0, UP.top), LINES.primary);
    if (a.three && b.three) for (const s of [-1.08, 1.08]) string(bare, spot(a, s, UP.arm + 0.22), spot(b, s * same, UP.arm + 0.22), LINES.primary);
    const near = (p: Pole, y: number) => spot(p, -radius(y) - 0.05, y);
    string(bare, near(a, UP.neutral), near(b, UP.neutral), LINES.primary);
    string(black, near(a, UP.secondary), near(b, UP.secondary), LINES.secondary);
    string(black, near(a, UP.cable), near(b, UP.cable), LINES.telephone);
    string(black, near(a, UP.telephone), near(b, UP.telephone), LINES.telephone);
  };
  for (const row of lines) for (let i = 0; i + 1 < row.length; i++) if (Math.hypot(row[i]!.x - row[i + 1]!.x, row[i]!.z - row[i + 1]!.z) < 2.2 * POLE.apart) span(row[i]!, row[i + 1]!);
  // Where one street carries on as another, so do the wires.
  const ends = lines.flatMap((row) => (row.length > 1 ? [row[0]!, row.at(-1)!] : row));
  const joined = new Set<Pole>();
  for (const a of ends) {
    if (joined.has(a)) continue;
    const next = ends
      .filter((b) => b.road !== a.road && !joined.has(b))
      .map((b) => ({ b, d: Math.hypot(a.x - b.x, a.z - b.z) }))
      .filter(({ b, d }) => d < 1.3 * POLE.apart && d > 4 && Math.abs(a.way[0] * b.way[0] + a.way[1] * b.way[1]) > 0.9)
      .sort((p, q) => p.d - q.d)[0];
    if (!next) continue;
    span(a, next.b);
    joined.add(a).add(next.b);
  }

  /* A drop to each house from the nearest pole, to just under the eaves on the side it comes from. */
  const homes = new Map<number, Built>();
  for (const b of town.blocks) if (b.part === "home" && b.detail) if (!homes.has(b.whole) || b.long * b.wide > homes.get(b.whole)!.long * homes.get(b.whole)!.wide) homes.set(b.whole, b);
  for (const b of homes.values()) {
    const p = all.reduce<Pole | undefined>((best, q) => (!best || Math.hypot(q.x - b.x, q.z - b.z) < Math.hypot(best.x - b.x, best.z - b.z) ? q : best), undefined);
    if (!p || Math.hypot(p.x - b.x, p.z - b.z) > 42) continue;
    const [c, s] = [Math.cos(b.turn), Math.sin(b.turn)];
    const [u, v] = [(p.x - b.x) * c + (p.z - b.z) * s, (p.z - b.z) * c - (p.x - b.x) * s];
    const [eu, ev] = [Math.max(-b.long + 0.4, Math.min(b.long - 0.4, u)), Math.max(-b.wide + 0.4, Math.min(b.wide - 0.4, v))];
    const wall = new THREE.Vector3(b.x + eu * c - ev * s, b.base - o.level + b.eave - 0.5, b.z + eu * s + ev * c);
    string(black, spot(p, 0, UP.secondary), wall, LINES.drop, 10);
    string(black, spot(p, 0, UP.telephone), wall.clone().setY(wall.y - 0.45), LINES.drop, 10);
  }
  group.add(strands(bare, "#8f9392"), strands(black, "#17181a", undefined, 0));
  return group;
}

/**
 * A town built over what the laser survey measured: every building stands where it stands, as long, as wide and as tall as
 * it is, under the roof it has. The survey sees no walls, so siding, brick, windows and doors are what such a building has
 * in a Pennsylvania river town: a storey to each 2.7 metres, a window to each bay, the door on the street side.
 */
import * as THREE from "three";
import type { Block, Land, Town } from "../land/land";
import type { Planted } from "./forest";
import { claddingMaterial, Copies, Frame, Sheet, tint, type Cover, type P3, type Tint } from "./cladding";
import { SPECIES, type Name } from "./species";

/* ---------- Windows, made once and set in many walls ---------- */

const WHITE = tint("#e6e3da");
/** A double-hung window a metre wide and a metre and a half high, its sill at the origin: casing, sashes and sill. */
function windowFrame(): THREE.BufferGeometry {
  const f = new Frame(new Sheet(), [0, 0, 0], 0);
  const [w, h] = [0.5, 1.5];
  for (const s of [-1, 1]) f.box("paint", WHITE, Math.min(s * w, s * (w + 0.1)), Math.max(s * w, s * (w + 0.1)), -0.02, h, 0, 0.032, "yz");
  f.box("paint", WHITE, -w - 0.12, w + 0.12, h, h + 0.13, 0, 0.04, "z").box("paint", WHITE, -w - 0.15, w + 0.15, h + 0.13, h + 0.155, 0, 0.075, "z");
  f.box("paint", WHITE, -w - 0.13, w + 0.13, -0.065, -0.015, 0, 0.085, "z").box("paint", WHITE, -w - 0.09, w + 0.09, -0.16, -0.065, 0, 0.03, "z");
  // The upper sash stands in front of the lower one.
  const sash = (y0: number, y1: number, z: number) => {
    for (const s of [-1, 1]) f.box("paint", WHITE, Math.min(s * w, s * (w - 0.05)), Math.max(s * w, s * (w - 0.05)), y0, y1, 0, z, "yYz");
    f.box("paint", WHITE, -w + 0.05, w - 0.05, y0, y0 + 0.055, 0, z, "xXz").box("paint", WHITE, -w + 0.05, w - 0.05, y1 - 0.045, y1, 0, z, "xXz");
  };
  sash(h / 2 - 0.02, h, 0.026);
  sash(-0.015, h / 2 + 0.025, 0.014);
  return f.sheet.geometry();
}
function doorFrame(): THREE.BufferGeometry {
  const f = new Frame(new Sheet(), [0, 0, 0], 0);
  const [w, h] = [0.46, 2.08];
  for (const s of [-1, 1]) f.box("paint", WHITE, Math.min(s * w, s * (w + 0.12)), Math.max(s * w, s * (w + 0.12)), 0, h, 0, 0.045, "yz");
  f.box("paint", WHITE, -w - 0.14, w + 0.14, h, h + 0.16, 0, 0.055, "z").box("paint", WHITE, -w - 0.17, w + 0.17, h + 0.16, h + 0.19, 0, 0.1, "z");
  return f.sheet.geometry();
}
let pane: THREE.MeshPhysicalMaterial | undefined;
/** Window glass by day: dark, bright where it mirrors the sky, with a blind or curtains some way behind it. */
function paneMaterial(): THREE.MeshPhysicalMaterial {
  if (pane) return pane;
  const m = new THREE.MeshPhysicalMaterial({ color: "#ffffff", roughness: 0.045, ior: 1.72 });
  m.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nvarying vec2 vPane;\nvarying vec2 vBig;\nvarying vec3 vLean;\nflat varying float vOwn;").replace("#include <begin_vertex>", `#include <begin_vertex>
vPane = uv;
vec3 mAt = instanceMatrix[3].xyz;
vOwn = fract(sin(dot(mAt, vec3(12.9898, 39.425, 78.233))) * 43758.5453);
vBig = vec2(length(instanceMatrix[0].xyz), length(instanceMatrix[1].xyz));
mat3 mTurn = mat3(normalize(instanceMatrix[0].xyz), normalize(instanceMatrix[1].xyz), normalize(instanceMatrix[2].xyz));
vLean = (inverse(modelMatrix) * vec4(cameraPosition, 1.0)).xyz - (instanceMatrix * vec4(position, 1.0)).xyz;
vLean = vLean * mTurn;`);
    shader.fragmentShader = shader.fragmentShader.replace("#include <common>", "#include <common>\nvarying vec2 vPane;\nvarying vec2 vBig;\nvarying vec3 vLean;\nflat varying float vOwn;").replace("#include <color_fragment>", `#include <color_fragment>
{
  // Where the line of sight meets the plane of the blind, and the far wall of the room.
  vec2 lean = -vLean.xy / max(0.05, vLean.z) / vBig;
  vec2 hung = vPane + lean * 0.09;
  float kind = fract(vOwn * 7.3), drop = 0.12 + 0.75 * fract(vOwn * 23.7);
  vec3 room = vec3(0.014, 0.016, 0.018);
  vec2 back = vPane + lean * 2.6;
  room += vec3(0.05, 0.045, 0.036) * step(abs(back.x - 0.5), 1.6) * step(back.y, 1.4) * step(-0.3, back.y) * (0.4 + 0.6 * fract(vOwn * 91.0));
  float cloth = 0.0;
  vec3 stuff = vec3(0.42, 0.40, 0.35);
  if (kind < 0.42) {
    // A roller shade or slats, let down part of the way.
    cloth = step(1.0 - drop, hung.y);
    if (kind < 0.2) stuff *= 0.72 + 0.28 * smoothstep(0.1, 0.4, abs(fract(hung.y * vBig.y * 1.5 / 0.05) - 0.5));
  } else if (kind < 0.8) {
    // Curtains drawn back to either side, gathered in folds.
    float side = abs(hung.x - 0.5), edge = 0.24 + 0.09 * sin(hung.y * 3.0 + vOwn * 9.0);
    cloth = smoothstep(edge, edge + 0.02, side);
    stuff = mix(stuff, vec3(0.30, 0.24, 0.20), fract(vOwn * 57.0)) * (0.7 + 0.3 * sin(hung.x * vBig.x * 88.0 + vOwn * 40.0));
  }
  diffuseColor.rgb = mix(room, stuff * 0.62, cloth);
}`);
  };
  return (pane = m);
}

/* ---------- What the survey's blocks are ---------- */

const chance = (a: number, b = 0) => {
  const s = Math.sin(a * 127.1 + b * 311.7 + 1.37) * 43758.5453;
  return s - Math.floor(s);
};
const pick = <T>(list: readonly T[], r: number): T => list[Math.min(list.length - 1, Math.floor(r * list.length))]!;
const area = (b: Block) => 4 * b.long * b.wide;
/** Height of a roof over the ground beside it, at a place on the block's own axes. */
function climb(b: Block, u: number, v: number): number {
  const up = {
    flat: 0,
    gable: 1 - Math.abs(v) / b.wide,
    cross: 1 - Math.min(Math.abs(v) / b.wide, Math.abs(u) / b.long),
    hip: Math.min(b.wide - Math.abs(v), b.long - Math.abs(u)) / Math.min(b.wide, b.long),
    lean: (b.wide - v) / (2 * b.wide),
  }[b.roof];
  return b.eave + b.rise * up;
}
type Part = "home" | "porch" | "garage" | "shed" | "hall" | "store" | "canopy";
export interface Built extends Block {
  part: Part;
  /** Buildings whose blocks touch share a number, and so their colours. */
  whole: number;
  /** Way to the nearest street. */
  street: readonly [number, number];
  /** 2 near the camera, down to 0 far off. */
  detail: number;
}

const SIDING = ["#d9d6cb", "#e4e0d2", "#c9ccc6", "#b9c0c2", "#d8cda9", "#a9b3a4", "#c4b79c", "#8f9ba3", "#cfd3cf", "#ddd3b8", "#9a8f7e", "#e9e6db", "#7f8d86", "#b5a184"].map(tint);
const BRICKS = ["#7d4030", "#8a4a36", "#6f3a2e", "#93573f", "#84503f"].map(tint);
const SHINGLES = ["#4b4a49", "#57524c", "#3f4144", "#5d5145", "#666361", "#4e463e", "#50565a"].map(tint);
const METALS = ["#8e9596", "#a7aaa5", "#6f7c80", "#7d3f34", "#4f6156"].map(tint);
const PANELS = ["#c4c1b4", "#b4b8b5", "#a79f8c", "#d2cfc4", "#8f9a9e"].map(tint);
const DOORS = ["#7a2a22", "#2d4636", "#263a52", "#4b3426", "#d5d1c5", "#1f2224"].map(tint);
const BASE = tint("#918d84");
const STONE = tint("#b7b1a2");
const DECK = tint("#8c8578");
const WALK = tint("#a8a398");
const TAR = tint("#6d6b66");
const DARK = tint("#24272a");

export interface TownScene {
  group: THREE.Group;
  /** Every tree the survey found, as species that line such streets. */
  trees: Planted[];
  /** Whether a place lies in the surveyed square, where no tree is made up. */
  holds(x: number, z: number): boolean;
  /** Middles of the garages' doors and the way out of them, for drives. */
  drives: { from: [number, number]; to: [number, number] }[];
  blocks: Built[];
  /** The streets near enough to matter. */
  roads: { width: number; line: (readonly [number, number])[] }[];
  /** Height of what one stands on there: a bridge's deck, or the ground. */
  height(x: number, z: number): number;
  bridges: Bridge[];
  /** Whether a place is within `more` of a building's edge, or of a street's. */
  inside(x: number, z: number, more?: number): boolean;
  onStreet(x: number, z: number, more?: number): boolean;
  /** One line from `from` to `to` along the two streets that meet at `via`, each named by where it ends. */
  through(via: readonly [number, number], from: readonly [number, number], to: readonly [number, number]): (readonly [number, number])[];
}

/** The surveyed square's trees, and whether a place lies in that square. Country metres. */
export function townTrees(land: Land, data: Town, street: (x: number, z: number) => boolean): Pick<TownScene, "trees" | "holds"> {
  const trees = data.trees.flatMap((t, i): Planted[] => {
    const slim = t.crown / t.tall;
    const r = chance(i, 1);
    const name: Name = slim < 0.2 && t.tall > 7 && r < 0.75 ? (r < 0.4 ? "whitePine" : "hemlock") : t.tall < 5.5 && slim < 0.45 && r < 0.4 ? "redcedar" : pick(street(t.x, t.z) ? (["sugarMaple", "redMaple", "redMaple", "sugarMaple", "redOak"] as Name[]) : (["sugarMaple", "redMaple", "redOak", "tulipTree", "sweetBirch", "redMaple", "whitePine"] as Name[]).filter((n) => n in SPECIES), chance(i, 2));
    const y = land.height(t.x, t.z);
    return [{ name, at: [t.x, y - 0.12, t.z], size: t.tall / SPECIES[name].open.height, turn: chance(i, 3) * 6.283, chance: chance(i, 4), open: true }];
  });
  const box = { x: data.trees.reduce((m, t) => [Math.min(m[0]!, t.x), Math.max(m[1]!, t.x)], [1e9, -1e9]), z: data.trees.reduce((m, t) => [Math.min(m[0]!, t.z), Math.max(m[1]!, t.z)], [1e9, -1e9]) };
  return { trees, holds: (x, z) => x > box.x[0]! && x < box.x[1]! && z > box.z[0]! && z < box.z[1]! };
}

/** Builds the town round a place. All that comes back is in metres from `at`, with `level` as height 0. */
export function buildTown(land: Land, data: Town, o: { at: readonly [number, number]; level: number; eye: readonly [number, number]; also?: readonly [number, number]; near?: number; reach?: number }): TownScene {
  const { at, level, eye, also = eye, near = 190, reach = 2000 } = o;
  const group = new THREE.Group();
  const sheets = new Map<string, Sheet>();
  /** Faces go in tiles of 120 metres, so that those behind the camera are never drawn. */
  const sheetAt = (x: number, z: number) => {
    const key = `${Math.floor(x / 120)}/${Math.floor(z / 120)}`;
    let s = sheets.get(key);
    if (!s) sheets.set(key, (s = new Sheet()));
    return s;
  };
  const [frames, panes, doors] = [new Copies(), new Copies(), new Copies()];

  /* Which blocks touch, and what each one is. */
  const all: Built[] = data.blocks
    .filter((b) => Math.hypot(b.x - at[0], b.z - at[1]) < reach)
    .map((b) => {
      const [x, z] = [b.x - at[0], b.z - at[1]];
      const d = Math.min(Math.hypot(x - eye[0], z - eye[1]), Math.hypot(x - also[0], z - also[1]));
      return { ...b, x, z, part: "home" as Part, whole: -1, street: [0, 1] as const, detail: d < near ? 2 : d < near * 2.6 ? 1 : 0 };
    });
  const grid = new Map<string, Built[]>();
  const CELL = 24;
  for (const b of all) {
    const r = Math.hypot(b.long, b.wide) + 1;
    for (let i = Math.floor((b.x - r) / CELL); i <= Math.floor((b.x + r) / CELL); i++)
      for (let j = Math.floor((b.z - r) / CELL); j <= Math.floor((b.z + r) / CELL); j++) {
        const cell = grid.get(`${i}/${j}`);
        if (cell) cell.push(b);
        else grid.set(`${i}/${j}`, [b]);
      }
  }
  /** A place on a block's own axes. */
  const own = (b: Block, x: number, z: number): [number, number] => {
    const [c, s] = [Math.cos(b.turn), Math.sin(b.turn)];
    return [(x - b.x) * c + (z - b.z) * s, (z - b.z) * c - (x - b.x) * s];
  };
  const over = (x: number, z: number, not?: Block): Built[] =>
    (grid.get(`${Math.floor(x / CELL)}/${Math.floor(z / CELL)}`) ?? []).filter((b) => {
      if (b === not) return false;
      const [u, v] = own(b, x, z);
      return Math.abs(u) < b.long && Math.abs(v) < b.wide;
    });
  const place = (b: Block, u: number, v: number): [number, number] => [b.x + u * Math.cos(b.turn) - v * Math.sin(b.turn), b.z + u * Math.sin(b.turn) + v * Math.cos(b.turn)];
  const SIDES = [[0, 1], [0, -1], [1, 0], [-1, 0]] as const;
  /** Blocks just beyond one side. */
  const beyond = (b: Built, [p, q]: readonly [number, number], out = 0.6): Built[] => {
    const found = new Set<Built>();
    for (const t of [-0.7, 0, 0.7]) for (const n of over(...place(b, p ? p * (b.long + out) : t * b.long, q ? q * (b.wide + out) : t * b.wide), b)) found.add(n);
    return [...found];
  };
  let wholes = 0;
  for (const b of all) {
    if (b.whole >= 0) continue;
    const todo = [b];
    b.whole = wholes;
    for (let k = 0; k < todo.length; k++)
      for (const n of [...SIDES.flatMap((s) => beyond(todo[k]!, s)), ...over(todo[k]!.x, todo[k]!.z, todo[k]!)])
        if (n.whole < 0) {
          n.whole = wholes;
          todo.push(n);
        }
    wholes++;
  }
  const groups: Built[][] = Array.from({ length: wholes }, () => []);
  for (const b of all) groups[b.whole]!.push(b);
  const roads = land.roads.map(({ width, line }) => ({ width, line: Array.from({ length: line.length / 2 }, (_, i) => [line[2 * i]! - at[0], line[2 * i + 1]! - at[1]] as const) })).filter((r) => r.line.some(([x, z]) => Math.hypot(x, z) < reach + 300));
  /** The nearest point of any street, and how far it is. */
  const toStreet = (x: number, z: number, wide = 0) => {
    let best = { d: 1e9, x: 0, z: 1, width: 0 };
    for (const { width, line } of roads) {
      if (width < wide) continue;
      for (let i = 0; i + 1 < line.length; i++) {
        const [[ax, az], [bx, bz]] = [line[i]!, line[i + 1]!];
        const l = (bx - ax) ** 2 + (bz - az) ** 2 || 1;
        const t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / l));
        const [px, pz] = [ax + t * (bx - ax), az + t * (bz - az)];
        const d = Math.hypot(px - x, pz - z);
        if (d < best.d) best = { d, x: px, z: pz, width };
      }
    }
    return best;
  };
  const drives: TownScene["drives"] = [];
  for (const g of groups) {
    const main = g.reduce((a, b) => (area(b) * (b.eave + b.rise) > area(a) * (a.eave + a.rise) ? b : a));
    const s = toStreet(main.x, main.z, 5);
    const way = [(s.x - main.x) / (s.d || 1), (s.z - main.z) / (s.d || 1)] as const;
    const total = g.reduce((n, b) => n + area(b), 0);
    const large = area(main) > 330 || (main.roof === "flat" && area(main) > 95) || (main.use >= 1 && main.use <= 5 && area(main) > 210);
    for (const b of g) {
      b.street = way;
      const thin = 2 * Math.min(b.long, b.wide);
      if (b === main) b.part = large ? (main.eave + main.rise > 5.2 && main.roof === "flat" && area(main) < 1100 ? "store" : "hall") : total < 14 ? "shed" : g.length === 1 && b.eave < 3.4 && area(b) < 85 && s.d > 15 ? "garage" : "home";
      else if (b.eave < 4.1 && thin < 4.2 && area(b) < 70 && climb(main, 0, 0) > climb(b, 0, 0) + 0.7) b.part = "porch";
      else b.part = large ? (b.eave > 5 && b.roof === "flat" ? "store" : "hall") : "home";
    }
    // A canopy over filling pumps: a flat roof on its own, higher than a garage's and open below.
    if (g.length <= 2 && main.roof === "flat" && main.use !== 0 && main.eave > 3.6 && main.eave < 5.6 && total < 130) for (const b of g) b.part = "canopy";
  }

  /* ---------- Building them ---------- */

  for (const b of all) {
    const f = new Frame(sheetAt(b.x, b.z), [b.x, b.base - level, b.z], b.turn);
    const seed = b.whole;
    const home = b.part === "home" || b.part === "porch" || b.part === "garage" || b.part === "shed";
    const bricked = home ? chance(seed, 1) < 0.17 : b.part === "store" ? chance(seed, 1) < 0.9 : chance(seed, 1) < 0.3;
    const wall: [Cover, Tint] = bricked ? ["brick", pick(BRICKS, chance(seed, 2))] : home ? ["lap", pick(SIDING, chance(seed, 2))] : b.part === "store" ? ["block", pick(PANELS, chance(seed, 2))] : ["seam", pick(PANELS, chance(seed, 2))];
    const slope = b.rise / (b.roof === "lean" ? 2 * b.wide : b.roof === "hip" ? Math.min(b.wide, b.long) : b.wide);
    const roof: [Cover, Tint] = b.roof === "flat" ? ["gravel", TAR] : home && slope > 0.16 ? ["shingle", pick(SHINGLES, chance(seed, 3))] : ["seam", pick(METALS, chance(seed, 3))];
    const trim = home ? (chance(seed, 4) < 0.85 ? WHITE : pick(DOORS, chance(seed, 5))) : STONE;
    const parapet = b.roof === "flat" && (b.part === "store" || b.part === "hall");
    const eaves = b.part === "porch" || b.part === "canopy" ? 0 : parapet ? 0 : b.roof === "flat" ? 0.12 : home ? Math.min(0.42, 0.16 * Math.min(b.long, b.wide)) : 0.22;
    const [L, W] = [b.long - eaves, b.wide - eaves];
    const thick = home ? 0.17 : 0.24;

    /* The roof: a slab that follows the survey, with its edges boxed in. */
    const [l, w] = [b.long, b.wide];
    const top = (u: number, v: number): P3 => [u, climb(b, u, v), v];
    const mid = Math.max(0, l - w);
    const midv = Math.max(0, w - l);
    const faces: P3[][] = {
      flat: [[top(-l, w), top(l, w), top(l, -w), top(-l, -w)]],
      gable: [[top(-l, w), top(l, w), top(l, 0), top(-l, 0)], [top(l, -w), top(-l, -w), top(-l, 0), top(l, 0)]],
      cross: ([[1, 1], [-1, 1], [1, -1], [-1, -1]] as const).flatMap(([p, q]) => {
        const [o_, a, c, d] = [top(0, 0), top(p * l, 0), top(p * l, q * w), top(0, q * w)];
        return p * q > 0 ? [[o_, c, a], [o_, d, c]] : [[o_, a, c], [o_, c, d]];
      }),
      hip: [[top(-l, w), top(l, w), top(mid, midv), top(-mid, midv)], [top(l, -w), top(-l, -w), top(-mid, -midv), top(mid, -midv)], [top(l, w), top(l, -w), top(mid, -midv), top(mid, midv)], [top(-l, -w), top(-l, w), top(-mid, midv), top(-mid, -midv)]],
      lean: [[top(-l, w), top(l, w), top(l, -w), top(-l, -w)]],
    }[b.roof];
    if (parapet) {
      const [lip, deck] = [b.eave, b.eave - 0.55];
      f.laid("gravel", roof[1], [[-L, deck, W], [L, deck, W], [L, deck, -W], [-L, deck, -W]]);
      for (const [x0, x1, z0, z1] of [[-L, L, W - 0.25, W], [-L, L, -W, -W + 0.25], [L - 0.25, L, -W + 0.25, W - 0.25], [-L, -L + 0.25, -W + 0.25, W - 0.25]] as const) {
        f.box(wall[0], wall[1], x0 + 0.01, x1 - 0.01, deck, lip - 0.06, z0 + 0.01, z1 - 0.01, "yY");
        f.box("paint", trim, x0 - 0.04, x1 + 0.04, lip - 0.06, lip, z0 - 0.04, z1 + 0.04, b.detail ? "" : "y");
      }
      // Air handlers stand on the deck, each on its curb.
      if (b.detail) {
        const n = Math.min(6, Math.floor((4 * L * W) / 190));
        for (let i = 0; i < n; i++) {
          const [x, z] = [(chance(seed, 20 + i) - 0.5) * 1.4 * L, (chance(seed, 40 + i) - 0.5) * 1.3 * W];
          if (over(...place(b, x, z), b).some((n_) => n_.base + climb(n_, 0, 0) > b.base + deck + 0.5)) continue;
          const u = f.sub(x, deck, z);
          u.box("paint", DARK, -1.1, 1.1, 0, 0.3, -0.75, 0.75).box("paint", tint("#b3b5ae"), -1.2, 1.2, 0.3, 1.35, -0.85, 0.85, "");
          u.box("paint", DARK, -1.21, -0.35, 0.45, 1.2, -0.7, 0.7, "yYX").box("paint", DARK, 0.15, 0.95, 1.35, 1.42, -0.4, 0.4);
          u.box("paint", tint("#9b9e98"), -2.0, -1.2, 0.35, 0.95, -0.5, 0.5);
        }
      }
    } else {
      for (const p of faces) {
        // Shingles are laid up the slope from the eaves.
        const low = Math.min(...p.map((q) => q[1]));
        const foot = p.find((q) => q[1] === low)!;
        f.sheet.poly(roof[0], roof[1], p.map((q) => f.at(...q)), f.at(...foot), undefined, b.roof === "flat" ? [Math.cos(b.turn), 0, Math.sin(b.turn)] : undefined);
        if (b.detail) f.poly("paint", trim, [...p].reverse().map(([x, y, z]) => [x, y - thick, z] as P3));
      }
      const ridge = (p: P3, q: P3): P3[] => (b.roof === "gable" && p[0] === q[0]) || b.roof === "cross" ? [p, top((p[0] + q[0]) / 2, (p[2] + q[2]) / 2), q] : [p, q];
      const rim = [top(-l, w), top(l, w), top(l, -w), top(-l, -w)];
      rim.forEach((p, i) => {
        const line = ridge(p, rim[(i + 1) % 4]!);
        for (let k = 0; k + 1 < line.length; k++) {
          const [a, c] = [line[k]!, line[k + 1]!];
          f.poly("paint", trim, [[a[0], a[1] - thick, a[2]], [c[0], c[1] - thick, c[2]], c, a]);
        }
      });
      // Gutters under the level eaves, with a pipe down one corner.
      if (home && b.detail === 2 && b.roof !== "flat" && b.part !== "shed") {
        const low = b.roof === "lean" ? [1] : b.roof === "hip" || b.roof === "gable" ? [1, -1] : [];
        for (const s of low) {
          const g = f.sub(0, b.eave, s * w, s > 0 ? 0 : Math.PI);
          g.box("paint", WHITE, -l, l, -0.13, -0.02, 0, 0.11, "Yz").poly("paint", DARK, [[-l, -0.05, 0.1], [l, -0.05, 0.1], [l, -0.05, 0.01], [-l, -0.05, 0.01]]);
          if (b.part === "home") {
            const x = l - eaves - 0.12;
            g.box("paint", WHITE, x - 0.04, x + 0.04, -0.45, -0.12, -eaves + 0.02, 0.06).box("paint", WHITE, x - 0.04, x + 0.04, 0.25 - b.eave, -0.4, -eaves + 0.02, -eaves + 0.09);
          }
        }
      }
    }

    if (b.part === "canopy") {
      for (const [x, z] of [[-0.6, 0], [0.6, 0]] as const) {
        f.box("paint", STONE, x * l - 0.15, x * l + 0.15, 0, b.eave - thick, z - 0.15, z + 0.15, "yY").box("block", WALK, x * l - 0.6, x * l + 0.6, 0, 0.15, -1.6, 1.6);
        for (const s of [-1, 1]) f.box("paint", tint("#c9ccca"), x * l - 0.28, x * l + 0.28, 0.15, 1.95, s * 0.95 - 0.24, s * 0.95 + 0.24).box("paint", DARK, x * l - 0.29, x * l + 0.29, 1.15, 1.6, s * 0.95 - 0.2, s * 0.95 + 0.2, "yY");
      }
      f.box("paint", pick([tint("#a62a22"), tint("#1f5a8c"), tint("#2d6b46")], chance(seed, 6)), -l - 0.02, l + 0.02, b.eave - 0.75, b.eave + 0.02, -w - 0.02, w + 0.02, "yY");
      f.poly("paint", WHITE, [[-l, b.eave - 0.75, -w], [l, b.eave - 0.75, -w], [l, b.eave - 0.75, w], [-l, b.eave - 0.75, w]]);
      continue;
    }

    /* A porch: a deck on piers, posts under a beam, a rail between them, and steps down. */
    const floor = b.part === "garage" || b.part === "shed" ? 0.05 : home ? (groups[seed]!.some((g) => g.part === "home" && g.eave > 4.6) ? 0.62 : 0.4) : 0.12;
    if (b.part === "porch") {
      const facing = SIDES.map((side) => {
        const [dx, dz] = [side[0] * Math.cos(b.turn) - side[1] * Math.sin(b.turn), side[0] * Math.sin(b.turn) + side[1] * Math.cos(b.turn)];
        const shut = beyond(b, side).some((n) => n.part !== "porch" && n.base + climb(n, 0, 0) > b.base + climb(b, 0, 0));
        return { side, shut, street: dx * b.street[0] + dz * b.street[1] };
      });
      const front = facing.filter((s) => !s.shut).sort((p, q) => q.street - p.street)[0];
      const open = front && (front.street > 0.45 || chance(seed, b.long) < 0.5);
      if (open) {
        const under = (u: number, v: number) => climb(b, u, v) - thick;
        f.box("boards", DECK, -l + 0.12, l - 0.12, floor - 0.1, floor, -w + 0.12, w - 0.12);
        if (b.detail) f.box("paint", trim, -l + 0.16, l - 0.16, 0.02, floor - 0.1, -w + 0.16, w - 0.16, "yY");
        for (const { side: [p, q], shut } of facing) {
          if (shut) continue;
          const half = p ? w : l;
          const edge = (s: number): [number, number] => (p ? [p * (l - 0.22), s] : [s, q * (w - 0.22)]);
          const n = Math.max(1, Math.round((2 * half - 0.44) / 2.5));
          const span = (2 * half - 0.44) / n;
          for (let i = 0; i <= n; i++) {
            const [u, v] = edge(-half + 0.22 + i * span);
            f.box("paint", trim, u - 0.065, u + 0.065, floor, under(u, v) - 0.18, v - 0.065, v + 0.065, "yY");
            if (b.detail === 2) f.box("paint", trim, u - 0.1, u + 0.1, floor, floor + 0.16, v - 0.1, v + 0.1).box("paint", trim, u - 0.1, u + 0.1, under(u, v) - 0.3, under(u, v) - 0.18, v - 0.1, v + 0.1, "");
          }
          const [a, c] = [edge(-half + 0.22), edge(half - 0.22)];
          const g = new Frame(f.sheet, f.at((a[0] + c[0]) / 2, 0, (a[1] + c[1]) / 2), b.turn + (p ? Math.PI / 2 : 0));
          const [ya, yc] = [under(...a), under(...c)];
          for (const z of [-0.07, 0.07]) {
            const face: P3[] = [[-half + 0.15, ya - 0.2, z], [half - 0.15, yc - 0.2, z], [half - 0.15, yc, z], [-half + 0.15, ya, z]];
            g.poly("paint", trim, z > 0 ? face : face.reverse());
          }
          const isFront = front.side[0] === p && front.side[1] === q;
          const gap = isFront ? Math.floor(n / 2) : -1;
          if (b.detail) for (let i = 0; i < n; i++) {
            const [s0, s1] = [-half + 0.29 + i * span, -half + 0.15 + (i + 1) * span];
            if (i === gap) continue;
            g.box("paint", trim, s0, s1, floor + 0.84, floor + 0.9, -0.035, 0.035, "xX").box("paint", trim, s0, s1, floor + 0.1, floor + 0.14, -0.025, 0.025, "xX");
            if (b.detail === 2) for (let s = s0 + 0.09; s < s1; s += 0.125) g.box("paint", trim, s - 0.014, s + 0.014, floor + 0.14, floor + 0.84, -0.014, 0.014, "yY");
          }
          if (isFront) {
            const s = -half + 0.22 + (gap + 0.5) * span;
            const out = p ? p : q;
            // Steps face away from the house; g's z axis points out on two sides and in on the others.
            const way = p ? -out : out;
            const count = Math.max(2, Math.round(floor / 0.18));
            for (let k = 0; k < count; k++) {
              const [z0, z1] = [0.1 + k * 0.28, 0.1 + (k + 1) * 0.28];
              g.box("block", BASE, s - 0.65, s + 0.65, -0.3, floor - ((k + 1) * floor) / (count + 1), Math.min(way * z0, way * z1), Math.max(way * z0, way * z1));
            }
          }
        }
        continue;
      }
    }

    /* Walls: a foundation, then siding or brick up to the underside of the roof. */
    const storey = home ? 2.7 : b.part === "store" ? 3.6 : 4.5;
    const least = Math.min(climb(b, L, W), climb(b, -L, -W), climb(b, L, -W), climb(b, -L, W)) - (parapet ? 0.7 : thick);
    const stories = Math.max(1, Math.round((least - floor) / storey));
    const each = (least - floor) / stories;
    const toward = SIDES.map(([p, q]) => (p * Math.cos(b.turn) - q * Math.sin(b.turn)) * b.street[0] + (p * Math.sin(b.turn) + q * Math.cos(b.turn)) * b.street[1]);
    const front = toward.indexOf(Math.max(...toward));
    SIDES.forEach(([p, q], side) => {
      const half = p ? W : L;
      const g = p ? f.sub(p * L, 0, 0, p > 0 ? -Math.PI / 2 : Math.PI / 2) : f.sub(0, 0, q * W, q > 0 ? 0 : Math.PI);
      /** From a place along this wall to the block's axes. */
      const back = (s: number, out = 0): [number, number] => (p ? [p * (L + out), p > 0 ? -s : s] : [q > 0 ? s : -s, q * (W + out)]);
      const height = (s: number) => (parapet ? b.eave - 0.05 : climb(b, ...back(s)) - thick + 0.02);
      const kinks = [-half, half];
      if (b.roof === "gable" && p) kinks.push(0);
      if (b.roof === "cross") {
        const k = p ? (W / w) * (L / l) * w : (L / l) * (W / w) * l;
        kinks.push(0, ...(k < half ? [k, -k] : []));
      }
      kinks.sort((m, n) => m - n);
      for (let i = 0; i + 1 < kinks.length; i++) {
        const [a, c] = [kinks[i]!, kinks[i + 1]!];
        g.poly(wall[0], wall[1], [[a, floor, 0], [c, floor, 0], [c, height(c), 0], [a, height(a), 0]]);
      }
      g.poly("block", BASE, [[-half, -1.2, 0.02], [half, -1.2, 0.02], [half, floor, 0.02], [-half, floor, 0.02]]);
      g.poly("block", BASE, [[-half, floor, 0.02], [half, floor, 0.02], [half, floor, 0], [-half, floor, 0]]);
      if (wall[0] === "lap" && b.detail) for (const s of [-1, 1]) g.box("paint", trim, Math.min(s * half, s * (half - 0.11)), Math.max(s * half, s * (half - 0.11)) + (s > 0 ? 0.022 : 0), floor, height(s * half), 0, 0.022, "yYz");

      /** Whether this much of the wall is clear of everything built against it. */
      const clear = (s: number, y0: number, y1: number, half_: number) =>
        [-half_, 0, half_].every((d) => over(...place(b, ...back(s + d, 0.35)), b).every((n) => {
          const [u, v] = own(n, ...place(b, ...back(s + d, 0.35)));
          const roof_ = n.base + climb(n, u, v) - b.base;
          return n.part === "porch" ? y1 < roof_ - 0.22 || y0 > roof_ + 0.12 : y0 > roof_ + 0.12;
        }));
      const hang = (s: number, y: number, w_: number, h_: number) => {
        if (!clear(s, y - 0.15, y + h_ + 0.15, w_ / 2) || y + h_ + 0.12 > Math.min(height(s - w_ / 2), height(s + w_ / 2))) return;
        if (b.detail === 2) {
          frames.add(g, s, y, 0, w_, h_ / 1.5);
          panes.add(g, s, y, 0.006, w_, h_ / 1.5);
          if (wall[0] === "brick") g.box("paint", STONE, s - w_ / 2 - 0.12, s + w_ / 2 + 0.12, y + h_ + 0.02, y + h_ + 0.2, 0, 0.035, "z");
        } else {
          const [a, c] = [w_ / 2 + 0.11, 0.12];
          g.poly("window", trim, [[s - a, y - c, 0.03], [s + a, y - c, 0.03], [s + a, y + h_ + c, 0.03], [s - a, y + h_ + c, 0.03]], [[0, 0], [1, 0], [1, 1], [0, 1]]);
        }
      };
      const door = (s: number, y: number) => {
        const colour = pick(DOORS, chance(seed, 7));
        g.poly("overhead", colour, [[s - 0.46, y, 0.012], [s + 0.46, y, 0.012], [s + 0.46, y + 2.08, 0.012], [s - 0.46, y + 2.08, 0.012]], [[0.25, 0.25], [0.75, 0.25], [0.75, 1], [0.25, 1]]);
        if (b.detail === 2) {
          doors.add(g, s, y, 0, 1, 1);
          g.box("paint", tint("#c0a563"), s + 0.34, s + 0.39, y + 0.95, y + 1.0, 0.012, 0.07);
        }
        // Steps where no porch does the work.
        if (y > 0.15 && !over(...place(b, ...back(s, 0.6)), b).length) {
          const n = Math.max(1, Math.round(y / 0.18));
          for (let k = 0; k < n; k++) g.box("block", BASE, s - 0.75, s + 0.75, -0.4, y - (k * y) / n - 0.02, 0.02 + (k ? 0.9 + (k - 1) * 0.28 : 0), 0.9 + k * 0.28);
        }
      };

      if (b.part === "garage" || b.part === "shed") {
        const isFront = side === front;
        if (isFront && b.part === "garage") {
          const n = half > 2.7 ? 2 : 1;
          const w_ = Math.min(2.6, (2 * half - 0.5) / n - 0.25);
          for (let i = 0; i < n; i++) {
            const s = n === 1 ? 0 : (i - 0.5) * (w_ + 0.35);
            const h_ = Math.min(2.15, least - 0.25);
            g.poly("overhead", chance(seed, 8) < 0.7 ? WHITE : pick(SIDING, chance(seed, 9)), [[s - w_ / 2, 0.03, 0.015], [s + w_ / 2, 0.03, 0.015], [s + w_ / 2, h_, 0.015], [s - w_ / 2, h_, 0.015]], [[0, 0], [1, 0], [1, 1], [0, 1]]);
            if (b.detail) g.box("paint", trim, s - w_ / 2 - 0.1, s + w_ / 2 + 0.1, h_, h_ + 0.12, 0, 0.04, "z").box("paint", trim, s - w_ / 2 - 0.1, s - w_ / 2, 0, h_, 0, 0.035, "yz").box("paint", trim, s + w_ / 2, s + w_ / 2 + 0.1, 0, h_, 0, 0.035, "yz");
          }
          const [x, z] = place(b, ...back(0, 0.2));
          const s = toStreet(x, z);
          if (s.d < 60) drives.push({ from: [x, z], to: [s.x, s.z] });
        } else if (isFront) door(0, 0.05);
        else if (b.part === "garage" && p === 0) hang(0, 1.05, 0.75, 0.95);
        return;
      }
      if (b.part === "hall" || b.part === "store") {
        const street = side === front;
        const y1 = floor + Math.min(3.0, each - 0.7);
        const n = Math.max(1, Math.round((2 * half - 0.8) / (b.part === "store" ? 4.2 : 6)));
        const bay = (2 * half - 0.8) / n;
        const glazed = street && 2 * half < 60;
        for (let i = 0; i < n; i++) {
          const s = -half + 0.4 + (i + 0.5) * bay;
          const wide = bay / 2 - 0.28;
          if (glazed && b.detail && clear(s, floor, y1, wide) && (b.part === "store" || i % 2 === 0)) {
            g.poly("shop", tint("#3a3f40"), [[s - wide, floor + 0.45, 0.02], [s + wide, floor + 0.45, 0.02], [s + wide, y1, 0.02], [s - wide, y1, 0.02]], [[0, 0], [1, 0], [1, 1], [0, 1]]);
            g.box("paint", pick(DOORS, chance(seed, 10)), s - wide - 0.06, s + wide + 0.06, floor, floor + 0.45, 0, 0.05, "yz").box("paint", STONE, s - wide - 0.08, s + wide + 0.08, floor + 0.45, floor + 0.52, 0, 0.09, "z");
          }
          if (b.part === "store") {
            const pairs = Math.max(1, Math.round(bay / 2.1));
            for (let k = street ? 1 : 0; k < stories; k++) for (let j = 0; j < pairs; j++) hang(s - bay / 2 + ((j + 0.5) * bay) / pairs, floor + k * each + 0.95, 0.95, Math.min(1.9, each - 1.6));
          }
        }
        if (street && b.detail) {
          if (glazed) g.box("paint", pick(DOORS, chance(seed, 11)), -half + 0.2, half - 0.2, y1 + 0.12, y1 + 0.85, 0, 0.12, "z").box("paint", STONE, -half, half, y1 + 0.85, y1 + 0.95, 0, 0.2, "z");
          if (b.part === "store" && parapet) for (const [y, out] of [[b.eave - 0.5, 0.12], [b.eave - 0.3, 0.24], [b.eave - 0.12, 0.34]] as const) g.box("paint", STONE, -half - 0.02, half + 0.02, y, y + 0.14, 0, out, "z");
        }
        if (!street && b.part === "hall" && b.detail && toward[side]! < -0.5) for (const s of [-0.5, 0.1]) if (clear(s * half, 0, 3, 1.4)) g.poly("overhead", tint("#b9bab4"), [[s * half - 1.5, 0.05, 0.02], [s * half + 1.5, 0.05, 0.02], [s * half + 1.5, 3.1, 0.02], [s * half - 1.5, 3.1, 0.02]], [[0, 0], [1, 0], [1, 1], [0, 1]]);
        return;
      }

      /* A house. */
      const len = 2 * half;
      const n = Math.max(len > 2 ? 1 : 0, Math.floor((len - 0.7) / 2.55));
      const spots = Array.from({ length: n }, (_, i) => ((i + 0.5) / n - 0.5) * (len - 0.5));
      const doorAt = side === front && b === groups[seed]!.filter((m) => m.part === "home").sort((m, k) => area(k) - area(m))[0] ? Math.floor((n - 1) / 2 + (chance(seed, 12) - 0.5) * 1.2 + 0.5) : toward[side]! < -0.8 && n > 1 ? n - 1 : -1;
      const [w_, h_] = [0.78 + 0.16 * chance(seed, 13), Math.min(1.5, each - 1.25)];
      for (let k = 0; k < stories; k++)
        spots.forEach((s, i) => {
          const y = floor + k * each + Math.min(0.78, each - h_ - 0.35);
          if (k === 0 && i === doorAt && clear(s, floor, floor + 2.1, 0.5)) door(s, floor);
          else if (chance(seed * 7 + side, i * 5 + k) > (side === front ? 0.03 : 0.22)) hang(s, y, w_, h_);
        });
      if (kinks.length > 2 && b.rise > 1.7) hang(0, floor + stories * each + 0.35, w_ * 0.85, Math.min(1.15, b.rise * 0.45));
    });
  }

  /* Chimneys where the survey found them. */
  for (const c of data.chimneys) {
    const [x, z] = [c.x - at[0], c.z - at[1]];
    const under = over(x, z).sort((a, b) => b.base + b.eave - a.base - a.eave)[0];
    if (!under || Math.hypot(x, z) > reach) continue;
    const [u, v] = own(under, x, z);
    const from = under.base + climb(under, u, v) - level;
    const f = new Frame(sheetAt(x, z), [x, 0, z], under.turn);
    const top = c.top - level;
    if (under.part === "home") {
      f.box("brick", pick(BRICKS, chance(under.whole, 14)), -0.33, 0.33, from - 0.7, top - 0.12, -0.24, 0.24).box("paint", BASE, -0.39, 0.39, top - 0.12, top, -0.3, 0.3, "");
      if (under.detail) for (const s of [-0.13, 0.13]) f.box("paint", tint("#8d5a42"), s - 0.09, s + 0.09, top, top + 0.2, -0.09, 0.09);
    } else f.box("paint", tint("#9fa39e"), -0.16, 0.16, from - 0.1, top, -0.16, 0.16);
  }

  /* The bridges the survey flew over, and the way across each. */
  const bridges = data.decks.filter((d) => Math.hypot(d.x - at[0], d.z - at[1]) < reach).map((d): Bridge => ({ ...d, x: d.x - at[0], z: d.z - at[1], y: d.y - level }));
  const ground = (x: number, z: number) => land.height(x + at[0], z + at[1]) - level;
  /** The deck within `more` of a place, with how far along it that is. */
  const deck = (x: number, z: number, more: number) => {
    for (const b of bridges) {
      const [u, v] = [(x - b.x) * Math.cos(b.turn) + (z - b.z) * Math.sin(b.turn), (z - b.z) * Math.cos(b.turn) - (x - b.x) * Math.sin(b.turn)];
      if (Math.abs(u) < b.long + SLAB + more / 2 && Math.abs(v) < b.wide + more) return b.y + b.climb * u;
    }
    return undefined;
  };
  const height = (x: number, z: number) => deck(x, z, 0) ?? ground(x, z);
  for (const b of bridges) bridge(sheetAt(b.x, b.z), b, ground);
  streets(height, sheetAt, roads, { eye, near }, (x, z) => over(x, z).length > 0 || deck(x, z, 4) !== undefined);
  for (const s of sheets.values()) if (!s.empty) group.add(s.mesh());
  const square = new THREE.PlaneGeometry(1, 1.5);
  square.translate(0, 0.75, 0);
  group.add(frames.mesh(windowFrame(), claddingMaterial()), doors.mesh(doorFrame(), claddingMaterial()), panes.mesh(square, paneMaterial()));

  const { trees, holds } = townTrees(land, data, (x, z) => toStreet(x - at[0], z - at[1]).d < 12);
  const reaches = (a: readonly [number, number], b: readonly [number, number]) => Math.hypot(a[0] - b[0], a[1] - b[1]) < 3;
  return {
    group,
    trees,
    holds,
    drives,
    blocks: all,
    roads,
    height,
    bridges,
    inside: (x, z, more = 0) =>
      (grid.get(`${Math.floor(x / CELL)}/${Math.floor(z / CELL)}`) ?? []).some((b) => {
        const [u, v] = own(b, x, z);
        return Math.abs(u) < b.long + more && Math.abs(v) < b.wide + more;
      }),
    onStreet: (x, z, more = 0) => onRoad(roads, x, z, undefined, more),
    through(via, from, to) {
      /** The street between a far end and the crossing, laid so that it runs toward the crossing. */
      const leg = (end: readonly [number, number]) => {
        for (const { line } of roads) {
          const [a, b] = [line[0]!, line.at(-1)!];
          if (reaches(a, end) && reaches(b, via)) return line;
          if (reaches(b, end) && reaches(a, via)) return [...line].reverse();
        }
        throw new Error(`No street runs from ${end.join()} to ${via.join()}`);
      };
      return [...leg(from), ...[...leg(to)].reverse().slice(1)];
    },
  };
}

/* ---------- Bridges ---------- */

type Bridge = Town["decks"][number];
/** The approach slab beyond each end of a deck. */
const SLAB = 2.6;
const [CONCRETE, SHADE, ASPHALT] = [tint("#a9a69c"), tint("#8f8c83"), tint("#4a4a4a")];
/** Three spans of concrete beams on two bents of round columns, with a walk and a parapet down each side. */
function bridge(sheet: Sheet, b: Bridge, ground: (x: number, z: number) => number) {
  const f = new Frame(sheet, [b.x, b.y, b.z], b.turn);
  const [L, W] = [b.long, b.wide];
  /** A bar along the deck, which climbs with it. */
  const bar = (cover: Cover, colour: Tint, u0: number, u1: number, y0: number, y1: number, v0: number, v1: number) => {
    const p = (u: number, y: number, v: number): P3 => [u, y + b.climb * u, v];
    f.poly(cover, colour, [p(u0, y1, v1), p(u1, y1, v1), p(u1, y1, v0), p(u0, y1, v0)], [[u0, v1], [u1, v1], [u1, v0], [u0, v0]]);
    f.poly("paint", colour, [p(u0, y0, v0), p(u1, y0, v0), p(u1, y0, v1), p(u0, y0, v1)]);
    f.poly("paint", colour, [p(u0, y0, v1), p(u1, y0, v1), p(u1, y1, v1), p(u0, y1, v1)]).poly("paint", colour, [p(u1, y0, v0), p(u0, y0, v0), p(u0, y1, v0), p(u1, y1, v0)]);
    f.poly("paint", colour, [p(u1, y0, v1), p(u1, y0, v0), p(u1, y1, v0), p(u1, y1, v1)]).poly("paint", colour, [p(u0, y0, v0), p(u0, y0, v1), p(u0, y1, v1), p(u0, y1, v0)]);
  };
  bar("gravel", ASPHALT, -L - SLAB, L + SLAB, -0.24, 0, -W + 0.4, W - 0.4);
  for (const s of [-1, 1]) {
    const across = (from: number, to: number) => [Math.min(s * from, s * to), Math.max(s * from, s * to)] as const;
    bar("walk", CONCRETE, -L - SLAB, L + SLAB, -0.2, 0.17, ...across(W - 2.0, W - 0.38));
    // The parapet leans in toward its top.
    bar("paint", CONCRETE, -L, L, -0.3, 0.3, ...across(W - 0.42, W));
    bar("paint", CONCRETE, -L, L, 0.3, 0.8, ...across(W - 0.32, W - 0.04));
  }
  const bents = [-0.36 * L, 0.36 * L];
  const ends = [-L, ...bents, L];
  for (let i = 0; i < 3; i++)
    for (let k = 0; k < 6; k++) {
      const v = (k / 5 - 0.5) * 2 * (W - 0.9);
      const [u0, u1] = [ends[i]! + 0.06, ends[i + 1]! - 0.06];
      bar("paint", SHADE, u0, u1, -0.42, -0.24, v - 0.25, v + 0.25);
      bar("paint", SHADE, u0, u1, -0.95, -0.42, v - 0.09, v + 0.09);
      bar("paint", SHADE, u0, u1, -1.15, -0.95, v - 0.23, v + 0.23);
    }
  const foot = (u: number, v: number) => {
    const [x, , z] = f.at(u, 0, v);
    return ground(x, z) - b.y - 0.6;
  };
  for (const u of bents) {
    f.box("paint", CONCRETE, u - 0.5, u + 0.5, -2.15 + b.climb * u, -1.15 + b.climb * u, -W + 0.5, W - 0.5, "");
    for (const v of [-0.7, 0, 0.7].map((t) => t * W)) {
      const n = 16;
      const at = (i: number, y: number): P3 => [u + 0.46 * Math.cos((i / n) * 6.2832), y, v - 0.46 * Math.sin((i / n) * 6.2832)];
      for (let i = 0; i < n; i++) f.poly("paint", CONCRETE, [at(i, foot(u, v)), at(i + 1, foot(u, v)), at(i + 1, -2.15 + b.climb * u), at(i, -2.15 + b.climb * u)]);
    }
  }
  for (const s of [-1, 1]) {
    const low = Math.min(foot(s * L, -W), foot(s * L, 0), foot(s * L, W));
    f.box("walk", CONCRETE, Math.min(s * L, s * (L + 0.9)), Math.max(s * L, s * (L + 0.9)), low, -0.24 + b.climb * s * L, -W, W, "y");
    // Wing walls hold the bank back along the road's edge.
    for (const t of [-1, 1]) f.box("paint", CONCRETE, Math.min(s * L, s * (L + 5)), Math.max(s * L, s * (L + 5)), low, 0.2, Math.min(t * W, t * (W - 0.3)), Math.max(t * W, t * (W - 0.3)), "y");
  }
}

/* ---------- Curbs, walks and painted lines ---------- */

/** Whether a place is on any street but `not`, or within `more` of its edge. */
const onRoad = (roads: TownScene["roads"], x: number, z: number, not: object | undefined, more: number) =>
  roads.some((r) => {
    if (r === not) return false;
    for (let i = 0; i + 1 < r.line.length; i++) {
      const [[ax, az], [bx, bz]] = [r.line[i]!, r.line[i + 1]!];
      const l = (bx - ax) ** 2 + (bz - az) ** 2 || 1;
      const t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / l));
      if (Math.hypot(ax + t * (bx - ax) - x, az + t * (bz - az) - z) < r.width / 2 + more) return true;
    }
    return false;
  });

/** Strips that follow the streets, broken where another street crosses. */
function streets(height: (x: number, z: number) => number, sheetAt: (x: number, z: number) => Sheet, roads: TownScene["roads"], o: { eye: readonly [number, number]; near: number }, taken: (x: number, z: number) => boolean) {
  for (const road of roads) {
    if (road.width < 5 || road.width > 20) continue;
    // Even steps along the street.
    const pts: { x: number; z: number; dx: number; dz: number; s: number }[] = [];
    let s = 0;
    for (let i = 0; i + 1 < road.line.length; i++) {
      const [[ax, az], [bx, bz]] = [road.line[i]!, road.line[i + 1]!];
      const l = Math.hypot(bx - ax, bz - az);
      const n = Math.max(1, Math.round(l / 1.52));
      for (let k = i ? 1 : 0; k <= n; k++) pts.push({ x: ax + ((bx - ax) * k) / n, z: az + ((bz - az) * k) / n, dx: (bx - ax) / l, dz: (bz - az) / l, s: s + (l * k) / n });
      s += l;
    }
    const h = road.width / 2;
    const strip = (cover: Cover, colour: Tint, one: number, other: number, up: number, drop: number, clear: number) => {
      const [from, to] = [Math.min(one, other), Math.max(one, other)];
      for (let i = 0; i + 1 < pts.length; i++) {
        const [a, b] = [pts[i]!, pts[i + 1]!];
        if (Math.hypot(a.x - o.eye[0], a.z - o.eye[1]) > o.near * 1.7) continue;
        const spot = (p: typeof a, off: number): P3 => [p.x - p.dz * off, height(p.x - p.dz * off, p.z + p.dx * off) + up, p.z + p.dx * off];
        const mid = (from + to) / 2;
        const [mx, mz] = [(a.x + b.x) / 2 - a.dz * mid, (a.z + b.z) / 2 + a.dx * mid];
        if (onRoad(roads, mx, mz, road, clear) || (clear > 0 && taken(mx, mz))) continue;
        const sheet = sheetAt(mx, mz);
        const q: P3[] = [spot(a, to), spot(b, to), spot(b, from), spot(a, from)];
        const place: [number, number][] = [[a.s, to], [b.s, to], [b.s, from], [a.s, from]];
        sheet.poly(cover, colour, q, q[0]!, place);
        if (drop) {
          const down = (p: P3): P3 => [p[0], p[1] - drop, p[2]];
          for (const [p, r] of [[q[3]!, q[2]!], [q[1]!, q[0]!]] as const) sheet.poly("paint", colour, [down(r), down(p), p, r], down(r));
        }
      }
    };
    for (const side of [-1, 1]) {
      strip("walk", WALK, side * h, side * (h + 0.16), 0.13, 0.16, 0.05);
      strip("walk", WALK, side * (h + 1.5), side * (h + 2.8), 0.07, 0.12, 0.3);
    }
    if (s > 300 || road.width > 9.5) for (const side of [-1, 1]) strip("paint", tint("#c99b1c"), side * 0.08, side * 0.19, 0.045, 0, -1);
  }
}

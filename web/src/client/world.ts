/**
 * A pipeline company as a place: one small country holding everything the chapters talk about.
 * The page flies around it, and src/places.ts photographs it for the chapter openings and share cards.
 */
import * as THREE from "three";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { noise } from "./noise";

const { PI, cos, hypot, max, min, sin } = Math;
const V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);
const step = (a: number, b: number, x: number) => {
  const t = min(1, max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
/** The same numbers every time, so the live scene and the photographs agree. */
const dice = (seed: number) => () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

/* ---------- Where things are ---------- */

export type Place = "all" | "meter" | "station" | "trench" | "power" | "control" | "office" | "tanks" | "rack" | "spread" | "town";
export interface Shot {
  eye: [number, number, number];
  look: [number, number, number];
  fov: number;
  /** The width-to-height below which the lens widens to keep the subject in. */
  wide?: number;
}
export const SHOTS: Record<Place, Shot> = {
  all: { eye: [5, 21, 38], look: [1.5, -1.4, 0], fov: 37, wide: 2.2 },
  meter: { eye: [-17.6, 3.9, 0.6], look: [-24, 0.5, -6.2], fov: 36 },
  station: { eye: [-3.4, 5.2, 0.4], look: [-10.4, 1.1, -9.2], fov: 38 },
  trench: { eye: [7.6, 2.5, -2.7], look: [2, 0.45, -7], fov: 42 },
  power: { eye: [11.6, 3.7, 1.8], look: [19.4, 3, -9.6], fov: 44 },
  control: { eye: [1.2, 4.4, 9.4], look: [-3, 1, 2.2], fov: 34 },
  office: { eye: [13.6, 3.4, 10], look: [7, 3, 2.4], fov: 42 },
  tanks: { eye: [-9.4, 7.4, 19.6], look: [-19.6, 0.8, 7.2], fov: 38 },
  rack: { eye: [2.6, 3.4, 19.4], look: [-4, 1, 12.2], fov: 38 },
  spread: { eye: [13.6, 5.6, 15.4], look: [23.6, 0, 6.4], fov: 42 },
  town: { eye: [24, 5.5, 1], look: [30, 2.6, -11.5], fov: 40 },
};
/** Points worth a label, in the same units. */
export const MARKS = {
  meter: V(-24, 1.25, -6),
  transmitter: V(-22.1, 1.5, -5),
  station: V(-10, 3.3, -9.4),
  pipe: V(2.2, -0.35, -6.75),
  beyond: V(-3, 0.5, -7.4),
  stack: V(16.9, 5.6, -10.6),
  town: V(30, 2.8, -11),
  screens: V(-3, 2.3, 1),
  desk: V(-2.2, 0.9, 3),
  roof: V(7, 4.8, 2.4),
  door: V(8, 0.7, 4),
  light: V(-22.8, 2.1, 5.2),
  heavy: V(-18.6, 2.1, 5.2),
  blend: V(-14.7, 2.1, 9.6),
  truck: V(-2.6, 1.3, 13.4),
  canopy: V(-5.6, 2.3, 12),
  laid: V(16.8, 0.5, 7.9),
  strung: V(22.6, 0.7, 7.2),
  staked: V(30.4, 1.1, 5.4),
} satisfies Record<string, THREE.Vector3>;
export type Mark = keyof typeof MARKS;

const curve = (points: [number, number][]) => new THREE.CatmullRomCurve3(points.map(([x, z]) => V(x, 0, z)), false, "centripetal");
const GAS = curve([[-46, -3], [-32, -5], [-24, -6], [-17, -7.4], [-10, -7.6], [-3, -7.5], [2.2, -6.8], [9, -7.2], [16, -7.4], [24, -9], [30, -9]]);
const OIL = curve([[-17, 9.4], [-12.6, 11], [-8, 10.4], [-2, 9.6], [5, 9.6], [11, 8.8], [17.4, 7.9]]);
const AHEAD = curve([[17.4, 7.9], [22, 7.2], [27, 6.2], [32, 4.9], [40, 4.4]]);
const PADS: [x: number, z: number, r: number][] = [[-24, -6, 3.6], [-10, -9.4, 4.6], [18.4, -10, 5.6], [30, -11, 6], [-3, 2.2, 3.4], [7, 2.4, 3.8], [-19, 7.4, 7.2], [-4, 12.6, 4.4]];

const traces = [GAS, OIL, AHEAD].map((c) => c.getSpacedPoints(110));
const away = (trace: THREE.Vector3[], x: number, z: number) => {
  let best = 1e9;
  for (let i = 0; i < trace.length - 1; i++) {
    const [a, b] = [trace[i]!, trace[i + 1]!];
    const [dx, dz] = [b.x - a.x, b.z - a.z];
    const t = min(1, max(0, ((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz)));
    best = min(best, (a.x + dx * t - x) ** 2 + (a.z + dz * t - z) ** 2);
  }
  return Math.sqrt(best);
};
/** How far open the ground is: the dig on the gas line, and the ditch waiting for pipe. */
const dig = (x: number, z: number, d: number[]) =>
  max(step(-1.4, -0.4, x) * step(5.8, 4.8, x) * step(0.95, 0.5, d[0]!), step(17.6, 18.6, x) * step(27.5, 26, x) * step(0.75, 0.4, away2(x, z)) * 0.7);
/** The ditch runs beside the strung pipe, a little to the north. */
const away2 = (x: number, z: number) => away(traces[2]!, x, z + 1.15);

const terrain = (x: number, z: number) => {
  const d = traces.map((t) => away(t, x, z));
  let level = 1;
  for (const [px, pz, r] of PADS) level = min(level, step(r, r + 5.5, hypot(x - px, z - pz)));
  const way = min(...d);
  level = min(level, step(1.5, 6, way));
  let [h, a, f] = [0, 1, 0.085];
  for (let o = 0; o < 4; o++) {
    h += a * (noise(x * f + o * 17.7 + 40, z * f - o * 5.3 + 40) - 0.42);
    a *= 0.45;
    f *= 2.07;
  }
  const rim = step(15, 30, hypot(x * 0.55, z));
  h = max(-0.25, h) * (4.6 + rim * 7) * level;
  const bay = step(9.5, 5.5, hypot((x + 35) * 0.8, z - 12));
  h = mix(h, -1.5, bay);
  const open = dig(x, z, d);
  // What came out of the ditches is heaped beside them.
  const heap = max(step(-1.2, 0, x) * step(6, 4.6, x) * step(0.75, 0, Math.abs(z + 8.35)), step(17.4, 18.6, x) * step(27, 25, x) * step(0.75, 0, Math.abs(away2(x, z) - 1.35)) * (z < 6.4 - (x - 18) * 0.12 ? 1 : 0));
  const spoil = heap * (0.62 + 0.5 * noise(x * 1.9 + 3, z * 1.9 + 3));
  return { h: h - open * 1.15 + spoil * 0.5, open: max(open, min(1, spoil * 1.6)), way, level, bay };
};

/* ---------- Paint and parts ---------- */

const PAINT = {
  steel: { color: 0xc3d0d2, metalness: 0.92, roughness: 0.3 },
  white: { color: 0xdfe9e8, metalness: 0.1, roughness: 0.55 },
  wall: { color: 0x7d9497, metalness: 0.15, roughness: 0.75 },
  roof: { color: 0x2c464b, metalness: 0.35, roughness: 0.6 },
  dark: { color: 0x15262a, metalness: 0.4, roughness: 0.6 },
  slab: { color: 0x4f6367, metalness: 0, roughness: 0.95 },
  soil: { color: 0x6a5138, metalness: 0, roughness: 1 },
  gas: { color: 0xffcf33, metalness: 0.25, roughness: 0.4 },
  oil: { color: 0xff8450, metalness: 0.25, roughness: 0.4 },
  coat: { color: 0x2fae9f, metalness: 0.2, roughness: 0.45 },
  tree: { color: 0x1c4a42, metalness: 0, roughness: 1 },
  light: { color: 0xf2c14e, metalness: 0.1, roughness: 0.25, emissive: 0xc98a1c, emissiveIntensity: 0.55 },
  heavy: { color: 0x5a2418, metalness: 0.1, roughness: 0.25, emissive: 0x7a2412, emissiveIntensity: 0.5 },
  sour: { color: 0xe0703a, metalness: 0.1, roughness: 0.25, emissive: 0xa84214, emissiveIntensity: 0.55 },
  blend: { color: 0xb07a35, metalness: 0.1, roughness: 0.25, emissive: 0x7a4c14, emissiveIntensity: 0.55 },
  warm: { color: 0xffd58a, basic: true },
  cool: { color: 0x8ef0ff, basic: true },
  red: { color: 0xff5a52, basic: true },
  flagged: { color: 0xffe04a, basic: true },
} as const satisfies Record<string, { color: number; metalness?: number; roughness?: number; emissive?: number; emissiveIntensity?: number; basic?: boolean }>;
type Paint = keyof typeof PAINT;

/** Collects parts and welds everything of one paint into a single mesh. */
class Kit {
  private parts = new Map<Paint, THREE.BufferGeometry[]>();
  private base = new THREE.Matrix4();
  private m = new THREE.Matrix4();
  readonly halos: { at: THREE.Vector3; size: number; colour: number }[] = [];

  /** Runs `make` with everything it adds moved and turned as one piece. */
  group(x: number, y: number, z: number, turn: number, make: () => void) {
    const was = this.base.clone();
    this.base.multiply(new THREE.Matrix4().makeRotationY(turn).setPosition(x, y, z));
    make();
    this.base.copy(was);
  }
  add(paint: Paint, geometry: THREE.BufferGeometry, x = 0, y = 0, z = 0, q?: THREE.Quaternion) {
    const g = geometry.index ? geometry.toNonIndexed() : geometry;
    g.applyMatrix4(this.m.compose(V(x, y, z), q ?? new THREE.Quaternion(), V(1, 1, 1)).premultiply(this.base));
    const list = this.parts.get(paint) ?? [];
    list.push(g);
    this.parts.set(paint, list);
  }
  /** A box standing on `y`. */
  box(paint: Paint, w: number, h: number, d: number, x: number, y: number, z: number, turn = 0) {
    this.add(paint, new THREE.BoxGeometry(w, h, d), x, y + h / 2, z, new THREE.Quaternion().setFromAxisAngle(V(0, 1, 0), turn));
  }
  block(paint: Paint, w: number, h: number, d: number, x: number, y: number, z: number, r = 0.06) {
    this.add(paint, new RoundedBoxGeometry(w, h, d, 2, r), x, y + h / 2, z);
  }
  can(paint: Paint, r: number, h: number, x: number, y: number, z: number, top = r, sides = 28) {
    this.add(paint, new THREE.CylinderGeometry(top, r, h, sides), x, y + h / 2, z);
  }
  rod(paint: Paint, r: number, a: THREE.Vector3, b: THREE.Vector3, sides = 12) {
    const along = b.clone().sub(a);
    this.add(paint, new THREE.CylinderGeometry(r, r, along.length(), sides), (a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2, new THREE.Quaternion().setFromUnitVectors(V(0, 1, 0), along.normalize()));
  }
  bend(paint: Paint, r: number, points: THREE.Vector3[], sides = 12) {
    this.add(paint, new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points, false, "catmullrom", 0.08), points.length * 14, r, sides));
  }
  halo(colour: number, size: number, x: number, y: number, z: number) {
    this.halos.push({ at: V(x, y, z).applyMatrix4(this.base), size, colour });
  }
  meshes() {
    return [...this.parts].map(([paint, list]) => ({ paint, geometry: mergeGeometries(list)! }));
  }
}

/* ---------- The buildings ---------- */

/** Rows of windows on all four sides, some lit. */
function windows(k: Kit, w: number, h: number, d: number, y: number, cols: number, rows: number, lit: number, roll: () => number) {
  const [ww, wh] = [w / cols, h / rows];
  for (let r = 0; r < rows; r++)
    for (const side of [0, 1, 2, 3]) {
      const n = side % 2 ? max(1, Math.round(d / ww)) : cols;
      const span = (side % 2 ? d : w) / n;
      for (let c = 0; c < n; c++) {
        const on = roll() < lit;
        const along = (c + 0.5) * span - (side % 2 ? d : w) / 2;
        const out = (side % 2 ? w : d) / 2 + 0.008;
        const [x, z] = side === 0 ? [along, out] : side === 1 ? [out, along] : side === 2 ? [along, -out] : [-out, along];
        k.box(on ? "warm" : "dark", side % 2 ? 0.012 : span * 0.62, wh * 0.52, side % 2 ? span * 0.62 : 0.012, x, y + r * wh + wh * 0.26, z);
      }
    }
}
const fence = (k: Kit, w: number, d: number) => {
  for (const [a, b] of [[V(-w, 0, -d), V(w, 0, -d)], [V(w, 0, -d), V(w, 0, d)], [V(-w, 0, d), V(-w, 0, -d)]] as const) {
    const n = Math.round(a.distanceTo(b) / 0.7);
    for (let i = 0; i <= n; i++) k.rod("steel", 0.016, a.clone().lerp(b, i / n), a.clone().lerp(b, i / n).setY(0.62), 5);
    for (const y of [0.3, 0.6]) k.rod("steel", 0.009, a.clone().setY(y), b.clone().setY(y), 4);
  }
};
const lamp = (k: Kit, x: number, z: number, h = 1.7) => {
  k.rod("steel", 0.022, V(x, 0, z), V(x, h, z), 6);
  k.box("warm", 0.2, 0.035, 0.09, x, h, z);
  k.halo(0xffd58a, 1.5, x, h, z);
};
const flange = (k: Kit, x: number, y: number, z: number, r: number, across = false) =>
  k.rod("steel", r * 1.55, across ? V(x, y, z - 0.045) : V(x - 0.045, y, z), across ? V(x, y, z + 0.045) : V(x + 0.045, y, z), 20);
const valve = (k: Kit, x: number, y: number, z: number, r: number) => {
  k.add("dark", new THREE.SphereGeometry(r * 1.7, 18, 12), x, y, z);
  k.rod("steel", 0.03, V(x, y, z), V(x, y + r * 3.4, z), 8);
  k.add("red", new THREE.TorusGeometry(r * 1.35, 0.022, 8, 22), x, y + r * 3.4, z, new THREE.Quaternion().setFromAxisAngle(V(1, 0, 0), PI / 2));
};

function meterStation(k: Kit) {
  k.box("slab", 6.4, 0.08, 4.6, 0, 0, 0.1);
  for (const [i, z] of [-0.9, 0, 0.9].entries()) {
    k.rod("steel", 0.15, V(-2.2, 0.62, z), V(2.2, 0.62, z), 26);
    for (const x of [-1.75, -0.95, 0.62, 1.4]) flange(k, x, 0.62, z, 0.15);
    // The meter itself, with its transmitter on a post.
    k.rod("gas", 0.26, V(-0.32, 0.62, z), V(0.32, 0.62, z), 28);
    for (const x of [-0.34, 0.34]) flange(k, x, 0.62, z, 0.2);
    k.rod("steel", 0.04, V(0, 0.8, z), V(0, 1.08, z), 8);
    k.block("white", 0.24, 0.2, 0.2, 0, 1.06, z, 0.03);
    k.box("cool", 0.15, 0.09, 0.012, 0, 1.12, z + 0.104);
    k.halo(0x8ef0ff, 0.42, 0, 1.16, z + 0.12);
    valve(k, -1.35, 0.62, z, 0.15);
    for (const x of [-1.1, 1.05]) k.box("slab", 0.16, 0.5, 0.3, x, 0, z);
    if (i < 2) k.box("wall", 4.2, 0.03, 0.34, 0, 0.2, z + 0.45);
  }
  for (const x of [-2.2, 2.2]) {
    k.rod("steel", 0.2, V(x, 0.62, -1.3), V(x, 0.62, 1.3), 26);
    for (const z of [-1.32, 1.32]) k.add("steel", new THREE.SphereGeometry(0.2, 20, 14), x, 0.62, z);
  }
  // The shelter for the heating-value instrument, and its sample line.
  k.block("wall", 1.3, 1, 0.9, 1.9, 0.06, 1.95 - 0.05, 0.04);
  k.box("roof", 1.46, 0.08, 1.06, 1.9, 1.06, 1.9);
  k.box("warm", 0.3, 0.3, 0.012, 1.6, 0.5, 2.36);
  k.box("dark", 0.34, 0.7, 0.014, 2.15, 0.08, 2.356);
  k.halo(0xffd58a, 1.3, 1.6, 0.65, 2.5);
  k.bend("coat", 0.022, [V(0, 0.9, 0.9), V(0.6, 1.3, 1.2), V(1.4, 1.28, 1.6), V(1.6, 1.08, 1.8)], 6);
  fence(k, 3.3, 2.5);
  lamp(k, -2.9, 1.9);
  lamp(k, 2.9, -2.1);
}

function compressor(k: Kit) {
  k.box("slab", 9, 0.08, 6.4, 0, 0, 0);
  k.block("wall", 4.8, 1.55, 2.1, 0, 0.06, -0.9, 0.05);
  const gable = new THREE.Shape([[-1.2, 0], [1.2, 0], [0.24, 0.62], [-0.24, 0.62]].map(([a, b]) => new THREE.Vector2(a, b)));
  k.add("roof", new THREE.ExtrudeGeometry(gable, { depth: 5, bevelEnabled: false }), -2.5, 1.6, -0.9, new THREE.Quaternion().setFromAxisAngle(V(0, 1, 0), PI / 2));
  for (let i = 0; i < 6; i++) k.box("warm", 0.48, 0.42, 0.014, -2 + i * 0.8, 0.72, 0.158);
  k.box("dark", 0.95, 1, 0.016, 0, 0.08, 0.162);
  k.halo(0xffd58a, 3.6, 0, 0.9, 0.5);
  for (const x of [-1.7, 0, 1.7]) {
    k.can("steel", 0.2, 1.9, x, 1.7, -1.2, 0.17);
    k.can("dark", 0.24, 0.12, x, 3.55, -1.2);
    k.rod("steel", 0.17, V(x, 0.4, 0.2), V(x, 0.4, 2), 20);
    flange(k, x, 0.4, 0.75, 0.16, true);
    valve(k, x, 0.4, 1.3, 0.15);
    // Scrubbers in front, taking liquids out of the gas.
    k.can("white", 0.26, 1.15, x + 0.62, 0.08, 1.15);
    k.add("white", new THREE.SphereGeometry(0.26, 22, 12, 0, PI * 2, 0, PI / 2), x + 0.62, 1.23, 1.15);
  }
  k.halo(0xff8a52, 0.8, 0, 3.7, -1.2);
  // Coolers: a deck of fans on legs.
  k.group(3.5, 0, -0.9, 0, () => {
    k.box("dark", 1.5, 0.5, 2.4, 0, 0.9, 0);
    for (const x of [-0.66, 0.66]) for (const z of [-1.1, 1.1]) k.rod("steel", 0.035, V(x, 0, z), V(x, 0.95, z), 6);
    for (const z of [-0.75, 0, 0.75]) {
      k.can("steel", 0.36, 0.14, 0, 1.4, z);
      k.can("dark", 0.31, 0.02, 0, 1.535, z);
      for (let b = 0; b < 4; b++) k.box("steel", 0.56, 0.012, 0.07, 0, 1.55, z, (b * PI) / 4);
    }
  });
  k.rod("gas", 0.2, V(-3.4, 0.4, 2), V(3.4, 0.4, 2), 26);
  lamp(k, -4, 2.6, 2);
  lamp(k, 4, 2.6, 2);
}

function powerPlant(k: Kit, roll: () => number) {
  k.box("slab", 10, 0.08, 7.4, 0, 0, 0);
  k.block("wall", 4.6, 2, 2.6, -0.4, 0.06, 0.6, 0.05);
  k.box("roof", 4.8, 0.12, 2.8, -0.4, 2.06, 0.6);
  k.group(-0.4, 0, 0.6, 0, () => windows(k, 4.6, 1.5, 2.6, 0.4, 11, 2, 0.8, roll));
  k.halo(0xffd58a, 3.4, -0.4, 1.4, 2.2);
  for (const x of [-1.5, 0.7]) {
    k.block("dark", 1.4, 2.5, 1.5, x, 0.06, -1.6, 0.05);
    for (let i = 0; i < 5; i++) k.box("steel", 1.46, 0.05, 1.56, x, 0.4 + i * 0.5, -1.6);
    k.can("white", 0.34, 5.2, x, 0.06, -2.7, 0.27);
    for (const y of [3.9, 4.6]) k.can("red", 0.3, 0.13, x, y, -2.7, 0.292);
    k.halo(0xff5a52, 1.1, x, 5.35, -2.7);
  }
  // The cooling tower, waisted.
  const tower = Array.from({ length: 18 }, (_, i) => {
    const t = i / 17;
    return new THREE.Vector2(1.55 * Math.sqrt(1 + ((t - 0.72) * 1.55) ** 2) * 0.72, t * 3.4);
  });
  k.add("white", new THREE.LatheGeometry(tower, 44), 3.3, 0.06, -1.3);
  k.add("dark", new THREE.CircleGeometry(1.08, 36), 3.3, 3.36, -1.3, new THREE.Quaternion().setFromAxisAngle(V(1, 0, 0), -PI / 2));
  k.box("dark", 1.5, 0.7, 0.9, 3.5, 0.06, 2.1);
  for (const x of [3.05, 3.5, 3.95]) k.can("steel", 0.05, 0.45, x, 0.76, 2.1);
  lamp(k, -4.3, 2.9, 2);
  lamp(k, 1.9, 3, 2);
}
function pylon(k: Kit, x: number, z: number) {
  k.group(x, 0, z, 0, () => {
    for (const [sx, sz] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) k.rod("steel", 0.022, V(sx * 0.4, 0, sz * 0.4), V(sx * 0.07, 3.8, sz * 0.07), 5);
    for (const y of [0.9, 1.7, 2.4]) {
      const r = mix(0.4, 0.07, y / 3.8);
      const up = mix(0.4, 0.07, (y + 0.65) / 3.8);
      for (const [a, b] of [[V(-r, y, -r), V(up, y + 0.65, -up)], [V(r, y, -r), V(up, y + 0.65, up)], [V(r, y, r), V(-up, y + 0.65, up)], [V(-r, y, r), V(-up, y + 0.65, -up)]] as const) k.rod("steel", 0.012, a, b, 4);
    }
    for (const [y, w] of [[2.9, 0.95], [3.4, 0.7]] as const) k.rod("steel", 0.022, V(0, y, -w), V(0, y, w), 5);
  });
}
const wires = (k: Kit, xs: [number, number][]) => {
  for (let i = 0; i < xs.length - 1; i++)
    for (const [y, w] of [[2.88, 0.93], [2.88, -0.93], [3.38, 0.68], [3.38, -0.68]] as const) {
      const [a, b] = [V(xs[i]![0], y, xs[i]![1] + w), V(xs[i + 1]![0], y, xs[i + 1]![1] + w)];
      k.bend("steel", 0.007, [a, a.clone().lerp(b, 0.25).setY(y - 0.36), a.clone().lerp(b, 0.5).setY(y - 0.48), a.clone().lerp(b, 0.75).setY(y - 0.36), b], 3);
    }
};

function town(k: Kit, roll: () => number) {
  for (let i = -4; i <= 4; i++)
    for (let j = -3; j <= 3; j++) {
      const near = 1 - hypot(i / 5, j / 4);
      if (near < 0.05 || roll() < 0.12) continue;
      const [w, d] = [0.62 + roll() * 0.3, 0.62 + roll() * 0.3];
      const h = 0.5 + near * near * (1.2 + roll() * 3.2);
      k.group(i * 1.15 + roll() * 0.2, 0, j * 1.15 + roll() * 0.2, 0, () => {
        k.box(roll() < 0.4 ? "wall" : "roof", w, h, d, 0, 0, 0);
        windows(k, w, h - 0.12, d, 0.06, 4, max(2, Math.round(h / 0.24)), 0.42, roll);
      });
    }
  k.halo(0xffc878, 11, 0, 1.2, 0);
}

/** One storey with the roof and the near walls taken off, so the room can be seen. */
function controlRoom(k: Kit) {
  k.box("slab", 5.4, 0.14, 4.2, 0, 0, 0);
  k.box("dark", 5, 0.03, 3.8, 0, 0.14, 0);
  k.box("wall", 5.1, 2, 0.12, 0, 0.14, -1.95);
  k.box("wall", 0.12, 2, 3.9, -2.5, 0.14, 0);
  k.box("wall", 0.12, 0.5, 3.9, 2.5, 0.14, 0);
  k.box("roof", 5.24, 0.1, 0.3, 0, 2.14, -1.92);
  k.box("dark", 4.5, 1.36, 0.06, 0, 0.62, -1.86);
  for (const [i, x] of [-1.45, 0, 1.45].entries()) {
    k.group(x, 0.14, i === 1 ? 0.15 : 0.45, i === 0 ? 0.24 : i === 2 ? -0.24 : 0, () => {
      k.block("white", 1.2, 0.05, 0.52, 0, 0.42, 0, 0.02);
      for (const s of [-0.52, 0.52]) k.box("dark", 0.05, 0.42, 0.42, s, 0, 0);
      for (const s of [-0.36, 0, 0.36]) {
        k.box("dark", 0.33, 0.23, 0.02, s, 0.52, -0.13);
        k.box("cool", 0.3, 0.19, 0.012, s, 0.54, -0.113);
      }
      k.halo(0x8ef0ff, 1, 0, 0.66, -0.05);
      // A chair, and someone in it at two of the three desks.
      k.can("dark", 0.13, 0.04, 0, 0.26, 0.52, 0.13, 16);
      k.rod("steel", 0.02, V(0, 0, 0.52), V(0, 0.27, 0.52), 6);
      k.box("dark", 0.26, 0.32, 0.04, 0, 0.32, 0.66);
      if (i === 1) return;
      k.add(i ? "coat" : "gas", new THREE.CapsuleGeometry(0.1, 0.22, 4, 12), 0, 0.5, 0.52);
      k.add("white", new THREE.SphereGeometry(0.078, 16, 12), 0, 0.8, 0.5);
    });
  }
  // The mast.
  k.group(3.5, 0, -1.6, 0, () => {
    for (const a of [0, 1, 2].map((n) => (n * PI * 2) / 3)) k.rod("steel", 0.02, V(cos(a) * 0.26, 0, sin(a) * 0.26), V(cos(a) * 0.05, 5, sin(a) * 0.05), 5);
    for (let y = 0.4; y < 4.8; y += 0.4) k.add("steel", new THREE.TorusGeometry(mix(0.26, 0.05, y / 5), 0.01, 4, 3), 0, y, 0, new THREE.Quaternion().setFromAxisAngle(V(1, 0, 0), PI / 2));
    for (const [y, turn] of [[3.2, 0.6], [3.9, 2.4]] as const)
      k.add("white", new THREE.SphereGeometry(0.34, 24, 10, 0, PI * 2, 0, 0.95), sin(turn) * -0.06, y, cos(turn) * -0.06, new THREE.Quaternion().setFromEuler(new THREE.Euler(-PI / 2, turn, 0, "YXZ")));
    k.add("red", new THREE.SphereGeometry(0.05, 12, 8), 0, 5.04, 0);
    k.halo(0xff5a52, 1.2, 0, 5.05, 0);
  });
}

function office(k: Kit, roll: () => number) {
  k.box("slab", 6.4, 0.08, 5, 0, 0, 0);
  k.box("dark", 3.6, 0.7, 2.2, 0, 0.08, 0);
  k.box("warm", 1.5, 0.5, 0.02, 0.9, 0.14, 1.105);
  k.halo(0xffd58a, 2.4, 0.9, 0.4, 1.4);
  k.block("wall", 4, 3.5, 2.5, 0, 0.72, 0, 0.05);
  windows(k, 4, 3.3, 2.5, 0.82, 9, 5, 0.58, roll);
  k.box("roof", 4.1, 0.1, 2.6, 0, 4.2, 0);
  k.box("dark", 1.2, 0.36, 0.9, -0.8, 4.3, 0);
  k.box("slab", 1.9, 0.05, 1.3, 0.9, 0.7, 1.7);
  for (const x of [0.1, 1.7]) k.rod("steel", 0.03, V(x, 0.05, 2.25), V(x, 0.72, 2.25), 8);
  for (const [x, c] of [[-2.3, "white"], [-1.5, "coat"], [2.5, "gas"]] as const) {
    k.block(c, 0.42, 0.16, 0.86, x, 0.14, 2.3, 0.05);
    k.block("dark", 0.36, 0.14, 0.44, x, 0.28, 2.34, 0.05);
  }
  lamp(k, -2.9, 1.8);
  lamp(k, 2.9, 1.2);
}

/** Tanks with a slice cut away, so the crude inside can be seen. */
function tankFarm(k: Kit) {
  const R = 1.42;
  const H = 1.75;
  k.box("slab", 13.6, 0.05, 10.2, 0, 0, 0);
  for (const [x, z, paint, level] of [
    [-3.9, -2.4, "light", 0.82], [0.3, -2.4, "heavy", 0.64], [4.3, -2.4, "sour", 0.74],
    [-3.9, 2.1, "light", 0.46], [0.3, 2.1, "sour", 0.88], [4.3, 2.1, "blend", 0.58],
  ] as const) {
    k.group(x, 0.05, z, 0, () => {
      const [from, sweep] = [-0.32 + PI / 2, PI * 1.62];
      for (const r of [R, R - 0.05]) k.add("white", new THREE.CylinderGeometry(r, r, H, 60, 1, true, from, sweep), 0, H / 2, 0);
      for (const y of [0.02, 0.62, 1.2, H]) k.add("steel", new THREE.TorusGeometry(R + 0.02, y === H ? 0.05 : 0.018, 6, 60, sweep), 0, y, 0, new THREE.Quaternion().setFromEuler(new THREE.Euler(PI / 2, 0, -from + PI / 2 - sweep, "XYZ")));
      k.can(paint, R - 0.07, H * level, 0, 0.02, 0, R - 0.07, 60);
      k.can("steel", R - 0.09, 0.05, 0, H * level + 0.03, 0, R - 0.09, 60);
      for (let i = 0; i < 26; i++) {
        const a = PI * 0.95 + i * 0.062;
        k.box("steel", 0.2, 0.02, 0.09, sin(a) * (R + 0.12), 0.05 + i * (H / 26), cos(a) * (R + 0.12), a);
      }
    });
    k.halo(PAINT[paint].color, 1.9, x + 0.5, 0.8, z + 1.2);
  }
  for (const z of [-4.9, -0.2, 4.6]) k.box("slab", 13.2, 0.34, 0.14, 0, 0, z);
  for (const x of [-6.6, -1.8, 2.3, 6.5]) k.box("slab", 0.14, 0.34, 9.6, x, 0, -0.15);
  k.bend("oil", 0.09, [V(-6.4, 0.22, -0.55), V(-2, 0.22, -0.55), V(2.2, 0.22, -0.55), V(6.4, 0.22, -0.4)], 12);
  for (const x of [-3.9, 0.3, 4.3]) for (const z of [-1, 0.65]) k.rod("oil", 0.07, V(x, 0.22, -0.5), V(x, 0.22, z), 10);
  lamp(k, -6.4, 4.4, 2.3);
  lamp(k, 6.4, -4.6, 2.3);
}

const truck = (k: Kit, x: number, z: number, turn: number, paint: Paint) =>
  k.group(x, 0.05, z, turn, () => {
    const lying = new THREE.Quaternion().setFromAxisAngle(V(0, 0, 1), PI / 2);
    k.add("steel", new THREE.CapsuleGeometry(0.31, 2, 6, 28), -0.35, 0.66, 0, lying);
    k.box("dark", 2.8, 0.07, 0.4, -0.2, 0.26, 0);
    k.box(paint, 1.9, 0.09, 0.012, -0.35, 0.62, 0.312);
    k.block(paint, 0.62, 0.68, 0.62, 1.42, 0.24, 0, 0.07);
    k.box("dark", 0.03, 0.24, 0.5, 1.735, 0.58, 0);
    k.box("warm", 0.02, 0.06, 0.1, 1.745, 0.34, 0.2);
    k.box("warm", 0.02, 0.06, 0.1, 1.745, 0.34, -0.2);
    k.halo(0xffe2a8, 0.7, 1.85, 0.4, 0);
    for (const wx of [-1.3, -0.98, 0.95, 1.45]) for (const s of [-0.27, 0.27]) k.rod("dark", 0.15, V(wx, 0.15, s - 0.06), V(wx, 0.15, s + 0.06), 18);
  });
function loadingRack(k: Kit) {
  k.box("slab", 8.6, 0.05, 5.6, 0, 0, 0.2);
  k.box("roof", 5.2, 0.12, 3.6, 0, 2.05, -0.1);
  k.box("oil", 5.24, 0.07, 3.64, 0, 2.17, -0.1);
  for (const x of [-2.3, 2.3]) for (const z of [-1.6, 1.4]) k.rod("steel", 0.05, V(x, 0, z), V(x, 2.06, z), 10);
  for (const z of [-1, 0.8]) {
    for (const x of [-1.4, 0, 1.4]) k.box("warm", 0.8, 0.025, 0.09, x, 2.02, z);
    k.halo(0xffe2a8, 3.2, 0, 1.8, z);
  }
  k.box("slab", 3.4, 0.16, 0.4, -0.2, 0.05, -0.1);
  for (const x of [-1.1, 0.4]) {
    k.block("white", 0.24, 0.62, 0.22, x, 0.2, -0.1, 0.03);
    k.box("cool", 0.15, 0.13, 0.012, x, 0.6, 0.016);
    k.halo(0x8ef0ff, 0.4, x, 0.66, 0.05);
    for (const s of [-1, 1]) k.bend("oil", 0.035, [V(x, 0.7, -0.1), V(x, 1.72, -0.1 + s * 0.12), V(x, 1.7, -0.1 + s * 0.6), V(x, 1.08, -0.1 + s * 0.95)], 8);
  }
  truck(k, 0.1, 0.88, 0, "gas");
  truck(k, 0.1, -1.1, 0, "coat");
  truck(k, 4.7, 2.2, -0.35, "oil");
  lamp(k, -3.9, 2.5, 2);
  lamp(k, 3.9, -2, 2);
}

function ship(k: Kit) {
  const hull = new THREE.Shape();
  hull.moveTo(-3.6, -0.55);
  hull.lineTo(2.6, -0.55);
  hull.quadraticCurveTo(3.6, -0.4, 4.1, 0);
  hull.quadraticCurveTo(3.6, 0.4, 2.6, 0.55);
  hull.lineTo(-3.6, 0.55);
  hull.quadraticCurveTo(-3.85, 0, -3.6, -0.55);
  const flat = new THREE.Quaternion().setFromAxisAngle(V(1, 0, 0), -PI / 2);
  k.add("dark", new THREE.ExtrudeGeometry(hull, { depth: 0.75, bevelEnabled: false, curveSegments: 16 }), 0, -0.6, 0, flat);
  k.add("oil", new THREE.ExtrudeGeometry(hull, { depth: 0.07, bevelEnabled: false, curveSegments: 16 }), 0, 0.15, 0, flat);
  k.block("white", 0.8, 1.05, 0.9, -2.9, 0.2, 0, 0.04);
  for (const y of [0.55, 0.85, 1.08]) k.box("warm", 0.014, 0.08, 0.7, -2.49, y, 0);
  k.can("oil", 0.14, 0.5, -3.2, 1.25, 0);
  for (const z of [-0.2, 0, 0.2]) k.rod("steel", 0.035, V(-2.3, 0.34, z), V(2.7, 0.34, z), 8);
  for (const x of [-1.2, 0.1, 1.4]) k.rod("steel", 0.045, V(x, 0.36, -0.42), V(x, 0.36, 0.42), 8);
  k.halo(0xffd58a, 1.6, -2.4, 0.9, 0);
}

/** A tractor with a side boom, for lowering pipe into the ditch. */
const sideboom = (k: Kit, x: number, z: number, turn: number) =>
  k.group(x, 0, z, turn, () => {
    for (const s of [-0.3, 0.3]) k.block("dark", 1.15, 0.28, 0.2, 0, 0, s, 0.12);
    k.block("gas", 0.85, 0.36, 0.42, 0.05, 0.24, 0, 0.05);
    k.block("dark", 0.36, 0.36, 0.38, -0.3, 0.56, 0, 0.04);
    k.box("gas", 0.42, 0.04, 0.44, -0.3, 0.92, 0);
    k.rod("steel", 0.034, V(0.3, 0.3, 0.34), V(0.1, 1.75, 1.05), 8);
    k.rod("steel", 0.034, V(-0.3, 0.3, 0.34), V(0.1, 1.75, 1.05), 8);
    k.rod("dark", 0.012, V(0.1, 1.75, 1.05), V(0.1, 0.5, 1.15), 5);
    k.rod("dark", 0.012, V(0.1, 1.75, 1.05), V(-0.2, 0.7, -0.1), 5);
    k.halo(0xffe2a8, 0.6, 0.5, 0.45, 0);
  });
const digger = (k: Kit, x: number, z: number, turn: number) =>
  k.group(x, 0, z, turn, () => {
    for (const s of [-0.3, 0.3]) k.block("dark", 1.2, 0.26, 0.22, 0, 0, s, 0.12);
    k.can("dark", 0.26, 0.1, 0, 0.26, 0);
    k.block("gas", 0.95, 0.42, 0.66, -0.12, 0.36, 0, 0.06);
    k.block("dark", 0.38, 0.4, 0.28, 0.2, 0.62, 0.17, 0.04);
    k.rod("gas", 0.06, V(0.3, 0.62, -0.1), V(1.15, 1.45, -0.1), 8);
    k.rod("gas", 0.05, V(1.15, 1.45, -0.1), V(1.75, 0.6, -0.1), 8);
    k.block("dark", 0.3, 0.28, 0.36, 1.72, 0.32, -0.1, 0.06);
  });

/** The stretch still being laid: welded pipe, then loose joints, then survey stakes. */
function spread(k: Kit, roll: () => number) {
  const n = 8;
  for (let i = 0; i < n; i++) {
    const [a, b] = [AHEAD.getPointAt(0.03 + i * 0.056), AHEAD.getPointAt(0.03 + i * 0.056 + 0.046)];
    const skew = i < 3 ? 0 : (roll() - 0.5) * 0.22;
    const y = 0.34;
    k.rod("coat", 0.145, V(a.x, y, a.z - skew), V(b.x, y, b.z + skew), 24);
    for (const [p, s] of [[a, -skew], [b, skew]] as const) {
      const inward = b.clone().sub(a).normalize().multiplyScalar(p === a ? 0.1 : -0.1);
      k.rod("steel", 0.149, V(p.x, y, p.z + s), V(p.x + inward.x, y, p.z + s + inward.z), 24);
      k.box("soil", 0.3, 0.2, 0.5, mix(p.x, (a.x + b.x) / 2, 0.3), 0, mix(p.z, (a.z + b.z) / 2, 0.3));
    }
  }
  for (let i = 0; i < 11; i++) {
    const p = AHEAD.getPointAt(0.52 + i * 0.045);
    for (const s of [-0.5, 0.5]) {
      k.rod("white", 0.018, V(p.x, 0, p.z + s), V(p.x, 0.8, p.z + s), 5);
      k.box("flagged", 0.2, 0.12, 0.01, p.x + 0.11, 0.68, p.z + s);
      k.halo(0xffe04a, 0.5, p.x + 0.1, 0.74, p.z + s);
    }
  }
  sideboom(k, 18.9, 8.95, -2.99);
  sideboom(k, 21.4, 8.65, -2.99);
  digger(k, 26.6, 7.5, 2.75);
  k.halo(0xbfe8ff, 2.6, 23.35, 0.45, 6.98);
  k.block("white", 1.1, 0.5, 0.5, 20.3, 0.16, 10.2, 0.08);
  k.block("dark", 0.4, 0.3, 0.46, 20.95, 0.28, 10.2, 0.06);
}

/** The open dig: a fence, a crew with an instrument, and the pipe with its coating cleaned back. */
function dugOut(k: Kit) {
  digger(k, -1.7, -5.5, -0.25);
  for (let i = 0; i <= 7; i++) {
    const x = -0.9 + i * 0.95;
    k.rod("steel", 0.016, V(x, 0, -5.55 + sin(i) * 0.05), V(x, 0.6, -5.55 + sin(i) * 0.05), 5);
    if (i < 7) k.box("flagged", 0.95, 0.03, 0.008, x + 0.475, 0.5, -5.55);
  }
  for (const [x, z, c, up] of [[2.9, -6.15, "coat", -1.12], [1.1, -5.2, "gas", 0], [4.4, -5.2, "oil", 0]] as const) {
    k.add(c, new THREE.CapsuleGeometry(0.1, 0.3, 4, 12), x, up + 0.52, z);
    for (const s of [-0.05, 0.05]) k.rod("dark", 0.04, V(x + s, up, z), V(x + s, up + 0.32, z), 6);
    k.add("white", new THREE.SphereGeometry(0.09, 16, 12), x, up + 0.88, z);
  }
  k.block("white", 1.5, 0.62, 0.62, -5.4, 0.2, -5.6, 0.08);
  k.block("dark", 0.5, 0.3, 0.56, -4.85, 0.6, -5.6, 0.06);
  for (const wx of [-5.9, -4.9]) for (const s of [-5.9, -5.3]) k.rod("dark", 0.15, V(wx, 0.15, s - 0.04), V(wx, 0.15, s + 0.04), 16);
  lamp(k, 0.4, -8.9, 1.8);
  lamp(k, 4.6, -8.9, 1.8);
}

/* ---------- Lines ---------- */

/** How high each line runs. The gas line drops into the dig, where it lies uncovered. */
const gasAt = (x: number) => 0.36 - 1.02 * step(-2.6, -1.2, x) * step(6.8, 5.6, x);
const laid = (c: THREE.Curve<THREE.Vector3>, y: (x: number) => number, n: number) => new THREE.CatmullRomCurve3(c.getSpacedPoints(n).map((p) => V(p.x, y(p.x), p.z)), false, "catmullrom", 0.5);

/* ---------- The scene ---------- */

export interface World {
  canvas: HTMLCanvasElement;
  size(w: number, h: number, ratio?: number): void;
  /** Points the camera. `shift` moves the subject right by that share of the width. */
  aim(shot: Shot, shift?: number, rise?: number): void;
  /** Where a labelled point falls in the frame, from 0 to 1 both ways. */
  spot(mark: Mark): { x: number; y: number };
  draw(dt: number): void;
}

export interface Options {
  /** Finer ground and shadows, for photographs. */
  fine?: boolean;
  /** Draws the whole country as a glowing wireframe, for the simulated one. */
  model?: number;
}

export function world({ fine = false, model }: Options = {}): World {
  const roll = dice(20270313);
  const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: "high-performance", preserveDrawingBuffer: fine });
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.12;
  renderer.shadowMap.enabled = model === undefined;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.shadowMap.autoUpdate = false;
  const scene = new THREE.Scene();
  const ink = new THREE.Color(0x040b0d);
  scene.background = ink;
  scene.fog = new THREE.FogExp2(0x0b2a30, 0.0135);
  const camera = new THREE.PerspectiveCamera(36, 1, 0.1, 160);

  const maker = new THREE.PMREMGenerator(renderer);
  scene.environment = maker.fromScene(new RoomEnvironment(), 0.04).texture;
  scene.environmentIntensity = 0.32;
  maker.dispose();
  scene.add(new THREE.HemisphereLight(0x8fd8e6, 0x0b1a1c, 0.6));
  const sun = new THREE.DirectionalLight(0xffd3a0, 2.7);
  sun.position.set(-30, 17, 18);
  sun.castShadow = true;
  sun.shadow.mapSize.setScalar(fine ? 8192 : 2048);
  Object.assign(sun.shadow.camera, { left: -44, right: 44, top: 30, bottom: -30, near: 1, far: 90 });
  sun.shadow.bias = -0.0004;
  sun.shadow.normalBias = 0.03;
  const rim = new THREE.DirectionalLight(0x53c7ff, 1.1);
  rim.position.set(24, 12, -26);
  scene.add(sun, rim);

  /* Ground */
  const [W, D] = [104, 64];
  const land = new THREE.PlaneGeometry(W, D, fine ? 860 : 300, fine ? 530 : 185).rotateX(-PI / 2);
  const at = land.getAttribute("position") as THREE.BufferAttribute;
  const colour = new Float32Array(at.count * 3);
  const [grass, high, soil, gravel, sand, c] = [0x123030, 0x1f4a47, 0x6d4d33, 0x26393b, 0x3f4c44, 0].map((h) => new THREE.Color(h)) as [THREE.Color, THREE.Color, THREE.Color, THREE.Color, THREE.Color, THREE.Color];
  const spots: [number, number, number][] = [];
  for (let i = 0; i < at.count; i++) {
    const [x, z] = [at.getX(i), at.getZ(i)];
    const t = terrain(x, z);
    at.setY(i, t.h);
    c.copy(grass).lerp(high, step(0.2, 5, t.h)).lerp(gravel, (1 - t.level) * 0.55).lerp(sand, step(0.1, 0.6, t.bay));
    c.lerp(soil, max(t.open, step(1.7, 1.1, t.way) * step(15.5, 17.5, x) * 0.75, step(1.9, 1.2, t.way) * step(-2, -0.6, x) * step(7, 5.6, x) * step(-3, -5, z) * 0.6));
    c.multiplyScalar(0.86 + 0.28 * noise(x * 1.7 + 9, z * 1.7 + 9));
    colour.set([c.r, c.g, c.b], i * 3);
    if (t.level > 0.55 && t.bay < 0.02 && t.h > 0.3) spots.push([x, t.h, z]);
  }
  land.setAttribute("color", new THREE.BufferAttribute(colour, 3));
  land.computeVertexNormals();
  const glow = model === undefined ? new THREE.Color(0x3fd9c7) : new THREE.Color(model);
  const ground = new THREE.MeshStandardMaterial({ vertexColors: model === undefined, color: model === undefined ? 0xffffff : 0x0a0d12, roughness: 0.96, metalness: 0 });
  ground.onBeforeCompile = (shader) => {
    shader.uniforms.glow = { value: glow };
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vAt; uniform vec3 glow;\nfloat hash(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }\nfloat grain(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }\nfloat ruled(float v, float w){ float d = abs(fract(v - .5) - .5) / max(fwidth(v), 1e-5); return 1. - smoothstep(w - .6, w + .6, d); }")
      .replace("#include <color_fragment>", "#include <color_fragment>\nfloat near = smoothstep(.35, .02, fwidth(vAt.x)); diffuseColor.rgb *= .72 + .4 * grain(vAt.xz * 3.1) + .3 * near * (grain(vAt.xz * 17.) - .3);")
      .replace(
        "#include <emissivemap_fragment>",
        model === undefined
          ? "float contour = ruled(vAt.y * 1.9, .55) * smoothstep(.75, .2, fwidth(vAt.y * 1.9)) * step(.12, vAt.y); totalEmissiveRadiance += glow * contour * .2;"
          : "float mesh = max(ruled(vAt.x * .8, .5), ruled(vAt.z * .8, .5)) * .55 + ruled(vAt.y * 1.6, .9) * step(.1, vAt.y) * 1.3; totalEmissiveRadiance += glow * mesh;",
      );
  };
  const plain = new THREE.Mesh(land, ground);
  plain.receiveShadow = true;
  scene.add(plain);
  const water = new THREE.Mesh(new THREE.CircleGeometry(22, 60).rotateX(-PI / 2), new THREE.MeshStandardMaterial({ color: model === undefined ? 0x0d3440 : 0x0a0d12, roughness: 0.16, metalness: 0.55 }));
  water.position.set(-36, -0.42, 12);
  scene.add(water);

  // The last light, low along the horizon.
  const sky = new THREE.Mesh(
    new THREE.SphereGeometry(120, 48, 24),
    new THREE.ShaderMaterial({
      side: THREE.BackSide,
      depthWrite: false,
      fog: false,
      uniforms: { low: { value: model === undefined ? new THREE.Color(0x0c2f37) : glow.clone().multiplyScalar(0.006) }, ink: { value: ink } },
      vertexShader: "varying vec3 vP; void main(){ vP = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }",
      fragmentShader:
        "varying vec3 vP; uniform vec3 low; uniform vec3 ink; void main(){ float up = clamp(normalize(vP).y, 0., 1.); gl_FragColor = vec4(mix(low, ink, pow(smoothstep(0., .34, up), .55)), 1.);\n#include <colorspace_fragment>\n}",
    }),
  );
  scene.add(sky);

  /* Everything built */
  const k = new Kit();
  k.group(-24, 0, -6, -0.16, () => meterStation(k));
  k.group(-10, 0, -9.7, 0, () => compressor(k));
  k.group(18.4, 0, -10.6, 0, () => powerPlant(k, roll));
  k.group(30.5, 0, -11.5, 0.12, () => town(k, roll));
  k.group(-3, 0, 2.2, 0, () => controlRoom(k));
  k.group(7, 0, 2.2, 0, () => office(k, roll));
  k.group(-19, 0, 7.4, 0, () => tankFarm(k));
  k.group(-4, 0, 12.6, 0, () => loadingRack(k));
  k.group(-31, 0, 12.4, PI / 2 + 0.12, () => ship(k));
  k.box("slab", 4.6, 0.14, 0.7, -28.3, 0.02, 10.4);
  k.bend("oil", 0.08, [V(-25.6, 0.3, 7), V(-27, 0.3, 9.6), V(-29.4, 0.34, 10.4), V(-30.2, 0.75, 10.8)], 10);
  spread(k, roll);
  dugOut(k);
  const line: [number, number][] = [[23.4, -13], [27.4, -15], [33, -17], [41, -19]];
  for (const [x, z] of line) pylon(k, x, z);
  wires(k, line);
  for (const [trace, y] of [[traces[0]!, gasAt], [traces[1]!, () => 0.3]] as const)
    for (let i = 3; i < trace.length - 2; i += 3) {
      const p = trace[i]!;
      if (y(p.x) < 0.3 && y === gasAt) continue;
      k.box("slab", 0.12, y(p.x), 0.46, p.x, 0, p.z);
    }

  const solid = new Map<Paint, THREE.Material>();
  const lines = model === undefined ? undefined : new THREE.LineBasicMaterial({ color: glow, toneMapped: false });
  const shell = new THREE.MeshBasicMaterial({ color: 0x05080c, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 });
  const put = (geometry: THREE.BufferGeometry, material: THREE.Material, crease = 24) => {
    const mesh = new THREE.Mesh(geometry, lines ? shell : material);
    mesh.castShadow = mesh.receiveShadow = !(material instanceof THREE.MeshBasicMaterial);
    scene.add(mesh);
    if (lines) scene.add(new THREE.LineSegments(new THREE.EdgesGeometry(geometry, crease), lines));
    return mesh;
  };
  for (const { paint, geometry } of k.meshes()) {
    const p: { color: number; metalness?: number; roughness?: number; emissive?: number; emissiveIntensity?: number; basic?: boolean } = PAINT[paint];
    const material = p.basic
      ? new THREE.MeshBasicMaterial({ color: p.color, toneMapped: false })
      : new THREE.MeshStandardMaterial({ color: p.color, metalness: p.metalness, roughness: p.roughness, emissive: p.emissive ?? 0, emissiveIntensity: p.emissiveIntensity ?? 1, side: paint === "white" ? THREE.DoubleSide : THREE.FrontSide });
    solid.set(paint, material);
    put(geometry, material);
  }

  /* The two lines, with product moving through them */
  const phase = { value: 0 };
  const flowing = (color: number, repeats: number) => {
    const m = new THREE.MeshStandardMaterial({ color, metalness: 0.3, roughness: 0.34 });
    m.onBeforeCompile = (shader) => {
      shader.uniforms.phase = phase;
      shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nvarying float vAlong;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAlong = uv.x;");
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\nvarying float vAlong; uniform float phase;")
        .replace("#include <emissivemap_fragment>", `float s = fract(vAlong * ${repeats.toFixed(1)} - phase); totalEmissiveRadiance += diffuseColor.rgb * (.16 + 1.15 * smoothstep(0., .08, s) * smoothstep(.5, .1, s));`);
    };
    return m;
  };
  const run = (path: THREE.Curve<THREE.Vector3>, pieces: number, r: number, color: number, repeats: number) => {
    const pipe = put(new THREE.TubeGeometry(path, pieces, r, 18), flowing(color, repeats), 181);
    if (lines) pipe.material = new THREE.MeshBasicMaterial({ color: glow, toneMapped: false });
  };
  run(laid(GAS, gasAt, 90), 620, 0.19, 0xffcf33, 44);
  run(laid(OIL, () => 0.3, 50), 300, 0.16, 0xff8450, 22);

  /* Trees, where the ground is wild */
  const pine = mergeGeometries([0, 1, 2].map((n) => new THREE.ConeGeometry(0.3 - n * 0.07, 0.5 - n * 0.04, 8).translate(0, n * 0.24 - 0.2, 0)))!;
  const pines = new THREE.InstancedMesh(pine, new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 1 }), model === undefined ? (fine ? 1500 : 800) : 0);
  const m = new THREE.Matrix4();
  for (let i = 0; i < pines.count; i++) {
    const [x, y, z] = spots[Math.floor(roll() * spots.length)]!;
    const grow = 0.55 + roll() * 0.95;
    pines.setMatrixAt(i, m.compose(V(x + roll() * 0.3, y + 0.36 * grow, z + roll() * 0.3), new THREE.Quaternion(), V(grow, grow * (0.9 + roll() * 0.5), grow)));
    pines.setColorAt(i, c.set(0x1f5148).multiplyScalar(0.65 + roll() * 0.75));
  }
  pines.castShadow = true;
  scene.add(pines);

  /* The control room's wall of screens */
  const wall = document.createElement("canvas");
  [wall.width, wall.height] = [1024, 308];
  const pen = wall.getContext("2d")!;
  pen.fillStyle = "#04161b";
  pen.fillRect(0, 0, 1024, 308);
  pen.lineWidth = 5;
  for (const [ink, y, lift, end] of [["#ffe04a", 96, 34, 1024], ["#3fd9c7", 190, 26, 700], ["#ff8450", 246, 16, 470]] as const) {
    pen.strokeStyle = ink;
    pen.beginPath();
    for (let x = 24; x < end - 24; x += 6) pen.lineTo(x, y + sin(x / 74 + y) * lift + sin(x / 31) * 6);
    pen.stroke();
    for (let x = 60; x < end - 24; x += 140) {
      pen.fillStyle = "#eafffb";
      pen.beginPath();
      pen.arc(x, y + sin(x / 74 + y) * lift + sin(x / 31) * 6, 9, 0, PI * 2);
      pen.fill();
    }
  }
  for (let i = 0; i < 16; i++) {
    pen.fillStyle = i % 5 === 3 ? "#ff9466" : "#52e0a4";
    pen.fillRect(748 + i * 16, 280 - (30 + roll() * 96), 10, 126);
  }
  pen.strokeStyle = "#1b4a52";
  pen.lineWidth = 6;
  for (const x of [342, 683]) pen.strokeRect(x, -10, 1, 330);
  const picture = new THREE.CanvasTexture(wall);
  picture.colorSpace = THREE.SRGBColorSpace;
  picture.anisotropy = 8;
  const screens = new THREE.Mesh(new THREE.PlaneGeometry(4.36, 1.24), new THREE.MeshBasicMaterial({ map: picture, toneMapped: false, color: lines ? glow : 0xffffff }));
  screens.position.set(-3, 1.3, 0.375);
  scene.add(screens);

  /* Light that spills */
  const soft = document.createElement("canvas");
  soft.width = soft.height = 128;
  const brush = soft.getContext("2d")!;
  const spill = brush.createRadialGradient(64, 64, 0, 64, 64, 64);
  for (const [stop, alpha] of [[0, 0.95], [0.12, 0.5], [0.35, 0.16], [0.7, 0.035], [1, 0]] as const) spill.addColorStop(stop, `rgba(255,255,255,${alpha})`);
  brush.fillStyle = spill;
  brush.fillRect(0, 0, 128, 128);
  const puff = new THREE.CanvasTexture(soft);
  if (!lines || fine)
    for (const h of k.halos) {
      const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: puff, color: lines ? glow : h.colour, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, opacity: 0.5, toneMapped: false }));
      sprite.position.copy(h.at);
      sprite.scale.setScalar(h.size);
      scene.add(sprite);
    }
  for (const [x, y, z, hue, power, reach] of [
    [-24, 2.6, -4.4, 0xffd9a0, 9, 7], [-10, 2.2, -7.2, 0xffd08a, 16, 9], [2.4, 1.7, -5.2, 0xffe0ae, 11, 6], [-3, 1.6, 2, 0x9fefff, 9, 5],
    [-4, 1.7, 12.6, 0xffe2b0, 20, 7], [8, 1, 5, 0xffd9a0, 7, 5], [-19, 3, 8, 0xffd9a0, 14, 11], [23.35, 0.7, 7.1, 0xcfeeff, 14, 6],
  ] as const) {
    const light = new THREE.PointLight(hue, power, reach, 1.7);
    light.position.set(x, y, z);
    scene.add(light);
  }

  const v = new THREE.Vector3();
  let [w, h] = [1, 1];
  renderer.shadowMap.needsUpdate = true;
  return {
    canvas: renderer.domElement,
    size(width, height, ratio = 1) {
      [w, h] = [width, height];
      renderer.setPixelRatio(ratio);
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
    },
    aim(shot, shift = 0, rise = 0) {
      // A narrow frame needs a wider lens to hold the same subject.
      camera.fov = shot.fov * min(1.75, max(1, (shot.wide ?? 1.45) / camera.aspect));
      camera.position.set(...shot.eye);
      camera.lookAt(...shot.look);
      if (shift || rise) camera.setViewOffset(w, h, -shift * w, rise * h, w, h);
      else camera.clearViewOffset();
      camera.updateProjectionMatrix();
      camera.updateMatrixWorld();
    },
    spot(mark) {
      v.copy(MARKS[mark]).project(camera);
      return { x: (v.x + 1) / 2, y: (1 - v.y) / 2 };
    },
    draw(dt) {
      phase.value = (phase.value + dt * 0.55) % 1;
      renderer.render(scene, camera);
    },
  };
}

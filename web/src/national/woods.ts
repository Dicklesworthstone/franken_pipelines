/**
 * Trees where the photograph shows them, grown by the page's own forest (src/scene/forest.ts) and swayed by its wind
 * solver. The photograph says where a crown is and how thick the woods are about it; the kinds and heights are chosen here.
 */
import * as THREE from "three";
import { Forest, type Planted } from "../scene/forest";
import type { Name } from "../scene/species";
import type { Ground } from "./ground";
import type { WindAsked } from "./wind-worker";

declare const SOLVER_URL: string, WIND_WORKER_URL: string;

/** Metres between trees in full woods. */
const APART = 6.7;
/** Trees this near a place the visitor looks from are drawn whole when close; the rest are always pictures. */
const WHOLE = 330;
/** Thinned beyond this, where one picture hides the next. */
const THICK = 800;
/** Metres to the top of the tallest tree, and from its trunk to the ends of its limbs. */
const [TALLEST, LIMB] = [36, 6];
/** Metres back from which the trees begin to give way to the photograph, which shows them better, and have gone. */
const [FADE, GONE] = [700, 1500];

const chance = (i: number, j: number, k: number) => {
  const s = Math.sin(i * 127.1 + j * 311.7 + k * 74.7) * 43758.5453;
  return s - Math.floor(s);
};
type Mix = readonly (readonly [Name, number])[];
const pick = (mix: Mix, r: number): Name => {
  let left = r * mix.reduce((n, [, share]) => n + share, 0);
  for (const [name, share] of mix) if ((left -= share) < 0) return name;
  return mix[0]![0];
};
/** The nine trees the forest can grow, mixed as each part of the country leans: needles in the West, pine and oak in the South. */
export function mixOf(lon: number, lat: number): Mix {
  if (lon < -103) return [["whitePine", 0.55], ["hemlock", 0.3], ["redcedar", 0.15]];
  if (lat < 36.5 && lon > -97) return [["whitePine", 0.42], ["redOak", 0.32], ["redMaple", 0.12], ["tulipTree", 0.09], ["redcedar", 0.05]];
  if (lon < -95) return [["redcedar", 0.3], ["redOak", 0.35], ["redMaple", 0.2], ["blackCherry", 0.15]];
  return [["redOak", 0.29], ["redMaple", 0.22], ["sugarMaple", 0.14], ["blackCherry", 0.1], ["sweetBirch", 0.08], ["tulipTree", 0.06], ["hemlock", 0.06], ["whitePine", 0.05]];
}

/** Trees by themselves and in hedgerows are lower than those that grow up among others. */
const grown = (thick: number) => 0.4 + 0.55 * Math.min(1, thick * 1.25);
/**
 * One tree to each cell of a jittered grid wherever `land.woods` finds a crown, at most `most` of them, evenly thinned. They
 * come in the order of their own numbers, so that any first part of the list is an even thinning of the whole.
 */
export function stand(land: Pick<Ground, "woods" | "height" | "reach">, mix: Mix, keep: (x: number, z: number) => boolean, most: number): Planted[] {
  const out: Planted[] = [], n = Math.ceil(land.reach / APART);
  for (let j = -n; j <= n; j++)
    for (let i = -n; i <= n; i++) {
      const x = (i + 0.12 + 0.76 * chance(i, j, 1)) * APART, z = (j + 0.12 + 0.76 * chance(i, j, 2)) * APART;
      if (Math.hypot(x, z) > THICK && chance(i, j, 3) < 0.4) continue;
      const thick = land.woods(x, z);
      if (!thick || keep(x, z)) continue;
      const size = grown(thick) * (0.84 + 0.32 * chance(i, j, 4));
      out.push({ name: pick(mix, chance(i, j, 5)), at: [x, land.height(x, z) - 0.2 * size, z], size, turn: chance(i, j, 6) * 6.283, chance: chance(i, j, 7), open: thick < 0.55 });
    }
  return out.sort((a, b) => a.chance - b.chance).slice(0, most);
}

/** A height that fills a byte of `canopy`, metres. */
export const ROOF = 48;
/**
 * The trees seen from straight above on the ground's own grid, two bytes to a square: how much of it lies
 * under a crown, and how high that crown reaches.
 */
export function canopy(trees: readonly Planted[], { side, metre, pixel }: Pick<Ground["grid"], "side" | "metre" | "pixel">): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(side * side * 2);
  for (const { at, size } of trees) {
    const [px, py] = pixel(at[0], at[2]), r = LIMB * size * metre, high = Math.min(255, Math.round((TALLEST * size * 255) / ROOF));
    for (let y = Math.max(0, Math.floor(py - r)); y <= Math.min(side - 1, py + r); y++)
      for (let x = Math.max(0, Math.floor(px - r)); x <= Math.min(side - 1, px + r); x++) {
        // Thick to half the way out and thin at the ends of the limbs.
        const dx = x + 0.5 - px, dy = y + 0.5 - py, s = Math.min(1, 2 - (2 * Math.sqrt(dx * dx + dy * dy)) / r) * 255, k = (y * side + x) * 2;
        if (s <= 0) continue;
        if (s > out[k]!) out[k] = s;
        if (high > out[k + 1]!) out[k + 1] = high;
      }
  }
  return out;
}
/**
 * The shade those crowns cast on level ground, two bytes to a square: how much of the sun they keep from it, and how much
 * of it lies under a crown. A crown fills the upper three quarters of its tree.
 */
export function cast(seen: Uint8Array, { side, beam: [bx, by] }: Pick<Ground["grid"], "side" | "beam">): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(side * side * 2), step = Math.max(1, 0.8 / Math.max(1e-6, Math.hypot(bx, by)));
  for (let y = 0, k = 0; y < side; y++)
    for (let x = 0; x < side; x++, k += 2) {
      const cover = seen[k]!, top = (seen[k + 1]! * ROOF) / 255;
      if (!cover) continue;
      out[k + 1] = cover;
      for (let up = top / 4; up <= top; up += step) {
        const i = Math.round(x - bx * up), j = Math.round(y - by * up);
        if (i < 0 || j < 0 || i >= side || j >= side) break;
        const at = (j * side + i) * 2;
        if (cover > out[at]!) out[at] = cover;
      }
    }
  return out;
}

/**
 * Which way to stand from the pipe, `back` metres off, to see it from a hill: the usual place where nothing is in the way, or
 * else along the line, which is kept clear, or higher, to look over the trees. `turn` is the way the line runs, radians from
 * east towards south, and so is `yaw`.
 */
export function outlook(land: Pick<Ground, "woods" | "height">, turn: number, back: number): { yaw: number; pitch: number } {
  const top = (x: number, z: number) => {
    let thick = 0;
    for (const [a, b] of [[0, 0], [LIMB, 0], [-LIMB, 0], [0, LIMB], [0, -LIMB]] as const) thick = Math.max(thick, land.woods(x + a, z + b));
    return land.height(x, z) + (thick && TALLEST * grown(thick));
  };
  const open = (yaw: number, pitch: number, places: readonly number[]) => {
    const flat = Math.cos(pitch) * back, x = Math.cos(yaw) * flat, z = Math.sin(yaw) * flat, y = 2 + Math.sin(pitch) * back;
    return places.every((along) => {
      const [a, b] = [Math.cos(turn) * along, Math.sin(turn) * along], from = land.height(a, b) + 2;
      for (let s = 1; s > 0.03; s -= 0.02) if (from + (y - from) * s < top(a + (x - a) * s, b + (z - b) * s)) return false;
      return true;
    });
  };
  const usual = { yaw: turn + Math.PI - 0.82, pitch: 0.2 };
  // The pipe here and where it runs a little way off on each side, or if woods or a bend hide those, the pipe here.
  for (const places of [[-30, 0, 30], [0]])
    for (const pitch of [0.2, 0.3, 0.42, 0.56, 0.72, 0.9])
      for (const off of [-0.82, 0.82, -0.4, 0.4, -0.15, 0.15, 0])
        for (const way of [Math.PI, 0]) if (open(turn + way + off, pitch, places)) return { yaw: turn + way + off, pitch };
  return { ...usual, pitch: 1.1 };
}

/** The wind solver's numbers as they last came from its own thread. Still air until the first come. */
class Wind {
  private readonly worker = new Worker(WIND_WORKER_URL, { type: "module" });
  private readonly names: string[] = [];
  private now = new Float32Array(0);
  private waiting = true;
  fresh = false;
  constructor() {
    this.worker.onmessage = (e: MessageEvent<Float32Array<ArrayBuffer>>) => {
      this.now = e.data;
      this.waiting = false;
      this.fresh = true;
    };
    this.worker.onerror = (e) => console.error("The wind didn’t load.", e.message);
  }
  private ask(what: WindAsked) {
    this.waiting = true;
    this.worker.postMessage(what);
  }
  index(name: string) {
    return this.names.push(name) - 1;
  }
  value(i: number) {
    return this.now[i] ?? 0;
  }
  /** Once every channel has been asked for by `index`. */
  start() {
    this.ask({ solver: SOLVER_URL, names: this.names });
  }
  step(seconds: number) {
    if (!this.waiting) this.ask({ seconds });
  }
  stop() {
    this.worker.terminate();
  }
}

export interface Planting {
  lon: number;
  lat: number;
  /** Where the visitor stands to look. */
  from: readonly THREE.Vector3[];
  /** Places to leave clear. */
  keep: (x: number, z: number) => boolean;
  /** For phones: fewer trees, and none drawn branch by branch. */
  light: boolean;
  /** Whether the visitor has left, and there is nothing to plant for. */
  over: () => boolean;
}
/** Lets the page draw and answer between one piece of work and the next. */
const breath = () => new Promise<void>((done) => setTimeout(done, 20));

export class Woods {
  readonly group: THREE.Group;
  private constructor(
    private readonly forest: Forest,
    private readonly wind: Wind,
    private readonly far: THREE.InstancedBufferGeometry,
    readonly count: number,
    private readonly from: readonly THREE.Vector3[],
    private readonly land: Ground,
  ) {
    this.group = forest.group;
  }
  /** Grows them a piece at a time while the page goes on. Nothing where the photograph shows no trees. */
  static async plant(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, land: Ground, o: Planting): Promise<Woods | undefined> {
    await breath();
    const trees = stand(land, mixOf(o.lon, o.lat), o.keep, o.light ? 14_000 : 90_000);
    if (!trees.length) return undefined;
    const wind = new Wind();
    try {
      await breath();
      if (o.over()) return wind.stop(), undefined;
      const forest = new Forest(renderer, { wind, season: 0.1 });
      wind.start();
      if (!o.light) {
        const near = trees.filter((t) => o.from.some((p) => Math.hypot(t.at[0] - p.x, t.at[2] - p.z) < WHOLE));
        for (const name of new Set(near.map((t) => t.name)))
          for (const open of [true, false]) {
            await breath();
            if (o.over()) return wind.stop(), undefined;
            forest.plant(near.filter((t) => t.name === name && !!t.open === open));
          }
      }
      await breath();
      if (o.over()) return wind.stop(), undefined;
      const far = forest.picture(trees, forest.photograph(renderer, o.light ? 192 : 384));
      await breath();
      if (o.over()) return wind.stop(), undefined;
      await renderer.compileAsync(forest.group, camera, scene);
      if (o.over()) return wind.stop(), undefined;
      const seen = canopy(trees, land.grid);
      await breath();
      land.shadow(cast(seen, land.grid));
      return new Woods(forest, wind, far.geometry as THREE.InstancedBufferGeometry, trees.length, o.light ? [] : o.from, land);
    } catch (e) {
      wind.stop();
      throw e;
    }
  }
  step(seconds: number) {
    this.wind.step(seconds);
    if (!this.wind.fresh) return;
    this.wind.fresh = false;
    this.forest.breeze.update();
  }
  /** Once a frame, before drawing. `back` is how far back the visitor has gone. */
  face(camera: THREE.PerspectiveCamera, towards: THREE.Vector3, back: number) {
    const share = Math.max(0, Math.min(1, (GONE - back) / (GONE - FADE)));
    this.group.visible = share > 0;
    this.land.shade(share);
    if (!share) return;
    this.far.instanceCount = Math.ceil(this.count * share);
    const { x, z } = camera.position;
    // Whole trees stand only round about the places to look from. Seen from anywhere else, every tree is its picture.
    this.forest.spare(share === 1 && this.from.some((p) => Math.hypot(x - p.x, z - p.z) < WHOLE - 150) ? 1 : 0.01);
    camera.updateMatrixWorld();
    this.forest.sort(camera, towards);
  }
  stop() {
    this.wind.stop();
  }
}

/**
 * The country the scenes stand in, as the page reads it: heights, cover, roads, rivers and buildings of the real square
 * round Jersey Shore, Pennsylvania, baked by src/land/bake.ts. Nothing here draws.
 */
import { unzipped } from "./unzip";
export const SQUARE = {
  /** UTM zone 18 north, metres. */
  west: 306_000,
  south: 4_561_000,
  side: 9_216,
  /** Height above the sea that the page calls 0. */
  level: 160,
} as const;

/** Side of the wider square that reaches the horizon, metres. */
export const WIDE = 49_152;

/** From a pixel of a 1,024-pixel map of the square to the page's metres. */
const px = (x: number, y: number): [number, number] => [x * 9 - 4608, y * 9 - 4608];
/** Where the company's own places stand: open, level ground, found in the elevation and land cover. */
export const SITES = {
  spread: { at: px(836, 240) },
  dig: { at: px(932, 240) },
  station: { at: px(846, 424) },
  gate: { at: px(611, 669) },
  terminal: { at: px(887, 659) },
  power: { at: px(749, 665) },
  town: { at: px(355, 730) },
} as const satisfies Record<string, { at: [number, number] }>;
export type Site = keyof typeof SITES;
/** The company's lines across the country. Woods are cleared `clear` metres either side of each. */
export const ROUTES = {
  /** The gas main, across Pine Creek's valley and over the hills either side. */
  main: { clear: 14, line: [px(470, 330), px(560, 296), px(640, 262), px(740, 240), px(806, 240), px(866, 240), px(905, 250), px(959, 230), px(1024, 204)] },
  /** Its branch down the valley, through the compressor station to the town's gate. */
  branch: { clear: 11, line: [px(882, 244), px(893, 300), px(892, 345), px(878, 385), px(861, 424), px(838, 470), px(832, 506), px(792, 540), px(700, 592), px(640, 640), px(611, 669)] },
  /** The products line into the terminal. */
  products: { clear: 11, line: [px(1024, 592), px(960, 612), px(910, 640), px(887, 659)] },
  /** The power plant's transmission line. */
  wires: { clear: 24, line: [px(749, 652), px(756, 560), px(744, 480), px(700, 380), px(652, 210), px(640, 0)] },
} as const satisfies Record<string, { clear: number; line: [number, number][] }>;

/** The square of the town that the laser survey was read over: its middle and half its side. */
export const TOWN = { at: [-1100, 2100], half: 1000 } as const;
export const ROOFS = ["flat", "gable", "cross", "hip", "lean"] as const;
/** The picture of the town's paving, centred on its place: cells a side, metres a cell, the reflectance drawn white, and the share of it below which ground is paved. */
export const PAVING = { count: 2048, step: 0.5, white: 38_000, edge: 0.75 } as const;
/** The town as it is stored: whole centimetres, thousandths of a radian, and tenths of a metre for trees. */
export interface TownFile {
  blocks: number[];
  chimneys: number[];
  cars: number[];
  trees: number[];
  /** The measured width of each of the country's roads, in tenths of a metre; 0 where the survey does not say. */
  streets: number[];
  decks: number[];
}
/** A rectangle of a building under one roof. Its own axes: u along `turn` (from +x toward +z), v a quarter turn on. */
export interface Block {
  x: number;
  z: number;
  /** Half its length and half its width. The ridge runs along the length; a lean-to falls toward +v. */
  long: number;
  wide: number;
  turn: number;
  roof: (typeof ROOFS)[number];
  /** Height of the ground beside it, of the eaves above that, and how far the roof climbs from them. */
  base: number;
  eave: number;
  rise: number;
  /** Blocks of one building share a number. */
  house: number;
  /** 0 homes, 1 shops, 2 industry, 3 farms, 4 schools and government, 5 assembly, 6 not known. */
  use: number;
}
export interface Town {
  blocks: Block[];
  chimneys: { x: number; z: number; top: number }[];
  /** Cars and trucks as they stood on the day of the flight. */
  cars: { x: number; z: number; turn: number; long: number; tall: number }[];
  trees: { x: number; z: number; tall: number; crown: number }[];
  streets: number[];
  /** Bridge decks: half length and width, bearing, height of the roadway's middle, and how much it climbs a metre along the bearing. */
  decks: { x: number; z: number; turn: number; long: number; wide: number; y: number; climb: number }[];
}
export function unpackTown(f: TownFile): Town {
  const rows = (list: number[], n: number) => Array.from({ length: list.length / n }, (_, i) => list.slice(i * n, i * n + n));
  return {
    blocks: rows(f.blocks, 11).map(([x, z, long, wide, turn, roof, base, eave, rise, house, use]) => ({ x: x! / 100, z: z! / 100, long: long! / 100, wide: wide! / 100, turn: turn! / 1000, roof: ROOFS[roof!]!, base: base! / 100, eave: eave! / 100, rise: rise! / 100, house: house!, use: use! })),
    chimneys: rows(f.chimneys, 3).map(([x, z, top]) => ({ x: x! / 100, z: z! / 100, top: top! / 100 })),
    cars: rows(f.cars, 5).map(([x, z, turn, long, tall]) => ({ x: x! / 100, z: z! / 100, turn: turn! / 1000, long: long! / 100, tall: tall! / 100 })),
    trees: rows(f.trees, 4).map(([x, z, tall, crown]) => ({ x: x! / 10, z: z! / 10, tall: tall! / 10, crown: crown! / 10 })),
    streets: f.streets.map((w) => w / 10),
    decks: rows(f.decks, 7).map(([x, z, turn, long, wide, y, climb]) => ({ x: x! / 100, z: z! / 100, turn: turn! / 1000, long: long! / 100, wide: wide! / 100, y: y! / 100, climb: climb! / 1e4 })),
  };
}

export interface LandHead {
  roads: { width: number; line: number[] }[];
  rails: number[][];
  water: number[][];
  creeks: number[][];
  buildings: { kind: number; tall: number; line: number[] }[];
}
export type Line = Float32Array;
/** Steps in tenths of a metre back to places in metres. */
export function unpackLine(steps: number[]): Line {
  const out = new Float32Array(steps.length);
  let [x, z] = [0, 0];
  for (let i = 0; i < steps.length; i += 2) {
    x += steps[i]!;
    z += steps[i + 1]!;
    out[i] = x / 10;
    out[i + 1] = z / 10;
  }
  return out;
}

/** Distance from a place to a straight stretch of line. */
export function offLine(x: number, z: number, a: readonly [number, number], b: readonly [number, number]): number {
  const [dx, dz] = [b[0] - a[0], b[1] - a[1]];
  const t = Math.min(1, Math.max(0, ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz || 1)));
  return Math.hypot(a[0] + dx * t - x, a[1] + dz * t - z);
}

/** A square of heights on a grid of posts. */
export class Heights {
  readonly h: Float32Array;
  constructor(
    bytes: Uint8Array,
    readonly count: number,
    unit: number,
    /** Middle and side, metres. */
    readonly at: readonly [number, number],
    readonly side: number,
  ) {
    const n = count * count;
    if (bytes.length !== n * 2) throw new Error(`Expected ${n * 2} bytes of heights, got ${bytes.length}`);
    const v = new Int32Array(n);
    this.h = new Float32Array(n);
    for (let j = 0; j < count; j++)
      for (let i = 0; i < count; i++) {
        const k = j * count + i;
        const d = ((bytes[k]! | (bytes[n + k]! << 8)) << 16) >> 16;
        const guess = i && j ? v[k - 1]! + v[k - count]! - v[k - count - 1]! : i ? v[k - 1]! : j ? v[k - count]! : 0;
        v[k] = guess + d;
        this.h[k] = v[k]! * unit;
      }
  }
  get step() {
    return this.side / (this.count - 1);
  }
  /** Grades a pad: level (or shaped by `shape`, in the pad's own axes) inside, easing back to the lie of the land. */
  grade(pad: { at: readonly [number, number]; half: readonly [number, number]; turn?: number; blend: number; level: number; shape?: (along: number, across: number) => number }) {
    const { at, half, blend, level, shape } = pad;
    const [c, s] = [Math.cos(pad.turn ?? 0), Math.sin(pad.turn ?? 0)];
    for (let j = 0; j < this.count; j++)
      for (let i = 0; i < this.count; i++) {
        const [dx, dz] = [this.at[0] - this.side / 2 + i * this.step - at[0], this.at[1] - this.side / 2 + j * this.step - at[1]];
        const [u, w] = [dx * c + dz * s, -dx * s + dz * c];
        const out = Math.hypot(Math.max(0, Math.abs(u) - half[0]), Math.max(0, Math.abs(w) - half[1]));
        if (out >= blend) continue;
        const t = out / blend;
        const k = j * this.count + i;
        const to = level + (shape ? shape(u, w) : 0);
        this.h[k] = to + (this.h[k]! - to) * t * t * (3 - 2 * t);
      }
  }
  holds(x: number, z: number, margin = 0): boolean {
    const half = this.side / 2 - margin;
    return Math.abs(x - this.at[0]) <= half && Math.abs(z - this.at[1]) <= half;
  }
  /** Height at a place, straight between the posts. */
  height(x: number, z: number): number {
    const u = Math.min(this.count - 1.001, Math.max(0, (x - this.at[0] + this.side / 2) / this.step));
    const w = Math.min(this.count - 1.001, Math.max(0, (z - this.at[1] + this.side / 2) / this.step));
    const [i, j] = [Math.floor(u), Math.floor(w)];
    const [a, b] = [u - i, w - j];
    const k = j * this.count + i;
    const { h, count } = this;
    return (h[k]! * (1 - a) + h[k + 1]! * a) * (1 - b) + (h[k + count]! * (1 - a) + h[k + count + 1]! * a) * b;
  }
}

/** What grows or stands on a piece of ground, from the National Land Cover Database. */
export const COVER = { water: 1, lawn: 2, houses: 3, streets: 4, downtown: 5, bare: 6, broadleaf: 7, evergreen: 8, mixed: 9, shrub: 10, grass: 11, pasture: 12, crops: 13, swamp: 14, marsh: 15 } as const;

/** What a field holds in the middle of October: corn or soybean stubble, new wheat or a cover crop, hay, or bare ground. */
export const FIELD = { corn: 1, soy: 2, sown: 3, hay: 4, bare: 5 } as const;
/** Cells a side in the picture of the fields, two bytes each: kind and heading (of 32 in a half turn, from +x toward +z), then the field's own number. */
export const FIELDS = 2048;

export class Land {
  readonly far: Heights;
  readonly horizon: Heights;
  readonly cover: Uint8Array;
  /** Every field (see {@link FIELDS}), first all the kinds and headings, then all the numbers. */
  readonly fields: Uint8Array;
  /** The cover of the wider square, a cell every 48 m. */
  readonly wide: Uint8Array;
  readonly roads: { width: number; line: Line }[];
  readonly rails: Line[];
  readonly water: Line[];
  readonly creeks: Line[];
  readonly buildings: { kind: number; tall: number; line: Line }[];
  private readonly near = new Map<Site, Heights>();

  private constructor(
    private readonly fetchBytes: (name: string) => Promise<Uint8Array>,
    head: LandHead,
    cover: Uint8Array,
    wide: Uint8Array,
    far: Uint8Array,
    horizon: Uint8Array,
    fields: Uint8Array,
  ) {
    this.fields = fields;
    this.far = new Heights(far, 513, 0.1, [0, 0], SQUARE.side);
    this.horizon = new Heights(horizon, 513, 0.5, [0, 0], WIDE);
    const apart = (pairs: Uint8Array) => Uint8Array.from({ length: pairs.length * 2 }, (_, i) => (i & 1 ? pairs[i >> 1]! >> 4 : pairs[i >> 1]! & 15));
    this.cover = apart(cover);
    this.wide = apart(wide);
    this.roads = head.roads.map((r) => ({ width: r.width, line: unpackLine(r.line) }));
    this.rails = head.rails.map(unpackLine);
    this.water = head.water.map(unpackLine);
    this.creeks = head.creeks.map(unpackLine);
    this.buildings = head.buildings.map((b) => ({ ...b, line: unpackLine(b.line) }));
  }
  /** `bytes` answers the unzipped file of a name under media/land. */
  static async open(bytes: (name: string) => Promise<Uint8Array>): Promise<Land> {
    const [map, cover, wide, far, horizon, fields] = await Promise.all(["map.json", "cover.bin", "wide.bin", "far.bin", "horizon.bin", "fields.bin"].map(bytes));
    return new Land(bytes, JSON.parse(new TextDecoder().decode(map!)) as LandHead, cover!, wide!, far!, horizon!, fields!);
  }
  /** Loads the two-metre ground round a place. */
  async approach(site: Site): Promise<Heights> {
    let h = this.near.get(site);
    if (!h) this.near.set(site, (h = new Heights(await this.fetchBytes(`near-${site}.bin`), 513, 0.02, SITES[site].at, 1024)));
    return h;
  }
  private measured: Promise<Town> | undefined;
  /** Every roof, chimney, tree, parked car and bridge of the town. Its streets take their measured widths. */
  town(): Promise<Town> {
    return (this.measured ??= this.fetchBytes("town.json").then((b) => {
      const town = unpackTown(JSON.parse(new TextDecoder().decode(b)) as TownFile);
      town.streets.forEach((w, i) => w && (this.roads[i]!.width = w));
      return town;
    }));
  }
  /** Height of the ground, from the finest survey loaded there. */
  height(x: number, z: number): number {
    for (const h of this.near.values()) if (h.holds(x, z)) return h.height(x, z);
    return this.far.holds(x, z) ? this.far.height(x, z) : this.horizon.height(x, z);
  }
  /** Metres from the nearest of the company's cleared routes' edges; below 0 is inside one. */
  cleared(x: number, z: number): number {
    let best = 1e9;
    for (const { clear, line } of Object.values(ROUTES))
      for (let i = 0; i + 1 < line.length; i++) best = Math.min(best, offLine(x, z, line[i]!, line[i + 1]!) - clear);
    return best;
  }
  coverAt(x: number, z: number): number {
    const n = 1024;
    for (const [side, cells] of [[SQUARE.side, this.cover], [WIDE, this.wide]] as const) {
      const [i, j] = [Math.floor((x / side + 0.5) * n), Math.floor((z / side + 0.5) * n)];
      if (i >= 0 && j >= 0 && i < n && j < n) return cells[j * n + i]!;
    }
    return COVER.broadleaf;
  }
}

/** The country, fetched as the site serves it. */
export const fetchLand = (base = "/media/land/") => Land.open((name) => unzipped(`${base}${name}.gz`));

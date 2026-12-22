/**
 * The country the opening scene's line crosses, as src/land/east.ts bakes it: true heights and rivers from the
 * Chesapeake to Long Island, with the line's 300 miles to the same scale.
 */
import { unzipped } from "../land/unzip";

export const EAST = {
  /** Metres of country to one unit of the scene. */
  unit: 11_100,
  /** The scene's rectangle: its north-west corner, and how far it runs along the ridges and toward the sea. */
  west: -26,
  north: -28,
  wide: 58,
  deep: 42,
  across: 580,
  down: 420,
  /** Metres to one step of the stored heights, and how many times too high they are drawn. */
  rise: 6,
  tall: 42,
  /** Where the line delivers: beside New York harbour. */
  end: { lonLat: [-74.2, 40.66], at: [11, -1.5] },
} as const;
export interface EastHead {
  rivers: number[][];
}

export class East {
  /** Heights in steps of `EAST.rise` metres, row by row from the north-west; 0 is the sea. */
  readonly steps: Uint8Array<ArrayBuffer>;
  readonly rivers: number[][];
  constructor(file: Uint8Array) {
    const long = new DataView(file.buffer, file.byteOffset).getUint32(0, true);
    this.rivers = (JSON.parse(new TextDecoder().decode(file.subarray(4, 4 + long))) as EastHead).rivers;
    const { across, down } = EAST;
    const from = file.subarray(4 + long);
    const s = (this.steps = new Uint8Array(across * down));
    for (let j = 0; j < down; j++)
      for (let i = 0; i < across; i++) {
        const k = j * across + i;
        s[k] = from[k]! + (i ? s[k - 1]! : 0) + (j ? s[k - across]! : 0) - (i && j ? s[k - across - 1]! : 0);
      }
  }
  static async fetch(): Promise<East> {
    return new East(await unzipped("/media/land/east.bin.gz"));
  }
  /** Height of the ground in the scene's units, as tall as it is drawn. */
  height(x: number, z: number): number {
    const { west, north, wide, deep, across, down, rise, tall, unit } = EAST;
    const u = Math.min(across - 1.001, Math.max(0, ((x - west) / wide) * (across - 1)));
    const v = Math.min(down - 1.001, Math.max(0, ((z - north) / deep) * (down - 1)));
    const [i, j] = [Math.floor(u), Math.floor(v)];
    const [a, b] = [u - i, v - j];
    const at = (p: number, q: number) => this.steps[(j + q) * across + i + p]!;
    return ((at(0, 0) * (1 - a) + at(1, 0) * a) * (1 - b) + (at(0, 1) * (1 - a) + at(1, 1) * a) * b) * ((rise * tall) / unit);
  }
}

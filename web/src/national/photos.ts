/** Which photographs the USGS National Map has of North America, so that no other is asked for. scripts/national/photos.py writes the file. */
import file from "../../data/national/photos.json";

interface Blocks {
  /** The first block held here, and how many are in a row. */
  x: number;
  y: number;
  wide: number;
  held: string;
}
/** Tiles across a block, and the finest zoom with blocks of its own. Past it there is just what lies under them. */
const BLOCK = 16, LAST = 15;
const zooms = new Map(Object.entries(file as Record<string, Blocks>).map(([z, b]) => [Number(z), { ...b, bits: Uint8Array.from(atob(b.held), (c) => c.charCodeAt(0)) }]));

/** Whether there is a photograph at a tile of the web's map. Up to zoom 8 there is one of everywhere. */
export function photographed(z: number, x: number, y: number): boolean {
  const b = zooms.get(Math.min(z, LAST)), size = BLOCK * 2 ** Math.max(0, z - LAST);
  if (!b) return true;
  const i = Math.floor(x / size) - b.x, k = (Math.floor(y / size) - b.y) * b.wide + i;
  return i >= 0 && i < b.wide && k >= 0 && k < b.bits.length * 8 && !!((b.bits[k >> 3]! >> (7 - (k & 7))) & 1);
}

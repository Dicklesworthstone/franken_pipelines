/** Which photographs the USGS National Map has of North America, so that no other is asked for. scripts/national/photos.py writes the file. */
import file from "../../data/national/photos.json";

interface Blocks {
  /** Tiles across a block, the first block held here, and how many are in a row. */
  block: number;
  x: number;
  y: number;
  wide: number;
  held: string;
}
const zooms = new Map(Object.entries(file as Record<string, Blocks>).map(([z, b]) => [Number(z), { ...b, bits: Uint8Array.from(atob(b.held), (c) => c.charCodeAt(0)) }]));

/** Whether there is a photograph at a tile of the web's map. Up to zoom 8 there is one of everywhere. */
export function photographed(z: number, x: number, y: number): boolean {
  const b = zooms.get(z);
  if (!b) return true;
  const i = Math.floor(x / b.block) - b.x, k = (Math.floor(y / b.block) - b.y) * b.wide + i;
  return i >= 0 && i < b.wide && k >= 0 && k < b.bits.length * 8 && !!((b.bits[k >> 3]! >> (7 - (k & 7))) & 1);
}

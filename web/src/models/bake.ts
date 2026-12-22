/**
 * `bun run models [name ...]`: makes the 3D models and writes them to media/models/<name>.bin.gz, which are committed so
 * that a site build makes nothing.
 */
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { finish } from "./finish";
import { loosely, type Model } from "./shop";

export interface Order {
  make(): Promise<Model> | Model;
  /** Height of the ground under it. */
  floor?: number;
  /** For a model only ever seen from metres away: how far its curves may stray, in metres. */
  loose?: number;
  /** For a room that carries its lamps' light: the longest edge that light may cross, in metres. */
  lit?: number;
  /** For what stands in such a room without being part of it: the light it is given, as `lit` measures it. */
  given?: number;
  /** The finest detail in its shade, metres, where the usual one for its looseness is too coarse. */
  grain?: number;
  flex?: (piece: string, x: number, y: number, z: number) => number;
}
const into = join(resolve(import.meta.dir, "../.."), "media/models");
export async function bake(name: string, order: Order, dir = into) {
  const start = performance.now();
  const model = await (order.loose ? loosely(order.loose, order.make) : order.make());
  const made = finish(model, { floor: order.floor, flex: order.flex, lit: order.lit, given: order.given, grain: order.grain ?? (order.loose && Math.max(0.09, order.loose * 500)) });
  mkdirSync(dir, { recursive: true });
  // Zipped here: the site's host sends files of this kind as they are.
  await Bun.write(join(dir, `${name}.bin.gz`), Bun.gzipSync(Buffer.from(made.file), { level: 9 }));
  const kb = (n: number) => Math.round(n / 1024);
  const count = (n: number) => n.toLocaleString("en-US");
  console.log(`${name}: ${count(made.triangles)} triangles, ${count(made.corners)} corners, ${kb(made.file.length)} KB, ${kb(Bun.gzipSync(Buffer.from(made.file)).length)} KB gzipped, ${((performance.now() - start) / 1000).toFixed(1)} s`);
}

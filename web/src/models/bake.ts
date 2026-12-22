/**
 * `bun run models [name ...]`: makes the 3D models and writes them to media/models/<name>.bin, which are committed so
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
  flex?: (piece: string, x: number, y: number, z: number) => number;
}
const into = join(resolve(import.meta.dir, "../.."), "media/models");
export async function bake(name: string, order: Order, dir = into) {
  const start = performance.now();
  const model = await (order.loose ? loosely(order.loose, order.make) : order.make());
  const made = finish(model, { floor: order.floor, flex: order.flex, grain: order.loose && Math.max(0.09, order.loose * 500) });
  mkdirSync(dir, { recursive: true });
  await Bun.write(join(dir, `${name}.bin`), made.file);
  const kb = (n: number) => Math.round(n / 1024);
  const count = (n: number) => n.toLocaleString("en-US");
  console.log(`${name}: ${count(made.triangles)} triangles, ${count(made.corners)} corners, ${kb(made.file.length)} KB, ${kb(Bun.gzipSync(Buffer.from(made.file)).length)} KB gzipped, ${((performance.now() - start) / 1000).toFixed(1)} s`);
}

/**
 * `bun run afar`: bakes the company as it is seen from the air into media/models/valley.bin.gz, and its compressor station
 * in little into mini.bin.gz, out of the same models and places the page shows close by (afar-page.ts does the work, in
 * Chrome). Run it after the models and machines.wasm.
 */
import { join, resolve } from "node:path";
import { MeshoptEncoder } from "meshoptimizer/encoder";
import { chromium } from "playwright-core";
import type { AfarFile, AfarPiece } from "../scene/afar";

type Made = Awaited<ReturnType<typeof import("./afar-page").start>>;
const web = resolve(import.meta.dir, "../..");
const bytes = (s: string) => new Uint8Array(Buffer.from(s, "base64"));

async function write(to: string, name: string, file: Made[string]) {
  await MeshoptEncoder.ready;
  const bodies: Uint8Array[] = [];
  const pieces = file.pieces.map(({ name, low, span, place, look, index: faces }): AfarPiece => {
    const index = new Uint32Array(bytes(faces).buffer);
    const [move, vertices] = MeshoptEncoder.reorderMesh(index, true, false);
    const put = (from: Uint8Array) => {
      const to = new Uint8Array(vertices * 8);
      move.forEach((t, i) => t < vertices && to.set(from.subarray(i * 8, i * 8 + 8), t * 8));
      return MeshoptEncoder.encodeVertexBuffer(to, vertices, 8);
    };
    const parts = [put(bytes(place)), put(bytes(look)), MeshoptEncoder.encodeIndexBuffer(new Uint8Array(index.buffer), index.length, 4)];
    bodies.push(...parts);
    return { name, low, span, vertices, indices: index.length, parts: parts.map((p) => p.length) };
  });
  const head = new TextEncoder().encode(JSON.stringify({ pieces, marks: file.marks } as AfarFile));
  const whole = Buffer.concat([new Uint8Array(new Uint32Array([head.length]).buffer), head, ...bodies]);
  const zipped = Bun.gzipSync(whole, { level: 9 });
  await Bun.write(join(to, `${name}.bin.gz`), zipped);
  console.log(`${name}: ${Math.round(whole.length / 1024)} KB, ${Math.round(zipped.length / 1024)} KB gzipped`);
}

export async function afar(into = join(web, "media/models"), page = join(web, "src/models/afar-page.ts"), models = into) {
  const bundle = await Bun.build({ entrypoints: [page], target: "browser", format: "esm", root: "/" });
  if (!bundle.success) throw new AggregateError(bundle.logs, "The page did not bundle");
  const code = await bundle.outputs[0]!.text();
  const server = Bun.serve({
    port: 0,
    async fetch(r) {
      const path = new URL(r.url).pathname;
      if (path === "/page.js") return new Response(code, { headers: { "content-type": "text/javascript" } });
      if (path === "/") return new Response("<!doctype html><title>afar</title>", { headers: { "content-type": "text/html" } });
      const file = Bun.file(path.startsWith("/media/models/") ? join(models, path.slice(14)) : join(web, path));
      return (await file.exists()) ? new Response(file) : new Response("no", { status: 404 });
    },
  });
  const browser = await chromium.launch({ channel: "chrome", args: ["--use-angle=metal"] });
  try {
    const tab = await browser.newPage();
    tab.on("console", (m) => console.log(m.text()));
    tab.on("pageerror", (e) => console.error(e.message));
    await tab.goto(server.url.href);
    const made = await tab.evaluate(async () => {
      const url = "/page.js";
      return ((await import(url)) as { open(): Promise<Made> }).open();
    });
    for (const [name, file] of Object.entries(made)) await write(into, name, file);
  } finally {
    await browser.close();
    server.stop(true);
  }
}
if (import.meta.main) await afar();

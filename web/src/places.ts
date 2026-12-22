/**
 * Photographs the model company in src/client/world.ts, once per chapter:
 *   media/places/<name>.webp   what a chapter opens on
 *   media/places/marks.json    where each labelled point falls in its picture, as shares of the frame
 *
 *   bun src/places.ts [name ...] && bun run build
 *
 * src/share.ts uses the same studio for the backdrops of the link previews.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium, type Browser } from "playwright-core";
import type { Mark, Place, Shot, World } from "./client/world";

export interface Photo {
  place: Place;
  marks: Mark[];
  /** Seconds the place has been running when its picture is taken. */
  after?: number;
}
export const PHOTOS: Record<string, Photo> = {
  all: { place: "all", marks: ["meter", "station", "stack", "roof", "screens", "light", "truck"], after: 24 },
  meter: { place: "meter", marks: ["meter", "transmitter"] },
  trench: { place: "trench", marks: ["pipe", "beyond"], after: 8.6 },
  station: { place: "station", marks: ["station"] },
  rack: { place: "rack", marks: ["truck", "canopy"] },
  tanks: { place: "tanks", marks: ["light", "heavy", "blend"] },
  power: { place: "power", marks: ["stack", "turbine", "line"], after: 40 },
  office: { place: "office", marks: ["roof", "door"], after: 6 },
  control: { place: "control", marks: ["screens", "desk"], after: 6 },
  model: { place: "model", marks: ["stack", "truck"] },
  spread: { place: "spread", marks: ["laid", "strung"] },
  town: { place: "town", marks: [], after: 6 },
};

export interface Frame extends Photo {
  /** Where from, if not from the place's own view. */
  shot?: Shot;
  width: number;
  height: number;
  /** How far right of centre the subject sits, as a share of the width. */
  shift: number;
  /** How far above centre it sits, as a share of the height. */
  rise?: number;
  /** Pixels drawn per pixel kept, on each side. */
  over: number;
  type: "image/webp" | "image/jpeg" | "image/png";
}
export type Marks = Partial<Record<Mark, [left: number, top: number]>>;

const root = resolve(import.meta.dir, "..");

/** A page holding the model company, ready to photograph from anywhere. */
export async function studio(browser: Browser) {
  const bundle = await Bun.build({ entrypoints: [join(root, "src/client/world.ts")], target: "browser", format: "esm", minify: true });
  if (!bundle.success) throw new AggregateError(bundle.logs, "The model company did not bundle");
  const code = await bundle.outputs[0]!.text();
  const server = Bun.serve({
    port: 0,
    fetch(r) {
      const { pathname } = new URL(r.url);
      if (pathname === "/world.js") return new Response(code, { headers: { "content-type": "text/javascript" } });
      if (pathname === "/wasm/machines.wasm") return new Response(Bun.file(join(root, "machines/dist/machines.wasm")));
      if (/^\/media(\/[\w-][\w.-]*)+$/.test(pathname)) return new Response(Bun.file(join(root, pathname)));
      return new Response("<!doctype html><title>places</title>", { headers: { "content-type": "text/html" } });
    },
  });
  const page = await browser.newPage();
  page.on("pageerror", (e) => console.error(e.message));
  page.on("console", (m) => m.type() === "error" && console.error(m.text()));
  await page.goto(server.url.href);
  return {
    async take(frame: Frame): Promise<{ image: Buffer; marks: Marks }> {
      const made = await page.evaluate(async (f) => {
        const url = "/world.js";
        const { World, SHOTS } = (await import(url)) as typeof import("./client/world");
        // One world serves every picture.
        const view = await ((globalThis as { view?: Promise<World> }).view ??= World.open("/wasm/machines.wasm", undefined, { fine: true }));
        view.size(f.width * f.over, f.height * f.over);
        await view.show(f.place);
        view.aim(f.shot ?? SHOTS[f.place], f.shift, f.rise);
        view.run(f.after ?? 3);
        // The clouds, the trees' pictures and the reflections settle over the first frames.
        for (let i = 0; i < 4; i++) view.draw(1 / 60);
        // Read before the first wait: another picture may move the camera during it.
        const round = (n: number) => Math.round(n * 1000) / 1000;
        const marks = f.marks.map((m) => [m, [round(view.spot(m).x), round(view.spot(m).y)]] as const);
        const small = new OffscreenCanvas(f.width, f.height);
        const pen = small.getContext("2d")!;
        pen.imageSmoothingQuality = "high";
        pen.drawImage(view.renderer.domElement, 0, 0, f.width, f.height);
        const bytes = new Uint8Array(await (await small.convertToBlob({ type: f.type, quality: 0.84 })).arrayBuffer());
        let text = "";
        for (const b of bytes) text += String.fromCharCode(b);
        return { image: btoa(text), marks };
      }, frame);
      return { image: Buffer.from(made.image, "base64"), marks: Object.fromEntries(made.marks) as unknown as Marks };
    },
    async close() {
      await page.close();
      server.stop(true);
    },
  };
}

if (import.meta.main) {
  const into = join(root, "media/places");
  mkdirSync(into, { recursive: true });
  const wanted = process.argv.slice(2);
  const browser = await chromium.launch({ channel: "chrome", args: ["--use-angle=metal"] });
  const marksFile = join(into, "marks.json");
  const marks: Record<string, Marks> = existsSync(marksFile) ? JSON.parse(readFileSync(marksFile, "utf8")) : {};
  const room = await studio(browser);
  for (const [name, photo] of Object.entries(PHOTOS)) {
    if (wanted.length && !wanted.includes(name)) continue;
    const shot = await room.take({ ...photo, width: 1920, height: 860, shift: 0.17, over: 2, type: "image/webp" });
    writeFileSync(join(into, `${name}.webp`), shot.image);
    marks[name] = shot.marks;
    writeFileSync(marksFile, JSON.stringify(marks, null, 1) + "\n");
    console.log(`places/${name}.webp ${Math.round(shot.image.length / 1024)} KB`);
  }
  await room.close();
  await browser.close();
}

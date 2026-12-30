/**
 * The water round a place in the 3D view: the lakes, rivers, canals and sea that hold water all year in the USGS National
 * Hydrography Dataset, as a plain picture that the reader's own browser asks the National Map to draw. Some hours the service
 * that draws it is slow or down. Then the water is read off the tiles that the National Map keeps ready.
 */
import * as THREE from "three";
import { noiseTexture } from "../scene/material";
import { WAVES } from "../scene/waves";

const SERVICE = "https://hydro.nationalmap.gov/arcgis/rest/services/nhd/MapServer/export";
/** The same water drawn beforehand, with names and streams over it, on the server that the photographs come from. */
const READY = "https://basemap.nationalmap.gov/arcgis/rest/services/USGSHydroCached/MapServer";
/** Metres from the middle of the web's square map to its edge. */
const HALF = 20037508.342789244;
export const SIDE = 1024;
/** West, north, east and south, as shares of the web's square map. */
export type Square = readonly [number, number, number, number];

const BLUE = [0, 0, 255, 255], RED = [255, 0, 0, 255];
const layer = (id: number, definitionExpression: string, color: number[]) => ({ id, source: { type: "mapLayer", mapLayerId: id }, definitionExpression, drawingInfo: { renderer: { type: "simple", symbol: { type: "esriSFS", style: "esriSFSSolid", color } }, showLabels: false } });
/** Water is blue. The first of these lies on top. */
const LAYERS = JSON.stringify([
  // Bays, canals, locks, rapids, sea and rivers, but not a bed that is dry for part of the year.
  layer(9, "FTYPE IN (312,336,398,431,445,460) AND FCODE <> 46003", BLUE),
  // Lakes and reservoirs, in the same way. Playa and ice are left out.
  layer(12, "FTYPE IN (390,436) AND FCODE NOT IN (39001,39005,39006)", BLUE),
  // An estuary is one shape with all its marshes in it. They have shapes of their own, and are land.
  layer(12, "FTYPE = 466", RED),
  layer(12, "FTYPE = 493", BLUE),
]);

/** Where the picture of a square's water is asked for. */
export function address([u0, v0, u1, v1]: Square): string {
  const at = (s: number) => ((s * 2 - 1) * HALF).toFixed(1), metres = (u1 - u0) * 2 * HALF;
  // The service draws its finest shapes at scales down to 1:73,220, which it reckons from the dots it is told lie in an inch.
  const dpi = Math.max(1, Math.min(96, Math.floor((72_000 * SIDE * 0.0254) / metres)));
  const ask = { bbox: [at(u0), at(1 - v1), at(u1), at(1 - v0)].join(), bboxSR: "3857", imageSR: "3857", size: `${SIDE},${SIDE}`, dpi: String(dpi), format: "png8", transparent: "true", dynamicLayers: LAYERS, f: "image" };
  return `${SERVICE}?${new URLSearchParams(ask)}`;
}

/**
 * How much of each pixel is water in the service's picture, 0 to 255. At an edge it mixes a colour with what lies behind. Red
 * has no green or blue in it and the clear ground counts as white, so blue is ahead of green by just as much as there is water.
 */
export const share = (rgba: Uint8ClampedArray) => Uint8Array.from({ length: rgba.length / 4 }, (_, i) => Math.max(0, rgba[i * 4 + 2]! - rgba[i * 4 + 1]!));

/** The colour of water in the ready-made tiles, how many of them go across a square, and pixels to a side of one. */
const FILL = [203, 230, 255] as const, ACROSS = 5, TILE = 256;
/** The National Map keeps its tiles in blocks this many to a side, and says of only one block at a time what is in it. */
const BLOCK = 128;
/**
 * The tiles that a square takes in, `out` zooms out from the usual one, and the corner of each in a picture `side` pixels wide.
 * `held` is where the National Map says which of them it has, and of how many each address tells.
 */
export function tiles([u0, v0, u1, v1]: Square, out = 0) {
  const zoom = Math.round(Math.log2(ACROSS / (u1 - u0))) - out, n = 2 ** zoom, all: { url: string; x: number; y: number }[] = [];
  const [west, north, east, south] = [Math.floor(u0 * n), Math.floor(v0 * n), Math.ceil(u1 * n), Math.ceil(v1 * n)];
  for (let y = north; y < south; y++) for (let x = west; x < east; x++) all.push({ url: `${READY}/tile/${zoom}/${y}/${x}`, x: (x - u0 * n) * TILE, y: (y - v0 * n) * TILE });
  const held: { url: string; count: number }[] = [], next = (i: number, end: number) => Math.min(end, (Math.floor(i / BLOCK) + 1) * BLOCK);
  for (let y = north; y < south; y = next(y, south))
    for (let x = west; x < east; x = next(x, east)) {
      const wide = next(x, east) - x, high = next(y, south) - y;
      held.push({ url: `${READY}/tilemap/${zoom}/${y}/${x}/${wide}/${high}?f=json`, count: wide * high });
    }
  return { side: Math.round((u1 - u0) * n * TILE), all, held };
}
/** Whether the National Map's answer says that it has every one of `count` tiles. Where it has none it answers with an error instead. */
export const whole = (answer: { data?: number[] }, count: number) => answer.data?.length === count && answer.data.every((v) => v === 1);
/**
 * The water in a picture of those tiles, `side` pixels wide, made `SIDE` wide: what has the colour of water, and what is drawn
 * over water. That is a name, a stream or the water's own edge with more water than clear ground within three pixels.
 */
export function filled(rgba: Uint8ClampedArray, side: number): Uint8Array<ArrayBuffer> {
  // Water counts 1 and clear ground -1. `sum` has the count of all that lies above and to the left.
  const [red, green, blue] = FILL, wide = side + 1, kind = new Int8Array(side * side), sum = new Int32Array(wide * wide), wet = new Uint8Array(side * side), NEAR = 3;
  for (let y = 0, i = 0; y < side; y++)
    for (let x = 0, row = 0; x < side; x++, i++) {
      const p = i * 4, clear = rgba[p + 3]!;
      if (clear < 40) kind[i] = -1;
      else if (clear === 255 && Math.abs(rgba[p]! - red) < 4 && Math.abs(rgba[p + 1]! - green) < 4 && Math.abs(rgba[p + 2]! - blue) < 4) kind[i] = 1;
      sum[(y + 1) * wide + x + 1] = sum[y * wide + x + 1]! + (row += kind[i]!);
    }
  for (let y = 0, i = 0; y < side; y++) {
    const top = Math.max(0, y - NEAR) * wide, foot = Math.min(side, y + NEAR + 1) * wide;
    for (let x = 0; x < side; x++, i++) {
      if (kind[i]! < 0) continue;
      const west = Math.max(0, x - NEAR), east = Math.min(side, x + NEAR + 1);
      if (kind[i] || sum[foot + east]! - sum[foot + west]! - sum[top + east]! + sum[top + west]! > 0) wet[i] = 255;
    }
  }
  // Between four pixels of one picture lies one of the other.
  const out = new Uint8Array(SIDE * SIDE), last = side - 1, at = Float64Array.from({ length: SIDE }, (_, i) => Math.max(0, Math.min(last, ((i + 0.5) * side) / SIDE - 0.5)));
  for (let j = 0, i = 0; j < SIDE; j++) {
    const b = Math.floor(at[j]!), t = at[j]! - b, upper = b * side, lower = Math.min(last, b + 1) * side;
    for (let k = 0; k < SIDE; k++, i++) {
      const a = Math.floor(at[k]!), s = at[k]! - a, c = Math.min(last, a + 1);
      out[i] = (wet[upper + a]! * (1 - s) + wet[upper + c]! * s) * (1 - t) + (wet[lower + a]! * (1 - s) + wet[lower + c]! * s) * t;
    }
  }
  return out;
}

/** What one of the National Map's servers sends, asked for a second time if it fails, as each does now and then. */
const sent = async (url: string, signal: AbortSignal) => {
  const ask = async () => {
    const r = await fetch(url, { signal });
    if (!r.ok) throw new Error(`${r.status} from ${url}`);
    return r;
  };
  return ask().catch(ask);
};
/** Pictures side by side on one canvas, as the plain numbers of its pixels. */
async function drawn(all: { url: string; x: number; y: number }[], side: number, signal: AbortSignal) {
  const pen = new OffscreenCanvas(side, side).getContext("2d", { willReadFrequently: true })!;
  await Promise.all(all.map(async ({ url, x, y }) => {
    const image = await createImageBitmap(await (await sent(url, signal)).blob(), { colorSpaceConversion: "none" });
    pen.drawImage(image, x, y);
    image.close();
  }));
  return pen.getImageData(0, 0, side, side).data;
}
/** The water out of the ready-made tiles. Some places lack the finer zooms, and there it comes from two zooms further out. */
async function ready(box: Square, signal: AbortSignal) {
  for (const out of [0, 2]) {
    const { side, all, held } = tiles(box, out);
    const has = await Promise.all(held.map(async ({ url, count }) => whole(await (await sent(url, signal)).json(), count)));
    if (has.every(Boolean)) return filled(await drawn(all, side, signal), side);
  }
  throw new Error("the National Map has no tiles of water here");
}

/** The last few pictures that came. A dig moved along its line mostly needs the same two again. */
const kept = new Map<string, Uint8Array<ArrayBuffer>>();

/** Where water lies in a square: `SIDE` by `SIDE` from the north-west corner, 255 for water and 0 for land. */
export class Water {
  constructor(readonly box: Square, readonly mask: Uint8Array<ArrayBuffer>) {}
  /** None if neither the service nor the tiles come in eight seconds. Then the ground is as the photograph shows it. */
  static async over(box: Square): Promise<Water | undefined> {
    const url = address(box);
    let mask = kept.get(url);
    if (!mask) {
      const stop = new AbortController(), bell = setTimeout(() => stop.abort(), 8000);
      // The service mostly answers within a second. Once it is late or has failed the tiles are asked for, and what comes first is used.
      const first = drawn([{ url, x: 0, y: 0 }], SIDE, stop.signal).then(share), late = new Promise<undefined>((go) => setTimeout(go, 1500));
      const second = Promise.race([first.catch(() => undefined), late]).then((came) => came ?? ready(box, stop.signal));
      mask = await Promise.any([first, second]).catch(() => undefined);
      clearTimeout(bell);
      stop.abort();
      if (mask) kept.set(url, mask);
      if (kept.size > 6) kept.delete(kept.keys().next().value!);
    }
    return mask && new Water(box, mask.slice());
  }
  /** Whether the picture takes in a place, its edges with it. */
  holds(u: number, v: number): boolean {
    const [u0, v0, u1, v1] = this.box;
    return u >= u0 && v >= v0 && u <= u1 && v <= v1;
  }
  at(u: number, v: number): boolean {
    const [u0, v0, u1, v1] = this.box, along = (s: number) => Math.min(SIDE - 1, Math.floor(s * SIDE));
    return this.holds(u, v) && this.mask[along((v - v0) / (v1 - v0)) * SIDE + along((u - u0) / (u1 - u0))]! > 127;
  }
  /** The shapes stop three miles or so out, and so do the photographs. What lies past both and no higher than the sea is the sea. */
  offshore(bare: (u: number, v: number) => boolean, height: (u: number, v: number) => number) {
    const [u0, v0, u1, v1] = this.box;
    for (let i = 0; i < this.mask.length; i++) {
      if (this.mask[i]) continue;
      const u = u0 + (((i % SIDE) + 0.5) / SIDE) * (u1 - u0), v = v0 + ((Math.floor(i / SIDE) + 0.5) / SIDE) * (v1 - v0);
      if (bare(u, v) && height(u, v) <= 0) this.mask[i] = 255;
    }
  }
  /** Whether there is enough to see. */
  get any() {
    let wet = 0;
    for (const m of this.mask) if (m) wet++;
    return wet > 40;
  }
  private drawn?: THREE.DataTexture;
  get picture() {
    if (this.drawn) return this.drawn;
    const t = (this.drawn = new THREE.DataTexture(this.mask, SIDE, SIDE, THREE.RedFormat));
    t.magFilter = THREE.LinearFilter;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.generateMipmaps = true;
    t.needsUpdate = true;
    return t;
  }
}

/** Lays water in a material that wears a photograph of `box`. The photograph stays, as the colour of the water's body, and the sky is mirrored in its waves. */
export function wetted(s: THREE.WebGLProgramParametersWithUniforms, water: Water, box: Square, time: { value: number }, dull: number) {
  const [u0, v0, u1, v1] = box, [a0, b0, a1, b1] = water.box;
  Object.assign(s.uniforms, {
    uWater: { value: water.picture },
    // From the photograph's own coordinates, which run up from its south edge, to the picture's, which run down from its north.
    uWaterAt: { value: new THREE.Vector4((u0 - a0) / (a1 - a0), (v1 - b0) / (b1 - b0), (u1 - u0) / (a1 - a0), -(v1 - v0) / (b1 - b0)) },
    uTime: time,
    uNoise: { value: noiseTexture() },
  });
  if (!s.vertexShader.includes("varying vec3 vAt;")) {
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
    s.fragmentShader = s.fragmentShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;");
  }
  s.fragmentShader = s.fragmentShader
    .replace("#include <common>", `#include <common>\nuniform sampler2D uWater;\nuniform vec4 uWaterAt;\nuniform float uTime;\nuniform sampler2D uNoise;\n${WAVES}`)
    .replace(
      "#include <color_fragment>",
      `#include <color_fragment>
float wet = smoothstep(0.35, 0.65, texture2D(uWater, uWaterAt.xy + vMapUv * uWaterAt.zw).r), seen_ = length(fwidth(vAt.xz));
// The gusts' pattern repeats, which shows over miles of open water, so far off they are evened out.
float gust_ = mix(gusts(vAt.xz, uTime), 0.45, smoothstep(0.5, 4.0, seen_));
vec3 body_ = texture2D(map, vMapUv).rgb, wave_ = wet > 0.0 ? waves(vAt.xz, uTime, seen_, gust_) : vec3(0.0);
diffuseColor.rgb = mix(diffuseColor.rgb, body_ * 0.7, wet);`,
    )
    .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, ruffled(0.06, wave_.z), wet);")
    .replace("#include <clearcoat_normal_fragment_begin>", "normal = normalize(mix(normal, normalize((viewMatrix * vec4(-wave_.x, 1.0, -wave_.y, 0.0)).xyz), wet));\n#include <clearcoat_normal_fragment_begin>")
    // The ground's share of the sky is held down, for much of it is hidden among grass and clods. Water takes all of it.
    .replace("#include <lights_fragment_maps>", `#include <lights_fragment_maps>\n#if defined( RE_IndirectSpecular )\nradiance *= mix(1.0, ${(1 / dull).toFixed(4)}, wet);\n#endif`);
}

/**
 * The nearest place to the middle, going along a line either way, with dry ground for `room` metres all round it: where it is,
 * which way the line runs there, and how far along that is. None within `reach` metres if the line stays under water.
 */
export function ashore(line: readonly (readonly [number, number])[], water: (x: number, z: number) => boolean, room = 15, reach = 3000) {
  const far = [0];
  let start = 0, least = Infinity;
  for (let i = 1; i < line.length; i++) {
    const [ax, az] = line[i - 1]!, [bx, bz] = line[i]!, long = Math.hypot(bx - ax, bz - az);
    const t = long ? Math.max(0, Math.min(1, -(ax * (bx - ax) + az * (bz - az)) / long ** 2)) : 0, off = Math.hypot(ax + t * (bx - ax), az + t * (bz - az));
    if (off < least) [least, start] = [off, far[i - 1]! + t * long];
    far.push(far[i - 1]! + long);
  }
  const dry = (x: number, z: number) => !water(x, z) && Array.from({ length: 8 }, (_, i) => (i * Math.PI) / 4).every((a) => !water(x + room * Math.cos(a), z + room * Math.sin(a)));
  for (let gone = 0; gone <= reach; gone += 5)
    for (const s of gone ? [start - gone, start + gone] : [start]) {
      const i = far.findIndex((f, k) => k > 0 && s <= f && f > far[k - 1]!);
      if (s < 0 || i < 0) continue;
      const [ax, az] = line[i - 1]!, [bx, bz] = line[i]!, long = far[i]! - far[i - 1]!, way = [(bx - ax) / long, (bz - az) / long] as const, t = s - far[i - 1]!;
      const at = [ax + way[0] * t, az + way[1] * t] as const;
      if (dry(...at)) return { at, way, gone };
    }
  return undefined;
}

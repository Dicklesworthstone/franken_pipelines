/**
 * The water round a place in the 3D view: the lakes, rivers, canals and sea that hold water all year in the USGS National
 * Hydrography Dataset, as a plain picture that the reader's own browser asks the National Map to draw.
 */
import * as THREE from "three";
import { noiseTexture } from "../scene/material";
import { WAVES } from "../scene/waves";

const SERVICE = "https://hydro.nationalmap.gov/arcgis/rest/services/nhd/MapServer/export";
/** Metres from the middle of the web's square map to its edge. */
const HALF = 20037508.342789244;
export const SIDE = 1024;
/** West, north, east and south, as shares of the web's square map. */
export type Square = readonly [number, number, number, number];

const white = { type: "simple", symbol: { type: "esriSFS", style: "esriSFSSolid", color: [255, 255, 255, 255] } };
const layer = (id: number, definitionExpression: string) => ({ id, source: { type: "mapLayer", mapLayerId: id }, definitionExpression, drawingInfo: { renderer: white, showLabels: false } });
const LAYERS = JSON.stringify([
  // Bays, canals, locks, rapids, sea and rivers, but not a bed that is dry for part of the year.
  layer(9, "FTYPE IN (312,336,398,431,445,460) AND FCODE <> 46003"),
  // Lakes, reservoirs and estuaries, in the same way. Marsh, playa and ice are left out.
  layer(12, "FTYPE IN (390,436,493) AND FCODE NOT IN (39001,39005,39006)"),
]);

/** Where the picture of a square's water is asked for. */
export function address([u0, v0, u1, v1]: Square): string {
  const at = (s: number) => ((s * 2 - 1) * HALF).toFixed(1), metres = (u1 - u0) * 2 * HALF;
  // The service draws its finest shapes at scales down to 1:73,220, which it reckons from the dots it is told lie in an inch.
  const dpi = Math.max(1, Math.min(96, Math.floor((72_000 * SIDE * 0.0254) / metres)));
  const ask = { bbox: [at(u0), at(1 - v1), at(u1), at(1 - v0)].join(), bboxSR: "3857", imageSR: "3857", size: `${SIDE},${SIDE}`, dpi: String(dpi), format: "png8", transparent: "true", dynamicLayers: LAYERS, f: "image" };
  return `${SERVICE}?${new URLSearchParams(ask)}`;
}

/** The last few pictures that came. A dig moved along its line mostly needs the same two again. */
const kept = new Map<string, Uint8Array<ArrayBuffer>>();

/** Where water lies in a square: `SIDE` by `SIDE` from the north-west corner, 255 for water and 0 for land. */
export class Water {
  constructor(readonly box: Square, readonly mask: Uint8Array<ArrayBuffer>) {}
  /** None if the service doesn't answer in eight seconds, or fails twice. Then the ground is as the photograph shows it. */
  static async over(box: Square): Promise<Water | undefined> {
    const url = address(box), stop = new AbortController(), bell = setTimeout(() => stop.abort(), 8000);
    const ask = async (cache: RequestCache) => {
      const r = await fetch(url, { signal: stop.signal, cache });
      const image = await createImageBitmap(await r.blob()), pen = new OffscreenCanvas(SIDE, SIDE).getContext("2d", { willReadFrequently: true })!;
      pen.drawImage(image, 0, 0);
      image.close();
      const { data } = pen.getImageData(0, 0, SIDE, SIDE);
      return Uint8Array.from({ length: SIDE * SIDE }, (_, i) => data[i * 4 + 3]!);
    };
    let mask = kept.get(url);
    if (!mask) {
      // Now and then an answer hangs while a fresh one comes in a second or two. So it is asked again after three seconds, or
      // as soon as it fails, and the first to come is used. A browser would hold back a second request that may use its cache.
      const first = ask("default"), late = new Promise((go) => setTimeout(go, 3000));
      const second = Promise.race([first.catch(() => undefined), late]).then((came) => (came ? first : ask("no-store")));
      mask = await Promise.any([first, second]).catch(() => undefined);
      if (mask) kept.set(url, mask);
      if (kept.size > 6) kept.delete(kept.keys().next().value!);
    }
    clearTimeout(bell);
    stop.abort();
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

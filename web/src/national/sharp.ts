/**
 * A sharper photograph of the ground round the dig, from the USGS and USDA's own flights: half a metre to a pixel, where the
 * National Map's tiles have two. The service cuts it to order and can take a minute, so it is laid over the ground
 * once it comes, in the colours of the photograph already there.
 */
import * as THREE from "three";

const SERVICE = "https://imagery.nationalmap.gov/arcgis/rest/services/USGSNAIPPlus/ImageServer/exportImage";
/** Metres to a side, squares to a side over which the colours are matched, and pixels to a side to measure them from. */
const WIDE = 1200, CELLS = 8, FINE = 256;
const ROUND = 40075016.686, rad = Math.PI / 180;

export type Box = readonly [u0: number, v0: number, u1: number, v1: number];
/** The square of the web's map round a place that the sharper photograph takes in. */
export function around(u: number, v: number, lat: number): Box {
  const half = WIDE / 2 / (ROUND * Math.cos(lat * rad));
  return [u - half, v - half, u + half, v + half];
}
export const address = ([u0, v0, u1, v1]: Box, pixels: number) =>
  `${SERVICE}?bbox=${[u0 - 0.5, 0.5 - v1, u1 - 0.5, 0.5 - v0].map((s) => (s * ROUND).toFixed(2)).join()}&bboxSR=3857&imageSR=3857&size=${pixels},${pixels}&format=jpg&f=image`;

/** Averages of a picture's red, green and blue over `cells` by `cells` squares, from the part of it that `at` names in its own pixels. */
export function averages(image: Uint8ClampedArray, side: number, [x0, y0, x1, y1]: Box, cells: number): Float32Array {
  const out = new Float32Array(cells * cells * 3), count = new Uint32Array(cells * cells);
  for (let y = Math.max(0, Math.ceil(y0)); y < Math.min(side, y1); y++) {
    const row = Math.min(cells - 1, Math.floor(((y - y0) / (y1 - y0)) * cells)) * cells;
    for (let x = Math.max(0, Math.ceil(x0)); x < Math.min(side, x1); x++) {
      const i = (y * side + x) * 4, j = row + Math.min(cells - 1, Math.floor(((x - x0) / (x1 - x0)) * cells));
      for (let c = 0; c < 3; c++) out[j * 3 + c] = out[j * 3 + c]! + image[i + c]!;
      count[j] = count[j]! + 1;
    }
  }
  return out.map((sum, i) => sum / Math.max(1, count[Math.floor(i / 3)]!));
}
/** How strongly a picture varies about its own broad colours. */
function spread(fine: Float32Array, broad: Float32Array): number {
  let sum = 0;
  for (let y = 0; y < FINE; y++)
    for (let x = 0; x < FINE; x++) {
      const i = (y * FINE + x) * 3, j = (Math.floor((y / FINE) * CELLS) * CELLS + Math.floor((x / FINE) * CELLS)) * 3;
      sum += (fine[i]! + fine[i + 1]! + fine[i + 2]! - broad[j]! - broad[j + 1]! - broad[j + 2]!) ** 2;
    }
  return Math.sqrt(sum);
}
/**
 * What gives one photograph the colours of another of the same place. Two flights differ in season, sun and haze. What is
 * broad comes from the old one, `want`, in place of the new one's own, `was`; and as haze flattens a picture, `gain` is how
 * much stronger the rest is made.
 */
export function match(sharp: Uint8ClampedArray, now: Uint8ClampedArray, side: number, at: Box) {
  const all: Box = [0, 0, FINE, FINE], was = averages(sharp, FINE, all, CELLS), want = averages(now, side, at, CELLS);
  const gain = spread(averages(now, side, at, FINE), want) / Math.max(1, spread(averages(sharp, FINE, all, FINE), was));
  return { was, want, gain: Math.max(0.8, Math.min(2.2, gain)) };
}

const flat = () => {
  const t = new THREE.DataTexture(new Uint8Array(4), 1, 1);
  t.needsUpdate = true;
  return t;
};
const small = (rgb: Float32Array) => {
  const t = new THREE.DataTexture(Uint8Array.from({ length: CELLS * CELLS * 4 }, (_, i) => (i % 4 === 3 ? 255 : Math.round(rgb[Math.floor(i / 4) * 3 + (i % 4)]!))), CELLS, CELLS);
  t.magFilter = t.minFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  return t;
};

/** What the ground's shader reads. Until the photograph comes, `uCame` is 0 and the rest stands empty. */
export const uniforms = () => ({
  uSharp: { value: flat() as THREE.Texture },
  uWas: { value: flat() },
  uWant: { value: flat() },
  uKept: { value: flat() },
  /** The sharper square within the closest one: its north-west corner, and one over its size. */
  uOver: { value: new THREE.Vector4(0, 0, 1, 1) },
  uGain: { value: 1 },
  uCame: { value: 0 },
});
export const PARS = `uniform sampler2D uSharp, uWas, uWant, uKept;
uniform vec4 uOver;
uniform float uGain, uCame;`;
/** Goes after \`shot\` is read. North is at the top of both pictures, and at 1 in the ground's own coordinates. */
export const LAY = `if (uCame > 0.0) {
  vec2 on_ = vec2(vMapUv.x, 1.0 - vMapUv.y), in_ = (on_ - uOver.xy) * uOver.zw, rim_ = smoothstep(0.0, 0.14, in_) * (1.0 - smoothstep(0.86, 1.0, in_));
  // What is brighter than its surroundings levels off towards white, or pale roads would burn out.
  vec3 want_ = texture2D(uWant, in_).rgb, off_ = (texture2D(uSharp, in_).rgb - texture2D(uWas, in_).rgb) * uGain, room_ = max(1.0 - want_, 0.05);
  vec3 fine_ = max(want_ + mix(off_, room_ * (1.0 - exp(-off_ / room_)), step(0.0, off_)), 0.0);
  fine_ = mix(fine_ / 12.92, pow((fine_ + 0.055) / 1.055, vec3(2.4)), step(0.04045, fine_));
  shot.rgb = mix(shot.rgb, fine_, uCame * rim_.x * rim_.y * (1.0 - texture2D(uKept, on_).r));
}`;

/**
 * Fetches the photograph and hangs it on the shader. `now` is the closest photograph as it lies on the ground, `side` pixels
 * across and over `box`; `kept` marks the pixels of it that were painted over, which stay. False if there is no such picture.
 */
export async function sharpen(to: ReturnType<typeof uniforms>, at: Box, box: Box, now: Uint8ClampedArray, kept: Uint8Array<ArrayBuffer>, side: number, pixels: number, blank: (image: ImageBitmap) => boolean, stop: AbortSignal): Promise<boolean> {
  const ask = () => fetch(address(at, pixels), { signal: AbortSignal.any([stop, AbortSignal.timeout(90_000)]) });
  let r = await ask();
  if (r.status >= 500) {
    // A busy service now and then says so at once, and answers the next time.
    await new Promise((done) => setTimeout(done, 3000));
    if (stop.aborted) return false;
    r = await ask();
  }
  if (!r.ok || !r.headers.get("content-type")?.startsWith("image/")) return false;
  const image = await createImageBitmap(await r.blob(), { colorSpaceConversion: "none", premultiplyAlpha: "none" });
  if (stop.aborted || blank(image)) return image.close(), false;
  // Halved again and again, so that every pixel counts, which one big step leaves to the browser.
  let from: ImageBitmap | OffscreenCanvas = image;
  for (let n = pixels / 2; n >= FINE; n /= 2) {
    const half: OffscreenCanvas = new OffscreenCanvas(n, n);
    half.getContext("2d", { willReadFrequently: n === FINE })!.drawImage(from, 0, 0, n, n);
    from = half;
  }
  const seen = (from as OffscreenCanvas).getContext("2d")!.getImageData(0, 0, FINE, FINE).data;
  const share = (s: number, k: 0 | 1) => (s - box[k]) / (box[k + 2]! - box[k]);
  const [x0, y0, x1, y1] = [share(at[0], 0), share(at[1], 1), share(at[2], 0), share(at[3], 1)];
  const { was, want, gain } = match(seen, now, side, [x0 * side, y0 * side, x1 * side, y1 * side]);
  const map = new THREE.Texture(image), mask = new THREE.DataTexture(kept, side, side, THREE.RedFormat);
  map.flipY = false;
  map.anisotropy = 8;
  map.needsUpdate = true;
  mask.magFilter = mask.minFilter = THREE.LinearFilter;
  mask.unpackAlignment = 1;
  mask.needsUpdate = true;
  Object.assign(to.uSharp, { value: map });
  Object.assign(to.uWas, { value: small(was) });
  Object.assign(to.uWant, { value: small(want) });
  Object.assign(to.uKept, { value: mask });
  to.uOver.value.set(x0, y0, 1 / (x1 - x0), 1 / (y1 - y0));
  to.uGain.value = gain;
  return true;
}

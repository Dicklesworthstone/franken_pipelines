/**
 * The real ground at any point in the country, loaded by the reader's own browser: heights from Terrain Tiles on AWS and
 * photographs from the USGS National Map, both public. Three squares lie one inside the next, each coarser and wider.
 * Metres from the chosen point, x east, z south, y up from the ground there.
 */
import * as THREE from "three";
import { GRAINS, grainUniforms } from "../scene/soil";
import { GRASS } from "./grass";
import { photographed } from "./photos";
import { around, LAY, PARS, sharpen, uniforms } from "./sharp";
import { Water, wetted } from "./water";

/** The pictures from space that the site has of its own, for places in Canada and Mexico: zoom-x-y of the first tile → where it is. */
declare const OVERHEAD: Record<string, string>;
const OWN = typeof OVERHEAD === "undefined" ? {} : OVERHEAD;
const HEIGHTS = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";
const PHOTOS = "https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile";
/** Zoom of the photograph, how many of its tiles make a side, and the zoom of the heights under it. */
const RINGS = [
  { photo: 16, side: 5, heights: 14, cells: 200 },
  { photo: 14, side: 5, heights: 12, cells: 120 },
  { photo: 11, side: 5, heights: 9, cells: 120 },
] as const;
const R = 6371007.2, rad = Math.PI / 180;

/** Web Mercator, as shares of the whole square from its north-west corner. */
export const mercator = (lon: number, lat: number): [number, number] => [(lon + 180) / 360, (1 - Math.asinh(Math.tan(lat * rad)) / Math.PI) / 2];
export const unmercator = (u: number, v: number): [lon: number, lat: number] => [u * 360 - 180, Math.atan(Math.sinh(Math.PI * (1 - 2 * v))) / rad];
/** Metres east and south of a point, good to a few metres over the tens of kilometres in view. */
export const flat = (lon0: number, lat0: number) => ({
  to: (lon: number, lat: number): [x: number, z: number] => [(lon - lon0) * rad * R * Math.cos(lat0 * rad), -(lat - lat0) * rad * R],
  from: (x: number, z: number): [lon: number, lat: number] => [lon0 + x / (rad * R * Math.cos(lat0 * rad)), lat0 - z / (rad * R)],
});
/**
 * A line of the map as it lies on the ground, in metres from the middle of `local`. What is straight on the map's projection
 * bows on the ground, by 40 m over 50 km, so a run is followed step by step: 25 m near the middle and wider far away.
 */
export function laid(points: ArrayLike<number>, local: (x: number, y: number) => [number, number]): [number, number][] {
  const out = [local(points[0]!, points[1]!)];
  for (let i = 2; i + 1 < points.length; i += 2) {
    const ax = points[i - 2]!, ay = points[i - 1]!, dx = points[i]! - ax, dy = points[i + 1]! - ay, long = Math.hypot(dx, dy);
    for (let gone = 0; gone < long; ) {
      gone = Math.min(long, gone + Math.max(25, Math.min(2000, Math.hypot(...out[out.length - 1]!) / 80)));
      out.push(local(ax + (dx * gone) / long, ay + (dy * gone) / long));
    }
  }
  return out;
}

/** The publisher has no picture of this place, as over open sea. */
class Nothing extends Error {}
/** A tile from its publisher, asked for up to three times: the USGS now and then refuses one that it gives a moment later. */
export const picture = async (url: string, left = 2): Promise<ImageBitmap> => {
  try {
    const r = await fetch(url);
    if (r.status === 404) throw new Nothing();
    if (!r.ok) throw Error(`${new URL(url).host} answered ${r.status}`);
    return await createImageBitmap(await r.blob(), { colorSpaceConversion: "none", premultiplyAlpha: "none" });
  } catch (e) {
    if (e instanceof Nothing || !left) throw e;
    await new Promise((done) => setTimeout(done, 500 * (3 - left)));
    return picture(url, left - 1);
  }
};
/** Whether a photograph has nothing in it, or gaps (clear, black or white), from the colours of points spread over it: red, green, blue and alpha, 0 to 255. */
export function blank(points: Uint8ClampedArray): "all" | "some" | "none" {
  let none = 0;
  for (let i = 0; i < points.length; i += 4) {
    const least = Math.min(points[i]!, points[i + 1]!, points[i + 2]!), most = Math.max(points[i]!, points[i + 1]!, points[i + 2]!);
    if (points[i + 3]! < 128 || most <= 2 || least >= 253) none++;
  }
  // A white roof or a black pond is a point or two.
  return none * 4 === points.length ? "all" : none > points.length / 100 ? "some" : "none";
}

let eye: OffscreenCanvasRenderingContext2D | undefined;
/** Colours at points spread over a tile, 16 to a side. */
export function points(image: ImageBitmap): Uint8ClampedArray {
  eye ??= new OffscreenCanvas(16, 16).getContext("2d", { willReadFrequently: true })!;
  eye.imageSmoothingEnabled = false;
  eye.clearRect(0, 0, 16, 16);
  eye.drawImage(image, 0, 0, 16, 16);
  return eye.getImageData(0, 0, 16, 16).data;
}

/** Rubs out what a photograph leaves blank past a coast or a border, and the two pixels round it, where the two are mixed. */
function rub(pen: OffscreenCanvasRenderingContext2D, left: number, top: number) {
  const image = pen.getImageData(left, top, 256, 256), d = image.data, none: number[] = [];
  for (let i = 0; i < d.length; i += 4)
    if (d[i + 3]! < 250 || Math.max(d[i]!, d[i + 1]!, d[i + 2]!) <= 4 || Math.min(d[i]!, d[i + 1]!, d[i + 2]!) >= 250) none.push(i / 4);
  for (const p of none)
    for (let y = Math.max(0, (p >> 8) - 2); y <= Math.min(255, (p >> 8) + 2); y++)
      for (let x = Math.max(0, (p & 255) - 2); x <= Math.min(255, (p & 255) + 2); x++) d[(y * 256 + x) * 4 + 3] = 0;
  pen.putImageData(image, left, top);
}
/** A block of tiles as one picture, and how many failed. A tile that doesn't come leaves its square empty; none at
 *  all is an error. A photograph can also come with parts of it, or all, left out: then the picture is `bare` there, and
 *  `none` says that nothing of it is there. */
async function mosaic(url: (x: number, y: number) => string | undefined, x0: number, y0: number, w: number, h: number, photos = false) {
  let bare = false;
  const canvas = new OffscreenCanvas(w * 256, h * 256), pen = canvas.getContext("2d", { willReadFrequently: true })!;
  const came = await Promise.allSettled(
    Array.from({ length: w * h }, async (_, i) => {
      const from = url(x0 + (i % w), y0 + Math.floor(i / w));
      if (!from) throw new Nothing();
      const image = await picture(from);
      const holes = photos ? blank(points(image)) : "none", at = [(i % w) * 256, Math.floor(i / w) * 256] as const;
      if (holes !== "all") pen.drawImage(image, ...at);
      image.close();
      if (holes === "all") throw new Nothing();
      if (holes === "none") return;
      rub(pen, ...at);
      bare = true;
    }),
  );
  const lost = came.flatMap((c) => (c.status === "rejected" ? [c.reason as unknown] : [])), failed = lost.filter((e) => !(e instanceof Nothing));
  if (lost.length === came.length && (failed.length || !photos)) throw failed[0] ?? lost[0];
  return { canvas, pen, failed: failed.length, bare: bare || lost.length > 0, none: lost.length === came.length };
}

/** Averages of a square picture over squares of 2r + 1 pixels, its edge pixels standing for what lies past them. */
function blur(from: Float32Array, n: number, r: number): Float32Array {
  const across = new Float32Array(n * n), out = new Float32Array(n * n), last = n - 1, share = 1 / (2 * r + 1);
  for (let row = 0; row < n * n; row += n) {
    let sum = from[row]! * (r + 1);
    for (let i = 1; i <= r; i++) sum += from[row + i]!;
    for (let i = 0; i < n; i++) {
      across[row + i] = sum * share;
      sum += from[row + (i + r < last ? i + r + 1 : last)]! - from[row + (i > r ? i - r : 0)]!;
    }
  }
  // Down the columns, all of them a row at a time.
  const sums = new Float64Array(n);
  for (let j = -r; j <= r; j++) for (let i = 0, row = (j > 0 ? j : 0) * n; i < n; i++) sums[i] = sums[i]! + across[row + i]!;
  for (let j = 0; j < n; j++) {
    const row = j * n, next = (j + r < last ? j + r + 1 : last) * n, past = (j > r ? j - r : 0) * n;
    for (let i = 0; i < n; i++) {
      const sum = sums[i]!;
      out[row + i] = sum * share;
      sums[i] = sum + across[next + i]! - across[past + i]!;
    }
  }
  return out;
}
/** Keeps what holds a square of 2r + 1 marked pixels, and clears what is thinner. */
function broad(marks: Float32Array, n: number, r: number) {
  const core = blur(marks, n, r);
  for (let i = 0; i < core.length; i++) core[i] = core[i]! > 0.97 ? 1 : 0;
  const near = blur(core, n, r + 1);
  for (let i = 0; i < near.length; i++) if (near[i]! < 1e-6) marks[i] = 0;
  return marks;
}
/**
 * Where a photograph of n by n pixels, two metres each, shows the crowns of trees: 1 there and 0 elsewhere. Woods are dark,
 * green for their brightness, and rough at the scale of a crown. Crops and water are smooth, and roads and roofs are bright.
 *
 * All in plain loops: Firefox took seconds over 1.6 million pixels with a function called for each.
 */
export function crowns(pixels: Uint8ClampedArray, n: number): Uint8Array {
  const all = n * n, light = new Float32Array(all), square = new Float32Array(all), leaf = new Float32Array(all);
  for (let i = 0, p = 0; i < all; i++, p += 4) {
    const r = pixels[p]!, g = pixels[p + 1]!, b = pixels[p + 2]!, l = 0.3 * r + 0.59 * g + 0.11 * b;
    light[i] = l;
    square[i] = l * l;
    leaf[i] = g - (r + b) / 2;
  }
  const mean = blur(light, n, 3), power = blur(square, n, 3), green = blur(leaf, n, 3), sure = new Float32Array(all), maybe = new Float32Array(all);
  for (let i = 0; i < all; i++) {
    const m = mean[i]!, over = 1 / (m + 12), g = green[i]! * over, spread = power[i]! - m * m;
    if (m >= 142 || spread <= 0) continue;
    const rough = Math.sqrt(spread) * over;
    // Each test runs from 0, plainly not, to 1, plainly so.
    let dark = (118 - m) / 40, leafy = (g + 0.015) / 0.05, uneven = (rough - 0.1) / 0.1;
    if (dark > 0 && leafy > 0 && uneven > 0) sure[i] = (dark < 1 ? dark : 1) * (leafy < 1 ? leafy : 1) * (uneven < 1 ? uneven : 1) > 0.35 ? 1 : 0;
    // Pale and leafless woods pass an easier one.
    dark = (142 - m) / 34;
    leafy = (g - 0.004) / 0.03;
    uneven = (rough - 0.085) / 0.05;
    if (dark > 0 && leafy > 0 && uneven > 0) maybe[i] = (dark < 1 ? dark : 1) * (leafy < 1 ? leafy : 1) * (uneven < 1 ? uneven : 1);
  }
  const wood = blur(maybe, n, 2);
  for (let i = 0; i < all; i++) wood[i] = wood[i]! > 0.45 ? 1 : 0;
  // Where dark crops meet something bright the edge is dark, green and rough too, but thin. So the darkest must be as wide
  // as a crown, and the paler wider still.
  broad(sure, n, 1);
  broad(wood, n, 4);
  const found = new Uint8Array(all);
  for (let i = 0; i < all; i++) found[i] = sure[i] || wood[i] ? 1 : 0;
  return found;
}

/**
 * Takes the haze out of a photograph. The air between the aeroplane and the ground adds light of its own, mostly blue and green,
 * and as much of it everywhere. The darkest things in the picture are deep shade, which is all but black, so what is seen
 * there is the haze (dark-object subtraction, Chavez 1988). It is taken off as light, and the picture made as bright as it
 * was. The answer is what each red, green and blue from 0 to 255 becomes.
 */
export function air(pixels: Uint8ClampedArray): [Uint8ClampedArray, Uint8ClampedArray, Uint8ClampedArray] {
  const light = Float32Array.from({ length: 256 }, (_, v) => (v <= 10 ? v / 3294.6 : ((v / 255 + 0.055) / 1.055) ** 2.4)), count = new Uint32Array(766);
  for (let p = 0; p < pixels.length; p += 4) count[pixels[p]! + pixels[p + 1]! + pixels[p + 2]!]!++;
  let dim = 0;
  for (let seen = count[0]!; seen < pixels.length / 400; ) seen += count[++dim]!;
  const all = [0, 0, 0], dark = [0, 0, 0];
  let shade = 0;
  for (let p = 0; p < pixels.length; p += 4) {
    const r = pixels[p]!, g = pixels[p + 1]!, b = pixels[p + 2]!;
    all[0]! += light[r]!;
    all[1]! += light[g]!;
    all[2]! += light[b]!;
    if (r + g + b > dim) continue;
    dark[0]! += light[r]!;
    dark[1]! += light[g]!;
    dark[2]! += light[b]!;
    shade++;
  }
  // Shade is not quite black. Where there is none the darkest thing is soil, or water: but air scatters blue the most, so what
  // is redder or greener than that is no haze, and no more than half of all the light is.
  const mean = all.map((c) => (c * 4) / pixels.length), haze = mean.map((m, c) => Math.min((0.8 * Math.min(dark[c]!, 1.25 * dark[2]!)) / shade, 0.5 * m));
  const bright = ([r, g, b]: number[]) => 0.2126 * r! + 0.7152 * g! + 0.0722 * b!, gain = bright(mean) / Math.max(1e-6, bright(mean) - bright(haze));
  return haze.map((h) => Uint8ClampedArray.from({ length: 256 }, (_, v) => {
    const l = Math.max(0, light[v]! - h) * gain;
    return 255 * (l <= 0.0031308 ? 12.92 * l : 1.055 * l ** (1 / 2.4) - 0.055);
  })) as [Uint8ClampedArray, Uint8ClampedArray, Uint8ClampedArray];
}

/** Half the width of the strip kept clear of trees over the pipe, metres. Companies keep about fifty feet. */
const STRIP = 8;
/** Paints open ground over the crowns along a line through the photograph, and takes them off the list. `path` is in pixels. */
export function clear(pixels: Uint8ClampedArray, found: Uint8Array, n: number, path: readonly (readonly [number, number])[], wide: number) {
  // The colour of the open ground there is, or of dry grass where it is woods from edge to edge.
  const open = [0, 0, 0];
  let seen = 0;
  for (let i = 0; i < n * n; i += 7) {
    const r = pixels[i * 4]!, g = pixels[i * 4 + 1]!, b = pixels[i * 4 + 2]!;
    if (found[i] || g <= b || g < r - 12 || r + g + b < 225 || r + g + b > 480) continue;
    open[0]! += r;
    open[1]! += g;
    open[2]! += b;
    seen++;
  }
  const tone = seen > (n * n) / 700 ? open.map((c) => c / seen) : [122, 128, 84];
  const share = new Float32Array(n * n), room = wide * 1.5 + 1;
  for (let k = 1; k < path.length; k++) {
    const [ax, ay] = path[k - 1]!, [bx, by] = path[k]!, dx = bx - ax, dy = by - ay, long = dx * dx + dy * dy || 1;
    for (let y = Math.max(0, Math.floor(Math.min(ay, by) - room)); y <= Math.min(n - 1, Math.max(ay, by) + room); y++)
      for (let x = Math.max(0, Math.floor(Math.min(ax, bx) - room)); x <= Math.min(n - 1, Math.max(ax, bx) + room); x++) {
        const t = Math.max(0, Math.min(1, ((x + 0.5 - ax) * dx + (y + 0.5 - ay) * dy) / long)), off = Math.hypot(x + 0.5 - ax - dx * t, y + 0.5 - ay - dy * t);
        const s = Math.max(0, Math.min(1, (wide * 1.35 - off) / (wide * 0.5)));
        if (s > share[y * n + x]!) share[y * n + x] = s;
      }
  }
  for (let i = 0; i < n * n; i++) {
    const s = share[i]!;
    if (!s || !found[i]) continue;
    const mottle = 0.94 + 0.12 * Math.abs((Math.sin((i % n) * 12.9898 + Math.floor(i / n) * 78.233) * 43758.5453) % 1);
    for (let c = 0; c < 3; c++) pixels[i * 4 + c] = pixels[i * 4 + c]! * (1 - s) + tone[c]! * mottle * s;
    found[i] = 0;
  }
}

/** The photograph from space that lies under a square: the only one there is of the open sea, Canada and Mexico. */
async function space(box: readonly [number, number, number, number]) {
  const n = 2 ** 8, x0 = Math.floor(box[0] * n), y0 = Math.floor(box[1] * n), w = Math.ceil(box[2] * n) - x0, h = Math.ceil(box[3] * n) - y0;
  return { box: [x0 / n, y0 / n, (x0 + w) / n, (y0 + h) / n] as const, photo: await mosaic((x, y) => `${PHOTOS}/8/${y}/${x}`, x0, y0, w, h) };
}
/** Lays a picture under what is left empty, in the colours of the part that is not: its own differ, taken from another height by another lens. */
function match(pen: OffscreenCanvasRenderingContext2D, from: OffscreenCanvasRenderingContext2D) {
  const { width, height } = pen.canvas, top = pen.getImageData(0, 0, width, height), under = from.getImageData(0, 0, width, height).data, d = top.data, own = [0, 0, 0], other = [1, 1, 1];
  for (let i = 0; i < d.length; i += 16) if (d[i + 3]! === 255) for (let c = 0; c < 3; c++) {
    own[c]! += d[i + c]!;
    other[c]! += under[i + c]!;
  }
  const gain = own.map((v, c) => (v ? Math.max(0.6, Math.min(2.5, v / other[c]!)) : 1));
  for (let i = 0; i < d.length; i += 4) {
    const a = d[i + 3]! / 255;
    if (a < 1) for (let c = 0; c < 3; c++) d[i + c] = d[i + c]! * a + under[i + c]! * gain[c]! * (1 - a);
    d[i + 3] = 255;
  }
  pen.putImageData(top, 0, 0);
}
/** Paints what is left empty in a mosaic in the average colour of the rest. */
function fill({ canvas, pen }: { canvas: OffscreenCanvas; pen: OffscreenCanvasRenderingContext2D }) {
  const small = new OffscreenCanvas(1, 1).getContext("2d")!;
  small.drawImage(canvas, 0, 0, 1, 1);
  const [r, g, b, a] = small.getImageData(0, 0, 1, 1).data;
  if (!a) return;
  pen.globalCompositeOperation = "destination-over";
  pen.fillStyle = `rgb(${r} ${g} ${b})`;
  pen.fillRect(0, 0, canvas.width, canvas.height);
  pen.globalCompositeOperation = "source-over";
}

/** Heights over a block of tiles, in metres above the sea. */
export class Heights {
  constructor(
    private readonly z: number,
    private readonly x0: number,
    private readonly y0: number,
    private readonly wide: number,
    private readonly tall: number,
    private readonly data: Float32Array,
  ) {}
  static async over(z: number, u0: number, v0: number, u1: number, v1: number) {
    const n = 2 ** z, x0 = Math.floor(u0 * n - 0.01), y0 = Math.floor(v0 * n - 0.01), w = Math.floor(u1 * n + 0.01) - x0 + 1, h = Math.floor(v1 * n + 0.01) - y0 + 1;
    const got = await mosaic((x, y) => `${HEIGHTS}/${z}/${x}/${y}.png`, x0, y0, w, h).catch(() => undefined);
    // A tile that is missing would lie as a pit in the ground.
    if (!got || got.bare) throw Error("The ground’s heights didn’t download.");
    const { data } = got.pen.getImageData(0, 0, w * 256, h * 256), out = new Float32Array(w * h * 65536);
    for (let i = 0; i < out.length; i++) out[i] = data[i * 4]! * 256 + data[i * 4 + 1]! + data[i * 4 + 2]! / 256 - 32768;
    return new Heights(z, x0, y0, w * 256, h * 256, out);
  }
  at(u: number, v: number) {
    const n = 2 ** this.z * 256;
    const x = Math.max(0, Math.min(this.wide - 1.001, u * n - this.x0 * 256 - 0.5)), y = Math.max(0, Math.min(this.tall - 1.001, v * n - this.y0 * 256 - 0.5));
    const i = Math.floor(x), j = Math.floor(y), s = x - i, t = y - j, k = j * this.wide + i, d = this.data;
    return (d[k]! * (1 - s) + d[k + 1]! * s) * (1 - t) + (d[k + this.wide]! * (1 - s) + d[k + this.wide + 1]! * s) * t;
  }
}

/**
 * The surface as drawn: heights at the corners of n by n cells, each cell two flat triangles split from its top right to its
 * bottom left. Anything that stands on the ground asks this, because the finer heights can lie metres off it on a slope.
 */
export function surface(corners: Float32Array, n: number, s: number, t: number) {
  const x = Math.max(0, Math.min(n, s * n)), y = Math.max(0, Math.min(n, t * n)), i = Math.min(n - 1, Math.floor(x)), j = Math.min(n - 1, Math.floor(y));
  const f = x - i, g = y - j, k = j * (n + 1) + i, b = corners[k + 1]!, c = corners[k + n + 1]!;
  if (f + g <= 1) return corners[k]! + f * (b - corners[k]!) + g * (c - corners[k]!);
  const d = corners[k + n + 2]!;
  return d + (1 - f) * (c - d) + (1 - g) * (b - d);
}

export interface Cut {
  /** Way the cut runs, radians from east towards south, its half length and half width in metres, and its corners' radius. */
  turn: number;
  half: [number, number];
  round: number;
}
export interface Ground {
  group: THREE.Group;
  /** Metres above the sea at the chosen point. */
  sea: number;
  height(x: number, z: number): number;
  /** Whether every photograph came. */
  whole: boolean;
  /** Whether an aerial photograph shows any of the closest square. Out at sea and past a border there is none. */
  aerial: boolean;
  /** Whether the ground is the site's own picture from space, as it is in Canada and Mexico. */
  orbit: boolean;
  /** Metres from the chosen point to beyond the farthest corner of the closest photograph. */
  reach: number;
  /** How much of the ground round about is under trees, 0 to 1, where a crown stands at this very place; 0 where none does. */
  woods(x: number, z: number): number;
  /** Whether water stands or runs at a place, all year round. */
  water(x: number, z: number): boolean;
  /** Whether the shapes of the water came. If they didn't, nothing here knows where it lies. */
  shored: boolean;
  /** Moves the waves on, to a time in seconds, and says whether there are any to move. */
  waves(seconds: number): boolean;
  /** The photograph's colour at a place close by, 0 to 255 each. */
  colour(x: number, z: number): [number, number, number];
  /**
   * Squares of about four metres over the closest photograph: how many to a side, how many to a metre, where among them a
   * place lies, from the north-west corner, and how many a sunbeam crosses, east and south, for each metre up.
   */
  grid: { side: number; metre: number; pixel(x: number, z: number): [number, number]; beam: [number, number] };
  /** Takes the shade the trees cast on that grid (`cast` in woods.ts), to lie on the ground where the true shadows end. */
  shadow(cast: Uint8Array<ArrayBuffer>): void;
  /**
   * Lays a sharper photograph over the middle, `pixels` to a side, and says whether there was one. It can take a minute.
   * `sharp` is how much of it shows, 0 to 1, and starts at none.
   */
  sharpen(pixels: number, stop: AbortSignal): Promise<boolean>;
  sharp: { value: number };
  /** How much of that shade is laid, 0 to 1. None once the trees have given way to the photograph, which has its own. */
  shade(share: number): void;
}

/** Carries the colours of the water in a photograph, `seen`, on over the sea past its edge. From space the same sea has another colour. */
function onward(pen: OffscreenCanvasRenderingContext2D, seen: Uint8ClampedArray, water: (s: number, t: number) => boolean) {
  const n = pen.canvas.width, own = new OffscreenCanvas(n, n).getContext("2d", { willReadFrequently: true })!, kept = own.createImageData(n, n);
  const wet = Uint8Array.from({ length: n * n }, (_, i) => Number(water(((i % n) + 0.5) / n, (Math.floor(i / n) + 0.5) / n)));
  let some = 0;
  for (let i = 0; i < wet.length; i++) {
    if (!wet[i] || seen[i * 4 + 3]! < 255) continue;
    kept.data.set(seen.subarray(i * 4, i * 4 + 4), i * 4);
    some++;
  }
  if (some < 20 * n) return;
  own.putImageData(kept, 0, 0);
  // Each picture is half the size of the last, so what one lacks the next has from further off.
  const halves = [own.canvas];
  for (let w = n; w > 1; ) {
    const half = new OffscreenCanvas((w = Math.ceil(w / 2)), w).getContext("2d")!;
    half.drawImage(halves.at(-1)!, 0, 0, w, w);
    halves.push(half.canvas);
  }
  own.globalCompositeOperation = "destination-over";
  own.imageSmoothingQuality = "high";
  for (const half of halves.slice(1)) own.drawImage(half, 0, 0, n, n);
  own.fillStyle = `rgb(${[...halves.at(-1)!.getContext("2d")!.getImageData(0, 0, 1, 1).data.subarray(0, 3)].join(" ")})`;
  own.fillRect(0, 0, n, n);
  const on = own.getImageData(0, 0, n, n).data, top = pen.getImageData(0, 0, n, n);
  for (let i = 0; i < wet.length; i++) if (wet[i] && !seen[i * 4 + 3]) top.data.set(on.subarray(i * 4, i * 4 + 3), i * 4);
  pen.putImageData(top, 0, 0);
}

/** The site's own picture, five tiles across, made as large as a mosaic of them. */
async function owned(url: string) {
  const image = await picture(url), canvas = new OffscreenCanvas(1280, 1280), pen = canvas.getContext("2d", { willReadFrequently: true })!;
  pen.imageSmoothingQuality = "high";
  pen.drawImage(image, 0, 0, 1280, 1280);
  image.close();
  return { canvas, pen, failed: 0, bare: false, none: false };
}
/** The site's own pictures of the two outer squares about a place, if it has them. scripts/national/overhead.py makes them. */
export const overhead = (tiles: { x0: number; y0: number }[], own = OWN): [near: string, far: string] | undefined => {
  const [near, far] = [1, 2].map((k) => own[`${RINGS[k]!.photo}-${tiles[k]!.x0}-${tiles[k]!.y0}`]);
  return near && far ? [near, far] : undefined;
};

/** The squares of the web's map that the rings take in about a place. */
export const squares = (lon: number, lat: number) => {
  const [u, v] = mercator(lon, lat);
  return RINGS.map((ring) => {
    const n = 2 ** ring.photo, x0 = Math.floor(u * n) - (ring.side >> 1), y0 = Math.floor(v * n) - (ring.side >> 1);
    return { x0, y0, box: [x0 / n, y0 / n, (x0 + ring.side) / n, (y0 + ring.side) / n] as const };
  });
};

/** The water about a place, close by and further out. The closest ring lies well inside the next, and shares its picture. */
export async function shores(lon: number, lat: number) {
  const tiles = squares(lon, lat), plane = flat(lon, lat), [close, wide] = await Promise.all([Water.over(tiles[1]!.box), Water.over(tiles[2]!.box)]);
  const water = (x: number, z: number) => {
    const at = mercator(...plane.from(x, z));
    return !!(close?.holds(...at) ? close : wide)?.at(...at);
  };
  return { close, wide, water };
}

/** The ground about a point, with the sun the way `sun` points. `line` is the way the pipe runs through it, in metres, which is kept clear of trees. */
export async function ground(renderer: THREE.WebGLRenderer, lon: number, lat: number, cut: Cut, sun: THREE.Vector3, line: readonly (readonly [number, number])[] = [], asked = shores(lon, lat)): Promise<Ground> {
  const [u, v] = mercator(lon, lat), plane = flat(lon, lat);
  const tiles = squares(lon, lat), own = overhead(tiles), [mid, far] = own?.map(owned) ?? [];
  /** The closest square, out of the middle of the next one's picture. */
  const inner = async () => {
    const [a, b] = [tiles[0]!.box, tiles[1]!.box], { canvas } = await mid!, scale = canvas.width / (b[2] - b[0]), made = new OffscreenCanvas(1280, 1280), pen = made.getContext("2d", { willReadFrequently: true })!;
    pen.imageSmoothingQuality = "high";
    pen.drawImage(canvas, (a[0] - b[0]) * scale, (a[1] - b[1]) * scale, (a[2] - a[0]) * scale, (a[3] - a[1]) * scale, 0, 0, 1280, 1280);
    return { canvas: made, pen, failed: 0, bare: false, none: false };
  };
  const loaded = await Promise.all(
    RINGS.map(async (ring, k) => {
      const { x0, y0, box } = tiles[k]!;
      const [photo, heights] = await Promise.all([own ? [inner, () => mid!, () => far!][k]!() : mosaic((x, y) => (photographed(ring.photo, x, y) ? `${PHOTOS}/${ring.photo}/${y}/${x}` : undefined), x0, y0, ring.side, ring.side, true), Heights.over(ring.heights, ...box)]);
      return { ring, box, photo, heights, corners: new Float32Array((ring.cells + 1) ** 2) };
    }),
  );
  const { close, wide, water } = await asked, wet = [close, close, wide];
  let coast: Uint8ClampedArray | undefined;
  for (const [k, water] of [[1, close], [2, wide]] as const) {
    const { photo, box, heights } = loaded[k]!;
    if (!water || !photo.bare) continue;
    const { width } = photo.canvas, seen = photo.pen.getImageData(0, 0, width, width).data;
    water.offshore((s, t) => !seen[(Math.floor(((t - box[1]) / (box[3] - box[1])) * width) * width + Math.floor(((s - box[0]) / (box[2] - box[0])) * width)) * 4 + 3], (s, t) => heights.at(s, t));
    if (k === 2) coast = seen;
  }
  // Where a photograph is missing, the wider and coarser one lies under it, and under the widest the one from space.
  for (let k = loaded.length - 1; k >= 0; k--) {
    const { photo, box } = loaded[k]!;
    if (!photo.bare) continue;
    const under = loaded[k + 1] ?? (await space(box).catch(() => undefined));
    if (under) {
      const scale = under.photo.canvas.width / (under.box[2] - under.box[0]), { width, height } = photo.canvas;
      const from = new OffscreenCanvas(width, height).getContext("2d", { willReadFrequently: true })!;
      from.drawImage(under.photo.canvas, (box[0] - under.box[0]) * scale, (box[1] - under.box[1]) * scale, (box[2] - box[0]) * scale, (box[3] - box[1]) * scale, 0, 0, width, height);
      match(photo.pen, from);
    } else fill(photo);
    if (k === 2 && coast) onward(photo.pen, coast, (s, t) => wide!.at(box[0] + s * (box[2] - box[0]), box[1] + t * (box[3] - box[1])));
  }
  // Off the coast and in rivers the tide reaches, the heights are those of the bed. Water lies over it, level with the sea.
  const level = (k: number, s: number, t: number) => {
    const h = loaded[k]!.heights.at(s, t);
    return h < 0 && wet[k]?.at(s, t) ? 0 : h;
  };
  const near = loaded[0]!, sea = level(0, u, v), group = new THREE.Group();
  const side = near.photo.canvas.width, share = (x: number, z: number) => mercator(...plane.from(x, z));
  const pixel = (x: number, z: number): [number, number] => {
    const [s, t] = share(x, z), [u0, v0, u1, v1] = near.box;
    return [((s - u0) / (u1 - u0)) * side, ((t - v0) / (v1 - v0)) * side];
  };
  const image = near.photo.pen.getImageData(0, 0, side, side), pixels = image.data, found = crowns(pixels, side), metre = (pixel(100, 0)[0] - pixel(0, 0)[0]) / 100;
  // Dark water looks like treetops from above, but no tree stands in it.
  if (close)
    for (let i = 0; i < found.length; i++)
      if (found[i] && close.at(near.box[0] + (((i % side) + 0.5) / side) * (near.box[2] - near.box[0]), near.box[1] + ((Math.floor(i / side) + 0.5) / side) * (near.box[3] - near.box[1]))) found[i] = 0;
  // The haze of the closest photograph is taken out of all three, so that they still meet.
  const [red, green, blue] = air(pixels);
  const wash = (p: Uint8ClampedArray) => {
    for (let i = 0; i < p.length; i += 4) {
      p[i] = red[p[i]!]!;
      p[i + 1] = green[p[i + 1]!]!;
      p[i + 2] = blue[p[i + 2]!]!;
    }
  };
  wash(pixels);
  const before = pixels.slice();
  for (const { photo } of loaded.slice(1)) {
    const wide = photo.pen.getImageData(0, 0, photo.canvas.width, photo.canvas.height);
    wash(wide.data);
    photo.pen.putImageData(wide, 0, 0);
  }
  if (line.length > 1) clear(pixels, found, side, line.map(([x, z]) => pixel(x, z)), STRIP * metre);
  // Close to, a photograph of treetops makes poor soil, so the floor of the woods is laid under the trees round the cut.
  const [cx, cy] = pixel(0, 0), floor = [96, 86, 60], span = 60 * metre;
  for (let y = Math.max(0, Math.floor(cy - span)); y < Math.min(side, cy + span); y++)
    for (let x = Math.max(0, Math.floor(cx - span)); x < Math.min(side, cx + span); x++) {
      const i = y * side + x, s = Math.max(0, Math.min(1, 2 - (2 * Math.hypot(x - cx, y - cy)) / span)) * 0.72;
      if (found[i]) for (let c = 0; c < 3; c++) pixels[i * 4 + c] = pixels[i * 4 + c]! * (1 - s) + floor[c]! * s;
    }
  near.photo.pen.putImageData(image, 0, 0);
  // What was painted over here a sharper photograph would show again.
  const kept = new Uint8Array(side * side), finer = uniforms();
  for (let i = 0; i < kept.length; i++) if (pixels[i * 4] !== before[i * 4] || pixels[i * 4 + 1] !== before[i * 4 + 1] || pixels[i * 4 + 2] !== before[i * 4 + 2]) kept[i] = 255;
  const about = blur(new Float32Array(found), side, Math.round(30 * metre));
  const bare = new THREE.DataTexture(new Uint8Array(2), 1, 1, THREE.RGFormat);
  bare.needsUpdate = true;
  const trees: Trees = { cast: { value: bare }, share: { value: 0 } }, time = { value: 0 }, rippled = wet.map((w) => w?.any);
  loaded.forEach(({ ring, box: [u0, v0, u1, v1], photo, corners }, k) => {
    const inner = loaded[k - 1]?.box, n = ring.cells;
    const at: number[] = [], uv: number[] = [], index: number[] = [];
    const put = (i: number, j: number, drop = 0) => {
      const s = u0 + ((u1 - u0) * i) / n, t = v0 + ((v1 - v0) * j) / n, [x, z] = plane.to(...unmercator(s, t));
      at.push(x, level(k, s, t) - sea - drop, z);
      uv.push(i / n, 1 - j / n);
      return at.length / 3 - 1;
    };
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) corners[j * (n + 1) + i] = at[put(i, j) * 3 + 1]!;
    const inside = (i: number, j: number) => {
      if (!inner) return false;
      const a = u0 + ((u1 - u0) * i) / n, b = v0 + ((v1 - v0) * j) / n, e = (u1 - u0) / n;
      return a >= inner[0] && a + e <= inner[2] && b >= inner[1] && b + e <= inner[3];
    };
    for (let j = 0; j < n; j++)
      for (let i = 0; i < n; i++) {
        if (inside(i, j)) continue;
        const a = j * (n + 1) + i;
        index.push(a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2);
      }
    // A skirt hangs from the rim, so that no gap shows where a finer square meets a coarser one.
    const skirt = (a: [number, number], b: [number, number]) => {
      const p = put(...a), r = put(...b), pd = put(...a, 60 * 4 ** k), rd = put(...b, 60 * 4 ** k);
      index.push(p, r, pd, r, rd, pd);
    };
    for (const [a, b] of [[(k: number) => [k, 0], (k: number) => [k + 1, 0]], [(k: number) => [k + 1, n], (k: number) => [k, n]], [(k: number) => [0, k + 1], (k: number) => [0, k]], [(k: number) => [n, k], (k: number) => [n, k + 1]]] as ((k: number) => [number, number])[][])
      for (let q = 0; q < n; q++) skirt(a!(q), b!(q));
    // The coarser one has one round the hole it leaves for the finer, which may lie lower there.
    for (let j = 0; inner && j < n; j++)
      for (let i = 0; i < n; i++) {
        if (inside(i, j)) continue;
        if (inside(i + 1, j)) skirt([i + 1, j], [i + 1, j + 1]);
        if (inside(i - 1, j)) skirt([i, j + 1], [i, j]);
        if (inside(i, j + 1)) skirt([i, j + 1], [i + 1, j + 1]);
        if (inside(i, j - 1)) skirt([i + 1, j], [i, j]);
      }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(at, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(index);
    g.computeVertexNormals();
    const map = new THREE.CanvasTexture(photo.canvas);
    map.colorSpace = THREE.SRGBColorSpace;
    map.anisotropy = 8;
    const dull = 0.55, m = new THREE.MeshStandardMaterial({ map, roughness: 1, metalness: 0, side: THREE.DoubleSide, envMapIntensity: dull }), water = rippled[k] ? wet[k] : undefined;
    m.onBeforeCompile = (s) => {
      if (!k) closer(s, renderer, cut, trees, finer);
      if (water) wetted(s, water, [u0, v0, u1, v1], time, dull);
    };
    m.customProgramCacheKey = () => `ground ${k ? "far" : "near"} ${water ? "wet" : "dry"}`;
    const mesh = new THREE.Mesh(g, m);
    mesh.receiveShadow = true;
    group.add(mesh);
  });

  const spot = (x: number, z: number) => {
    const [px, py] = pixel(x, z);
    return px >= 0 && py >= 0 && px < side && py < side ? Math.floor(py) * side + Math.floor(px) : -1;
  };
  return {
    group,
    sea,
    whole: loaded.every((l) => !l.photo.failed),
    aerial: !own && !loaded[0]!.photo.none,
    orbit: !!own,
    // Outside the United States the service mostly answers with a blank picture, which shows no shores.
    shored: !!close && !!wide && (!own || close.any || wide.any),
    reach: Math.max(...pixel(0, 0).flatMap((p) => [p, side - p])) * (Math.SQRT2 / metre),
    woods(x, z) {
      const i = spot(x, z);
      return i >= 0 && found[i] ? about[i]! : 0;
    },
    height(x, z) {
      const [s, t] = share(x, z), ring = loaded.find(({ box }) => s >= box[0] && s <= box[2] && t >= box[1] && t <= box[3]) ?? loaded[2]!;
      const [u0, v0, u1, v1] = ring.box;
      return surface(ring.corners, ring.ring.cells, (s - u0) / (u1 - u0), (t - v0) / (v1 - v0));
    },
    water,
    waves(seconds) {
      time.value = seconds;
      return rippled.some(Boolean);
    },
    colour(x, z) {
      const i = Math.max(0, spot(x, z)) * 4;
      return [pixels[i]!, pixels[i + 1]!, pixels[i + 2]!];
    },
    grid: { side: side / 2, metre: metre / 2, pixel: (x, z) => pixel(x, z).map((p) => p / 2) as [number, number], beam: [((sun.x / sun.y) * metre) / 2, ((sun.z / sun.y) * metre) / 2] },
    shadow(cast) {
      const t = new THREE.DataTexture(cast, side / 2, side / 2, THREE.RGFormat);
      t.magFilter = t.minFilter = THREE.LinearFilter;
      t.needsUpdate = true;
      trees.cast.value = t;
    },
    sharpen: (pixels_, stop) => sharpen(finer, around(u, v, lat), near.box, pixels, kept, side, pixels_, (image) => blank(points(image)) !== "none", stop),
    sharp: finer.uCame,
    shade(share) {
      trees.share.value = trees.cast.value === bare ? 0 : share;
    },
  };
}

interface Trees {
  cast: { value: THREE.Texture };
  share: { value: number };
}
const f = (n: number) => n.toFixed(4);
/** Close to, a pixel of the photograph is two paces wide. The soil's own grain is laid over it there, and the cut taken out. */
function closer(s: THREE.WebGLProgramParametersWithUniforms, renderer: THREE.WebGLRenderer, cut: Cut, trees: Trees, finer: ReturnType<typeof uniforms>) {
  Object.assign(s.uniforms, finer, grainUniforms(renderer), { uCut: { value: new THREE.Vector4(Math.cos(cut.turn), Math.sin(cut.turn), ...cut.half) }, uRound: { value: cut.round }, uCast: trees.cast, uShade: trees.share });
  s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
  s.fragmentShader = s.fragmentShader
    .replace(
      "#include <common>",
      `#include <common>
varying vec3 vAt;
uniform vec4 uCut;
uniform float uRound;
uniform sampler2D uCast;
uniform float uShade;
${PARS}
${GRAINS}
float speck(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float cloud(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(speck(i), speck(i + vec2(1, 0)), f.x), mix(speck(i + vec2(0, 1)), speck(i + vec2(1, 1)), f.x), f.y);
}`,
    )
    .replace(
      "#include <map_fragment>",
      `vec2 across_ = vec2(dot(vAt.xz, uCut.xy), dot(vAt.xz, vec2(-uCut.y, uCut.x)));
vec2 corner_ = abs(across_) - uCut.zw + uRound;
if (length(max(corner_, 0.0)) + min(max(corner_.x, corner_.y), 0.0) < uRound) discard;
float away = length(vViewPosition), mid = 1.0 - smoothstep(400.0, 1100.0, away), fine = 1.0 - smoothstep(25.0, 170.0, away);
// The photograph has a pixel to two metres. Read a little to one side and the other it loses its squares and keeps its lines.
vec2 at_ = vAt.xz;
vec2 wander = vec2(cloud(at_ * 0.55) + 0.5 * cloud(at_ * 1.7), cloud(at_.yx * 0.55 + 37.0) + 0.5 * cloud(at_.yx * 1.7 + 11.0)) - 0.75;
vec4 shot = textureGrad(map, vMapUv + wander * mid * ${(0.9 / (RINGS[0].side * 256)).toFixed(7)}, dFdx(vMapUv), dFdy(vMapUv));
${LAY}
diffuseColor *= shot;
// Between tufts of grass the soil is in their shade. The same measure of where they stand is in grass.ts.
{
  vec3 c = pow(shot.rgb, vec3(0.4545));
  float over = max(c.g, 0.12), green = (c.g - 0.5 * (c.r + c.b)) / over, straw = (min(c.r, c.g) - c.b) / over, red = (c.r - c.g) / over;
  float grass = max(smoothstep(${GRASS.green.map(f).join()}, green), 0.85 * smoothstep(${GRASS.straw.map(f).join()}, straw) * (1.0 - smoothstep(${GRASS.red.map(f).join()}, red)));
  diffuseColor.rgb *= 1.0 - 0.38 * grass * (1.0 - smoothstep(18.0, 34.0, length(vAt.xz)));
}
// Tufts and clods from there down to what the screen can show; hardly any on what is grey, as roads and roofs are.
float dot_ = max(length(dFdx(at_)), length(dFdy(at_))), tuft = 0.0;
tuft += (cloud(at_ * 0.33 + 5.0) - 0.5) * 0.7 * (1.0 - smoothstep(0.2, 0.6, 0.33 * dot_));
tuft += (cloud(at_ * 0.9 + 9.0) - 0.5) * 0.9 * (1.0 - smoothstep(0.2, 0.6, 0.9 * dot_));
tuft += (cloud(at_ * 2.3 + 3.0) - 0.5) * 0.9 * (1.0 - smoothstep(0.2, 0.6, 2.3 * dot_));
tuft += (cloud(at_ * 5.9 + 1.0) - 0.5) * 0.9 * (1.0 - smoothstep(0.2, 0.6, 5.9 * dot_));
float most_ = max(shot.r, max(shot.g, shot.b)), least_ = min(shot.r, min(shot.g, shot.b));
float earthy = smoothstep(0.05, 0.22, (most_ - least_) / max(most_, 0.001));
diffuseColor.rgb *= 1.0 + tuft * mix(0.1, 0.6, earthy) * mid * (1.0 - 0.6 * fine);
Grain soil = grainOf(uDirt, vAt.xz, 0.8, cloud(vAt.xz * 0.12));
float mottle = 0.72 + 0.56 * (0.6 * cloud(vAt.xz * 0.45) + 0.4 * cloud(vAt.xz * 1.9));
// Within a few paces crumbs and stones stand up from the ground and shade each other.
float near_ = 1.0 - smoothstep(9.0, 34.0, away);
diffuseColor.rgb *= mix(1.0, mottle * mix(0.45 + 0.85 * soil.light, 0.2 + 1.25 * soil.light, near_), fine);`,
      )
      .replace(
        "#include <aomap_fragment>",
        `#include <aomap_fragment>
#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS > 0
if (uShade > 0.0) {
  // The true shadows stop at the edge of their square, which in the woods drew a line across the ground.
  vec2 square_ = abs(vDirectionalShadowCoord[0].xy / vDirectionalShadowCoord[0].w - 0.5) * 2.0, cast_ = texture2D(uCast, vec2(vMapUv.x, 1.0 - vMapUv.y)).rg * uShade;
  reflectedLight.directDiffuse *= 1.0 - 0.88 * cast_.r * smoothstep(0.7, 0.94, max(square_.x, square_.y));
  reflectedLight.indirectDiffuse *= 1.0 - 0.35 * cast_.g;
}
#endif`,
      )
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = normalize(normal + (viewMatrix * vec4(-soil.slope.x, 0.0, -soil.slope.y, 0.0)).xyz * mix(0.18, 0.62, near_) * fine);");
}

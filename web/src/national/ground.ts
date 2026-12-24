/**
 * The real ground at any point in the country, loaded by the reader's own browser: heights from Terrain Tiles on AWS and
 * photographs from the USGS National Map, both public. Three squares lie one inside the next, each coarser and wider.
 * Metres from the chosen point, x east, z south, y up from the ground there.
 */
import * as THREE from "three";
import { GRAINS, grainUniforms } from "../scene/soil";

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

/** The publisher has no picture of this place, as over open sea. */
class Nothing extends Error {}
const picture = async (url: string) => {
  const r = await fetch(url);
  if (r.status === 404) throw new Nothing();
  if (!r.ok) throw Error(`${new URL(url).host} answered ${r.status}`);
  return createImageBitmap(await r.blob(), { colorSpaceConversion: "none", premultiplyAlpha: "none" });
};
/** A block of tiles as one picture, and how many of them never came. A tile that doesn't come leaves its square as it was;
 *  none at all is an error. */
async function mosaic(url: (x: number, y: number) => string, x0: number, y0: number, w: number, h: number) {
  const canvas = new OffscreenCanvas(w * 256, h * 256), pen = canvas.getContext("2d", { willReadFrequently: true })!;
  const came = await Promise.allSettled(
    Array.from({ length: w * h }, async (_, i) => {
      const image = await picture(url(x0 + (i % w), y0 + Math.floor(i / w)));
      pen.drawImage(image, (i % w) * 256, Math.floor(i / w) * 256);
      image.close();
    }),
  );
  const lost = came.filter((c) => c.status === "rejected");
  if (lost.length === came.length) throw (lost[0] as PromiseRejectedResult).reason;
  return { canvas, pen, lost: lost.length };
}

/** Paints the empty squares of a mosaic in the average colour of the rest. */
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
    const { pen, lost } = await mosaic((x, y) => `${HEIGHTS}/${z}/${x}/${y}.png`, x0, y0, w, h);
    if (lost) throw Error("Some of the ground’s heights didn’t download.");
    const { data } = pen.getImageData(0, 0, w * 256, h * 256), out = new Float32Array(w * h * 65536);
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
  /** Way the cut runs, radians from east towards south, and its half length and half width in metres. */
  turn: number;
  half: [number, number];
}
export interface Ground {
  group: THREE.Group;
  /** Metres above the sea at the chosen point. */
  sea: number;
  height(x: number, z: number): number;
  /** Whether every photograph came. */
  whole: boolean;
  /** The photograph's colour at a place close by, 0 to 255 each. */
  colour(x: number, z: number): [number, number, number];
}

export async function ground(renderer: THREE.WebGLRenderer, lon: number, lat: number, cut: Cut): Promise<Ground> {
  const [u, v] = mercator(lon, lat), plane = flat(lon, lat);
  const loaded = await Promise.all(
    RINGS.map(async (ring) => {
      const n = 2 ** ring.photo, x0 = Math.floor(u * n) - (ring.side >> 1), y0 = Math.floor(v * n) - (ring.side >> 1);
      const box = [x0 / n, y0 / n, (x0 + ring.side) / n, (y0 + ring.side) / n] as const;
      const [photo, heights] = await Promise.all([mosaic((x, y) => `${PHOTOS}/${ring.photo}/${y}/${x}`, x0, y0, ring.side, ring.side), Heights.over(ring.heights, ...box)]);
      return { ring, box, photo, heights, corners: new Float32Array((ring.cells + 1) ** 2) };
    }),
  ).catch((e) => {
    throw e instanceof Nothing ? Error("there are no aerial photographs of this place. Try a line on land.") : e;
  });
  // Where a photograph is missing the ground takes the average colour of the ones that came.
  for (const { photo } of loaded) if (photo.lost) fill(photo);
  const near = loaded[0]!, sea = near.heights.at(u, v), group = new THREE.Group();
  loaded.forEach(({ ring, box: [u0, v0, u1, v1], photo, heights, corners }, k) => {
    const inner = loaded[k - 1]?.box, n = ring.cells;
    const at: number[] = [], uv: number[] = [], index: number[] = [];
    const put = (i: number, j: number, drop = 0) => {
      const s = u0 + ((u1 - u0) * i) / n, t = v0 + ((v1 - v0) * j) / n, [x, z] = plane.to(...unmercator(s, t));
      at.push(x, heights.at(s, t) - sea - drop, z);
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
    for (const [a, b] of [[(k: number) => [k, 0], (k: number) => [k + 1, 0]], [(k: number) => [k + 1, n], (k: number) => [k, n]], [(k: number) => [0, k + 1], (k: number) => [0, k]], [(k: number) => [n, k], (k: number) => [n, k + 1]]] as ((k: number) => [number, number])[][])
      for (let q = 0; q < n; q++) {
        const p = put(...a!(q)), r = put(...b!(q)), pd = put(...a!(q), 60 * 4 ** k), rd = put(...b!(q), 60 * 4 ** k);
        index.push(p, r, pd, r, rd, pd);
      }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(at, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(index);
    g.computeVertexNormals();
    const map = new THREE.CanvasTexture(photo.canvas);
    map.colorSpace = THREE.SRGBColorSpace;
    map.anisotropy = 8;
    const m = new THREE.MeshStandardMaterial({ map, roughness: 1, metalness: 0, side: THREE.DoubleSide, envMapIntensity: 0.55 });
    if (!k) closer(m, renderer, cut);
    const mesh = new THREE.Mesh(g, m);
    mesh.receiveShadow = true;
    group.add(mesh);
  });

  const side = near.photo.canvas.width, pixels = near.photo.pen.getImageData(0, 0, side, side).data;
  const share = (x: number, z: number) => mercator(...plane.from(x, z));
  return {
    group,
    sea,
    whole: loaded.every((l) => !l.photo.lost),
    height(x, z) {
      const [s, t] = share(x, z), ring = loaded.find(({ box }) => s >= box[0] && s <= box[2] && t >= box[1] && t <= box[3]) ?? loaded[2]!;
      const [u0, v0, u1, v1] = ring.box;
      return surface(ring.corners, ring.ring.cells, (s - u0) / (u1 - u0), (t - v0) / (v1 - v0));
    },
    colour(x, z) {
      const [s, t] = share(x, z), [u0, v0, u1, v1] = near.box;
      const px = Math.max(0, Math.min(side - 1, Math.floor(((s - u0) / (u1 - u0)) * side))), py = Math.max(0, Math.min(side - 1, Math.floor(((t - v0) / (v1 - v0)) * side)));
      return [...pixels.subarray((py * side + px) * 4, (py * side + px) * 4 + 3)] as [number, number, number];
    },
  };
}

/** Close to, a pixel of the photograph is two paces wide. The soil's own grain is laid over it there, and the cut taken out. */
function closer(m: THREE.MeshStandardMaterial, renderer: THREE.WebGLRenderer, cut: Cut) {
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, grainUniforms(renderer), { uCut: { value: new THREE.Vector4(Math.cos(cut.turn), Math.sin(cut.turn), ...cut.half) } });
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying vec3 vAt;
uniform vec4 uCut;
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
if (abs(across_.x) < uCut.z && abs(across_.y) < uCut.w) discard;
#include <map_fragment>
float away = length(vViewPosition);
float fine = 1.0 - smoothstep(25.0, 170.0, away);
Grain soil = grainOf(uDirt, vAt.xz, 0.8, cloud(vAt.xz * 0.12));
float mottle = 0.72 + 0.56 * (0.6 * cloud(vAt.xz * 0.45) + 0.4 * cloud(vAt.xz * 1.9));
diffuseColor.rgb *= mix(1.0, mottle * (0.45 + 0.85 * soil.light), fine);`,
      )
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = normalize(normal + (viewMatrix * vec4(-soil.slope.x, 0.0, -soil.slope.y, 0.0)).xyz * 0.18 * fine);");
  };
}

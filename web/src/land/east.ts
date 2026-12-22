/**
 * `bun run east`: the ground under the opening scene's 300-mile line. It is the real country from the Chesapeake to
 * Long Island and west over the Appalachians, turned so that the ridges lie across the picture: heights from the USGS
 * 3D Elevation Program, rivers from Natural Earth. Writes media/land/east.bin.gz, which src/client/east.ts opens.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { EAST, type EastHead } from "../client/east";

const root = resolve(import.meta.dir, "../..");
const kept = join(process.env.TMPDIR || tmpdir(), "fpline-land/east");
mkdirSync(kept, { recursive: true });
async function get(name: string, url: string): Promise<Buffer> {
  const file = join(kept, name);
  if (!existsSync(file)) {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${name}: ${r.status}`);
    writeFileSync(file, new Uint8Array(await r.arrayBuffer()));
  }
  return readFileSync(file);
}

/** Albers' equal-area projection of the lower 48 states (EPSG 5070), in metres. */
const RAD = Math.PI / 180;
const [A, E2] = [6_378_137, 0.006_694_380_022_9];
const E = Math.sqrt(E2);
const q = (lat: number) => {
  const s = Math.sin(lat * RAD);
  return (1 - E2) * (s / (1 - E2 * s * s) - Math.log((1 - E * s) / (1 + E * s)) / (2 * E));
};
const m = (lat: number) => Math.cos(lat * RAD) / Math.sqrt(1 - E2 * Math.sin(lat * RAD) ** 2);
const n = (m(29.5) ** 2 - m(45.5) ** 2) / (q(45.5) - q(29.5));
const c = m(29.5) ** 2 + n * q(29.5);
const rho = (lat: number) => (A * Math.sqrt(c - n * q(lat))) / n;
const albers = (lon: number, lat: number): [number, number] => {
  const t = n * (lon + 96) * RAD;
  return [rho(lat) * Math.sin(t), rho(23) - rho(lat) * Math.cos(t)];
};

/* The picture's own axes: x runs north-east along the ridges, z south-east to the sea. */
const [lon, lat] = EAST.end.lonLat;
const end = albers(lon, lat);
const ahead = albers(lon + 0.1 / Math.cos(lat * RAD), lat + 0.1);
const long = Math.hypot(ahead[0] - end[0], ahead[1] - end[1]);
const [ux, uy] = [(ahead[0] - end[0]) / long, (ahead[1] - end[1]) / long];
const toMap = (x: number, z: number): [number, number] => {
  const [a, b] = [(x - EAST.end.at[0]) * EAST.unit, (z - EAST.end.at[1]) * EAST.unit];
  return [end[0] + ux * a + uy * b, end[1] + uy * a - ux * b];
};
const toScene = (px: number, py: number): [number, number] => {
  const [a, b] = [px - end[0], py - end[1]];
  return [EAST.end.at[0] + (ux * a + uy * b) / EAST.unit, EAST.end.at[1] + (uy * a - ux * b) / EAST.unit];
};

const { west, north, wide, deep, across, down } = EAST;
const ends = [[west, north], [west + wide, north], [west, north + deep], [west + wide, north + deep]].map(([x, z]) => toMap(x!, z!));
const CELL = 500; // metres
const [x0, x1] = [Math.min(...ends.map((p) => p[0])) - 3000, Math.max(...ends.map((p) => p[0])) + 3000];
const [y0, y1] = [Math.min(...ends.map((p) => p[1])) - 3000, Math.max(...ends.map((p) => p[1])) + 3000];
const [cols, rows] = [Math.ceil((x1 - x0) / CELL), Math.ceil((y1 - y0) / CELL)];
const raw = await get(
  `heights-${Math.round(x0)}-${Math.round(y0)}-${cols}x${rows}.bsq`,
  `https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?bbox=${[x0, y0, x0 + cols * CELL, y0 + rows * CELL].join(",")}&bboxSR=5070&imageSR=5070&size=${cols},${rows}&format=bsq&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image`,
);
const high = new Float32Array(raw.buffer.slice(raw.byteOffset, raw.byteOffset + cols * rows * 4));
if (high.length !== cols * rows) throw new Error(`heights: ${raw.length} bytes`);
// Off the coast, and past the border, the survey has nothing.
const known = (v: number) => v > -100 && v < 2500;

/** The mean of the survey over one step of the picture's grid, weighted toward its middle. */
const step = (wide / (across - 1)) * EAST.unit;
const reach = Math.ceil((step * 1.1) / CELL);
const bytes = new Uint8Array(across * down);
let [most, sea] = [0, 0];
for (let j = 0; j < down; j++)
  for (let i = 0; i < across; i++) {
    const [px, py] = toMap(west + (wide * i) / (across - 1), north + (deep * j) / (down - 1));
    const [ci, cj] = [(px - x0) / CELL - 0.5, rows - (py - y0) / CELL - 0.5];
    let [sum, weight] = [0, 0];
    for (let b = Math.floor(cj) - reach; b <= Math.ceil(cj) + reach; b++)
      for (let a = Math.floor(ci) - reach; a <= Math.ceil(ci) + reach; a++) {
        if (a < 0 || b < 0 || a >= cols || b >= rows) continue;
        const v = high[b * cols + a]!;
        if (!known(v)) continue;
        const w = Math.exp((-2.6 * ((a - ci) ** 2 + (b - cj) ** 2) * CELL * CELL) / (step * step));
        sum += Math.max(0, v) * w;
        weight += w;
      }
    const h = weight ? sum / weight : 0;
    most = Math.max(most, h);
    // Land never rounds down to the sea.
    const v = h < 0.6 ? 0 : Math.min(255, Math.max(1, Math.round(h / EAST.rise)));
    if (!v) sea++;
    bytes[j * across + i] = v;
  }

/* Rivers, as lines in the picture's own units. */
interface River {
  properties: { name?: string | null; scalerank?: number };
  geometry: { type: string; coordinates: number[][] | number[][][] } | null;
}
const NATURAL = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson";
const rivers: number[][] = [];
for (const name of ["ne_10m_rivers_lake_centerlines", "ne_10m_rivers_north_america"]) {
  const { features } = JSON.parse((await get(`${name}.geojson`, `${NATURAL}/${name}.geojson`)).toString("utf8")) as { features: River[] };
  for (const { geometry } of features) {
    if (!geometry) continue;
    const lines = (geometry.type === "LineString" ? [geometry.coordinates] : geometry.coordinates) as number[][][];
    for (const line of lines) {
      let run: number[] = [];
      const close = () => {
        if (run.length >= 6) rivers.push(run);
        run = [];
      };
      for (const [lon, lat] of line) {
        if (lon! < -86 || lon! > -68 || lat! < 34 || lat! > 47) {
          close();
          continue;
        }
        const [x, z] = toScene(...albers(lon!, lat!));
        if (x < west || x > west + wide || z < north || z > north + deep) {
          close();
          continue;
        }
        if (run.length && Math.hypot(x - run.at(-2)!, z - run.at(-1)!) < 0.06) continue;
        run.push(Math.round(x * 100) / 100, Math.round(z * 100) / 100);
      }
      close();
    }
  }
}

const head = new TextEncoder().encode(JSON.stringify({ rivers } satisfies EastHead));
// Each height as its difference from what the three before it lead to, which packs far smaller.
const file = new Uint8Array(4 + head.length + bytes.length);
new DataView(file.buffer).setUint32(0, head.length, true);
file.set(head, 4);
for (let j = 0; j < down; j++)
  for (let i = 0; i < across; i++) {
    const at = (a: number, b: number) => (a < 0 || b < 0 ? 0 : bytes[b * across + a]!);
    file[4 + head.length + j * across + i] = (at(i, j) - at(i - 1, j) - at(i, j - 1) + at(i - 1, j - 1)) & 255;
  }
const zipped = Bun.gzipSync(file, { level: 9 });
await Bun.write(join(root, "media/land/east.bin.gz"), zipped);
console.log(`east: ${across} by ${down}, highest ${Math.round(most)} m, ${Math.round((sea / bytes.length) * 100)}% sea, ${rivers.length} rivers, ${Math.round(zipped.length / 1024)} KB`);

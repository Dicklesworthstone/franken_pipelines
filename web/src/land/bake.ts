/**
 * `bun run land`: fetches the real country the site's scenes stand in and writes it to media/land/, which is committed
 * so that a site build fetches nothing.
 *
 * It is a square 9,216 m a side round Jersey Shore, Pennsylvania, where Pine Creek meets the West Branch of the
 * Susquehanna. Everything comes from public federal data:
 *   heights    USGS 3D Elevation Program
 *   cover      USDA Cropland Data Layer 2025, with its fields; National Land Cover Database 2021 out to the horizon
 *   roads      Census Bureau TIGER, with the railroads
 *   rivers     USGS National Hydrography Dataset
 *   buildings  USA Structures (Oak Ridge National Laboratory and FEMA): outline, height and kind only
 *
 * The page's axes: x east and z south in metres from the middle of the square, y up from 160 m above the sea.
 */
import { existsSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fields } from "./fields";
import { SITES, SQUARE, WIDE, type LandHead } from "./land";

const { west, south, side } = SQUARE;
const [east, north] = [west + side, south + side];
const middle = { x: west + side / 2, y: south + side / 2 };
const cache = join(process.env.TMPDIR || tmpdir(), "fpline-land");
const out = join(resolve(import.meta.dir, "../.."), "media/land");
mkdirSync(cache, { recursive: true });
mkdirSync(out, { recursive: true });

async function get(name: string, url: string, body?: Record<string, string>): Promise<ArrayBuffer> {
  const file = join(cache, name);
  if (!existsSync(file)) {
    const ask = () => fetch(url, body ? { method: "POST", body: new URLSearchParams(body) } : undefined);
    let r = await ask();
    // The public servers drop a request now and then.
    for (let again = 0; !r.ok && again < 4; again++) {
      await Bun.sleep(2000 * (again + 1));
      r = await ask();
    }
    if (!r.ok) throw new Error(`${name}: ${r.status} from ${new URL(url).host}`);
    await Bun.write(file, await r.arrayBuffer());
    console.log("fetched", name);
  }
  return Bun.file(file).arrayBuffer();
}

/* ---------- Heights ---------- */

const DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage";
async function heights(name: string, box: [number, number, number, number], count: number): Promise<Float32Array> {
  // The service samples the middle of each pixel; the page wants posts on the edges, so the box grows by half a step.
  const step = (box[2] - box[0]) / (count - 1);
  const grown = [box[0] - step / 2, box[1] - step / 2, box[2] + step / 2, box[3] + step / 2].join(",");
  const raw = await get(`${name}.bsq`, `${DEM}?bbox=${grown}&bboxSR=26918&imageSR=26918&size=${count},${count}&format=bsq&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image`);
  const h = new Float32Array(raw.slice(0, count * count * 4));
  if (h.length !== count * count || h.some((v) => !(v > -50 && v < 1500))) throw new Error(`${name}: not heights`);
  return h;
}
/** Heights as whole steps of `unit` metres, each stored as its difference from what the two before it lead to. */
function packed(h: Float32Array, count: number, unit: number): Uint8Array {
  const v = Int32Array.from(h, (x) => Math.round((x - SQUARE.level) / unit));
  const d = new Int16Array(v.length);
  for (let j = 0; j < count; j++)
    for (let i = 0; i < count; i++) {
      const at = (y: number, x: number) => (x < 0 || y < 0 ? 0 : v[y * count + x]!);
      const guess = i && j ? at(j, i - 1) + at(j - 1, i) - at(j - 1, i - 1) : i ? at(j, i - 1) : at(j - 1, i);
      d[j * count + i] = v[j * count + i]! - guess;
    }
  // Low bytes then high bytes: gzip likes them apart.
  const bytes = new Uint8Array(d.length * 2);
  d.forEach((x, i) => ([bytes[i], bytes[d.length + i]] = [x & 255, (x >> 8) & 255]));
  return bytes;
}

/* ---------- Cover ---------- */

/** The national legend's colours, and what the page makes of each. */
const LEGEND: Record<string, number> = {
  "71,107,160": 1, // open water
  "221,201,201": 2, // developed: open space, low, medium, high
  "216,147,130": 3,
  "237,0,0": 4,
  "170,0,0": 5,
  "178,173,163": 6, // bare
  "104,170,99": 7, // deciduous, evergreen, mixed forest
  "28,99,48": 8,
  "181,201,142": 9,
  "204,186,124": 10, // shrub
  "226,226,193": 11, // grass
  "219,216,61": 12, // pasture
  "170,112,40": 13, // crops
  "186,216,234": 14, // wooded and open wetland
  "112,163,186": 15,
};
async function cover(name: string, box: [number, number, number, number], count: number): Promise<Uint8Array> {
  const layer = "NLCD_2021_Land_Cover_L48";
  const png = new Uint8Array(await get(`${name}.png`, `https://www.mrlc.gov/geoserver/mrlc_display/${layer}/wms?service=WMS&version=1.1.1&request=GetMap&layers=${layer}&styles=&bbox=${box.join()}&srs=EPSG:26918&width=${count}&height=${count}&format=image/png`));
  // The map comes as a PNG with a palette, a byte a pixel: read just that much of the format.
  const view = new DataView(png.buffer);
  const parts: Uint8Array[] = [];
  let palette = new Uint8Array();
  for (let at = 8; at < png.length; ) {
    const [size, kind] = [view.getUint32(at), String.fromCharCode(...png.subarray(at + 4, at + 8))];
    const body = png.subarray(at + 8, at + 8 + size);
    if (kind === "IHDR" && (body[8] !== 8 || body[9] !== 3 || body[12] !== 0)) throw new Error("cover: not a plain palette picture");
    if (kind === "PLTE") palette = body.slice();
    if (kind === "IDAT") parts.push(body);
    at += size + 12;
  }
  const rows = Bun.inflateSync(Buffer.concat(parts).subarray(2));
  const kinds = new Uint8Array(count * count);
  const line = new Uint8Array(count);
  for (let j = 0; j < count; j++) {
    const o = j * (count + 1);
    const before = line.slice();
    for (let i = 0; i < count; i++) {
      const [left, up, corner] = [i ? line[i - 1]! : 0, before[i]!, i ? before[i - 1]! : 0];
      const p = left + up - corner;
      const [a, b, c] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - corner)];
      const guess = [0, left, up, (left + up) >> 1, a <= b && a <= c ? left : b <= c ? up : corner][rows[o]!]!;
      line[i] = rows[o + 1 + i]! + guess;
      const k = LEGEND[palette.subarray(line[i]! * 3, line[i]! * 3 + 3).join()];
      if (k === undefined) throw new Error(`cover: an unknown colour, ${palette.subarray(line[i]! * 3, line[i]! * 3 + 3).join()}`);
      kinds[j * count + i] = k;
    }
  }
  return kinds;
}

/** The Cropland Data Layer's own class numbers for a year, on the page's nine-metre cells. */
async function crops(year: number): Promise<Uint8Array> {
  const count = 1024;
  const time = Date.UTC(year, 0, 1);
  const box = [west, south, east, north].join(",");
  const raw = await get(`crops-${year}.bsq`, `https://pdi.scinet.usda.gov/image/rest/services/CDL_WM/ImageServer/exportImage?bbox=${box}&bboxSR=26918&imageSR=26918&size=${count},${count}&format=bsq&pixelType=U8&interpolation=RSP_NearestNeighbor&time=${time}&f=image`);
  // The classes, a byte each, and after them a bit for each cell that has one.
  if (raw.byteLength < count * count) throw new Error(`crops ${year}: ${raw.byteLength} bytes`);
  return new Uint8Array(raw, 0, count * count);
}

/* ---------- Lines and outlines ---------- */

type Ring = [number, number][];
interface Feature {
  properties: Record<string, string | number | null>;
  geometry: { type: string; coordinates: unknown } | null;
}
async function features(name: string, url: string, fields: string, where = "1=1"): Promise<Feature[]> {
  const all: Feature[] = [];
  for (let page = 0; ; page++) {
    const raw = await get(`${name}-${page}.json`, `${url}/query`, {
      where,
      geometry: [west, south, east, north].join(","),
      geometryType: "esriGeometryEnvelope",
      inSR: "26918",
      outSR: "26918",
      spatialRel: "esriSpatialRelIntersects",
      outFields: fields,
      returnGeometry: "true",
      geometryPrecision: "1",
      resultOffset: String(page * 1000),
      resultRecordCount: "1000",
      f: "geojson",
    });
    const got = JSON.parse(new TextDecoder().decode(raw)) as { features?: Feature[]; error?: { message: string } };
    if (!got.features) throw new Error(`${name}: ${got.error?.message ?? "no features"}`);
    all.push(...got.features);
    if (got.features.length < 1000) return all;
  }
}
const local = ([x, y]: [number, number]): [number, number] => [x - middle.x, middle.y - y];
const lines = (f: Feature): Ring[] => (!f.geometry ? [] : f.geometry.type === "LineString" ? [f.geometry.coordinates as Ring] : f.geometry.type === "MultiLineString" ? (f.geometry.coordinates as Ring[]) : []);
const rings = (f: Feature): Ring[] => (!f.geometry ? [] : f.geometry.type === "Polygon" ? [(f.geometry.coordinates as Ring[])[0]!] : f.geometry.type === "MultiPolygon" ? (f.geometry.coordinates as Ring[][]).map((p) => p[0]!) : []);
/** Leaves out points that lie within `off` metres of the line without them (Douglas and Peucker). */
function thin(line: Ring, off: number): Ring {
  if (line.length < 3) return line;
  const [a, b] = [line[0]!, line[line.length - 1]!];
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
  let [far, at] = [0, 0];
  for (let i = 1; i < line.length - 1; i++) {
    const p = line[i]!;
    const d = l < 0.01 ? Math.hypot(p[0] - a[0], p[1] - a[1]) : Math.abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / l;
    if (d > far) [far, at] = [d, i];
  }
  return far <= off ? [a, b] : [...thin(line.slice(0, at + 1), off).slice(0, -1), ...thin(line.slice(at), off)];
}
/** The part of an outline inside the wider square: rivers run on for a hundred kilometres past it (Sutherland and Hodgman). */
function inside(ring: Ring): Ring {
  const half = WIDE / 2 - 200;
  for (const [axis, sign] of [[0, 1], [0, -1], [1, 1], [1, -1]] as const) {
    const next: Ring = [];
    ring.forEach((p, i) => {
      const q = ring[(i + 1) % ring.length]!;
      const [a, b] = [half - sign * p[axis], half - sign * q[axis]];
      if (a >= 0) next.push(p);
      if (a >= 0 !== b >= 0) next.push([p[0] + ((q[0] - p[0]) * a) / (a - b), p[1] + ((q[1] - p[1]) * a) / (a - b)]);
    });
    ring = next;
    if (!ring.length) return ring;
  }
  return ring;
}
const TIGER = "https://tigerweb.geo.census.gov/arcgis/rest/services/TIGERweb/Transportation/MapServer";
const NHD = "https://hydro.nationalmap.gov/arcgis/rest/services/nhd/MapServer";
const BUILDINGS = "https://services2.arcgis.com/FiaPA4ga0iQKduv3/arcgis/rest/services/USA_Structures_View/FeatureServer/0";

/* ---------- Together ---------- */

const wider: [number, number, number, number] = [middle.x - WIDE / 2, middle.y - WIDE / 2, middle.x + WIDE / 2, middle.y + WIDE / 2];
const [far, wide, sown, wideKinds, main, streets, state, rails, banks, ponds, creeks, homes, ...near] = await Promise.all([
  heights("far", [west, south, east, north], 513),
  heights("horizon-513", wider, 513),
  Promise.all([crops(2025), crops(2024)]),
  cover("cover-wide", wider, 1024),
  features("roads-main", `${TIGER}/3`, "MTFCC"),
  features("roads-local", `${TIGER}/8`, "MTFCC"),
  // The third layer has the federal highways only; the state's own routes are in this one, with those again.
  features("roads-state", `${TIGER}/6`, "MTFCC,NAME,RTTYP"),
  features("rails", `${TIGER}/9`, "MTFCC"),
  features("rivers", `${NHD}/9`, "FTYPE"),
  features("ponds", `${NHD}/12`, "FTYPE"),
  features("creeks", `${NHD}/6`, "FTYPE"),
  features("buildings", BUILDINGS, "OCC_CLS,HEIGHT,SQMETERS"),
  ...Object.entries(SITES).map(([name, { at }]) => heights(`near-${name}-${at.join("_")}`, [middle.x + at[0] - 512, middle.y - at[1] - 512, middle.x + at[0] + 512, middle.y - at[1] + 512], 513)),
]);

const tenth = (n: number) => Math.round(n * 10);
/** Points as tenths of a metre, each after the first as a step from the last. */
const flat = (r: Ring): number[] => r.flatMap((p, i) => (i ? [tenth(p[0]) - tenth(r[i - 1]![0]), tenth(p[1]) - tenth(r[i - 1]![1])] : [tenth(p[0]), tenth(p[1])]));
const WIDTHS: Record<string, number> = { S1100: 22, S1200: 11, S1400: 6.4, S1500: 3.2, S1630: 6, S1640: 7, S1730: 4, S1740: 4 };
const ways = (all: Feature[]) => all.flatMap((f) => lines(f).map((l) => ({ width: WIDTHS[String(f.properties.MTFCC)] ?? 5, line: thin(l.map(local), 0.6) })));
const taken = ways([...main, ...streets]);
const long = (l: Ring) => l.reduce((s, q, i) => (i ? s + Math.hypot(q[0] - l[i - 1]![0], q[1] - l[i - 1]![1]) : 0), 0);
/** A road is listed once for each of its names, whole or in part. One that lies along another adds nothing. */
const along = (l: Ring, other: Ring) => {
  const near = ([x, z]: Ring[number]) => other.some(([ax, az], i) => {
    const q = other[i + 1];
    if (!q) return false;
    const n = (q[0] - ax) ** 2 + (q[1] - az) ** 2 || 1;
    const s = Math.max(0, Math.min(1, ((x - ax) * (q[0] - ax) + (z - az) * (q[1] - az)) / n));
    return Math.hypot(ax + s * (q[0] - ax) - x, az + s * (q[1] - az) - z) < 1.5;
  });
  return l.filter(near).length > 0.9 * l.length;
};
for (const one of ways(state).sort((p, q) => long(q.line) - long(p.line))) if (!taken.some((r) => along(one.line, r.line))) taken.push({ ...one, width: 9 });
// Those from the state come last: the town's measured street widths go by a road's number.
const roads = taken.map(({ width, line }) => ({ width, line: flat(line) }));
const KIND: Record<string, number> = { Residential: 0, Commercial: 1, Industrial: 2, Agriculture: 3, Education: 4, Government: 4, Assembly: 5 };
const buildings = homes.flatMap((f) => {
  const area = Number(f.properties.SQMETERS ?? 0);
  if (area < 18) return [];
  return rings(f).map((r) => {
    const line = thin(r.map(local), 0.5);
    line.pop();
    return { kind: KIND[String(f.properties.OCC_CLS)] ?? 6, tall: Math.round(Number(f.properties.HEIGHT ?? 0) * 10) / 10, line: flat(line) };
  });
}).filter((b) => b.line.length >= 6);

const head: LandHead = {
  roads,
  rails: rails.flatMap((f) => lines(f).map((l) => flat(thin(l.map(local), 0.8)))),
  water: [...banks, ...ponds].flatMap((f) => rings(f).map((r) => inside(r.map(local))).filter((r) => r.length > 2).map((r) => flat(thin(r, 1.5)))),
  creeks: creeks.flatMap((f) => lines(f).map((l) => flat(thin(l.map(local), 1.5)))),
  buildings,
};
async function write(name: string, bytes: Uint8Array | string) {
  const small = Bun.gzipSync(typeof bytes === "string" ? new TextEncoder().encode(bytes) : (bytes as Uint8Array<ArrayBuffer>), { level: 9 });
  await Bun.write(join(out, name), small);
  console.log(`${name}: ${(small.length / 1024).toFixed(0)} KB`);
}
// Two classes a byte.
const pairs = (k: Uint8Array) => Uint8Array.from({ length: k.length / 2 }, (_, i) => k[i * 2]! | (k[i * 2 + 1]! << 4));
await write("map.json.gz", JSON.stringify(head));
const grown = fields(sown[0], sown[1], 1024);
await write("cover.bin.gz", pairs(grown.cover));
await write("fields.bin.gz", grown.fields);
console.log(`${grown.count} fields`);
await write("wide.bin.gz", pairs(wideKinds));
await write("far.bin.gz", packed(far, 513, 0.1));
await write("horizon.bin.gz", packed(wide, 513, 0.5));
for (const [i, name] of Object.keys(SITES).entries()) await write(`near-${name}.bin.gz`, packed(near[i]!, 513, 0.02));
console.log(`${roads.length} roads, ${head.rails.length} rails, ${head.water.length} waters, ${head.creeks.length} creeks, ${buildings.length} buildings`);

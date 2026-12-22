/**
 * `bun run town`: reads the laser survey of Jersey Shore (USGS 3D Elevation Program, flown in 2017) and writes every roof,
 * chimney, tree, parked car and bridge in two kilometres square to media/land/town.json.gz, which is committed so that a site
 * build fetches nothing. What each building is for comes from USA Structures, through media/land/map.json.gz: run `bun run land` first.
 *
 * How brightly the ground sends the laser back tells asphalt, which is dark, from grass, which is bright. That gives every
 * street's width and, in media/land/paving.webp, a half-metre picture of the paving round the town's place.
 */
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { createLazPerf } from "laz-perf";
import sharp from "sharp";
import { Land, PAVING, ROOFS, SITES, SQUARE, TOWN, type TownFile } from "./land";
import { buildings, cars, chimneys, real, trees, type Box, type Returns } from "./roofs";

const EPT = "https://s3-us-west-2.amazonaws.com/usgs-lidar-public/USGS_LPC_PA_South_Central_B2_2017_LAS_2019";
const cache = join(process.env.TMPDIR || tmpdir(), "fpline-land/laser");
const media = join(resolve(import.meta.dir, "../.."), "media/land");
mkdirSync(cache, { recursive: true });
const box: Box = [TOWN.at[0] - TOWN.half, TOWN.at[1] - TOWN.half, TOWN.at[0] + TOWN.half, TOWN.at[1] + TOWN.half];

/* ---------- From the survey's Web Mercator to the page ---------- */

const middle = { x: SQUARE.west + SQUARE.side / 2, y: SQUARE.south + SQUARE.side / 2 };
// GRS80, with Krüger's series for the transverse Mercator to the third order: good to a millimetre here.
const [a, f] = [6378137, 1 / 298.257222101];
const n = f / (2 - f);
const A = (a / (1 + n)) * (1 + n ** 2 / 4 + n ** 4 / 64);
const series = [n / 2 - (2 / 3) * n ** 2 + (5 / 16) * n ** 3, (13 / 48) * n ** 2 - (3 / 5) * n ** 3, (61 / 240) * n ** 3];
const e = Math.sqrt(f * (2 - f));
function toPage(mx: number, my: number): [number, number] {
  const [lon, lat] = [mx / a + (75 * Math.PI) / 180, Math.atan(Math.sinh(my / a))];
  const t = Math.sinh(Math.atanh(Math.sin(lat)) - e * Math.atanh(e * Math.sin(lat)));
  const [xi, eta] = [Math.atan2(t, Math.cos(lon)), Math.atanh(Math.sin(lon) / Math.hypot(1, t))];
  let [E, N] = [eta, xi];
  series.forEach((k, i) => {
    const j = 2 * (i + 1);
    E += k * Math.cos(j * xi) * Math.sinh(j * eta);
    N += k * Math.sin(j * xi) * Math.cosh(j * eta);
  });
  return [500_000 + 0.9996 * A * E - middle.x, middle.y - 0.9996 * A * N];
}
function toMercator(x: number, z: number): [number, number] {
  let [mx, my] = [-8_601_000, 5_042_000];
  for (let i = 0; i < 20; i++) {
    const [px, pz] = toPage(mx, my);
    mx += (x - px) * 1.33;
    my -= (z - pz) * 1.33;
  }
  return [mx, my];
}

/* ---------- The survey's tiles ---------- */

async function get(name: string): Promise<Uint8Array<ArrayBuffer>> {
  const file = join(cache, name.replaceAll("/", "_"));
  if (!existsSync(file)) {
    let r = await fetch(`${EPT}/${name}`);
    for (let again = 0; !r.ok && again < 4; again++) {
      await Bun.sleep(1500 * (again + 1));
      r = await fetch(`${EPT}/${name}`);
    }
    if (!r.ok) throw new Error(`${name}: ${r.status}`);
    await Bun.write(file, await r.arrayBuffer());
  }
  return new Uint8Array(await Bun.file(file).arrayBuffer());
}
const json = async (name: string) => JSON.parse(new TextDecoder().decode(await get(name)));
const survey: { bounds: number[]; span: number } = await json("ept.json");
const corners = [[0, 1], [2, 1], [2, 3], [0, 3]].map(([i, j]) => toMercator(box[i!]!, box[j!]!));
const [x0, y0, x1, y1] = [Math.min(...corners.map((c) => c[0])), Math.min(...corners.map((c) => c[1])), Math.max(...corners.map((c) => c[0])), Math.max(...corners.map((c) => c[1]))];
const across = survey.bounds[3]! - survey.bounds[0]!;
const names: string[] = [];
async function walk(d: number, x: number, y: number, z: number, known: Record<string, number>): Promise<void> {
  const key = `${d}-${x}-${y}-${z}`;
  const w = across / 2 ** d;
  const [ax, ay] = [survey.bounds[0]! + x * w, survey.bounds[1]! + y * w];
  if (known[key] === undefined || ax > x1 || ax + w < x0 || ay > y1 || ay + w < y0) return;
  if (known[key] === -1) known = await json(`ept-hierarchy/${key}.json`);
  if (known[key]! > 0) names.push(key);
  if (w / survey.span <= 1.2) return;
  await Promise.all([0, 1, 2, 3, 4, 5, 6, 7].map((i) => walk(d + 1, 2 * x + (i & 1), 2 * y + ((i >> 1) & 1), 2 * z + (i >> 2), known)));
}
await walk(0, 0, 0, 0, await json("ept-hierarchy/0-0-0-0.json"));

const room = 24_000_000;
const seen: Returns = { x: new Float32Array(room), y: new Float32Array(room), z: new Float32Array(room), nth: new Uint8Array(room), of: new Uint8Array(room) };
let count = 0;
let every = 0;
const G = 2;
const gn = Math.ceil((2 * TOWN.half) / G) + 1;
const [sum, many] = [new Float64Array(gn * gn), new Uint32Array(gn * gn)];
/** How brightly the ground reflects, over single returns only: a leaf overhead takes some of the light. */
const pn = PAVING.count;
const [glow, lit] = [new Float64Array(pn * pn), new Uint16Array(pn * pn)];
const [px, pz] = [SITES.town.at[0] - (pn * PAVING.step) / 2, SITES.town.at[1] - (pn * PAVING.step) / 2];
const spans: [number, number, number][] = [];
const lib = dirname(Bun.resolveSync("laz-perf", import.meta.dir));
const laz = await createLazPerf({ locateFile: (p: string) => join(lib, p) });
function read(bytes: Uint8Array) {
  const v = new DataView(bytes.buffer);
  const [scale, offset] = [[131, 139, 147], [155, 163, 171]].map((l) => l.map((o) => v.getFloat64(o, true))) as [number[], number[]];
  const zip = new laz.LASZip();
  const at = laz._malloc(bytes.length);
  laz.HEAPU8.set(bytes, at);
  zip.open(at, bytes.length);
  const [total, long, format] = [zip.getCount(), zip.getPointLength(), zip.getPointFormat()];
  const p = laz._malloc(long);
  for (let i = 0; i < total; i++) {
    zip.getPoint(p);
    const d = new DataView(laz.HEAPU8.buffer, p, long);
    const [mx, my, h] = [0, 1, 2].map((k) => d.getInt32(4 * k, true) * scale[k]! + offset[k]!) as [number, number, number];
    const [x, z] = toPage(mx, my);
    if (x <= box[0] || x >= box[2] || z <= box[1] || z >= box[3]) continue;
    every++;
    const bits = d.getUint8(14);
    const kind = format >= 6 ? d.getUint8(16) : d.getUint8(15) & 31;
    if (kind === 2) {
      const cell = Math.floor((z - box[1]) / G) * gn + Math.floor((x - box[0]) / G);
      sum[cell]! += h - SQUARE.level;
      many[cell]!++;
      const [i, j] = [Math.floor((x - px) / PAVING.step), Math.floor((z - pz) / PAVING.step)];
      if (i >= 0 && j >= 0 && i < pn && j < pn && (format >= 6 ? bits >> 4 : (bits >> 3) & 7) === 1) {
        glow[j * pn + i]! += d.getUint16(12, true);
        lit[j * pn + i]!++;
      }
    } else if (kind === 17) {
      spans.push([x, h - SQUARE.level, z]);
    } else if (kind === 1) {
      seen.x[count] = x;
      seen.y[count] = h - SQUARE.level;
      seen.z[count] = z;
      seen.nth[count] = format >= 6 ? bits & 15 : bits & 7;
      seen.of[count++] = format >= 6 ? bits >> 4 : (bits >> 3) & 7;
    }
  }
  laz._free(p);
  laz._free(at);
  zip.delete();
}
for (let i = 0; i < names.length; i += 16) for (const tile of await Promise.all(names.slice(i, i + 16).map((k) => get(`ept-data/${k}.laz`)))) read(tile);
const all = Object.fromEntries(Object.entries(seen).map(([k, v]) => [k, v.subarray(0, count)])) as unknown as Returns;
console.log(`${names.length} tiles, ${(every / 1e6).toFixed(1)} million returns, ${(every / (2 * TOWN.half) ** 2).toFixed(1)} to the square metre`);

/* ---------- The ground, with what hides it filled from around ---------- */

let low = Float32Array.from(sum, (s, i) => (many[i] ? s / many[i]! : NaN));
while (low.some(Number.isNaN)) {
  const was = low;
  low = was.slice();
  for (let j = 0; j < gn; j++)
    for (let i = 0; i < gn; i++) {
      if (!Number.isNaN(was[j * gn + i]!)) continue;
      let [s, m] = [0, 0];
      for (const [p, q] of [[-1, 0], [1, 0], [0, -1], [0, 1]] as const) {
        const near = i + p < 0 || i + p >= gn || j + q < 0 || j + q >= gn ? NaN : was[(j + q) * gn + i + p]!;
        if (!Number.isNaN(near)) (s += near), m++;
      }
      if (m) low[j * gn + i] = s / m;
    }
}
const ground = (x: number, z: number) => {
  const [u, v] = [Math.min(gn - 1.001, Math.max(0, (x - box[0]) / G - 0.5)), Math.min(gn - 1.001, Math.max(0, (z - box[1]) / G - 0.5))];
  const [i, j] = [Math.floor(u), Math.floor(v)];
  const [p, q] = [u - i, v - j];
  return (low[j * gn + i]! * (1 - p) + low[j * gn + i + 1]! * p) * (1 - q) + (low[(j + 1) * gn + i]! * (1 - p) + low[(j + 1) * gn + i + 1]! * p) * q;
};

/* ---------- Paving, and how wide the streets are ---------- */

// Each half metre takes the mean of its neighbourhood; what a car or a roof hid is filled from around it.
const round = (i: number, j: number, each: (k: number) => void) => {
  for (let q = Math.max(0, j - 1); q <= Math.min(pn - 1, j + 1); q++) for (let p = Math.max(0, i - 1); p <= Math.min(pn - 1, i + 1); p++) each(q * pn + p);
};
let paved = new Float32Array(pn * pn);
for (let j = 0; j < pn; j++)
  for (let i = 0; i < pn; i++) {
    let [s, m] = [0, 0];
    round(i, j, (k) => ((s += glow[k]!), (m += lit[k]!)));
    paved[j * pn + i] = m ? s / m / PAVING.white : NaN;
  }
while (paved.some(Number.isNaN)) {
  const was = paved;
  paved = was.slice();
  for (let j = 0; j < pn; j++)
    for (let i = 0; i < pn; i++) {
      if (!Number.isNaN(was[j * pn + i]!)) continue;
      let [s, m] = [0, 0];
      round(i, j, (k) => Number.isNaN(was[k]!) || ((s += was[k]!), m++));
      if (m) paved[j * pn + i] = s / m;
    }
}
// Under trees the leaves dim some pulses and not others, which looks like paving in specks. Paving is dark all over, so only
// what lies within a step of a solidly dark patch counts.
const solid = new Uint8Array(pn * pn);
for (let j = 0; j < pn; j++)
  for (let i = 0; i < pn; i++) {
    let whole = 1;
    round(i, j, (k) => paved[k]! < PAVING.edge || (whole = 0));
    solid[j * pn + i] = whole;
  }
const patch = solid.slice();
for (let j = 0; j < pn; j++) for (let i = 0; i < pn; i++) if (patch[j * pn + i]) round(i, j, (k) => patch[k] || (solid[j * pn + i] = 0));
paved = paved.map((v, k) => {
  if (v >= PAVING.edge + 0.07) return v;
  const [i, j] = [k % pn, Math.floor(k / pn)];
  for (let q = Math.max(0, j - 3); q <= Math.min(pn - 1, j + 3); q++) for (let p = Math.max(0, i - 3); p <= Math.min(pn - 1, i + 3); p++) if (solid[q * pn + p]) return v;
  return 1;
});
const land = await Land.open(async (name) => new Uint8Array(gunzipSync(readFileSync(join(media, `${name}.gz`)))));
const shine = (x: number, z: number) => {
  const [i, j] = [Math.floor((x - px) / PAVING.step), Math.floor((z - pz) / PAVING.step)];
  return i >= 0 && j >= 0 && i < pn && j < pn ? paved[j * pn + i]! : NaN;
};
/** A street's width: the middle of the dark band's widths wherever it is bright on both sides, away from corners and lots. */
const wides = land.roads.map(({ line }) => {
  const found: number[] = [];
  for (let k = 0; k + 3 < line.length; k += 2) {
    const [ax, az, bx, bz] = [line[k]!, line[k + 1]!, line[k + 2]!, line[k + 3]!];
    const l = Math.hypot(bx - ax, bz - az);
    for (let s = 1; s < l; s += 2) {
      const at = (off: number) => shine(ax + ((bx - ax) * s - (bz - az) * off) / l, az + ((bz - az) * s + (bx - ax) * off) / l) < PAVING.edge;
      if (!at(0) && !at(1) && !at(-1)) continue;
      let [left, right] = [-1, 1];
      while (left > -11 && at(left)) left -= 0.25;
      while (right < 11 && at(right)) right += 0.25;
      if (left > -11 && right < 11 && right - left > 3) found.push(right - left);
    }
  }
  return found.length > 8 ? found.sort((p, q) => p - q)[found.length >> 1]! : 0;
});

/* ---------- Bridges ---------- */

const decks: { x: number; z: number; turn: number; long: number; wide: number; y: number; climb: number }[] = [];
const loose = new Map<string, [number, number, number][]>();
for (const p of spans) {
  const key = `${Math.floor(p[0] / 3)}/${Math.floor(p[2] / 3)}`;
  loose.set(key, [...(loose.get(key) ?? []), p]);
}
while (loose.size) {
  const deck: [number, number, number][] = [];
  const next = [[...loose.keys()][0]!];
  while (next.length) {
    const key = next.pop()!;
    const here = loose.get(key);
    if (!here) continue;
    loose.delete(key);
    deck.push(...here);
    const [i, j] = key.split("/").map(Number) as [number, number];
    for (let p = -1; p <= 1; p++) for (let q = -1; q <= 1; q++) next.push(`${i + p}/${j + q}`);
  }
  if (deck.length < 300) continue;
  const mean = (f: (p: [number, number, number]) => number) => deck.reduce((s, p) => s + f(p), 0) / deck.length;
  const [x, z] = [mean((p) => p[0]), mean((p) => p[2])];
  const turn = Math.atan2(2 * mean((p) => (p[0] - x) * (p[2] - z)), mean((p) => (p[0] - x) ** 2 - (p[2] - z) ** 2)) / 2;
  const own = deck.map((p) => [(p[0] - x) * Math.cos(turn) + (p[2] - z) * Math.sin(turn), (p[2] - z) * Math.cos(turn) - (p[0] - x) * Math.sin(turn), p[1]] as const);
  const spread = (k: 0 | 1) => {
    const v = own.map((p) => p[k]).sort((p, q) => p - q);
    return [v[Math.floor(v.length * 0.01)]!, v[Math.floor(v.length * 0.99)]!] as const;
  };
  const [[a0, a1], [b0, b1]] = [spread(0), spread(1)];
  // The roadway between the parapets, as a straight grade from end to end.
  const way = own.filter((p) => Math.abs(p[1] - (b0 + b1) / 2) < 3.2);
  const [ma, my] = [way.reduce((s, p) => s + p[0], 0) / way.length, way.reduce((s, p) => s + p[2], 0) / way.length];
  const climb = way.reduce((s, p) => s + (p[0] - ma) * (p[2] - my), 0) / way.reduce((s, p) => s + (p[0] - ma) ** 2, 0);
  const [mu, mv] = [(a0 + a1) / 2, (b0 + b1) / 2];
  decks.push({ x: x + mu * Math.cos(turn) - mv * Math.sin(turn), z: z + mu * Math.sin(turn) + mv * Math.cos(turn), turn, long: (a1 - a0) / 2, wide: (b1 - b0) / 2, y: my + climb * (mu - ma), climb });
}

/* ---------- Roofs, chimneys and trees ---------- */

const blocks = real(buildings(all, box, ground));
const pots = chimneys(all, blocks, box);
const cell = (x: number, z: number) => Math.floor((z - box[1]) * 2) * 8192 + Math.floor((x - box[0]) * 2);
const under = new Set<number>();
for (const b of blocks) {
  const [c, s] = [Math.cos(b.turn), Math.sin(b.turn)];
  for (let u = -b.long - 0.8; u <= b.long + 0.8; u += 0.3) for (let v = -b.wide - 0.8; v <= b.wide + 0.8; v += 0.3) under.add(cell(b.x + u * c - v * s, b.z + u * s + v * c));
}
const wood = trees(all, box, ground, (x, z) => under.has(cell(x, z)));
const parked = cars(all, box, ground, (x, z) => under.has(cell(x, z)));

// What each building is for: the use of the nearest outline in the national file, if one is close.
const uses = land.buildings.map(({ kind, line }) => {
  let [x, z] = [0, 0];
  for (let i = 0; i < line.length; i += 2) (x += line[i]! / (line.length / 2)), (z += line[i + 1]! / (line.length / 2));
  let reach = 0;
  for (let i = 0; i < line.length; i += 2) reach = Math.max(reach, Math.hypot(line[i]! - x, line[i + 1]! - z));
  return { kind, x, z, reach };
});
const use = (x: number, z: number) => {
  let [best, kind] = [1, 6];
  for (const u of uses) {
    const d = Math.hypot(u.x - x, u.z - z) / (u.reach + 5);
    if (d < best) [best, kind] = [d, u.kind];
  }
  return kind;
};
const cm = (v: number) => Math.round(v * 100);
const dm = (v: number) => Math.round(v * 10);
const file: TownFile = {
  blocks: blocks.flatMap((b) => [cm(b.x), cm(b.z), cm(b.long), cm(b.wide), Math.round(b.turn * 1000), ROOFS.indexOf(b.roof), cm(b.base), cm(b.eave), cm(b.rise), b.house, use(b.x, b.z)]),
  chimneys: pots.flatMap((p) => [cm(p.x), cm(p.z), cm(p.top)]),
  cars: parked.flatMap((c) => [cm(c.x), cm(c.z), Math.round(c.turn * 1000), cm(c.long), cm(c.tall)]),
  trees: wood.flatMap((t) => [dm(t.x), dm(t.z), dm(t.tall), dm(t.crown)]),
  streets: wides.map(dm),
  decks: decks.flatMap((d) => [cm(d.x), cm(d.z), Math.round(d.turn * 1000), cm(d.long), cm(d.wide), cm(d.y), Math.round(d.climb * 1e4)]),
};
const small = Bun.gzipSync(new TextEncoder().encode(JSON.stringify(file)), { level: 9 });
await Bun.write(join(media, "town.json.gz"), small);
// Ground brighter than paving is all drawn alike, since only paving is read from it.
const picture = await sharp(Uint8Array.from(paved, (v) => Math.round(Math.min(v, PAVING.edge + 0.07) * 255)), { raw: { width: pn, height: pn, channels: 1 } }).median(3).webp({ quality: 40, effort: 6 }).toBuffer();
await Bun.write(join(media, "paving.webp"), picture);
const tally = (list: (string | number)[]) => JSON.stringify(list.reduce<Record<string, number>>((m, k) => ((m[k] = (m[k] ?? 0) + 1), m), {}));
const middling = (v: number[]) => v.sort((p, q) => p - q)[v.length >> 1]!.toFixed(2);
console.log(`${new Set(blocks.map((b) => b.house)).size} roofs in ${blocks.length} blocks ${tally(blocks.map((b) => b.roof))}, ${pots.length} chimneys, ${parked.length} cars, ${wood.length} trees: ${(small.length / 1024).toFixed(0)} KB`);
console.log(`middle distance from the returns to the roofs ${middling(blocks.map((b) => b.miss))} m; ground against the elevation model ${middling(blocks.map((b) => b.base - land.far.height(b.x, b.z)))} m`);
const wide = wides.filter((w) => w > 0);
console.log(`${wide.length} streets measured, the middle one ${middling(wide)} m wide; ${decks.length} bridges; paving ${(picture.length / 1024).toFixed(0)} KB`);

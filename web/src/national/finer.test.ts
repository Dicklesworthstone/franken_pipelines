import { describe, expect, spyOn, test } from "bun:test";
import { existsSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { type Layer, LAYERS, lines, type Packed, unpack } from "./data";
import { CARRIED, DASH, Finer, follows, MAPPED, NEAR, PIECE, pieces, type Row, shows, square, type Square, tints, told, under } from "./finer";
import { albers, PRODUCT } from "./look";
import { finer, mapped } from "./page";

const read = (path: string) => unpack(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/national", path))));
const net = lines(read("lines.bin.gz")), all = new Set<Layer>(LAYERS), none = new Set<Layer>();
const name = ([lon, lat]: [number, number]) => albers(lon, lat).map((v) => Math.floor(v / finer.side)).join(".");
/** The squares with Midland and with Houston's ship channel in them. */
const midland = square(read(`finer/${name([-102.08, 31.9])}.bin.gz`), net.north), houston = square(read(`finer/${name([-95.2, 29.73])}.bin.gz`), net.north);
const row = (more: Partial<Record<0 | 1 | 2 | 3 | 4 | 5, unknown>> = {}): Row => Object.assign(["Acme", "", 0, 0, 20, 20], more) as Row;

describe("the squares", () => {
  test("the lines in them stand on the map where they should, and say what they are", () => {
    for (const [s, at] of [[midland, [-102.08, 31.9]], [houston, [-95.2, 29.73]]] as const) {
      const [x, y] = albers(...(at as unknown as [number, number]));
      let near = Infinity;
      for (let i = 0; i < s.points.length; i += 2) near = Math.min(near, Math.hypot(s.points[i]! - x, s.points[i + 1]! - y));
      expect(near).toBeLessThan(5000);
      expect(s.starts[s.links]).toBe(s.points.length / 2);
      for (let i = 0; i < s.links; i++) {
        if (!s.rows[s.row[i]!]) throw Error(`line ${i} has no row`);
        if (s.link[i]! >= net.links) throw Error(`line ${i} stands for a link that isn't there`);
        // Where a line is one of the national map's, both carry the same thing.
        if (s.link[i]! >= 0 && LAYERS[net.layer[s.link[i]!]!] !== CARRIED[s.rows[s.row[i]!]![2]]!.layer) throw Error(`line ${i} carries something else than its link`);
      }
      expect(s.hidden.length).toBeGreaterThan(10);
      expect(s.hidden.every((l) => l >= 0 && l < net.links)).toBe(true);
    }
    // Midland is a field of small gathering lines, and Houston's channel is thick with gas liquids and hydrogen.
    expect(midland.rows.filter((r) => r[3] === 1).length).toBeGreaterThan(50);
    expect(houston.rows.some((r) => CARRIED[r[2]]!.name === "Hydrogen")).toBe(true);
  });

  test("there is a file for each square the page lists, and only those in view are asked for", () => {
    for (const [x, y] of finer.tiles) expect(existsSync(join(import.meta.dir, `../../data/national/finer/${x}.${y}.bin.gz`)), `${x}.${y}`).toBe(true);
    const names = new Set(finer.tiles.map((t) => t.join("."))), [x, y] = albers(-102.08, 31.9);
    const seen = under({ x, y, scale: 1 / 60 }, 1440, 900, finer.side, (n) => names.has(n));
    expect(seen[0]).toBe(name([-102.08, 31.9]));
    expect(seen.length).toBeLessThanOrEqual(4);
    // Nothing is filed in Chicago.
    const [cx, cy] = albers(-87.6, 41.9);
    expect(under({ x: cx, y: cy, scale: 1 / 60 }, 1440, 900, finer.side, (n) => names.has(n))).toEqual([]);
  });
});

test("a square's links go by the numbers they had before Canada's were put in among them", () => {
  const packed: Packed = { head: { unit: 1, lines: 4, rows: [row()] }, arrays: { row: new Uint16Array(4), link: new Uint32Array([0, 5, 6, 7]), count: new Uint16Array([2, 2, 2, 2]), x: new Int32Array(8), y: new Int32Array(8), hidden: new Uint32Array([4, 5]) } };
  const plain = square(packed), moved = square(packed, [5, 105]);
  expect([[...plain.link], plain.hidden]).toEqual([[-1, 4, 5, 6], [4, 5]]);
  expect([[...moved.link], moved.hidden]).toEqual([[-1, 4, 105, 106], [4, 105]]);
});

describe("the squares from OpenStreetMap", () => {
  const folder = join(import.meta.dir, "../../data/openstreetmap/close"), open = (at: string) => square(unpack(Bun.gunzipSync(readFileSync(join(folder, `${at}.bin.gz`)))), net.north);

  test("there is one for each square the page lists, on the same grid, and none is a long wait", () => {
    expect(mapped.side).toBe(finer.side);
    expect(mapped.tiles.length).toBeGreaterThan(500);
    for (const [x, y] of mapped.tiles) expect(statSync(join(folder, `${x}.${y}.bin.gz`)).size).toBeLessThan(400_000);
    // Those miles are in the page's words, so they had better be there.
    expect(Object.values(mapped.products).reduce((n, p) => n + p.miles, 0)).toBeGreaterThan(180_000);
  });

  test("they know they are mapped, and the filed ones know they are not", () => {
    const chicago = open(name([-87.9, 41.6]));
    expect(chicago.mapped).toBe(true);
    expect(midland.mapped).toBe(false);
    expect(chicago.links).toBeGreaterThan(50);
    expect(chicago.hidden.every((l) => l >= 0 && l < net.links)).toBe(true);
    for (let i = 0; i < chicago.links; i++) if (chicago.link[i]! >= 0) expect(LAYERS[net.layer[chicago.link[i]!]!]).toBe(CARRIED[chicago.rows[chicago.row[i]!]![2]]!.layer!);
  });

  test("the panel says that volunteers mapped a line, and never that a state lists it", () => {
    const t = told(row({ 0: "Tennessee Gas Pipeline", 1: "Tennessee Gas Pipeline - Line 100/2", 4: 26, 5: 26 }), true);
    expect(t).toMatchObject({ words: "Known as Tennessee Gas Pipeline - Line 100/2. It carries gas.", says: "Mapped", source: "Mapped by OpenStreetMap’s volunteers", size: "26 inches across" });
    expect(told(row(), true).words).toBe("A main line. It carries gas.");
    expect(told(row({ 0: "Northern Border Pipeline", 1: "Northern Border Pipeline" }), true).words).toBe("A main line. It carries gas.");
    expect(told(row({ 3: 1 }), true).words).toBe("It takes gas from the wells to a plant, to tanks or to a larger line.");
    expect(told(row()).says).toBe("Listed");
  });

  test("a line whose size nobody knows is drawn as wide as a middling one, and grey when the map is coloured by size", () => {
    const rows = [row({ 4: 0, 5: 0 }), row({ 4: 16, 5: 16 }), row({ 3: 1, 4: 0, 5: 0 })], wide = tints(rows, "product", all, false), by = tints(rows, "size", all, false);
    expect(wide[3]).toBe(wide[7]!);
    expect(wide[11]!).toBeLessThan(wide[3]!);
    expect([...by.subarray(0, 3)]).toEqual([84, 112, 116]);
  });
});

describe("drawing them", () => {
  test("each line has its product's colour, a width by its real size, and none when its product is off", () => {
    const rows = [row(), row({ 2: 1, 4: 6.63, 5: 6.63 }), row({ 2: 4 }), row({ 3: 1, 4: 4.5, 5: 4.5 })];
    const on = tints(rows, "product", all, false), width = (t: Uint8Array, i: number) => t[i * 4 + 3]!;
    expect([...on.subarray(0, 3)].map((v) => v.toString(16).padStart(2, "0")).join("")).toBe(PRODUCT.gas.colour.slice(1));
    expect(width(on, 0)).toBeGreaterThan(width(on, 1));
    expect(width(on, 1)).toBeGreaterThan(width(on, 3));
    const off = tints(rows, "product", new Set<Layer>(["crude"]), false);
    expect([0, 1, 2, 3].map((i) => width(off, i) > 0)).toEqual([false, true, true, false]);
    // No button names carbon dioxide, so none takes it away.
    expect(shows(rows[2]!, none)).toBe(true);
    // One company has one colour wherever it is, and another has another.
    const by = tints([row({ 0: "Acme", 4: 4 }), row({ 0: "Acme", 2: 1 }), row({ 0: "Zenith" })], "company", all, false);
    expect([...by.subarray(0, 3)]).toEqual([...by.subarray(4, 7)]);
    expect([...by.subarray(0, 3)]).not.toEqual([...by.subarray(8, 11)]);
  });

  test("the chip gets every piece of the lines that show, and which way the national map's gas runs along them", () => {
    const national = { links: 2, starts: new Uint32Array([0, 2, 4]), points: new Float32Array([0, 0, 1000, 0, 0, 500, 1000, 500]) };
    const s: Square = {
      links: 3,
      starts: new Uint32Array([0, 3, 5, 7]),
      // The first runs with link 0, the second against link 1, and the third is on no other map.
      points: new Float32Array([0, 10, 300, 10, 300, 410, 900, 510, 100, 510, 0, 900, 50, 900]),
      rows: [row(), row({ 2: 1 })],
      row: new Uint16Array([0, 0, 1]),
      link: new Int32Array([0, 1, -1]),
      hidden: [0, 1],
      mapped: false,
    };
    // The first line leaves toward link 0's far end, and so runs its way.
    const out = pieces(s, tints(s.rows, "product", all, false), national), f = new Float32Array(out.buffer), u = new Uint32Array(out.buffer);
    expect(out.length).toBe(4 * PIECE);
    expect([...f.subarray(0, 4)]).toEqual([0, 10, 300, 10]);
    expect([0, 1, 2, 3].map((i) => u[i * 7 + 5])).toEqual([1, 1, 0x80000002, 0]);
    expect([0, 1, 2, 3].map((i) => f[i * 7 + 6])).toEqual([0, 300, 0, 0]);
    expect(pieces(s, tints(s.rows, "product", new Set<Layer>(["crude"]), false), national).length).toBe(PIECE);
    expect(["product", "flow", "pressure", "size", "company"].map((c) => follows(c as "flow", false))).toEqual([false, true, true, false, true]);
  });
});

test("a line that isn't open yet is dashed from its start to its end, dimmer than one that is, and never lit by the gas", () => {
  const rows = [row({ 1: "Eiger Express", 3: 4, 4: 48, 5: 48, 6: "mid-2028" } as never), row({ 4: 48, 5: 48 })], none = { links: 0, starts: new Uint32Array(1), points: new Float32Array(0) };
  // Two pieces with a corner between them, 7 km in all: dashes at 0 to 1.5, 3 to 4.5 and 6 to 7 km. The corner, at 4 km, cuts the second in two.
  const s: Square = { links: 1, starts: new Uint32Array([0, 3]), points: new Float32Array([0, 0, 4000, 0, 4000, 3000]), rows, row: new Uint16Array([0]), link: new Int32Array([-1]), hidden: [], mapped: false };
  const tint = tints(rows, "product", all, false), out = pieces(s, tint, none), f = new Float32Array(out.buffer, 0, out.length / 4), at = (i: number) => [...f.subarray(i * 7, i * 7 + 4)];
  expect(DASH).toBe(1500);
  expect(out.length).toBe(4 * PIECE);
  expect([0, 1, 2, 3].map(at)).toEqual([[0, 0, 1500, 0], [3000, 0, 4000, 0], [4000, 0, 4000, 500], [4000, 2000, 4000, 3000]]);
  expect([0, 1, 2, 3].map((i) => f[i * 7 + 6])).toEqual([0, 3000, 4000, 6000]);
  for (let c = 0; c < 3; c++) expect(tint[c]!).toBeLessThan(tint[4 + c]!);
  expect(told(rows[0]!)).toMatchObject({ kind: "Not open yet", words: "The Eiger Express pipeline will carry gas. It’s due to open in mid-2028.", size: "48 inches across" });
  expect(told(row({ 1: "Lumberjack", 3: 4 })).words).toBe("The Lumberjack pipeline will carry gas once it opens.");
});

describe("fetching them", () => {
  const file = (): Packed => ({ head: { unit: 2, lines: 1, rows: [row()] }, arrays: { row: new Uint16Array([0]), link: new Uint32Array([0]), count: new Uint16Array([2]), x: new Int32Array([0, 5]), y: new Int32Array([0, 5]), hidden: new Uint32Array([]) } });
  const at = (x: number, metres = 60) => ({ x, y: 50_000, scale: 1 / metres });
  const settle = () => new Promise((done) => setTimeout(done, 0));

  test("nothing is fetched until the map is near, and each square once", async () => {
    const asked: string[] = [];
    let came = 0;
    const f = new Finer({ "0.0": "a", "1.0": "b", "5.0": "c" }, 100_000, () => came++, () => {}, async (url) => (asked.push(url), file()));
    expect(f.look(at(50_000, NEAR + 1), 1000, 800)).toEqual([]);
    expect(asked).toEqual([]);
    expect(f.look(at(50_000), 1000, 800)).toEqual([]);
    f.look(at(50_000), 1000, 800);
    await settle();
    expect(asked).toEqual(["a"]);
    expect(came).toBe(1);
    expect(f.look(at(50_000), 1000, 800)).toEqual(["0.0"]);
    // Half way over the edge both are in view.
    f.look(at(100_000), 1000, 800);
    await settle();
    expect(f.look(at(100_000), 1000, 800).sort()).toEqual(["0.0", "1.0"]);
    expect(asked).toEqual(["a", "b"]);
    // A view that a flight only passes over shows what is here and asks for nothing.
    f.look(at(550_000), 1000, 800, true);
    expect(f.look(at(50_000), 1000, 800, true)).toEqual(["0.0"]);
    expect(asked).toEqual(["a", "b"]);
  });

  test("where a square has both filed and mapped lines, both are fetched and drawn", async () => {
    const asked: string[] = [], f = new Finer({ "0.0": "filed", [`${MAPPED}0.0`]: "mapped", [`${MAPPED}1.0`]: "next" }, 100_000, () => {}, () => {}, async (url) => (asked.push(url), file()));
    f.look(at(50_000), 1000, 800);
    await settle();
    expect(asked).toEqual(["filed", "mapped"]);
    expect(f.look(at(50_000), 1000, 800)).toEqual(["0.0", `${MAPPED}0.0`]);
    f.look(at(150_000), 1000, 800);
    await settle();
    expect(f.look(at(150_000), 1000, 800)).toEqual([`${MAPPED}1.0`]);
  });

  test("squares long out of view are let go, and fetched again when the reader comes back", async () => {
    const asked: string[] = [], went: string[] = [], urls = Object.fromEntries(Array.from({ length: 60 }, (_, i) => [`${i}.0`, `${i}`]));
    const f = new Finer(urls, 100_000, () => {}, (n) => went.push(n), async (url) => (asked.push(url), file()));
    for (let i = 0; i < 60; i++) {
      f.look(at(i * 100_000 + 50_000), 1000, 800);
      await settle();
      expect(f.look(at(i * 100_000 + 50_000), 1000, 800)).toEqual([`${i}.0`]);
    }
    expect(f.squares.size).toBe(40);
    expect(went).toEqual(Array.from({ length: 20 }, (_, i) => `${i}.0`));
    f.look(at(50_000), 1000, 800);
    await settle();
    expect(asked.filter((a) => a === "0").length).toBe(2);
  });

  test("a square that doesn't come leaves the map as it was", async () => {
    const quiet = spyOn(console, "error").mockImplementation(() => {});
    const f = new Finer({ "0.0": "a" }, 100_000, () => {}, () => {}, async () => Promise.reject(Error("no")));
    f.look(at(50_000), 1000, 800);
    await settle();
    expect(f.look(at(50_000), 1000, 800)).toEqual([]);
    expect(quiet).toHaveBeenCalledTimes(1);
    quiet.mockRestore();
  });
});

test("the panel says who runs a line, what it is for, how wide it is and who lists it", () => {
  expect(told(row({ 0: "Gray Oak Pipeline", 1: "Gray Oak", 2: 1, 4: 30, 5: 30 }))).toMatchObject({ operator: "Gray Oak Pipeline", name: "Crude oil", kind: "", words: "Part of the Gray Oak pipeline, which carries oil.", size: "30 inches across", source: "Listed by the Railroad Commission of Texas" });
  expect(told(row({ 3: 1, 4: 4.5, 5: 4.5 }))).toMatchObject({ kind: "Gathering line", words: "It takes gas from the wells to a plant, to tanks or to a larger line.", size: "4.5 inches across" });
  expect(told(row({ 0: "", 3: 2, 4: 6.63, 5: 10.75 }))).toMatchObject({ operator: "Operator not given", kind: "Offshore line", size: "6.63 to 10.75 inches across", source: "Listed by the federal Bureau of Safety and Environmental Enforcement" });
  expect(told(row({ 4: 0, 5: 0 })).size).toBe("");
});

test("a listed pipe has the solver's gas speed only if it is as wide as the solver has it", () => {
  const { fits } = told(row({ 4: 42, 5: 42 }));
  expect([42, 40.5, 36, 48, 30].map(fits)).toEqual([true, true, false, false, false]);
  expect(told(row({ 4: 24, 5: 30 })).fits(30)).toBe(false);
  expect(told(row({ 4: 0, 5: 0 })).fits(30)).toBe(false);
});

import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { type Packed, unpack } from "./data";
import { CLEAR, farm, foot, footprints, settle, stairs, type Stood } from "./farm";
import { overhead, squares } from "./ground";
import { lonlat } from "./look";
import { facts } from "./page";
import { type Site, sites, type SitesFile } from "./sites";
import { BARREL, holds, spread, tall, type Tank, Tanks } from "./tanks";
import { mixOf, stand } from "./woods";

const read = (name: string) => Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data", name)));
const plants = sites(JSON.parse(new TextDecoder().decode(read("national/sites.json.gz"))) as SitesFile, facts.stations), file = unpack(read("openstreetmap/tanks.bin.gz")), yards = new Tanks(file, plants);
const plant = (more: Partial<Site>): Site => ({ kind: "tanks", name: "A", company: "", x: 0, y: 0, known: 0, source: "", year: 2020, ...more });
const packed = (counts: Record<string, number[]>, rows: [x: number, y: number, wide: number, high: number][]): Packed => ({
  head: { plants: counts },
  arrays: Object.fromEntries(["x", "y", "wide", "high"].map((name, k) => [name, Int16Array.from(rows, (r) => r[k]!)])) as Packed["arrays"],
});
const stood = (x: number, z: number, wide = 20): Stood => ({ x, z, y: 0, wide, high: tall(wide), base: 0, measured: false, roof: "cone" });

describe("the tanks", () => {
  test("each plant has its own, whatever order the page lists the plants in", () => {
    const list = [plant({ kind: "pumps", x: 100 }), plant({ x: 1000 }), plant({ kind: "pumps", x: 200 }), plant({ x: 2000 })];
    const t = new Tanks(packed({ tanks: [2, 1], pumps: [0, 1] }, [[10, -20, 300, 0], [30, 40, 100, 95], [50, 0, 200, 0], [-10, 0, 120, 0]]), list);
    expect(list.map((_, i) => t.count(i))).toEqual([0, 2, 1, 1]);
    expect(t.of(1)).toEqual([
      { x: 1001, y: -2, wide: 30, high: tall(30), measured: false, roof: "cone" },
      { x: 1003, y: 4, wide: 10, high: 9.5, measured: true, roof: "cone" },
    ]);
    expect(t.of(2)[0]!.x).toBe(199);
    expect(t.of(3)[0]!.x).toBe(2005);
    expect(t.near(1000, 0, 100).length).toBe(2);
    expect(t.near(1000, 0, 5000).length).toBe(4);
    expect(() => new Tanks(packed({ tanks: [2] }, [[0, 0, 50, 0]]), list)).toThrow("don't add up");
  });

  test("the shipped file fits the plants the page lists, and the tanks at Cushing hold about what their owners say", () => {
    expect(plants.reduce((a, _, i) => a + yards.count(i), 0)).toBe(file.head.count as number);
    const cushing = plants.flatMap((p, i) => (p.kind === "tanks" && p.town === "Cushing" && p.state === "OK" ? [i] : []));
    const reported = cushing.reduce((a, i) => a + (plants[i]!.size ?? 0), 0), drawn = cushing.flatMap((i) => yards.of(i)).reduce((a, t) => a + holds(t), 0);
    expect(drawn / reported).toBeGreaterThan(0.85);
    expect(drawn / reported).toBeLessThan(1.2);
  });

  test("a height that a volunteer gave is kept, and any other follows from the width", () => {
    const every = plants.flatMap((_, i) => yards.of(i)), given = every.filter((t) => t.measured);
    expect(given.length).toBe(file.arrays.high!.filter((h) => h > 0).length);
    expect(given.length).toBeGreaterThan(500);
    for (const t of every) if (!t.measured && t.roof !== "dome") expect(t.high).toBe(tall(t.wide));
    expect([tall(3), tall(20), tall(80)].map((h) => +h.toFixed(2))).toEqual([5.77, 10.7, 14.6]);
  });

  test("the site has the ground of every plant abroad that can be stood in, and asks nobody else for it", () => {
    const own = Object.fromEntries(readdirSync(join(import.meta.dir, "../../data/overhead")).map((f) => [f.replace(".webp", ""), f]));
    const ground = (i: number) => {
      const { x, y } = spread(yards.of(i));
      return overhead(squares(...lonlat(x, y)), own);
    };
    const abroad = plants.flatMap((p, i) => (p.elsewhere && yards.count(i) ? [i] : []));
    expect(abroad.length).toBe(73);
    expect(abroad.filter((i) => !ground(i)).map((i) => plants[i]!.name)).toEqual([]);
    // The United States has better, by the USGS.
    expect(ground(plants.findIndex((p) => p.name === "Sabine Pass LNG Terminal"))).toBeUndefined();
  });

  test("an LNG terminal's great tanks are high enough to hold what it reports, and have domes", () => {
    const i = plants.findIndex((p) => p.name === "Sabine Pass LNG Terminal"), domes = yards.of(i).filter((t) => t.roof === "dome");
    expect(domes.length).toBe(plants[i]!.tanks as number);
    expect(domes.reduce((a, t) => a + holds(t), 0) / plants[i]!.size!).toBeCloseTo(1, 2);
    expect(Math.min(...domes.map((t) => t.high))).toBeGreaterThan(25);
    expect(holds({ wide: 2 * Math.sqrt(1 / Math.PI), high: BARREL })).toBeCloseTo(1, 9);
    // Never more domes than a plant reports, and none where the count isn't known.
    plants.forEach((p, k) => expect(yards.of(k).filter((t) => t.roof === "dome").length).toBeLessThanOrEqual(p.kind === "lng" ? (p.tanks ?? 0) : 0));
  });

  test("of the widest tanks beside an LNG terminal, the nearest are its own", () => {
    const beside = (tanks: number | undefined) => new Tanks(packed({ lng: [4] }, [[9000, 0, 800, 0], [100, 0, 790, 0], [-300, 0, 780, 0], [0, 0, 400, 0]]), [plant({ kind: "lng", tanks, size: 1_000_000 })]).of(0);
    expect(beside(2).map((t) => t.roof)).toEqual(["float", "dome", "dome", "float"]);
    expect(beside(2).filter((t) => t.roof === "dome").reduce((a, t) => a + holds(t), 0)).toBeCloseTo(1_000_000, 3);
    expect(beside(undefined).map((t) => t.roof)).toEqual(["float", "float", "float", "float"]);
    // One of five isn't drawn, so the rest aren't stretched to hold its share.
    expect(beside(5).every((t) => t.high === tall(t.wide))).toBe(true);
  });

  test("the middle of the tanks is weighed by the ground they cover", () => {
    const t = (x: number, wide: number) => ({ x, y: 0, wide }) as Tank;
    expect(spread([t(0, 10), t(100, 10)])).toEqual({ x: 50, y: 0, reach: 55 });
    expect(spread([t(0, 30), t(100, 10)]).x).toBeCloseTo(10, 9);
  });
});

describe("the tanks in 3D", () => {
  const hill = { height: (x: number) => 100 + x * 0.1 };

  test("each stands level where it is on the map, at the middle height of its ground", () => {
    const [a] = settle([{ x: 500, y: 300, wide: 40, high: 12, measured: true, roof: "float" }], hill, (x, y) => [x - 450, 310 - y]);
    expect(a).toMatchObject({ x: 50, z: 10, wide: 40, high: 12, y: 300 });
    expect(a!.base).toBeCloseTo(105, 9);
  });

  test("every tank at the largest farm in Cushing stands where the data has it, as wide, and no tree is in one or against it", () => {
    const at = plants.reduce((a, p, i) => (p.kind === "tanks" && p.town === "Cushing" && p.state === "OK" && yards.count(i) > (a < 0 ? 0 : yards.count(a)) ? i : a), -1), p = plants[at]!;
    // Its rows in the file come after those of every kind before it, and of every tank farm before it.
    const counts = file.head.plants as Record<string, number[]>, kinds = Object.keys(counts), order = plants.slice(0, at).filter((q) => q.kind === "tanks").length;
    const first = kinds.slice(0, kinds.indexOf("tanks")).reduce((a, k) => a + counts[k]!.reduce((b, n) => b + n, 0), 0) + counts.tanks!.slice(0, order).reduce((a, n) => a + n, 0);
    const list = settle(yards.of(at), hill, (x, y) => [x - p.x, p.y - y]), { x, y, wide } = file.arrays;
    expect(list.length).toBeGreaterThan(40);
    list.forEach((t, k) => expect([t.x, -t.z, t.wide]).toEqual([x![first + k]! / 10, y![first + k]! / 10, wide![first + k]! / 10].map((v) => expect.closeTo(v, 4))));
    const under = footprints(list), trees = stand({ reach: 1200, height: () => 0, woods: () => 0.9 }, mixOf(-96.7, 35.9), (a, b) => !!under(a, b, CLEAR), 1e6);
    expect(trees.length).toBeGreaterThan(10_000);
    let least = Infinity;
    for (const { at: [a, , b] } of trees) for (const t of list) least = Math.min(least, Math.hypot(t.x - a, t.z - b) - t.wide / 2);
    expect(least).toBeGreaterThan(CLEAR - 1e-6);
    expect(least).toBeLessThan(CLEAR + 5);
  });

  test("a place is found to be under a tank, or near one, and only then", () => {
    const list = [stood(0, 0), stood(64, 0, 80), stood(-500, 300, 6)], under = footprints(list);
    expect([under(9, 0), under(11, 0), under(11, 0, 2), under(100, 0), under(105, 0), under(-500, 304), under(-500, 304, 2)]).toEqual([list[0], undefined, list[0], list[1], undefined, undefined, list[2]]);
    // The same as looking at every tank in turn.
    for (let i = 0; i < 2000; i++) {
      const x = Math.sin(i * 12.9) * 560, z = Math.cos(i * 7.3) * 340, by = i % 17;
      expect(!!under(x, z, by)).toBe(list.some((t) => Math.hypot(t.x - x, t.z - z) < t.wide / 2 + by));
    }
  });

  test("a visitor stands off the water and outside every tank", () => {
    const list = [stood(0, 0, 80), ...Array.from({ length: 7 }, (_, i) => stood(Math.cos(i) * 85, Math.sin(i) * 85, 60))], under = footprints(list);
    const { yaw, far } = foot(under, list[0]!, { x: 1, z: 0 }, (x) => x < 0), x = Math.cos(yaw) * (40 + far), z = Math.sin(yaw) * (40 + far);
    expect(under(x, z)).toBeUndefined();
    expect(x).toBeGreaterThanOrEqual(0);
  });

  test("the walls and the roofs are drawn as wide and as high as the tanks, where they stand", () => {
    const list: Stood[] = [{ ...stood(10, 20, 30), base: 5 }, { ...stood(-300, 0, 80), roof: "float" }, { ...stood(200, -50, 78), high: 33, roof: "dome" }];
    const group = farm(list, { colour: () => [200, 200, 190], grid: { side: 100, metre: 1, pixel: (x, z) => [x + 50, z + 50], beam: [0, 0] } });
    group.updateMatrixWorld(true);
    const wall = group.children[0] as import("three").InstancedMesh;
    expect(wall.count).toBe(3);
    wall.geometry.computeBoundingBox();
    list.forEach((t, i) => {
      const m = wall.matrixWorld.clone();
      wall.getMatrixAt(i, m);
      const box = wall.geometry.boundingBox!.clone().applyMatrix4(m);
      expect([(box.min.x + box.max.x) / 2, (box.min.z + box.max.z) / 2, box.max.x - box.min.x, box.max.y]).toEqual([t.x, t.z, t.wide, t.base + t.high].map((v) => expect.closeTo(v, 2)));
    });
    // One wall and one rim for all, then a cone, a floating roof and its ring, a dome, and the stairs.
    expect(group.children.length).toBe(7);
    expect(farm([], { colour: () => [0, 0, 0], grid: { side: 1, metre: 1, pixel: () => [0, 0], beam: [0, 0] } }).children.length).toBe(0);
  });

  test("the stairs climb from the ground to the rim, close round the wall", () => {
    const t = { ...stood(100, 50, 60), base: 7 }, g = stairs([t]), p = g.getAttribute("position");
    let low = Infinity, high = -Infinity;
    for (let i = 0; i < p.count; i++) {
      const out = Math.hypot(p.getX(i) - 100, p.getZ(i) - 50) - 30;
      expect(out).toBeGreaterThan(0);
      expect(out).toBeLessThan(1);
      low = Math.min(low, p.getY(i));
      high = Math.max(high, p.getY(i));
    }
    expect(low).toBeCloseTo(7 - 0.12, 2);
    expect(high).toBeCloseTo(7 + t.high + 1.1, 2);
  });
});

import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { albers } from "./look";
import { facts } from "./page";
import { packed } from "./signs";
import { about, brief, COUNTRY, FEW, growth, type Kind, KINDS, ONE, ORDER, QUIET, Shown, since, type Site, siteAt, sites, type SitesFile, tint, volume, whereabouts, wideness } from "./sites";

const raw = new TextDecoder().decode(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/national/sites.json.gz"))));
const file: SitesFile = JSON.parse(raw);
const all = sites(file, facts.stations);
const of = (kind: Kind) => all.filter((s) => s.kind === kind);
const named = (kind: Kind, name: string) => {
  const hit = of(kind).find((s) => s.name === name);
  if (!hit) throw Error(`No ${kind} called ${name}`);
  return hit;
};
const site = (more: Partial<Site>): Site => ({ kind: "tanks", name: "A", company: "", x: 0, y: 0, known: 0, source: "", year: 2020, ...more });

describe("the plants", () => {
  test("every record of every source is kept or left out for a reason", () => {
    for (const [kind, k] of Object.entries(file.kinds)) {
      expect(k.count, kind).toBe(k.listed - Object.values(k.left).reduce((a, b) => a + b, 0));
      expect(of(kind as Kind).length, kind).toBe(k.count);
      for (const [column, v] of Object.entries(k)) if (Array.isArray(v) && column !== "also") expect(v.length, `${kind} ${column}`).toBe(k.count);
    }
    // The search finds a station by its place in the list, so they come first and in their own order.
    expect(all.slice(0, facts.stations.length).map((s) => [s.kind, s.name])).toEqual(facts.stations.map((s) => ["compressors", s.name]));
    expect(of("compressors").length).toBe(facts.stations.length);
    expect(Object.keys(file.kinds).sort()).toEqual(ORDER.filter((k) => k !== "compressors").sort());
  });

  test("the best known ones stand where they are, with what they are known for", () => {
    const near = (s: Site, x: number, y: number) => expect(Math.hypot(s.x - x, s.y - y)).toBeLessThan(5000);
    // The terminal's own docks.
    near(named("lng", "Sabine Pass LNG Terminal"), ...albers(-93.872, 29.744));
    expect(named("lng", "Sabine Pass LNG Terminal")).toMatchObject({ role: "both", tanks: 5, known: 0, state: "LA", since: 2008 });
    const cushing = of("tanks").filter((s) => s.town === "Cushing" && s.state === "OK");
    expect(cushing.length).toBe(18);
    expect(cushing.reduce((a, s) => a + (s.size ?? 0), 0) / 1e6).toBeCloseTo(88.7, 1);
    expect(of("reserve").reduce((a, s) => a + s.size!, 0)).toBe(713_500_000);
    // EIA's own total for January 2024 is 18.4 million barrels a day in use, and this counts what stands idle too.
    const home = of("refineries").filter((s) => !s.elsewhere), ours = home.filter((s) => s.role !== "finishing"), crude = ours.reduce((a, s) => a + s.size!, 0) / 1e6;
    expect(crude).toBeGreaterThan(18);
    expect(crude).toBeLessThan(20);
    // Five on EIA's list distil no crude oil, and the page doesn't say that they do.
    const rest = home.filter((s) => !ours.includes(s));
    expect(rest.map((s) => s.name).sort()).toEqual(["Channelview", "Mont Belvieu", "Mont Belvieu", "Silsbee", "Westlake"]);
    for (const s of rest) expect(about(s)).toEqual({ kind: "Oil products plant", what: "Finishes oils and fuels that other plants have begun.", rows: [] });
    for (const s of home.filter((s) => s.role === "simple")) expect(about(s).what, s.name).not.toMatch(/makes gasoline/);
    expect(home.filter((s) => s.cracks && s.role)).toEqual([]);
  });

  test("Canada's and Mexico's plants say which country they are in and which list they are from", () => {
    const abroad = all.filter((s) => s.elsewhere), within = (country: string) => abroad.filter((s) => s.state!.endsWith(`, ${country}`));
    expect([within("Canada").length, within("Mexico").length, abroad.length]).toEqual([848, 77, 926]);
    expect(new Set(abroad.map((s) => `${s.source}, ${s.year}`))).toEqual(new Set(["NACEI joint list of energy plants, 2017", "Wikipedia, 2026", "HIFLD LNG terminals, 2019"]));
    // Pemex's six older refineries can take in 1.64 million barrels a day, and Olmeca 340,000.
    expect(of("refineries").filter((s) => s.state!.endsWith("Mexico")).reduce((a, s) => a + s.size!, 0)).toBe(1_980_000);
    expect(about(named("refineries", "Syncrude"))).toEqual({ kind: "Oil sands upgrader", what: "Makes the tar of the oil sands into a light crude that a refinery can take.", rows: [["Can take in", "464,800 barrels a day"]] });
    expect(about(named("refineries", "Moose Jaw")).kind).toBe("Asphalt refinery");
    expect(whereabouts(named("refineries", "Tula"), {})).toBe("Tula de Allende, Hidalgo, Mexico");
    // No list says what these burn or hold, so what they can do says how large they are drawn.
    expect(brief(named("power", "Altamira II"))).toMatch(/^Gas-fired power plant · \d{3} MW$/);
    expect(since(named("lng", "LNG Canada"))).toBe(COUNTRY);
    expect(about(named("lng", "Altamira LNG")).rows).toEqual([["Can turn liquid to gas", "1.12 billion ft³ a day"], ["It can hold", "1.9 million barrels"]]);
  });

  test("a gas store in Canada says what it holds and gives, and is never coloured as one that rests, gives or takes", () => {
    const stores = of("stores");
    expect(stores.length).toBe(57);
    expect(new Set(stores.map((s) => s.state))).toEqual(new Set(["Alberta", "British Columbia", "Ontario", "Québec", "Saskatchewan"].map((p) => `${p}, Canada`)));
    // The list's own total, in million cubic feet.
    expect(Math.abs(stores.reduce((a, s) => a + (s.size ?? 0), 0) - 948_564)).toBeLessThan(5);
    expect(about(named("stores", "AECO Suffield"))).toEqual({ kind: "Underground gas store", what: "Gas kept for the winter in a worn-out oil or gas field.", rows: [["Holds when full", "84 billion cubic feet"], ["Can give back", "1.8 billion ft³ a day"]] });
    expect(about(named("stores", "Regina"))).toMatchObject({ what: "Gas kept for the winter in caverns washed out of salt.", rows: [["Holds when full", "2.6 billion cubic feet"]] });
    expect(about(named("stores", "Heritage")).rows).toEqual([]);
    expect(brief(named("stores", "Dimsdale"))).toBe("Underground gas store · 84 billion cubic feet");
    expect([volume(287), volume(4238), volume(94_537)]).toEqual(["287 million cubic feet", "4.2 billion cubic feet", "95 billion cubic feet"]);
    expect(new Set(stores.map(tint))).toEqual(new Set([QUIET]));
    expect(QUIET).not.toBe(KINDS.stores.colour);
    expect(tint(site({}))).toBe(KINDS.tanks.colour);
    // At every zoom, as the American ones.
    expect(new Set(stores.map(since))).toEqual(new Set([0]));
  });

  test("a capacity that can't be right is not shown", () => {
    const milford = of("tanks").find((s) => s.town === "Milford" && s.state === "IN")!;
    expect(milford.size).toBeUndefined();
    expect(Math.max(...of("tanks").map((s) => s.size ?? 0))).toBeLessThan(60_000_000);
  });

  test("the page downloads no telephone number, street address or web address", () => {
    expect(raw).not.toMatch(/\(?\b\d{3}\)?[-. ]\d{3}[-. ]\d{4}\b/);
    expect(raw).not.toMatch(/https?:|www\.|@/);
    expect(raw).not.toMatch(/"(address|telephone|phone|zip|contact)[^"]*":/i);
    const words = [...file.companies, ...Object.values(file.kinds).flatMap((k) => [...k.name, ...((k.town as string[]) ?? [])])];
    expect(words.filter((w) => /^\d+ .*\b(Street|St|Road|Rd|Avenue|Ave|Drive|Dr|Highway|Hwy|Blvd|Lane|Ln)\b\.?$/i.test(w ?? ""))).toEqual([]);
  });

  test("a plant known only by its town says so, and nothing else about its place", () => {
    const rough = all.filter((s) => s.known === 2);
    expect(rough.length).toBeGreaterThan(100);
    expect(new Set(rough.map((s) => s.kind))).toEqual(new Set<Kind>(["lng"]));
  });

  test("every plant has words for what it is, and figures with units", () => {
    for (const s of all) {
      const { kind, what, rows } = about(s);
      expect(kind && what, `${s.kind} ${s.name}`).toBeTruthy();
      expect(`${kind} ${what} ${brief(s)} ${rows.flat().join(" ")} ${whereabouts(s, facts.states)}`, s.name).not.toMatch(/undefined|null|NaN/);
      expect(s.name.length, JSON.stringify(s)).toBeGreaterThan(1);
    }
    expect(about(named("lng", "Sabine Pass LNG Terminal")).rows).toEqual([["Can turn gas to liquid", "5.1 billion ft³ a day"], ["Can turn liquid to gas", "4 billion ft³ a day"], ["Its 5 tanks hold", "5 million barrels"], ["In use since", "2008"]]);
    expect(about(site({ holds: "cf", ways: "pt", size: 250_000 }))).toEqual({ kind: "Tank farm", what: "Holds crude oil and fuels.", rows: [["Its tanks hold", "250,000 barrels"], ["Goes in and out by", "Pipeline and truck"]] });
    expect(brief(site({ kind: "compressors", size: 33_200 }))).toBe("Compressor station · 33,200 hp");
    expect(about(site({ kind: "compressors", size: 33_200, units: 11 })).rows).toEqual([["Can give", "33,200 hp from 11 compressors"]]);
    expect(about(site({ kind: "compressors", units: 1 })).rows).toEqual([["Has", "1 compressor"]]);
    expect(brief(site({ kind: "pumps" }))).toBe("Pump station");
    expect(whereabouts(site({ town: "Cushing", state: "OK" }), { OK: "Oklahoma" })).toBe("Cushing, Oklahoma");
    expect(whereabouts(named("lng", "Energía Costa Azul"), {})).toBe("Ensenada, Baja California, Mexico");
  });
});

describe("what shows", () => {
  test("the biggest show from afar, and all of them close in", () => {
    const k = KINDS.tanks, at = (size?: number) => since(site({ size }));
    expect([at(k.full), at(k.far), at(k.near), at(k.near - 1), at()]).toEqual([0, COUNTRY, FEW, ONE * 0.8, ONE * 0.8]);
    // The gas stores all show at every zoom, and have a test of their own.
    const shown = new Shown(all), rest = all.filter((s) => s.kind !== "stores"), seen = (scale: number) => rest.filter((s) => shown.site(s, scale)).length;
    // A phone with the country on it, a desk with the country, a state.
    expect(seen(1 / 13_000)).toBeLessThan(80);
    expect(seen(1 / 4400)).toBeLessThan(450);
    expect(seen(1 / 4400)).toBeGreaterThan(150);
    expect(seen(ONE)).toBe(rest.length);
  });

  test("a button brings up all of a kind, whether none of it or only the biggest was on the map, and then takes it away", () => {
    const list = [site({ kind: "pumps" }), site({ size: 1e9 }), site({})], shown = new Shown(list), far = 1 / 9000;
    expect([shown.state("pumps", far), shown.state("tanks", far), shown.state("stores", far), shown.state("rail", 1)]).toEqual(["false", "mixed", "true", "false"]);
    expect([shown.state("pumps", 1), shown.state("tanks", 1)]).toEqual(["true", "true"]);
    shown.press("tanks", far);
    expect([shown.state("tanks", far), shown.site(list[2]!, far), shown.state("pumps", far)]).toEqual(["true", true, "false"]);
    shown.press("tanks", far);
    // Coming nearer doesn't bring back what the reader has put away.
    expect([shown.state("tanks", far), shown.state("tanks", 1), shown.site(list[1]!, 1)]).toEqual(["false", "false", false]);
    shown.press("pumps", far);
    expect([shown.state("pumps", far), shown.site(list[0]!, far)]).toEqual(["true", true]);
    shown.press("stores", far);
    expect(shown.has("stores", 1)).toBe(false);
  });

  test("the pointer finds the nearest mark it can see, from its edge", () => {
    const list = [site({ x: 0 }), site({ x: 30, size: 1e9 }), site({ x: 31, kind: "rail" })], shown = new Shown(list), screen = (x: number, y: number): [number, number] => [x, y];
    const wide = (wideness(list[1]!) * growth(1)) / 2;
    expect(siteAt(list, shown, 1, 1, 0, 2, screen)).toBe(0);
    expect(siteAt(list, shown, 1, 30, wide + 1.5, 2, screen)).toBe(1);
    expect(siteAt(list, shown, 1, 30, wide + 2.5, 2, screen)).toBe(-1);
    // From afar only the big one is there to be found.
    expect(siteAt(list, shown, 1 / 9000, 0, 0, 2, screen)).toBe(-1);
    shown.press("tanks", 1);
    expect(siteAt(list, shown, 1, 0, 0, 2, screen)).toBe(-1);
  });

  test("what goes to the graphics chip says the same as what the pointer finds", () => {
    const list = [site({ x: 5, y: 7, size: KINDS.tanks.near }), site({ kind: "lng", role: "peak" })], shown = new Shown(list);
    expect([...packed(list, shown)].slice(0, 5)).toEqual([5, 7, wideness(list[0]!), FEW, 1].map(Math.fround));
    shown.press("lng", 1);
    expect(packed(list, shown)[8 + 2]).toBe(0);
    shown.press("lng", 1);
    expect([...packed(list, shown)].slice(8 + 2, 8 + 4)).toEqual([9, 0]);
  });
});

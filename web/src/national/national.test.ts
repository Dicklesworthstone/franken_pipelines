import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { calendar, columns, drawn, full, rock } from "./calendar";
import { abroad, type Canada, type Facts, filingAt, flowFile, type Layer, LAYERS, lines, mostOver, pipesOf, roomAt, unpack } from "./data";
import { downstream, painted } from "./flow";
import { clear, crowns, flat, laid, mercator, surface, unmercator } from "./ground";
import { albers, drag, flowShare, gasFlow, lonlat, MMCFD, nearestOn, onList, pace, past, RAMP, ramp, sized, speed, stroll, style, wide, within } from "./look";
import { fit, index, ruler, toSegment } from "./map";
import { average, moving, volume } from "./oil";
import { canopy, cast, mixOf, outlook, ROOF, stand } from "./woods";

const file = (name: string) => readFileSync(join(import.meta.dir, "../../data/national", name));
const net = lines(unpack(Bun.gunzipSync(file("lines.bin.gz"))));
const flow = flowFile(unpack(Bun.gunzipSync(file("flow.bin.gz"))));
const facts: Facts = JSON.parse(file("facts.json").toString());
const now = painted(flow, flow.flow);

/** Whether a link is one of Canada's gas lines, which come after the country's own. */
const inCanada = (i: number) => i >= net.north[0] && i < net.north[1];

test("the map holds the miles the federal files give for each product, and those of the lines they leave out", () => {
  // Miles from the source database itself, summed there on 23 December 2026. Pony Express's 14 features, 716.1 miles by the same
  // sum, come off the gas: that pipe carries crude now, and the crude miles already have it. So do Trailblazer's 39, which carry
  // carbon dioxide.
  const source: Record<Layer, number> = { gas: 226_442.7 - 716.1 - 436.8, crude: 45_443.9, products: 44_348.7, hgl: 35_862.7 };
  const got: Record<string, number> = {};
  for (let i = 0; i < net.links; i++) if (!inCanada(i)) got[LAYERS[net.layer[i]!]!] = (got[LAYERS[net.layer[i]!]!] ?? 0) + net.miles[i]! / 1000;
  // Five more come from Texas's list, on 26 December 2026, and four in Louisiana from OpenStreetMap, a day later.
  expect(facts.added.map((a) => [a.layer, a.name])).toEqual([...["Golden Pass", "Gulf Run", "Louisiana Energy Access", "Matterhorn Express", "Mountain Valley", "Permian Highway", "TransCameron", "Whistler"].map((name) => ["gas", name]), ["crude", "Wink to Webster"], ["hgl", "Arbuckle II"]]);
  for (const l of LAYERS) {
    // To a tenth of a mile, and as much for each line added, so joining can't lose or add a line unseen.
    const more = facts.added.filter((a) => a.layer === l), whole = source[l] + more.reduce((n, a) => n + a.miles, 0), off = 0.1 * (1 + more.length);
    expect(Math.abs(got[l]! - whole)).toBeLessThan(off);
    expect(Math.abs(facts.totals[l].miles - whole)).toBeLessThan(off);
  }
});

test("no join is made at a distance where over a third would be chance", () => {
  const { joined, joined_by_chance, bands } = facts.checks;
  for (const kind of ["touching", "near", "exchange"] as const) {
    expect(joined[kind]).toBeGreaterThan(0);
    expect(joined_by_chance[kind]! * 3).toBeLessThanOrEqual(joined[kind]!);
  }
  for (const l of LAYERS) {
    // The bands run without a gap from touching to 60 m, the furthest an end is ever joined.
    expect(bands[l].map(([metres]) => metres)).toEqual([1, 3, 10, 20, 40, 60]);
    for (const [metres, found, chance] of bands[l]) if (chance * 3 > found) throw Error(`${l}: ${chance} of ${found} joins out to ${metres} m would be chance`);
  }
  expect(bands.gas[0]![1]).toBe(joined.touching!);
  expect(bands.gas.slice(1).reduce((sum, [, found]) => sum + found, 0)).toBe(joined.near!);
});

test("every link names a real company, state and product, and gas comes first", () => {
  expect(net.gas).toBe(flow.links);
  for (let i = 0; i < net.links; i++) {
    if (net.company[i]! >= facts.companies.length || net.state[i]! >= net.states.length || (net.layer[i] === 0) !== i < net.gas) throw Error(`link ${i} is out of range`);
    if (!net.inches[i] || !net.strands[i]) throw Error(`link ${i} has no size`);
  }
});

test("the scores follow from the flows the page lists", () => {
  // The list leaves out borders with next to nothing on them, so it comes within half a point.
  const out = new Map<string, number>(), send = (s: string, v: number) => out.set(s, (out.get(s) ?? 0) + v);
  let miss = 0, hidden = 0, all = 0;
  for (const b of facts.borders) {
    const crossed = b.reported + b.unreported;
    miss += Math.abs(b.solved - crossed);
    hidden += Math.abs(b.hidden - crossed);
    all += Math.abs(crossed);
    send(b.from, b.solved - crossed);
    send(b.to, crossed - b.solved);
  }
  const { error, physics_error, fitted_error, least_error, simple_rule_error } = facts.checks;
  expect(Math.abs(miss / all - fitted_error)).toBeLessThan(0.005);
  // The table gives the middle of four shuffles, which can only come nearer than they do one by one.
  expect(hidden / all).toBeLessThan(error + 0.005);
  expect(hidden / all).toBeGreaterThan(error - 0.03);
  expect(Math.abs([...out.values()].reduce((sum, v) => sum + Math.abs(v), 0) / 2 / all - least_error)).toBeLessThan(0.005);
  // Reports from other borders have to help on one that is hidden, or the fit has no business on the map.
  expect([least_error, fitted_error, error, physics_error, simple_rule_error]).toEqual([least_error, fitted_error, error, physics_error, simple_rule_error].sort());
  expect(error).toBeLessThan(physics_error - 0.03);
});

test("gas that the border reports leave out is what both states' own accounts are out by", () => {
  const left = new Map(Object.entries(facts.accounts).map(([s, a]) => [s, a.production! + a.from_storage! + a.from_states! + a.from_abroad! - a.consumption!]));
  const used = Object.values(facts.accounts).reduce((n, a) => n + a.consumption!, 0), missed = facts.borders.filter((b) => b.unreported);
  expect(missed.map((b) => `${b.from}-${b.to}`).sort()).toEqual(["NM-TX", "VA-WV"]);
  // The solver starts from the same accounts, so the score mustn't owe anything to these borders.
  expect(Math.abs(facts.checks.sound_error - facts.checks.error)).toBeLessThan(0.01);
  expect(facts.checks.raw_error).toBeGreaterThan(facts.checks.error);
  for (const b of missed) {
    const [from, to] = b.unreported > 0 ? [b.from, b.to] : [b.to, b.from], gas = Math.abs(b.unreported);
    expect(gas).toBeGreaterThan(used / 100);
    expect(gas).toBeLessThan(left.get(from)! + 1);
    expect(gas).toBeLessThan(1 - left.get(to)!);
  }
});

test("a size says whether it is listed, its owner’s own or a common one, and the miles of each are the ones the page gives", () => {
  const sized: Record<string, number> = {}, listed: Record<string, number> = {};
  for (let i = 0; i < net.links; i++) {
    const l = LAYERS[net.layer[i]!]!;
    // Canada's are from papers on the line, or as wide as its gas needs. Only gas lines have a size from a federal approval or a map, and only crude lines have the pipe that their company files.
    if (!(inCanada(i) ? [7, 8] : l === "gas" ? [0, 1, 2, 3, 4, 5, 6] : l === "crude" ? [0, 1, 2, 3, 4, 9] : [0, 1, 2, 3, 4]).includes(net.known[i]!)) throw Error(`link ${i} doesn't say where its size is from`);
    if (inCanada(i)) continue;
    sized[l] = (sized[l] ?? 0) + (net.known[i] ? net.miles[i]! : 0) / 1000;
    listed[l] = (listed[l] ?? 0) + (onList(net.known[i]!) ? net.miles[i]! : 0) / 1000;
  }
  for (const l of LAYERS) {
    expect(Math.abs(sized[l]! - facts.totals[l].sized)).toBeLessThan(0.1);
    expect(Math.abs(listed[l]! - facts.totals[l].listed)).toBeLessThan(0.1);
    expect(facts.totals[l].listed).toBeGreaterThan(4000);
    expect(facts.totals[l].sized).toBeLessThan(facts.totals[l].miles);
  }
});

test("every station on a line says how far from it the station stands", () => {
  const every = facts.stations.filter((s) => s.link !== undefined), placed = every.filter((s) => s.from !== "NPRI"), north = every.filter((s) => s.from === "NPRI");
  expect(placed.length).toBe(facts.checks.stations_on_lines);
  expect(placed.length).toBeGreaterThan(700);
  expect(north.length).toBe(facts.north.stations);
  for (const s of north) expect(inCanada(s.link!), s.name).toBe(true);
  for (const s of facts.stations) {
    if (s.link === undefined) {
      expect(s.metres).toBeUndefined();
      continue;
    }
    // Five miles, or 25 for one that EPA lists, whose name or owner says which line it is on: EIA draws some lines that far from where they run.
    // Canada's maps are as rough as ten kilometres in places.
    if (s.link >= net.gas || !(s.metres! >= 0 && s.metres! <= (s.from === "both" || s.from === "EPA" ? 40_234 : s.from === "NPRI" ? 10_000 : 8047))) throw Error(`${s.name}: link ${s.link} at ${s.metres} m`);
    // The build measures to the line as its source has it. The drawn line leaves out corners, by up to 60 m, and rounds to 10.
    const [x, y] = [s.x * net.unit, s.y * net.unit], n = nearestOn(net.points.subarray(net.starts[s.link]! * 2, net.starts[s.link + 1]! * 2), x, y);
    if (Math.hypot(n.x - x, n.y - y) > s.metres! + 80) throw Error(`${s.name} stands ${Math.round(Math.hypot(n.x - x, n.y - y))} m from its line, not ${s.metres}`);
  }
  // Those are the farthest. Of the stations whose list names the line's company half stand within a mile of it, and nine in ten within three.
  const off = placed.filter((s) => s.from !== "both" && s.from !== "EPA").map((s) => s.metres!).sort((a, b) => a - b);
  expect(off.length).toBeGreaterThan(700);
  expect(off[off.length >> 1]!).toBeLessThan(1609);
  expect(off[Math.floor(0.9 * off.length)]!).toBeLessThan(4828);
});

test("a station raises the pressure at its own place in the solver, with the power it is listed with", () => {
  const power = new Map<number, number>();
  let alone = 0;
  for (const s of facts.stations) {
    expect(s.place === undefined, s.name).toBe(s.link === undefined);
    if (s.place === undefined) continue;
    const r = flow.run[s.link!]! - 1;
    if (r < 0) alone++; // both ends of its line are one place to the solver
    else if (flow.a[r] !== s.place && flow.b[r] !== s.place) throw Error(`${s.name} is at place ${s.place}, and its line runs from ${flow.a[r]} to ${flow.b[r]}`);
    power.set(s.place, (power.get(s.place) ?? 0) + (s.hp ?? 0));
  }
  expect(alone).toBeLessThan(5);
  const pumping = flow.arrays.pumping!;
  for (let p = 0; p < flow.places; p++) if (pumping[p]! !== (power.has(p) ? power.get(p)! + 1 : 0)) throw Error(`place ${p} has ${pumping[p]} and not ${power.get(p)}`);
  // Where it stands on the drawn line is where the line was cut for it, or an end within half a mile. One with no line cut for it would be miles away.
  // Where lines meet, the end may be two miles off: stations are built there, and EIA draws the lines no closer than that (`AT_JOINT` in build.py).
  const meet = new Uint16Array(flow.places);
  for (let r = 0; r < flow.runs; r++) for (const p of [flow.a[r]!, flow.b[r]!]) meet[p]!++;
  let far = 0, lone = 0;
  for (const s of facts.stations) {
    if (s.link === undefined) continue;
    const [x, y] = [s.x * net.unit, s.y * net.unit], n = nearestOn(net.points.subarray(net.starts[s.link]! * 2, net.starts[s.link + 1]! * 2), x, y);
    const ends = [net.starts[s.link]!, net.starts[s.link + 1]! - 1].map((k) => Math.hypot(net.points[k * 2]! - n.x, net.points[k * 2 + 1]! - n.y));
    const end = Math.min(...ends);
    far = Math.max(far, end);
    if (end >= 1000 && meet[s.place!]! < 3) lone++;
  }
  expect(far).toBeLessThan(3300);
  expect(lone).toBeLessThan(6); // some of the lines that meet at a joint are too short to be in the solver
});

test("drawn shapes are as long as the links say", () => {
  let drawn = 0, said = 0;
  for (let i = 0; i < net.links; i++) {
    if (net.states[net.state[i]!] === "AK" || inCanada(i)) continue;
    said += net.miles[i]! / 1000;
    for (let k = net.starts[i]!; k < net.starts[i + 1]! - 1; k++) drawn += Math.hypot(net.points[k * 2 + 2]! - net.points[k * 2]!, net.points[k * 2 + 3]! - net.points[k * 2 + 1]!) / 1609.344;
  }
  // The projection keeps areas true, so lengths are off by up to 1.3% one way or the other. Thinning takes a little more.
  expect(Math.abs(drawn / said - 1)).toBeLessThan(0.012);
});

test("Canada's lines are as long as they say, in Canada, and the page's figures for them add up", () => {
  // So far north of the projection's own latitudes its lengths are out, so these are measured on the globe.
  const rad = Math.PI / 180, far = ([a, b]: [number, number], [c, d]: [number, number]) =>
    2 * 3958.76 * Math.asin(Math.sqrt(Math.sin(((d - b) * rad) / 2) ** 2 + Math.cos(b * rad) * Math.cos(d * rad) * Math.sin(((c - a) * rad) / 2) ** 2));
  let drawn = 0, said = 0, sized = 0;
  for (let i = net.north[0]; i < net.north[1]; i++) {
    const at = Array.from({ length: net.starts[i + 1]! - net.starts[i]! }, (_, k) => lonlat(net.points[(net.starts[i]! + k) * 2]!, net.points[(net.starts[i]! + k) * 2 + 1]!));
    for (let k = 1; k < at.length; k++) drawn += far(at[k - 1]!, at[k]!);
    said += net.miles[i]! / 1000;
    if (onList(net.known[i]!)) sized += net.miles[i]! / 1000;
    if (!(net.states[net.state[i]!]! in facts.north.sent)) throw Error(`link ${i} is in ${net.states[net.state[i]!]}`);
  }
  expect(Math.abs(drawn / said - 1)).toBeLessThan(0.012);
  expect(Math.abs(said - facts.north.miles)).toBeLessThan(1);
  expect(Math.abs(sized - facts.north.sized)).toBeLessThan(1);
  // The miss that the page gives is over every point, and one without a line of ours carries nothing. Beside it is the miss without those.
  const all = facts.north.points, at = all.filter((p) => p.solved !== undefined);
  const miss = (some: typeof all) => some.reduce((n, p) => n + Math.abs((p.solved ?? 0) - p.measured), 0) / some.reduce((n, p) => n + p.measured, 0);
  expect([all.length, facts.north.listed]).toEqual([30, 32]);
  expect(at.length).toBeGreaterThanOrEqual(26);
  expect(miss(all)).toBeCloseTo(facts.north.error, 2);
  expect(miss(at)).toBeCloseTo(facts.north.reached_error, 2);
  // Every line is in the table of systems and companies, TransGas's in Saskatchewan among them.
  const rows = [...facts.north.systems, ...facts.north.others];
  expect(Math.abs(rows.reduce((n, r) => n + r.km, 0) - facts.north.miles * 1.609344)).toBeLessThan(rows.length);
  expect(facts.north.others.find((o) => o.company === "TransGas")!.in).toEqual(["SK"]);
});

test("the gas that reaches a place leaves it, but for what is put in or taken out there", () => {
  const left = Float64Array.from(flow.arrays.put!);
  let moved = 0;
  for (let r = 0; r < flow.runs; r++) {
    left[flow.a[r]!]! -= flow.flow[r]!;
    left[flow.b[r]!]! += flow.flow[r]!;
    moved = Math.max(moved, Math.abs(flow.flow[r]!));
  }
  expect(Math.max(...left.map(Math.abs))).toBeLessThan(moved * 1e-4);
});

test("the twelve months add up to the year at every place, and stores give in winter and take in summer", () => {
  const f = flowFile(unpack(Bun.gunzipSync(file("flow.bin.gz")))), year = calendar(unpack(Bun.gunzipSync(file("months.bin.gz"))), f.places);
  const days = year.days.reduce((a, d) => a + d, 0), months = year.days.map((_, m) => year.put(m));
  let apart = 0, all = 0;
  for (let p = 0; p < f.places; p++) {
    const mean = months.reduce((sum, put, m) => sum + put[p]! * year.days[m]!, 0) / days, was = f.arrays.put![p]!;
    apart += Math.abs(mean - was);
    all += Math.abs(was);
  }
  expect(apart / all).toBeLessThan(0.02);
  for (const m of [0, 1, 11]) expect(drawn(year.nation[m]!)).toBeGreaterThan(5000);
  for (const m of [4, 5, 8]) expect(drawn(year.nation[m]!)).toBeLessThan(-5000);
  // Of the 48 states' figures and the stores', either could have been read wrong. They are shared out from the one to the other.
  for (const [m, n] of year.nation.entries()) expect(Math.abs(year.stores.reduce((sum, s) => sum + s.net[m]!, 0) - drawn(n))).toBeLessThan(150);
});

test("every store lies in its own state, no fuller than it can be", () => {
  const f = flowFile(unpack(Bun.gunzipSync(file("flow.bin.gz")))), year = calendar(unpack(Bun.gunzipSync(file("months.bin.gz"))), f.places);
  const states: Record<string, number[][]> = JSON.parse(file("states.json").toString());
  expect(year.stores.length).toBeGreaterThan(350);
  for (const s of year.stores) {
    const [x, y] = [s.x / 100, s.y / 100];
    // The page's outlines are thinned to a mile, so a store on a border can lie that far outside its own.
    const off = Math.min(...states[s.state]!.map((ring) => {
      const at = within(ring, x, y) ? { x, y } : nearestOn(ring, x, y);
      return Math.hypot(at.x - x, at.y - y) * 100;
    }));
    if (off > 1609.344) throw Error(`${s.name} is ${off.toFixed(0)} m outside ${s.state}`);
    expect(s.name && s.company && rock(s)).toBeTruthy();
    expect(s.net.length).toBe(12);
  }
  for (const state of Object.keys(year.stored)) for (let m = 0; m < 12; m++) expect(year.stored[state]![m]! / year.holds[state]!).toBeLessThan(1.25);
  expect(full(year, "MI", 9)!).toBeGreaterThan(full(year, "MI", 2)! + 0.3);
  expect(full(year, "FL", 0)).toBeUndefined();
});

test("a month's column is as tall as its gas, with storage at the top or hanging below", () => {
  const month = { made: 0, power: 0, gave: 0, took: 0 };
  const [winter, summer] = columns([{ ...month, used: 80, gave: 30, took: 10 }, { ...month, used: 40, took: 20 }]);
  expect(winter).toEqual({ used: 0.8, from: 0.2, into: 0, floor: 0.2 });
  expect(summer).toEqual({ used: 0.4, from: 0, into: 0.2, floor: 0.2 });
});

test("every run joins two places and has a size, as the solver demands", () => {
  const { k, volume, bore, pipes } = flow.arrays;
  for (let r = 0; r < flow.runs; r++) if (flow.a[r] === flow.b[r] || ![k, volume, bore, pipes].every((v) => v![r]! > 0 && Number.isFinite(v![r]!))) throw Error("run " + r + " is no use");
});

test("a run's links carry its flow, turned the way each is drawn", () => {
  for (let i = 0; i < flow.links; i += 97) {
    const r = flow.run[i]! - 1;
    if (r >= 0) expect(Math.abs(now.flow[i]!)).toBe(Math.abs(flow.flow[r]!));
  }
});

test("moving marks pass from link to link along a run without a jump", () => {
  const lengths = Float32Array.from(net.miles.subarray(0, net.gas), (m) => m * 1.609344e-3), at = downstream(flow, flow.flow, lengths);
  // On a run cut in many links, the links' own stretches of the count must fill it once, with no gap and no overlap.
  const byRun = new Map<number, number[]>();
  for (let i = 0; i < flow.links; i++) if (flow.run[i]) byRun.set(flow.run[i]!, [...(byRun.get(flow.run[i]!) ?? []), i]);
  let looked = 0;
  for (const links of byRun.values()) {
    if (links.length < 4) continue;
    looked++;
    // Where no gas moves, the count goes the way that the run is numbered.
    const ahead = (i: number) => (now.flow[i] ? now.flow[i]! > 0 : !flow.sign[i]);
    const spans = links.map((i) => (ahead(i) ? [at[i]!, at[i]! + lengths[i]!] : [at[i]! - lengths[i]!, at[i]!])).sort((p, q) => p[0]! - q[0]!);
    for (let k = 1; k < spans.length; k++) expect(Math.abs(spans[k]![0]! - spans[k - 1]![1]!)).toBeLessThan(0.02);
  }
  expect(looked).toBeGreaterThan(100);
});

test("the projection agrees with the build's, and comes back", () => {
  // From scripts/national/network.py, albers(-104.99, 39.74): Denver.
  const [x, y] = albers(-104.99, 39.74);
  expect(x).toBeCloseTo(-760_451.623, 2);
  expect(y).toBeCloseTo(1_899_116.583, 2);
  const [lon, lat] = lonlat(x, y);
  expect(lon).toBeCloseTo(-104.99, 8);
  expect(lat).toBeCloseTo(39.74, 8);
});

test("web tiles: known corners and a round trip", () => {
  expect(mercator(-180, 85.0511287798066)).toEqual([0, expect.closeTo(0, 9)]);
  expect(mercator(0, 0)).toEqual([0.5, expect.closeTo(0.5, 12)]);
  const [lon, lat] = unmercator(...mercator(-81.5, 41.2));
  expect(lon).toBeCloseTo(-81.5, 9);
  expect(lat).toBeCloseTo(41.2, 9);
});

test("colours: hidden products get no width, and the ramp keeps its ends", () => {
  const painted = style(net, "product", new Set<Layer>(["crude"]), now, () => undefined);
  for (let i = 0; i < net.links; i += 53) expect(painted[i * 4 + 3]! > 0).toBe(LAYERS[net.layer[i]!] === "crude");
  expect(ramp(-1)).toEqual(RAMP[0]!);
  expect(ramp(2)).toEqual(RAMP[RAMP.length - 1]!);
});

test("flows read as the industry writes them", () => {
  expect(gasFlow(1500 * MMCFD)).toBe("1.50 billion ft³ a day");
  expect(gasFlow(-250 * MMCFD)).toBe("250 million ft³ a day");
  expect(flowShare(10 * MMCFD)).toBeCloseTo(0, 9);
  expect(flowShare(3000 * MMCFD)).toBeCloseTo(1, 9);
  expect(pace(0)).toBe(0);
  expect(pace(-3000 * MMCFD)).toBeCloseTo(-1, 9);
});

test("gas speed: 1 billion cubic feet a day at 800 psi in a 36-inch line is about 27 feet a second", () => {
  // By hand: 327.7 m³/s × 0.72 kg/m³ ÷ (5.516 MPa ÷ 121,399 J/kg) ÷ 0.624 m² = 8.32 m/s.
  const alone = speed(1000 * MMCFD, 800 * 6894.757, [36], flow.gas);
  expect(alone).toBeCloseTo(8.32, 1);
  // Two like it share the gas. One of 24 inches beside it, 23.4 inside, adds 4/9 of its room.
  expect(speed(1000 * MMCFD, 800 * 6894.757, [36, 36], flow.gas)).toBeCloseTo(alone / 2, 9);
  expect(speed(1000 * MMCFD, 800 * 6894.757, [36, 24], flow.gas)).toBeCloseTo((alone * 9) / 13, 9);
});

test("pipes side by side each have their own size, and are told by it", () => {
  expect([[42], [36, 36], [36, 30], [42, 36, 36], [24, 24, 24]].map(sized)).toEqual(["42 inches", "36 inches, 2 side by side", "36 and 30 inches, side by side", "42, 36 and 36 inches, side by side", "24 inches, 3 side by side"]);
  expect(net.mix.length).toBe(net.gas + facts.crude.links);
  let unlike = 0;
  for (let i = 0; i < net.links; i++) {
    const pipes = pipesOf(net, i);
    if (pipes.length !== net.strands[i] || pipes[0] !== net.inches[i]) throw Error(`link ${i} has ${pipes} for ${net.strands[i]} of ${net.inches[i]}`);
    if (new Set(pipes).size === 1) continue;
    // The widest first, and none so thin that it would be no loop of it. A crude line has only what its company files: Lakehead has 18 inches beside 48.
    const real = net.known[i] === 9;
    if (i >= net.gas && !real) throw Error(`link ${i} is no gas line, and nobody files its ${pipes} inches`);
    if (!net.mix[i] || pipes.some((d, k) => k && (d > pipes[k - 1]! || (!real && d < pipes[0]! / 2)))) throw Error(`link ${i} has pipes of ${pipes} inches`);
    unlike += net.miles[i]! / 1000;
  }
  // Of 227,322 miles of gas line, 34,696 have more than one pipe, and on 22,029 of those the pipes aren't alike.
  expect(unlike).toBeGreaterThan(10_000);
});

test("oil moves as fast as the companies' own figures say it does", () => {
  const { of } = moving(net, facts);
  const mph = (name: string, layer: Layer) => of.get(facts.companies.findIndex((c) => c.name === name) * LAYERS.length + LAYERS.indexOf(layer))!.speed * 2.236936;
  // Alyeska's fact book: 9,059,057 barrels fill the 800 miles of 48-inch pipe. Its history of throughput: 462,821 barrels a
  // day in 2025.
  // https://alyeska-pipe.com/wp-content/uploads/2025/01/24-APSC-0352-FACTBOOK-UPDATE-FOR-WEB-FINAL1_AA.pdf
  // https://alyeska-pipe.com/?p=1290
  expect(Math.abs(volume(48, 1, 800) / 9_059_057 - 1)).toBeLessThan(0.01);
  expect(Math.abs(mph("Alyeska Pipeline", "crude") / (800 / ((9_059_057 / 462_821) * 24)) - 1)).toBeLessThan(0.01);
  // EIA says gasoline on Colonial moves at about 5 mph, and Colonial itself says about 4. Neither is a measured average.
  // https://www.eia.gov/todayinenergy/detail.php?id=28032
  // https://www.colpipe.com/news/in-the-news/colonial-pipeline-101-know-colonial
  const colonial = mph("Colonial Pipeline Co", "products");
  expect(colonial).toBeGreaterThan(4);
  expect(colonial).toBeLessThan(6);
  // Nor can the system average more than its first main line makes when full: 1.37 million barrels a day in 40-inch pipe.
  // https://www.spglobal.com/commodity-insights/en/news-research/latest-news/refined-products/040425-colonial-pipeline-shippers-face-off-in-gasoline-liquidity-grade-volatility-tariff-feud
  expect(colonial).toBeLessThan(1.37e6 / volume(40, 1, 1) / 24);
  // The map's own average, which stands in for a company that reports no volume. It moves with the pipe sizes:
  // it was 3.44 mph with every size an estimate, and 3.34 with those that Texas lists, and with Wink to Webster on the map. It is 2.89 with the
  // pipe that crude oil's companies file with FERC, which is wider, and has more lines side by side, than the estimates were.
  expect(average(net, of) * 2.236936).toBeCloseTo(2.89, 1);
});

test("two pipes side by side carry twice as much, no faster", () => {
  // 100 miles of 24-inch line. The reported flow is what each pipe carries, so doubling the pipe leaves the speed alone.
  const line = (strands: number) => ({ ...net, gas: 0, links: 1, company: Uint16Array.of(0), layer: Uint8Array.of(1), miles: Uint32Array.of(100_000), inches: Uint8Array.of(24), strands: Uint8Array.of(strands) });
  const said = { ...facts, companies: [{ name: "A company", miles: { crude: 100 }, barrels_a_day: { crude: 200_000 } }] };
  const speed = (strands: number) => moving(line(strands), said).of.get(1)!.speed * 2.236936;
  expect(speed(1)).toBeCloseTo(200_000 / volume(24, 1, 1) / 24, 3);
  expect(speed(2)).toBeCloseTo(speed(1), 9);
});

test("a line that was turned over to something else is no gas line, and every line EIA draws is accounted for", () => {
  // Tallgrass has run Pony Express as a crude line since 2014. EIA's gas layer still shows it.
  expect(facts.companies.filter((c) => /pony express/i.test(c.name))).toEqual([]);
  // Trailblazer reported 464 miles of gas line for 2024 and 89 for 2025, when it began to move carbon dioxide.
  expect(facts.companies.filter((c) => /trailblazer/i.test(c.name))).toEqual([]);
  expect(Object.keys(facts.companies.find((c) => c.name === "Tallgrass Energy")!.miles)).toEqual(["crude"]);
  const drawn = LAYERS.reduce((n, l) => n + facts.totals[l].features, 0);
  expect([drawn, facts.checks.converted, facts.checks.without_a_line]).toEqual([33_554, 53, 52]);
});

test("a report that no pipe could match is left out, and only those", () => {
  const { of, reports, left } = moving(net, facts);
  const out = facts.companies.flatMap((c, i) => LAYERS.flatMap((l, k) => (c.barrels_a_day?.[l] && !of.has(i * LAYERS.length + k) ? [`${c.name}, ${l}`] : [])));
  // It would need it at 11 mph in the pipe drawn.
  expect(out).toEqual(["EnLink Midstream, hgl"]);
  // The build takes no volume from a report with most of its pipe in states where the map has none of the company's lines.
  // Marathon's gas liquids move in Texas, and the map has only its lines in Illinois, Indiana and Ohio.
  const marathon = facts.companies.find((c) => c.miles.hgl && /^Marathon/.test(c.name))!;
  expect(marathon.barrels_a_day?.crude).toBeGreaterThan(0);
  expect(marathon.barrels_a_day?.hgl).toBeUndefined();
  // Every report of Genesis's own lines would need its oil at 13 mph or more.
  expect(facts.companies.find((c) => c.name === "Genesis Energy")!.barrels_a_day).toBeUndefined();
  // Wink to Webster's own report has a pipe to be in since that line was added from Texas's list.
  const wink = facts.companies.findIndex((c) => /^Wink to Webster/i.test(c.name)) * LAYERS.length + LAYERS.indexOf("crude"), most = (1.5e6 / volume(36, 1, 1) / 24) * 1.01;
  expect(of.get(wink)!.barrels).toBeGreaterThan(1e6);
  expect([reports, left]).toEqual([77, 1]);
  // Oil pipelines are said to run at 3 to 8 mph. An average can be lower, but none that is kept is higher.
  // https://s3.documentcloud.org/documents/3891297/Briefing-Paper-Page-9-Pipeline-Safety.pdf
  // Wink to Webster was built for more: 1.5 million barrels a day in one 36-inch pipe, which is 9.9 mph. It is held to that.
  // https://www.gem.wiki/Wink_to_Webster_Pipeline
  for (const [at, { speed }] of of) if (!(speed * 2.236936 > 0.01 && speed * 2.236936 < (at === wink ? most : 8))) throw Error(`${facts.companies[Math.floor(at / LAYERS.length)]!.name}: ${speed * 2.236936} mph`);
});

test("a volume from an earlier report says which year it is for", () => {
  const of = (name: string) => facts.companies.find((c) => c.name === name)!;
  // These two gave barrels in place of barrel-miles in 2025 and in 2023, and came out 35 and 610 times too low.
  expect(of("Kuparuk Transportation").barrels_year).toEqual({ crude: 2024 });
  expect(of("Tallgrass Energy").barrels_year).toEqual({ crude: 2022 });
  // Phillips 66 bought EPIC's gas liquids line after 2024, and its next report has that line's volume in it.
  expect(of("Phillips 66 Pipeline").barrels_year!.hgl).toBe(2024);
  expect(of("Phillips 66 Pipeline").barrels_a_day!.hgl!).toBeLessThan(of("EPIC").barrels_a_day!.hgl! / 10);
  expect(of("Colonial Pipeline Co").barrels_year).toBeUndefined();
  for (const c of facts.companies) for (const [l, year] of Object.entries(c.barrels_year ?? {})) if (!(year < facts.year && c.barrels_a_day![l as Layer])) throw Error(`${c.name}, ${l}: ${year}`);
});

test("speeds and friction read as a person would say them", () => {
  expect(stroll(1.243)).toBe("2.8 mph: 100 miles in 36 hours");
  expect(stroll(0.0172)).toBe("0.04 mph: 100 miles in 108 days");
  expect([drag(38), drag(8.6), drag(0.2)]).toEqual(["8.9 psi a mile", "2.0 psi a mile", "Under 0.1 psi a mile"]);
  expect(drag(200)).toBe("47 psi a mile");
});

test("a mapper's pipe width reads in inches, whatever it was written in", () => {
  expect(wide("300")).toBe("11.8 inches (300 mm)");
  expect(wide("508 mm")).toBe("20 inches (508 mm)");
  expect(wide('30"')).toBe("30 inches");
  expect(wide("24 in")).toBe("24 inches");
  expect(wide("two pipes")).toBe("two pipes");
});

test("the nearest point of a bent line, and the way it runs there", () => {
  const at = nearestOn([0, 0, 10, 0, 10, 10], 12, 4);
  expect([at.x, at.y]).toEqual([10, 4]);
  expect(at.along).toBeCloseTo(Math.PI / 2, 12);
});

test("the grid finds what a search of every link finds", () => {
  const grid = index(net);
  for (const probe of [4000, 20_011, 41_234, 66_000]) {
    const [x, y] = [net.points[net.starts[probe]! * 2]! + 700, net.points[net.starts[probe]! * 2 + 1]! - 400];
    const near = (i: number) => {
      for (let k = net.starts[i]!; k < net.starts[i + 1]! - 1; k++) if (toSegment(x, y, net.points[k * 2]!, net.points[k * 2 + 1]!, net.points[k * 2 + 2]!, net.points[k * 2 + 3]!) < 3000 ** 2) return true;
      return false;
    };
    const found = grid.within(x - 3000, y - 3000, x + 3000, y + 3000);
    for (let i = 0; i < net.links; i++) if (near(i) && !found.has(i)) throw Error(`the grid misses link ${i} near ${probe}`);
  }
});

test("a view fits its box in the clear part of the screen, and the ruler is true", () => {
  const view = fit([0, 0, 1000, 500], 800, 600, [200, 0, 800, 600]);
  const sx = (500 - view.x) * view.scale + 400, sy = 300 - (250 - view.y) * view.scale;
  expect([sx, sy]).toEqual([expect.closeTo(500, 6), expect.closeTo(300, 6)]);
  const { miles, width } = ruler(0.01, 120);
  expect(width).toBeLessThanOrEqual(120);
  expect(width / 0.01 / 1609.344).toBeCloseTo(miles, 9);
});

test("what stands on the ground meets the surface that is drawn", () => {
  // Two cells by two. The middle of each triangle lies on the plane through its own three corners.
  const corners = Float32Array.from([0, 6, 0, 3, 9, 3, 0, 0, 12]), at = (s: number, t: number) => surface(corners, 2, s, t);
  for (let j = 0; j < 3; j++) for (let i = 0; i < 3; i++) expect(at(i / 2, j / 2)).toBe(corners[j * 3 + i]!);
  expect(at(1 / 6, 1 / 6)).toBeCloseTo((0 + 6 + 3) / 3, 5);
  expect(at(1 / 3, 1 / 3)).toBeCloseTo((6 + 3 + 9) / 3, 5);
  // On the split between a cell's two triangles, both give the same height.
  expect(at(0.3, 0.2)).toBeCloseTo(6 + 0.4 * (3 - 6), 5);
  // Past the edge, the edge's own height holds.
  expect(at(-1, 5)).toBe(corners[6]!);
});

/** A picture of `n` by `n` pixels painted by `at`, and the share of a square of it that `found` marks. */
const painting = (n: number, at: (x: number, y: number) => [number, number, number]) => {
  const pixels = new Uint8ClampedArray(n * n * 4);
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) pixels.set([...at(x, y), 255], (y * n + x) * 4);
  return pixels;
};
const marked = (found: Uint8Array, n: number, x0: number, y0: number, x1: number, y1: number) => {
  let sum = 0;
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) sum += found[y * n + x]!;
  return sum / ((x1 - x0) * (y1 - y0));
};
/** Treetops from above: a lit side and a dark side to every crown, four pixels across. */
const treetops = (x: number, y: number): [number, number, number] => ((x >> 1) + (y >> 1)) % 2 ? [38, 52, 34] : [84, 108, 66];

test("trees are told from crops, roads, water and roofs", () => {
  const n = 240, pixels = painting(n, (x, y) => {
    if (x < 120 && y < 120) return treetops(x, y);
    // Dark crops with a pale road through them, beside a field of stubble.
    if (x >= 120 && y < 120) return Math.abs(x - 160) < 3 ? [196, 190, 176] : x > 200 ? [170, 160, 130] : y < 60 ? [72, 104, 62] : [54, 82, 48];
    if (x < 120) return [28, 44, 58]; // water
    if (Math.hypot(x - 180, y - 180) < 5) return treetops(x, y); // one tree in pasture
    return x > 215 ? ((x >> 2) + (y >> 2)) % 2 ? [120, 118, 116] : [205, 203, 200] : [126, 138, 92]; // roofs along the edge
  });
  const found = crowns(pixels, n);
  expect(marked(found, n, 8, 8, 112, 112)).toBeGreaterThan(0.98);
  expect(marked(found, n, 128, 8, 232, 112)).toBe(0);
  expect(marked(found, n, 8, 128, 112, 232)).toBe(0);
  expect(marked(found, n, 178, 178, 183, 183)).toBe(1);
  expect(marked(found, n, 200, 128, 232, 232)).toBe(0);
});

test("the strip over the pipe is opened, and nothing beside it is touched", () => {
  const n = 200, pixels = painting(n, treetops), was = pixels.slice(), found = new Uint8Array(n * n).fill(1);
  clear(pixels, found, n, [[0, 60], [100, 60], [200, 160]], 4);
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const off = x < 100 ? Math.abs(y + 0.5 - 60) : Math.abs(y + 0.5 - (x + 0.5 - 40)) / Math.SQRT2, i = y * n + x;
      if (Math.abs(x - 100) < 8) continue; // the bend
      if (off < 3 && found[i]) throw Error(`a tree is left over the pipe at ${x}, ${y}`);
      if (off < 3 && pixels[i * 4 + 1]! < 110) throw Error(`the treetops still show over the pipe at ${x}, ${y}`);
      if (off > 7 && (!found[i] || pixels[i * 4 + 1] !== was[i * 4 + 1])) throw Error(`the woods beside the pipe changed at ${x}, ${y}`);
    }
});

test("trees are planted where the crowns are, as thickly as woods grow, and kept off what must stay clear", () => {
  const land = { reach: 300, height: () => 12, woods: (x: number) => (x < 0 && x > -300 ? 0.9 : 0) }, keep = (x: number, z: number) => Math.hypot(x, z) < 40;
  const trees = stand(land, mixOf(-77.6, 41.3), keep, 1e6);
  for (const { at: [x, , z] } of trees) if (x >= 0 || keep(x, z)) throw Error(`a tree stands at ${x}, ${z}`);
  const acres = (300 * 600 - (Math.PI * 40 ** 2) / 2) / 4046.86;
  expect(trees.length / acres).toBeGreaterThan(80);
  expect(trees.length / acres).toBeLessThan(100);
  // Thinned, it is the first part of the same list, and even over the ground.
  const few = stand(land, mixOf(-77.6, 41.3), keep, 1000);
  expect(few).toEqual(trees.slice(0, 1000));
  const north = few.filter((t) => t.at[2] < 0).length;
  expect(Math.abs(north - 500)).toBeLessThan(80);
  expect(stand({ ...land, woods: () => 0 }, mixOf(-106.9, 48.6), keep, 1e6)).toEqual([]);
});

test("a long straight run on the map passes through the place chosen on it, on the ground too", () => {
  for (const [lon, lat] of [[-95.2, 30.1], [-81.9, 40.4], [-121, 44]] as const)
    for (const way of [0, 0.8, 1.6, 2.4]) {
      const [x, y] = albers(lon, lat), half = 40_000, run = [x - half * Math.cos(way), y - half * Math.sin(way), x + 1.3 * half * Math.cos(way), y + 1.3 * half * Math.sin(way)];
      const at = nearestOn(run, x, y), plane = flat(...lonlat(at.x, at.y)), path = laid(run, (a, b) => plane.to(...lonlat(a, b)));
      const near = nearestOn(path.flat(), 0, 0);
      expect(Math.hypot(near.x, near.y)).toBeLessThan(0.1);
      expect(path[0]).toEqual(plane.to(...lonlat(run[0]!, run[1]!)));
      expect(path.at(-1)).toEqual(plane.to(...lonlat(run[2]!, run[3]!)));
      // Wide steps far off, so that a line hundreds of miles long stays cheap.
      expect(path.length).toBeLessThan(900);
    }
});
test("the trees seen from above cover the ground under their crowns, and the tallest crown counts", () => {
  // A hundred squares of two metres, with the north-west corner 100 m west and north of the middle.
  const side = 100, metre = 0.5, pixel = (x: number, z: number): [number, number] => [x * metre + 50, z * metre + 50];
  const tree = (x: number, z: number, size: number) => ({ name: "redOak" as const, at: [x, 0, z] as [number, number, number], size, turn: 0, chance: 0, open: false });
  const seen = canopy([tree(20, -30, 1), tree(20, -24, 0.5), tree(-400, 0, 1), tree(99, 99, 1)], { side, metre, pixel });
  const over = (x: number, z: number) => {
    const [px, py] = pixel(x, z), k = (Math.floor(py) * side + Math.floor(px)) * 2;
    return { cover: seen[k]! / 255, top: (seen[k + 1]! * ROOF) / 255 };
  };
  expect(over(20, -30).cover).toBe(1);
  // Tall and low trees stand here together: 36 m for a full-grown one.
  expect(over(20, -25.5).top).toBeCloseTo(36, 0);
  expect(over(20, -23).top).toBeCloseTo(18, 0);
  expect(over(27, -30)).toEqual({ cover: 0, top: 0 });
  expect(over(-20, 30)).toEqual({ cover: 0, top: 0 });
  // About the area of a crown six metres from its trunk to the ends of its limbs, thinning over its outer half.
  let sum = 0;
  for (let k = 0; k < seen.length; k += 2) sum += seen[k]! / 255 / metre ** 2;
  expect(sum).toBeGreaterThan(Math.PI * 9);
  expect(sum).toBeLessThan(2.3 * Math.PI * 36);

  // With the sun in the south-west at a slope of 1, a tree's shade falls to its north-east as far as the tree is tall.
  const slope = Math.SQRT1_2, shade = cast(canopy([tree(0, 0, 1)], { side, metre, pixel }), { side, beam: [-slope * metre, slope * metre] });
  const dark = (away: number, across = 0) => {
    const [px, py] = pixel(slope * (away + across), slope * (across - away));
    return shade[(Math.floor(py) * side + Math.floor(px)) * 2]! / 255;
  };
  for (const away of [12, 20, 30, 34]) expect(dark(away)).toBeGreaterThan(0.9);
  for (const away of [-12, -30, 46, 60]) expect(dark(away)).toBe(0);
  for (const across of [-12, 12]) expect(dark(22, across)).toBe(0);
  // The trunk lets the sun by under the crown, and what lies there is still under it.
  expect(dark(0)).toBe(0);
  expect(shade[(50 * side + 50) * 2 + 1]).toBe(255);
});

test("the hill view stands where the pipe can be seen, through woods, beside them and over a rise", () => {
  const turn = 0.6, across = (x: number, z: number) => z * Math.cos(turn) - x * Math.sin(turn);
  /** Whether a line from the eye to the pipe misses the ground and every crown, 36 m to the top and 5 m about the trunk. */
  const seen = (land: { woods(x: number, z: number): number; height(x: number, z: number): number }) => {
    const { yaw, pitch } = outlook(land, turn, 210), eye = [Math.cos(yaw) * Math.cos(pitch) * 210, 2 + Math.sin(pitch) * 210, Math.sin(yaw) * Math.cos(pitch) * 210] as const;
    for (let s = 0.05; s <= 1; s += 0.005) {
      const x = eye[0] * s, y = 2 + (eye[1] - 2) * s, z = eye[2] * s;
      if (y < land.height(x, z)) return false;
      for (let a = 0; a < 6.28; a += 0.4) if (land.woods(x + 5 * Math.cos(a), z + 5 * Math.sin(a)) && y < land.height(x, z) + 32) return false;
    }
    return true;
  };
  const level = () => 0, none = () => 0, usual = { yaw: turn + Math.PI - 0.82, pitch: 0.2 };
  expect(outlook({ woods: none, height: level }, turn, 210)).toEqual(usual);
  // Deep woods but for the strip over the pipe, straight and then bent forty metres off.
  const strip = (x: number, z: number) => (Math.abs(across(x, z)) < 8 ? 0 : 1);
  const bent = (x: number, z: number) => (Math.hypot(x, z) < 40 ? strip(x, z) : Math.abs(z - Math.sign(z) * 40 * Math.sin(turn)) < 8 ? 0 : 1);
  for (const woods of [strip, bent, (x: number, z: number) => (across(x, z) > 8 ? 1 : 0), (x: number, z: number) => (across(x, z) < -8 ? 1 : 0)]) expect(seen({ woods, height: level })).toBe(true);
  // A ridge 25 m high where the usual place would look through it.
  const ridge = (x: number, z: number) => 25 * Math.exp(-(((x - 90 * Math.cos(usual.yaw)) ** 2 + (z - 90 * Math.sin(usual.yaw)) ** 2) / 900));
  expect(seen({ woods: none, height: ridge })).toBe(true);
});
test("the lines abroad stay in their own countries and carry their licence", () => {
  const packed = readFileSync(join(import.meta.dir, "../../data/openstreetmap/canada-mexico.geojson.gz"));
  const source = JSON.parse(new TextDecoder().decode(Bun.gunzipSync(packed)));
  const terms = JSON.stringify({ ...source, features: [] });
  expect(terms).toContain("OpenStreetMap contributors");
  expect(terms).toContain("Open Database License");
  const away = abroad(source);
  expect(away.links).toBeGreaterThan(1000);
  expect(away.starts[away.links]! * 2).toBe(away.points.length);
  for (let i = 0; i < away.links; i++) {
    const first = away.starts[i]! * 2, [lon, lat] = lonlat(away.points[first]!, away.points[first + 1]!), { country, layer, way } = away.about[i]!;
    expect(LAYERS).toContain(layer);
    // Canada's southernmost land lies at 41.7 N, and Mexico's northernmost at 32.7 N.
    if (country === "CA" ? lat < 41.6 || lon > -52 : lat > 32.8 || lon < -118) throw Error("way " + way + " lies outside " + country);
  }
});

test("a line abroad names a line on the federal map only where the two nearly touch", () => {
  const source = JSON.parse(new TextDecoder().decode(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/openstreetmap/canada-mexico.geojson.gz")))));
  const tied = abroad(source).about.filter((a) => a.meets);
  // Fewer than a third may be there by chance.
  expect(source.ties.by_chance).toBeLessThan(source.ties.met / 3);
  expect(tied.flatMap((a) => a.meets!).length).toBe(source.ties.met);
  for (const { metres, company } of tied.flatMap((a) => a.meets!)) if (metres > 500 || !company) throw Error(company + " at " + metres);
});

test("Canada's points: in Canada or on its border, and a border flow agrees with the line across it", () => {
  const canada: Canada = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/canada.json"), "utf8"));
  expect(canada.year).toBe(facts.year);
  for (const p of canada.points) {
    if (p.lat < 42 || p.lat > 70 || p.lon > -52 || p.lon < -141 || !p.flows.length) throw Error(p.name);
    for (const f of p.flows) if (!(f.volume > 0) || !/^(north|south|east|west)/.test(f.way)) throw Error(p.name + " " + f.way);
  }
  // Northern Border takes over from Foothills at Monchy. EIA counts what comes in there and Canada what goes out.
  const monchy = canada.points.find((p) => p.name === "Monchy")!, out = (monchy.flows[0]!.volume * 1000) / 86400;
  const link = Array.from({ length: net.gas }, (_, i) => i).filter((i) => /^Northern Border/.test(facts.companies[net.company[i]!]!.name));
  const [x, y] = albers(monchy.lon, monchy.lat), gap = (i: number) => {
    const n = nearestOn(net.points.subarray(net.starts[i]! * 2, net.starts[i + 1]! * 2), x, y);
    return Math.hypot(n.x - x, n.y - y);
  };
  const nearest = link.reduce((a, b) => (gap(b) < gap(a) ? b : a));
  expect(gap(nearest)).toBeLessThan(5000);
  expect(Math.abs(now.flow[nearest]!) / out).toBeCloseTo(1, 1);
});

test("gas runs east out of the Rockies on Rockies Express, and out of the Permian", () => {
  // Gas once came in beyond the Cheyenne hub, which left this line empty there, and none of Texas's came in out west.
  const BCF = 28316846.592 / 86400;
  const lon = (k: number) => lonlat(net.points[k * 2]!, net.points[k * 2 + 1]!)[0];
  const eastward = (west: number, east: number) => {
    let sum = 0, all = 0;
    for (let i = 0; i < net.gas; i++) {
      if (!/^Rockies Express/.test(facts.companies[net.company[i]!]!.name)) continue;
      const a = lon(net.starts[i]!), b = lon(net.starts[i + 1]! - 1);
      if (Math.min(a, b) < west || Math.max(a, b) > east) continue;
      sum += now.flow[i]! * (b - a);
      all += Math.abs(b - a);
    }
    // Most of the stretch is really there to be read.
    expect(all).toBeGreaterThan((east - west) * 0.7);
    return sum / all / BCF;
  };
  // From the hub to Peetz, on to the Nebraska line, and across Nebraska. Billion cubic feet a day.
  for (const [west, east] of [[-104.7, -103.1], [-103, -101], [-101, -96]] as const) if (!(eastward(west, east) > 0.5)) throw Error(`${eastward(west, east)} between ${-west} and ${-east} W`);

  const made = facts.districts.TX!.made;
  expect(Object.values(made).reduce((s, v) => s + v, 0)).toBeCloseTo(1, 2);
  // Districts 7C, 8 and 8A are the Permian of Texas. The box takes in New Mexico's side too, which only adds to it.
  const permian = made.RTX07C! + made.RTX08! + made.RTX08A!;
  expect(permian).toBeGreaterThan(0.3);
  let out = 0;
  for (let p = 0; p < flow.places; p++) {
    const [x, y] = lonlat(flow.arrays.x![p]! * net.unit, flow.arrays.y![p]! * net.unit);
    if (x > -105 && x < -100.5 && y > 30 && y < 33.6) out += flow.arrays.put![p]! / BCF;
  }
  expect(out).toBeGreaterThan((permian * facts.accounts.TX!.production!) / 365);
});

test("a reported flow reads as a sentence, in the units its trade uses", () => {
  const f = { way: "south", trade: "export", product: "", layer: "gas", volume: 72288 } as const;
  expect(past(f)).toEqual(["South, leaving Canada", "2.55 billion ft³ a day"]);
  expect(past({ ...f, product: "domestic light / ngl", layer: "crude", trade: "intracanada / export", way: "east & south", volume: 333.9 })).toEqual(["Domestic light and gas liquids: east and south, within Canada and leaving it", "2,100,000 barrels a day"]);
});

test("companies carry their whole names, and a trunk line keeps its trunk size", () => {
  const names = facts.companies.map((c) => c.name);
  expect(new Set(names).size).toBe(names.length);
  expect(names).not.toContain("Midstream Partners");
  expect(facts.companies.find((c) => c.name === "Magellan Midstream Partners")!.miles.products).toBeGreaterThan(6800);
  // ETC Tiger reported 196 of its 198 miles as 42 inches.
  const tiger = names.indexOf("ETC Tiger Pipeline");
  let all = 0, wide = 0;
  for (let i = 0; i < net.gas; i++) {
    if (net.company[i] !== tiger) continue;
    all += net.miles[i]!;
    if (net.inches[i] === 42) wide += net.miles[i]!;
  }
  expect(all).toBeGreaterThan(0);
  expect(wide / all).toBeGreaterThan(0.97);
});

test("a spot is named by the state it is in, whatever line runs through it", () => {
  const states: Record<string, number[][]> = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/states.json"), "utf8"));
  const at = (lon: number, lat: number) => {
    const [x, y] = albers(lon, lat);
    return Object.keys(states).filter((c) => states[c]!.some((ring) => within(ring, x / 100, y / 100)));
  };
  expect(at(-106.878, 48.632)).toEqual(["MT"]);
  expect(at(-93.6, 41.6)).toEqual(["IA"]);
  expect(at(-87.6, 46.3)).toEqual(["MI"]); // the Upper Peninsula, a ring of its own
  expect(at(-105.5, 51)).toEqual([]); // Saskatchewan
  expect(at(-90, 27.5)).toEqual([]); // the Gulf
});

test("a line's panel has what its company filed at the border it passes over, or else at the nearest of its state", () => {
  const middle = (l: number) => [0, 1].map((k) => (net.points[2 * net.starts[l]! + k]! + net.points[2 * net.starts[l + 1]! - 2 + k]!) / 2) as [number, number];
  const named = (name: string) => facts.companies.findIndex((c) => c.name === name), at = (l: number) => filingAt(facts.filed, net, l, ...middle(l));
  let checked = 0;
  for (const f of facts.filed)
    for (const l of f.from ? f.links : []) {
      const got = at(l)!;
      expect(got.links).toContain(l);
      // Where a line passes over two borders at once, it is the one with the most gas.
      expect(Math.abs(got.filed)).toBeGreaterThanOrEqual(Math.abs(f.filed));
      checked++;
    }
  expect(checked).toBeGreaterThan(400);
  // Rockies Express takes gas west out of Ohio. Its lines in Indiana have that border or the one with Illinois, whichever is nearer.
  const rex = named("Rockies Express Pipeline"), pair = (f?: { from: string; to: string }) => f && `${f.from}-${f.to}`;
  const inside = [...Array(net.gas).keys()].filter((l) => net.company[l] === rex && net.states[net.state[l]!] === "IN");
  expect(new Set(inside.map((l) => pair(at(l))))).toEqual(new Set(["IL-IN", "IN-OH"]));
  // A company that sends nothing over a border has nothing to say.
  const gulf = net.company.findIndex((c, l) => l < net.gas && c === named("Gulf Coast Express"));
  expect(gulf).toBeGreaterThanOrEqual(0);
  expect(at(gulf)).toBeUndefined();
});

test("what a company's lines can carry over a border is EIA's figure or its own report's, and they are full from a hundredth under it", () => {
  const mine = facts.rooms.filter((r) => r.border !== undefined), at = (r: (typeof mine)[number], part: number) => mostOver(flow, r, Float64Array.from(flow.arrays.room!, (v) => -part * v));
  expect(mine.length).toBe(flow.arrays.room!.length);
  let own = 0;
  for (const r of mine) {
    const filed = Math.abs(facts.filed.find((f) => f.who === r.who && f.from === r.from && f.to === r.to)?.filed ?? 0) / 0.365, room = at(r, 0.5);
    expect(Math.abs(room.most / MMCFD / Math.max(r.room, filed) - 1)).toBeLessThan(0.01);
    expect(room.own).toBe(room.most / MMCFD > 1.001 * r.room);
    own += Number(room.own);
    expect([at(r, 0.98).full, at(r, 0.995).full, at(r, 1.3).full]).toEqual([false, true, true]);
  }
  expect(own).toBeGreaterThan(0);
  expect(own).toBeLessThan(mine.length / 10);
  // Before the solver has answered nothing is known to be full.
  expect(mostOver(flow, mine[0]!, []).full).toBe(false);
});

test("Mountain Valley files nothing, and its panel has what it was built for all the same", () => {
  const room = facts.rooms.find((r) => r.who === "MOUNTAIN VALLEY")!, link = room.links![0]!, [x, y] = [net.points[net.starts[link]! * 2]!, net.points[net.starts[link]! * 2 + 1]!];
  expect(filingAt(facts.filed, net, link, x, y)).toBeUndefined();
  expect(roomAt(facts.rooms, net, link, x, y)).toBe(room);
  expect(mostOver(flow, room, [])).toMatchObject({ own: false, full: false });
  expect(mostOver(flow, room, []).most / MMCFD).toBeCloseTo(2000, 1);
  // Nor has a line whose company never leaves its state.
  const home = facts.companies.findIndex((c, k) => !facts.rooms.some((r) => r.links?.some((l) => net.company[l] === k)) && c.miles.gas), its = net.company.indexOf(home);
  expect(roomAt(facts.rooms, net, its, x, y)).toBeUndefined();
});

test("the flows drawn are fitted to what the companies filed, and the scores say how far off they are", () => {
  const sum = (of: (f: (typeof facts.filed)[number]) => number) => facts.filed.reduce((n, f) => n + Math.abs(of(f)), 0);
  const { filed, years } = facts.checks;
  expect(sum((f) => f.solved - f.filed) / sum((f) => f.filed)).toBeCloseTo(filed.fitted_error, 3);
  expect(filed.fitted_error).toBeLessThan(0.1);
  expect(filed.error).toBeLessThan(filed.physics_error);
  expect(filed.carried).toBeGreaterThan(0.95);
  expect(Object.keys(years).sort()).toEqual(["2022", "2023", "2024"]);
  for (const y of Object.values(years)) expect(y.error).toBeLessThan(y.physics_error);
});

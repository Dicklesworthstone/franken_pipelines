/** The crude oil on the page: what a place on a line carries, how fast, and how the map's marks show it. scripts/national/test_crude.py tests how it is shared out. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { crudeFile, flowing, here, rubs } from "./crude";
import { type Facts, flowFile, lines, unpack } from "./data";
import { FlowNet } from "./flow";
import { basis, bore, oilFlow, onList } from "./look";
import { valve } from "./surge";

const read = (path: string) => new Uint8Array(readFileSync(join(import.meta.dir, "../..", path)));
const raw = unpack(Bun.gunzipSync(read("data/national/lines.bin.gz"))), net = lines(raw), oil = crudeFile(unpack(Bun.gunzipSync(read("data/national/crude.bin.gz"))));
const facts: Facts = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/facts.json"), "utf8"));
const year = flowing(oil, net, -1);
/** The longest link of a line by its number in the federal drawing, and its middle point. */
function middle(feature: number) {
  let link = -1;
  for (let i = oil.first; i < oil.first + oil.links; i++) if (raw.arrays.feature![i] === feature && (link < 0 || net.miles[i]! > net.miles[link]!)) link = i;
  const k = (net.starts[link]! + net.starts[link + 1]!) >> 1;
  return { link, x: net.points[k * 2]!, y: net.points[k * 2 + 1]! };
}
const at = (feature: number, month = -1) => {
  const { link, x, y } = middle(feature);
  return here(oil, net, link, x, y, month);
};
const KEYSTONE = 47, SPEARHEAD = 19, PEGASUS = 78, LAKEHEAD = 4, DAKOTA = 185;

test("the crude file has every crude line of the map, and its parts follow one another", () => {
  expect(oil.links).toBe(Array.from(net.layer).filter((l) => l === 1).length);
  expect(net.layer[oil.first]).toBe(1);
  expect(net.layer[oil.first - 1]).toBe(0);
  for (let k = 0; k < oil.links; k++) {
    if (oil.from[oil.start[k]!] !== 0 || oil.to[oil.start[k + 1]! - 1] !== 65535) throw Error(`link ${k} isn't covered`);
    for (let p = oil.start[k]! + 1; p < oil.start[k + 1]!; p++) if (oil.from[p] !== oil.to[p - 1]) throw Error(`part ${p} of link ${k} leaves a gap`);
  }
  expect(oil.start[oil.links]).toBe(oil.parts);
});

test("a place on a line has the flow of its own part", () => {
  // A link with several parts, picked at its two ends.
  let k = 0;
  while (oil.start[k + 1]! - oil.start[k]! < 3) k++;
  const link = k + oil.first, a = net.starts[link]! * 2, b = net.starts[link + 1]! * 2 - 2;
  expect(here(oil, net, link, net.points[a]!, net.points[a + 1]!, -1).part).toBe(oil.start[k]!);
  expect(here(oil, net, link, net.points[b]!, net.points[b + 1]!, -1).part).toBe(oil.start[k + 1]! - 1);
  // And each month its own: the year is the mean of them, each by its days.
  const days = Array.from({ length: 12 }, (_, m) => new Date(oil.year, m + 1, 0).getDate());
  expect(days.reduce((sum, d, m) => sum + d * at(DAKOTA, m).barrels, 0) / 365).toBeCloseTo(at(DAKOTA).barrels, -1);
  expect(at(DAKOTA, 0).barrels).not.toBe(at(DAKOTA, 6).barrels);
});

test("oil's speed is its flow over the room in its pipes", () => {
  // By hand for Keystone's 36-inch pipe, 0.8915 m inside: a barrel is 0.158987 m³ and a day 86,400 seconds.
  const k = at(KEYSTONE);
  expect(k.sizes).toEqual([36]);
  expect(k.speed).toBeCloseTo((k.barrels * 0.158987) / 86400 / 0.62428, 3);
  expect(k.quickest).toBeCloseTo(k.speed, 9);
  expect(k.canada).toBeGreaterThan(0.9);
  expect([k.most, k.by]).toEqual([630_000, "the Canada Energy Regulator"]);
  // Nothing on the map goes faster than Wink to Webster, full at 1.5 million barrels a day in 36 inches: 9.9 mph. Here is every part in every month.
  const speeds = rubs(oil, net).filter((_, i) => i % 4 === 0);
  expect(speeds.length).toBe(13 * oil.parts);
  expect(Math.max(...speeds) * 2.236936).toBeCloseTo((1.5e6 * 0.158987) / 86400 / 0.62428 * 2.236936, 1);
});

test("pipes side by side lose the same pressure, by the shipped solver", async () => {
  const solver = await FlowNet.open(read("flow/dist/flow.wasm"), flowFile(unpack(Bun.gunzipSync(read("data/national/flow.bin.gz")))));
  const s = at(SPEARHEAD), [wide, thin] = s.sizes as [number, number];
  expect([wide, thin]).toEqual([36, 24]);
  const fast = Math.abs(s.quickest), slow = fast * Math.sqrt(bore(thin) / bore(wide));
  // Between them they carry all of it.
  expect((Math.PI / 4) * (fast * bore(wide) ** 2 + slow * bore(thin) ** 2)).toBeCloseTo((Math.abs(s.barrels) * 0.158987294928) / 86400, 6);
  const [a, b] = solver.friction(Float64Array.of(fast, bore(wide), 850, 8e-3, slow, bore(thin), 850, 8e-3));
  // Friction's factor is a little more in the thin pipe, where the oil is less stirred.
  expect(b! / a!).toBeGreaterThan(1);
  expect(b! / a!).toBeLessThan(1.15);
  // The page asks for it in this order: the year, then each month, and part by part.
  const all = rubs(oil, net), row = (6 + 1) * oil.parts + s.part, july = at(SPEARHEAD, 6);
  expect(all.length).toBe(13 * oil.parts * 4);
  expect([...all.subarray(row * 4, row * 4 + 2)]).toEqual([Math.abs(july.quickest), bore(36)]);
});

test("a line that carries nothing says why, and its marks stand still", () => {
  const p = at(PEGASUS), { link } = middle(PEGASUS);
  expect([p.barrels, p.runs]).toEqual([0, false]);
  expect(p.why).toEqual(["Pegasus", "no company files it with FERC for 2025"]);
  expect([year.barrels[link - oil.first], year.motion[(link - oil.first) * 2 + 1]]).toEqual([0, 0]);
  // And so does one with only a trickle: it isn't a way that oil is sent.
  for (let m = -1; m < 12; m++) {
    const { barrels, motion } = flowing(oil, net, m);
    barrels.forEach((v, k) => {
      if ((v === 0) !== (motion[k * 2 + 1] === 0) || Math.abs(motion[k * 2 + 1]!) > 1) throw Error(`link ${k} in month ${m}: ${v} barrels, marks at ${motion[k * 2 + 1]}`);
    });
  }
  const miles = year.barrels.reduce((sum, v, k) => sum + (v ? net.miles[k + oil.first]! / 1000 : 0), 0);
  // The page counts a line that has oil moving in any month.
  expect(miles).toBeLessThanOrEqual(facts.crude.moving);
  expect(miles).toBeGreaterThan(0.9 * facts.crude.moving);
});

test("marks go the way of the oil, and pass from one link to the next without a jump", () => {
  // Both of these are drawn from south to north: Lakehead's oil comes down from Canada, and Dakota Access's goes south-east.
  const { link } = middle(LAKEHEAD), k = link - oil.first, a = net.starts[link]! * 2, b = net.starts[link + 1]! * 2 - 2;
  const south = net.points[b + 1]! < net.points[a + 1]!;
  expect(Math.sign(year.motion[k * 2 + 1]!)).toBe(south ? 1 : -1);
  let met = 0;
  for (let i = 0; i < oil.links; i++) {
    const next: number[] = [];
    for (let j = 0; j < oil.links; j++) if (j !== i && net.a[j + oil.first] === net.b[i + oil.first]) next.push(j);
    // Where one link alone goes on from the end of another, and oil runs on through both.
    const others = Array.from({ length: oil.links }, (_, j) => j).filter((j) => j !== i && [net.a[j + oil.first], net.b[j + oil.first]].includes(net.b[i + oil.first]));
    if (next.length !== 1 || others.length !== 1 || !(year.barrels[i]! > 0) || !(year.barrels[next[0]!]! > 0)) continue;
    met++;
    const end = year.motion[i * 2]! + (net.miles[i + oil.first]! / 1000) * 1.609344;
    if (Math.abs(year.motion[next[0]! * 2]! - end) > 0.01) throw Error(`the marks jump ${year.motion[next[0]! * 2]! - end} km from link ${i} to ${next[0]}`);
  }
  expect(met).toBeGreaterThan(30);
});

test("a valve has the side that the oil comes from before it", () => {
  const { link } = middle(KEYSTONE), from = net.starts[link]! * 2, until = net.starts[link + 1]! * 2;
  // A third of the way along the link as it is drawn.
  const p = net.points.subarray(from, until), far = [0];
  for (let i = 2; i < p.length; i += 2) far.push(far.at(-1)! + Math.hypot(p[i]! - p[i - 2]!, p[i + 1]! - p[i - 1]!));
  const i = far.findIndex((d) => d >= far.at(-1)! / 3), part = far[i]! / far.at(-1)!, metres = net.miles[link]! * 1.609344;
  const first = (speed: number) => {
    const v = valve(net, link, p[i * 2]!, p[i * 2 + 1]!, speed, 4.5e-5), of = (column: number) => v.room[8 + column * v.pieces]!;
    return { long: of(2), speed: of(5), from: of(0) };
  };
  expect(first(1).long / metres).toBeCloseTo(part, 3);
  expect(first(-1).long / metres).toBeCloseTo(1 - part, 3);
  expect([first(-1).speed, first(-1).from]).toEqual([1, 0]);
});

test("flows of oil and the source of its pipe read as a person would say them", () => {
  expect([353_780, -9_949, 9_950, 240].map(oilFlow)).toEqual(["354,000 barrels a day", "9,900 barrels a day", "10,000 barrels a day", "200 barrels a day"]);
  expect([basis(9), onList(9)]).toEqual(["Pipe, as its company files it", true]);
  // Of the country's crude lines, those of Form 6's filers are most.
  const { filed, miles, moving, unused, still }: Facts["crude"] = facts.crude;
  expect(filed / miles).toBeGreaterThan(0.6);
  expect(moving + unused + still.reduce((sum, s) => sum + s.miles, 0)).toBeCloseTo(miles, 0);
});

/** A valve slammed shut on real oil lines: the drawn network cut for the solver, and what the shipped solver says of it. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { type Facts, flowFile, LAYERS, lines, unpack } from "./data";
import { FlowNet } from "./flow";
import { bore } from "./look";
import { LIQUID, moving } from "./oil";
import { atValve, TAKE, valve, wash } from "./surge";

const read = (path: string) => new Uint8Array(readFileSync(join(import.meta.dir, "../..", path)));
const net = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz"))));
const facts: Facts = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/facts.json"), "utf8"));
const file = flowFile(unpack(Bun.gunzipSync(read("data/national/flow.bin.gz"))));
const solver = await FlowNet.open(read("flow/dist/flow.wasm"), file);
const oil = moving(net, facts).of;

/** The longest link of a company's crude or fuel, its middle, and how fast its oil moves. */
function longest(name: string, layer: "crude" | "products") {
  const c = facts.companies.findIndex((x) => x.name === name), l = LAYERS.indexOf(layer);
  let link = -1;
  for (let i = net.gas; i < net.links; i++) if (net.company[i] === c && net.layer[i] === l && (link < 0 || net.miles[i]! > net.miles[link]!)) link = i;
  const k = (net.starts[link]! + net.starts[link + 1]!) >> 1;
  return { link, x: net.points[k * 2]!, y: net.points[k * 2 + 1]!, speed: oil.get(c * LAYERS.length + l)!.speed };
}
const slam = (at: ReturnType<typeof longest>) => {
  const v = valve(net, at.link, at.x, at.y, at.speed, file.head.rough);
  return { v, s: solver.wave(v.room, v.places, v.pieces, v.marks) };
};
/** Friction's share of ρv²/2 for each bore of length, by Haaland's formula, which the solver doesn't use. */
const friction = ({ rho, mu }: { rho: number; mu: number }, d: number, v: number) => (-1.8 * Math.log10((file.head.rough / d / 3.7) ** 1.11 + (6.9 * mu) / (rho * v * d))) ** -2;
const colonial = longest("Colonial Pipeline Co", "products");
const three = [colonial, longest("Plains All American Pipeline", "crude"), longest("Enbridge", "crude")].map((at) => ({ at, ...slam(at) }));
const { v, s } = three[0]!;

test("the jump at the valve is Joukowsky's and a third of what friction took, at the speed of sound in a steel pipe", () => {
  for (const { at, v, s } of three) {
    const liquid = LIQUID[LAYERS[net.layer[at.link]!] as "crude" | "products"], { rho, sound } = liquid, u = at.speed, d = bore(net.inches[at.link]!);
    const held = sound / Math.sqrt(1 + (rho * sound ** 2 * 78) / 207e9);
    expect(s.sound).toBeCloseTo(held, 6);
    // While the valve shuts, over a time T, the oil that still arrives packs the line behind it. What reaches the valve at T
    // met the wave halfway through, where the line stood higher by friction over c·T/2. On its way down it crosses liquid
    // slowing evenly from u to rest, which takes a third of that back: 1/2 − 1/6 of friction over c·T is left. The wave
    // itself slows the liquid it runs into a little less than this says, so the solver comes out just under: 0.94, 0.93 and
    // 0.96 of that third on these lines when this was written. The jump is the largest change while the valve shuts, and with
    // no tank near enough to send an echo back in that time, the pressure climbs until T.
    const whole = rho * held * u, taken = ((friction(liquid, d, u) * rho * u ** 2) / 2 / d) * held * TAKE.shut;
    const packed = (s.jump - whole) / (taken / 3);
    expect(packed).toBeGreaterThan(0.9);
    expect(packed).toBeLessThan(1);
    expect(atValve(v, s, 0)).toBe(0);
    expect(atValve(v, s, TAKE.shut) / s.jump).toBeCloseTo(1, 1);
  }
});

test("the film has a number for every mark, and nothing has moved before the wave could reach it", () => {
  expect(s.frames).toBe(TAKE.length / TAKE.frame + 1);
  expect(s.film.length).toBe(s.frames * v.marks);
  expect(s.film.every(Number.isFinite)).toBe(true);
  expect(s.film.subarray(0, v.marks).every((p) => p === 0)).toBe(true);
  // A stroke's ends are marks of one picture.
  expect(v.strokes.reduce((most, x, i) => (i % 6 > 3 ? Math.max(most, x) : most), 0)).toBeLessThanOrEqual(v.marks - 1);
  for (const seconds of [4, 30, 90]) {
    const lit = wash(v, s, seconds);
    expect(lit.length).toBeGreaterThan(0);
    for (let i = 0; i < lit.length; i += 8) {
      // Straight across country is shorter than along the line, so a wave can't be drawn further off than it has run.
      const off = Math.hypot((lit[i]! + lit[i + 2]!) / 2 - colonial.x, (lit[i + 1]! + lit[i + 3]!) / 2 - colonial.y);
      if (off > seconds * s.sound * 1.02 + 4000) throw Error(`${off.toFixed(0)} m away after ${seconds} s`);
    }
  }
  expect(wash(v, s, 0)).toEqual([]);
});

test("the front fades with distance as friction says, on lines of any size", () => {
  // Half is gone after 2·ln3·c·D/(f·v) of one long pipe. Real ones change size and branch, which only takes more.
  for (const { at, s } of three) {
    const d = bore(net.inches[at.link]!);
    const f = friction(LIQUID[LAYERS[net.layer[at.link]!] as "crude" | "products"], d, at.speed), plain = (2 * Math.log(3) * s.sound * d) / (f * at.speed);
    if (!s.half) expect(plain).toBeGreaterThan(0.7 * s.sound * TAKE.length);
    else expect(s.half).toBeLessThan(1.35 * plain);
  }
});

test("beside a tank the valve's rise is Michaud's, and no more on top than the friction the stopped oil gives back", () => {
  // The tank's echo is home long before the valve has shut, so the rise is what the valve stops in the time there and back:
  // 2ρLv/T. As the oil slows it also gives back the pressure friction took over that length, all of it once it is still.
  let seen = 0;
  for (let i = net.gas; i < net.links && seen < 40; i += 7) {
    const u = oil.get(net.company[i]! * LAYERS.length + net.layer[i]!)?.speed, k = net.starts[i]! * 2;
    if (!u || net.miles[i]! < 3) continue;
    const v = valve(net, i, net.points[k]!, net.points[k + 1]!, u, file.head.rough), of = (column: number) => v.room[8 + column * v.pieces]!;
    // Only a line that starts at a tank, 500 m before the valve.
    if (v.room[8 + 7 * v.pieces + of(1)] !== 2) continue;
    seen++;
    const room = Float64Array.from(v.room);
    [room[6], room[7]] = [TAKE.shut, TAKE.step];
    const { film, frames } = solver.wave(room, v.places, v.pieces, v.marks);
    const rise = Math.max(...Array.from({ length: frames }, (_, f) => film[f * v.marks]!));
    const liquid = LIQUID[LAYERS[net.layer[i]!] as "crude" | "products" | "hgl"], long = of(2), d = of(3);
    const michaud = (2 * liquid.rho * long * u) / TAKE.shut, taken = (friction(liquid, d, u) * long * liquid.rho * u ** 2) / 2 / d;
    expect(rise).toBeGreaterThan(michaud);
    expect(rise).toBeLessThan(michaud + taken);
  }
  expect(seen).toBe(40);
});

test("a valve at the very end of a line can be followed, whether others join there or not", () => {
  const p = net.points, joined = new Map<number, number>();
  const mine = Array.from({ length: net.links }, (_, i) => i).filter((i) => i >= net.gas && net.company[i] === net.company[colonial.link] && net.layer[i] === net.layer[colonial.link]);
  for (const i of mine) for (const q of [net.a[i]!, net.b[i]!]) joined.set(q, (joined.get(q) ?? 0) + 1);
  let alone = 0, met = 0;
  for (const link of mine) {
    for (const [q, k] of [[net.a[link]!, net.starts[link]! * 2], [net.b[link]!, net.starts[link + 1]! * 2 - 2]] as const) {
      if (joined.get(q) === 1 ? alone++ > 5 : met++ > 5) continue;
      const { s } = slam({ ...colonial, link, x: p[k]!, y: p[k + 1]! });
      expect(s.jump).toBeGreaterThan(0);
      expect(s.film.every(Number.isFinite)).toBe(true);
    }
  }
  expect(alone).toBeGreaterThan(5);
  expect(met).toBeGreaterThan(5);
  expect(() => solver.wave(new Float64Array(3), 1, 1, 1)).toThrow("don't describe");
}, 60_000);

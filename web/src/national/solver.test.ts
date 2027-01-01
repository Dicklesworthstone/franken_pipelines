/** The solver as the page runs it: the shipped wasm on the shipped network. Its physics has its own tests in web/flow. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { calendar } from "./calendar";
import { type Facts, flowFile, lines, unpack } from "./data";
import { FlowNet } from "./flow";
import { LIQUID } from "./oil";
import { MMCFD, PSI } from "./look";

const read = (path: string) => new Uint8Array(readFileSync(join(import.meta.dir, "../..", path)));
const file = flowFile(unpack(Bun.gunzipSync(read("data/national/flow.bin.gz"))));
const year = calendar(unpack(Bun.gunzipSync(read("data/national/months.bin.gz"))), file.places);
const facts: Facts = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/facts.json"), "utf8"));
const net = await FlowNet.open(read("flow/dist/flow.wasm"), file);
const start = { flows: net.flows(), pressures: net.pressures(), ...net.totals() };
const HOUR = 3600;
/** The great lines of Canada. */
const EIGHT = ["TransCanada PipeLines", "NOVA Gas", "Foothills", "Westcoast", "Alliance Pipeline", "Enbridge Gas", "TransGas", "Trans Québec"];
const TEN = ["Transcontinental Gas", "Tennessee Gas", "Texas Eastern", "Rockies Express", "El Paso Natural", "Florida Gas", "Northern Border", "ANR Pipeline", "Gas Transmission", "Columbia Gas Tr"];

/** How far these flows are from the data build's, as a part of all that flows. */
const apart = (flows: Float64Array) => {
  let off = 0, all = 0;
  for (let r = 0; r < file.runs; r++) {
    off += Math.abs(flows[r]! - file.flow[r]!);
    all += Math.abs(file.flow[r]!);
  }
  return off / all;
};
const SAME = 0.02;
/** The country's own runs come first, and then Canada's, and the joints between them last. */
const NORTH = file.head.north as { places: number; runs: number; joints: number; towns: string[] };

test("it finds the flows that the data build's own solver found", () => {
  // Two programs, in Rust and in Python. They share the pipes and the loads, but the Rust one lets friction ease with speed.
  expect(apart(start.flows)).toBeLessThan(SAME);
});

test("the drives are what bring it to the fitted flows", async () => {
  const { drive: _, ...arrays } = file.arrays;
  const alone = apart((await FlowNet.open(read("flow/dist/flow.wasm"), { ...file, arrays })).flows());
  // Without them it doesn't find those flows, and they close at least four fifths of what is between.
  expect(alone).toBeGreaterThan(SAME);
  expect(apart(start.flows)).toBeLessThan(alone / 5);
}, 60_000);

test("Mountain Valley takes gas from West Virginia to Virginia, and no more than the 2 billion cubic feet a day it was built for", () => {
  const map = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz")))), mine = facts.companies.findIndex((c) => c.name === "Mountain Valley Pipeline");
  const links = Array.from({ length: map.gas }, (_, i) => i).filter((i) => map.company[i] === mine), run = (i: number) => file.run[i]! - 1;
  expect(links.reduce((n, i) => n + map.miles[i]!, 0) / 1000).toBeCloseTo(304, -1);
  let most = 0;
  for (const i of links) {
    const [a, b] = [map.starts[i]!, map.starts[i + 1]! - 1].map((k) => map.points[k * 2 + 1]!), q = (start.flows[run(i)] ?? 0) * (file.sign[i] ? -1 : 1);
    if (map.inches[i] !== 42 || map.known[i] !== 5) throw Error(`link ${i} is ${map.inches[i]} inches, from ${map.known[i]}`);
    // Its north end is the higher on the map. A piece of a mile or two may bend the other way.
    if (map.miles[i]! > 5000 && Math.sign(q) !== Math.sign(a! - b!)) throw Error(`link ${i} runs ${q} from ${a} to ${b}`);
    most = Math.max(most, Math.abs(q) / MMCFD);
  }
  // EIA's own accounts for the two states need 1.1 to 1.5 billion a day over the border that its report leaves out.
  expect(most).toBeGreaterThan(1100);
  expect(most).toBeLessThan(2000);
});

test("a company's lines carry no more over a border than they have room for, but where the gas has no other way, in the year and in every month", () => {
  const most = file.arrays.room!, mountain = facts.rooms.find((r) => r.who === "MOUNTAIN VALLEY")!;
  expect(most.length).toBeGreaterThan(250);
  const past = () => {
    const over = net.over(), beyond = [...most].map((room, g) => Math.max(0, Math.abs(over[g]!) - room)).filter((by, g) => by > 0.05 * most[g]!);
    // It was built for 2 billion cubic feet a day.
    expect(Math.abs(over[mountain.border!]!) / MMCFD).toBeLessThan(2000);
    return { borders: beyond.length, by: Math.round(beyond.reduce((n, by) => n + by, 0) / MMCFD) };
  };
  const seen = [past()];
  for (let m = 0; m < 12; m++) {
    net.load(year.put(m), year.push(m));
    seen.push(past());
  }
  net.load(file.arrays.put!);
  // Without the limits it was up to 23 borders and 2,600 million cubic feet a day over what their lines can carry.
  for (const { borders, by } of seen) if (borders > 12 || by > 1300) throw Error(JSON.stringify(seen));
}, 900_000);

test("what crosses between the US and Canada is what EIA measured there, over the year and in every month", () => {
  const { crossings } = facts.north, most = Math.max(...crossings.map((c) => Math.abs(c.into_us)));
  expect(NORTH.towns).toEqual(crossings.map((c) => c.town));
  const off = (want: (c: (typeof crossings)[number]) => number) => {
    const q = net.flows().subarray(NORTH.joints);
    expect(q.length).toBe(crossings.length);
    return Math.max(...crossings.map((c, i) => Math.abs(q[i]! * 0.0864 - want(c)))) / most;
  };
  expect(off((c) => c.into_us)).toBeLessThan(0.001);
  for (let m = 0; m < 12; m++) {
    net.load(year.put(m), year.push(m));
    expect(off((c) => c.months[m]!), `month ${m + 1}`).toBeLessThan(0.001);
  }
  net.load(file.arrays.put!);
}, 900_000);

test("a line shut in Alberta is felt in Montana within the day, and in Texas not at all", () => {
  // The Mainline's busiest stretch, at Empress. What leaves Canada at Port of Morgan comes off just before it.
  const map = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz")))), state = new Map<string, Set<number>>();
  let busiest = -1;
  for (let i = 0; i < map.gas; i++) {
    const r = file.run[i]! - 1, s = map.states[map.state[i]!]!;
    if (r < 0) continue;
    for (const p of [file.a[r]!, file.b[r]!]) if (p < NORTH.places) state.set(s, (state.get(s) ?? new Set()).add(p));
    if (i >= map.north[0] && facts.companies[map.company[i]!]!.name.startsWith("TransCanada") && (busiest < 0 || Math.abs(start.flows[r]!) > Math.abs(start.flows[busiest]!))) busiest = r;
  }
  const day = () => {
    for (let i = 0; i < 48; i++) net.run(HOUR / 2);
    const now = net.pressures();
    net.reset();
    return now;
  };
  const left = day();
  net.shut(busiest, true);
  const shut = day(), lost = (s: string) => Math.max(...[...state.get(s)!].map((p) => left[p]! - shut[p]!)) / PSI;
  expect(lost("MT")).toBeGreaterThan(200);
  expect(lost("TX")).toBeLessThan(1);
}, 300_000);

test("what comes into each place goes out of it", () => {
  const left = Float64Array.from(file.arrays.put!);
  let most = 0;
  for (let r = 0; r < file.runs; r++) {
    left[file.a[r]!]! -= start.flows[r]!;
    left[file.b[r]!]! += start.flows[r]!;
    most = Math.max(most, Math.abs(start.flows[r]!));
  }
  expect(Math.max(...left.map(Math.abs))).toBeLessThan(most * 1e-4);
});

/** Every place holds no more than its lines may, and at least half of that. */
function within(pressures: ArrayLike<number>, when: string) {
  const top = file.arrays.top!;
  for (let i = 0; i < file.places; i++) {
    const share = pressures[i]! / PSI / top[i]!;
    if (!(share >= 0.4999 && share <= 1.0001)) throw Error(`${pressures[i]! / PSI} psi at place ${i}, which may hold ${top[i]}, in ${when}`);
  }
}

test("each line runs at its own pressure: Gulfstream far above the rest, and none above its own limit", () => {
  const top = file.arrays.top!, map = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz"))));
  expect(Math.max(...top)).toBe(2180);
  // Every place has the limit of a published paper, or the 1,000 psi that the map supposes.
  const papers = new Set([1000, ...facts.limits.map((l) => l.psi)]);
  for (const t of top) if (!papers.has(t)) throw Error(`${t} psi is nobody's figure`);
  // A line's gas is never denser than its own paper allows, whatever joins it.
  let held = 0;
  for (let i = 0; i < map.gas; i++) {
    const r = file.run[i]! - 1;
    if (r < 0 || !map.limit[i]) continue;
    const most = facts.limits[map.limit[i]! - 1]!.psi, mean = (start.pressures[file.a[r]!]! + start.pressures[file.b[r]!]!) / 2 / PSI;
    if (mean > most * 1.0001) throw Error(`link ${i} runs at ${mean} psi and may hold ${most}`);
    held += map.miles[i]! / 1000;
  }
  expect(Math.abs(held / (facts.totals.gas.limited + facts.north.limited) - 1)).toBeLessThan(0.05);
});

test("pressures stay between the lowest and highest it is told to hold", () => {
  within(start.pressures, "the year");
  expect(start.delivered).toBeCloseTo(1, 9);
  expect(start.power).toBeGreaterThan(0);
});

test("compressors burn less than the country's pipelines report burning, and no station most of it", () => {
  // At a third of the fuel's heat turned into work and 1,036 Btu in a cubic foot. The model moves gas for the least work
  // there is, and EIA's figure takes in local mains too, so the model must come out under it, but not at next to nothing.
  // That figure is for the US, so the work is that of the US runs. Canada's stations list no power.
  const powers = net.powers(), ours = powers.subarray(0, NORTH.runs), work = ours.reduce((n, w) => n + w, 0);
  const fuel = (work * 365 * 86400 * 3) / (1036 * 1055.056) / 1e9;
  expect(fuel).toBeGreaterThan(facts.pipeline_fuel / 10);
  expect(fuel).toBeLessThan(facts.pipeline_fuel);
  const most = Math.max(...powers);
  expect(most / start.power).toBeLessThan(0.043);
  // Only a run that needs several stations in a row may take more than the listing of the one place it ends in.
  const into = new Float64Array(file.places), listed = file.arrays.pumping!;
  ours.forEach((w, r) => (into[start.flows[r]! < 0 ? file.a[r]! : file.b[r]!]! += w));
  const past = [...into].filter((w, p) => listed[p]! > 1 && w > (listed[p]! - 1) * 745.7 * 1.001);
  expect(past.length).toBeLessThan(12);
  // The stations that really stand there do most of the work, none counted for more than it has. The rest is supposed.
  const real = into.reduce((sum, w, p) => sum + (listed[p]! > 1 ? Math.min(w, (listed[p]! - 1) * 745.7) : 0), 0);
  expect(real / work).toBeGreaterThan(0.5);
  // Transco's at Appomattox does the lifting on its stretch, where one supposed 14 miles upstream once left it under 2% of its power.
  const [appomattox] = facts.stations.filter((s) => s.name === "No. 170 Appomattox");
  expect(into[appomattox!.place!]! / (appomattox!.hp! * 745.7)).toBeGreaterThan(0.5);
});

/** Steps the network on and gives the gas that came from nowhere, over the most that moves in a step. */
function made(steps: number, need = 1, step = HOUR, put: ArrayLike<number> = file.arrays.put!) {
  const through = Array.from(put).reduce((s, v) => s + Math.max(0, v), 0) * step;
  let worst = 0;
  for (let h = 0; h < steps; h++) {
    const was = net.totals().pack;
    net.step(step);
    const got = net.served();
    let moved = 0;
    for (let i = 0; i < file.places; i++) moved += put[i]! * got[i]! * (put[i]! < 0 ? need : 1);
    worst = Math.max(worst, Math.abs(net.totals().pack - was - moved * step) / through);
  }
  return worst;
}

test("whatever is shut, every cubic foot is accounted for", () => {
  const busy = [...start.flows.keys()].sort((a, b) => Math.abs(start.flows[b]!) - Math.abs(start.flows[a]!));
  for (const r of busy.slice(0, 20)) net.shut(r, true);
  expect(made(12)).toBeLessThan(1e-4);
  net.pressures().forEach((p, i) => {
    if (!(p > 0 && p < 1.05 * file.arrays.top![i]! * PSI)) throw Error(`${p / PSI} psi at place ${i}`);
  });
  net.reset();
  net.need(1.5);
  expect(made(6, 1.5)).toBeLessThan(1e-4);
  net.reset();
}, 900_000); // some 15 seconds of work, and far longer on a busy machine

test("left alone it doesn't drift, and a shut trunk line empties what lies beyond it", () => {
  // Past forty rounds it is going round in a circle, and halves the step. With nothing touched there is nothing to go round for.
  expect(net.step(HOUR)).toBeLessThanOrEqual(40);
  expect(Math.abs(net.totals().pack / start.pack - 1)).toBeLessThan(1e-7);
  net.reset();

  // The run with the most flow in the country.
  let run = 0;
  for (let r = 0; r < file.runs; r++) if (Math.abs(start.flows[r]!) > Math.abs(start.flows[run]!)) run = r;
  const [up, down] = start.flows[run]! > 0 ? [file.a[run]!, file.b[run]!] : [file.b[run]!, file.a[run]!];
  net.shut(run, true);
  net.step(HOUR);
  const now = net.pressures();
  expect(net.flows()[run]).toBe(0);
  expect(now[up]!).toBeGreaterThan(start.pressures[up]!);
  expect(now[down]!).toBeLessThan(start.pressures[down]!);

  net.reset();
  // Put back, it is as it was opened, to the last bit.
  expect(net.totals().pack).toBe(start.pack);
  expect(net.flows()).toEqual(start.flows);
  expect(net.pressures()).toEqual(start.pressures);
}, 60_000);

test("shutting the busiest line of any of ten companies takes few rounds, and no step many", () => {
  const map = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz")))), busiest = new Map<string, number>();
  for (let i = 0; i < file.links; i++) {
    const r = file.run[i]! - 1, who = TEN.find((name) => facts.companies[map.company[i]!]!.name.startsWith(name));
    if (r >= 0 && who && !(Math.abs(start.flows[r]!) <= Math.abs(start.flows[busiest.get(who)!]!))) busiest.set(who, r);
  }
  expect(busiest.size).toBe(10);
  let all = 0;
  for (const r of busiest.values()) {
    net.reset();
    net.shut(r, true);
    for (const rounds of [net.step(600), net.step(600)]) {
      expect(rounds).toBeLessThanOrEqual(40);
      all += rounds;
    }
  }
  net.reset();
  expect(all).toBeLessThanOrEqual(143);
}, 300_000);

test("behind a shut line gas stops within 5% of what each line may hold", () => {
  // The ten companies' busiest lines and those of Canada's eight, and the twenty busiest of all, each shut for twelve hours by the half hour.
  const most = file.arrays.top!, map = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz")))), flows = start.flows, shut = new Set<number>();
  for (const name of [...TEN, ...EIGHT]) {
    let best = -1;
    for (let i = 0; i < file.links; i++) {
      const r = file.run[i]! - 1;
      if (r >= 0 && facts.companies[map.company[i]!]!.name.startsWith(name) && (best < 0 || Math.abs(flows[r]!) > Math.abs(flows[best]!))) best = r;
    }
    shut.add(best);
  }
  for (const r of [...flows.keys()].sort((x, y) => Math.abs(flows[y]!) - Math.abs(flows[x]!)).slice(0, 20)) shut.add(r);
  for (const r of shut) {
    net.reset();
    net.shut(r, true);
    let rounds = 0;
    for (let i = 1; i <= 24; i++) {
      rounds += net.step(HOUR / 2);
      const now = net.pressures();
      for (let p = 0; p < file.places; p++) if (now[p]! > 1.05 * most[p]! * PSI) throw Error(`with run ${r} shut for ${i / 2} hours place ${p} holds ${Math.round(now[p]! / PSI)} psi of ${most[p]}`);
    }
    expect(rounds).toBeLessThanOrEqual(240);
  }
  net.reset();
}, 1_800_000);

test("a cold day draws the pipes down", () => {
  net.need(1.25);
  net.step(HOUR);
  expect(net.totals().pack).toBeLessThan(start.pack);
  net.reset();
}, 60_000);

test("the page's half hour is three steps of ten minutes, and they come nearer to one-minute steps than one step does", () => {
  for (const need of [1.25, 0.6]) {
    const hour = (go: () => unknown) => {
      net.reset();
      net.need(need);
      go();
      return net.pressures();
    };
    const times = (n: number, seconds: number) => () => {
      for (let i = 0; i < n; i++) net.step(seconds);
    };
    const fine = hour(times(60, 60)), off = (p: Float64Array) => p.reduce((n, v, i) => n + Number(Math.abs(v - fine[i]!) > 5 * PSI), 0);
    const page = hour(() => [net.run(HOUR / 2), net.run(HOUR / 2)]);
    expect(page).toEqual(hour(times(6, 600)));
    expect(off(page)).toBeLessThan(off(hour(times(2, HOUR / 2))) / 2);
  }
  net.reset();
}, 300_000);

test("a day goes by in the page's steps wherever the Demand slider is put, and with each company's busiest line shut", () => {
  const day = (need: number) => expect(made(144, need, 600)).toBeLessThan(1e-4);
  for (const need of [0.6, 0.8, 1.25, 1.6]) {
    net.need(need);
    day(need);
    net.reset();
  }
  const map = lines(unpack(Bun.gunzipSync(read("data/national/lines.bin.gz"))));
  for (const name of [...TEN, ...EIGHT]) {
    let busiest = -1;
    for (let i = 0; i < file.links; i++) {
      const r = file.run[i]! - 1;
      if (r >= 0 && facts.companies[map.company[i]!]!.name.startsWith(name) && (busiest < 0 || Math.abs(start.flows[r]!) > Math.abs(start.flows[busiest]!))) busiest = r;
    }
    net.shut(busiest, true);
    day(1);
    net.reset();
  }
}, 1_800_000);

test("the Demand slider moves the day wherever it is put, by the half hour", () => {
  // Its two ends, the places between where the network once couldn't settle, and an ordinary one on each side.
  for (const need of [0.6, 0.65, 0.7, 0.85, 1.15, 1.25, 1.45, 1.6]) {
    net.need(need);
    expect(made(4, need, HOUR / 2)).toBeLessThan(1e-4);
    // Less asked for packs the pipes, and more draws them down.
    expect(Math.sign(net.totals().pack - start.pack)).toBe(Math.sign(1 - need));
    net.reset();
  }
}, 900_000);

test("days of cold settle, and no full state border pumps gas back uphill", () => {
  const { border, across, height, put } = file.arrays;
  const over = [...new Set(Array.from(border!, (_, k) => Math.abs(across![k]!) - 1))];
  const tilt = (r: number) => Math.tanh((9.80665 * (height![file.b[r]!]! - height![file.a[r]!]!)) / file.head.zrt);
  // At half as much again the solver once gave up after twenty hours, and at a quarter more after 45.
  for (const [need, step, steps] of [[1.5, HOUR / 2, 48], [1.25, HOUR, 54]] as const) {
    net.need(need);
    for (let s = 1; s <= steps; s++) {
      expect(made(1, need, step, put!)).toBeLessThan(1e-4);
      const p = net.pressures(), q = net.flows(), power = net.powers();
      for (const r of over) {
        // What pressure and height would have the gas do, against what it does. A line that ran the other way at rest has been turned round.
        const head = p[file.a[r]!]! ** 2 * (1 - tilt(r)) - p[file.b[r]!]! ** 2 * (1 + tilt(r));
        if (start.flows[r]! * q[r]! < 0 && head * q[r]! < 0 && power[r] === 0 && Math.abs(q[r]!) > 1e-3) {
          throw Error(`at ${need}, hour ${(s * step) / HOUR}, run ${r} carries ${(q[r]! / MMCFD).toFixed(1)} MMcf/d back uphill over a border`);
        }
      }
    }
    net.reset();
  }
}, 1_800_000);

test("every month balances, and with its busiest line shut runs on with no gas made or lost", () => {
  for (let m = 0; m < 12; m++) {
    const put = year.put(m);
    net.load(put, year.push(m));
    const flows = net.flows(), left = Float64Array.from(put);
    let run = 0;
    for (let r = 0; r < file.runs; r++) {
      left[file.a[r]!]! -= flows[r]!;
      left[file.b[r]!]! += flows[r]!;
      if (Math.abs(flows[r]!) > Math.abs(flows[run]!)) run = r;
    }
    expect(Math.max(...left.map(Math.abs))).toBeLessThan(Math.abs(flows[run]!) * 1e-4);
    within(net.pressures(), `month ${m + 1}`);
    net.shut(run, true);
    expect(made(4, 1, HOUR / 2, put)).toBeLessThan(1e-4);
  }
  // And back to the year, as it was.
  net.load(file.arrays.put!);
  expect(net.totals().pack).toBeCloseTo(start.pack, -2);
}, 900_000);

test("friction on oil is Darcy's, with Colebrook's factor", () => {
  // Main lines and a small branch, for each liquid. Colebrook's equation is solved here by itself, by repeating it.
  for (const [v, bore, { rho, mu }] of [[1.24, 0.99, LIQUID.products], [0.76, 1.19, LIQUID.crude], [2, 0.74, LIQUID.crude], [1.2, 0.16, LIQUID.hgl]] as const) {
    const re = (rho * v * bore) / mu;
    let f = 0.02;
    for (let i = 0; i < 50; i++) f = (-2 * Math.log10(file.head.rough / bore / 3.7 + 2.51 / (re * Math.sqrt(f)))) ** -2;
    const [got] = net.friction(Float64Array.of(v, bore, rho, mu));
    expect(Math.abs(got! / ((f / bore) * rho * v * v * 0.5) - 1)).toBeLessThan(0.02);
  }
  expect([...net.friction(Float64Array.of(0, 0.5, 850, 8e-3))]).toEqual([0]);
});

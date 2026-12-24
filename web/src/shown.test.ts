/** What the page says about the engine's answers, and the odd inputs a visitor can give its figures. */
import { expect, test } from "bun:test";
import { join } from "node:path";
import { Engine, type Printed } from "./client/engine";
import { page } from "./content";
import { line, shaped, spell } from "./figures/outage";
import { lit } from "./figures/terminal";

const load = async (name: string) => Engine.fromBytes(await Bun.file(join(import.meta.dir, `../engine/dist/${name}.wasm`)).arrayBuffer());
const [engine, cli] = await Promise.all([load("engine"), load("terminal")]);
const typed = (line: string) => cli.call<Printed>(line);
const filed = (name: string) => Bun.file(join(import.meta.dir, "../filings", name));
type Pipe = [id: number, cost0: string, cost1: string, miles0: string, miles1: string];

test("index review: the restated 2019 costs move the proposal by 0.47 points", async () => {
  const { proposal, final } = (await filed("oil-index.json").json()) as Record<"proposal" | "final", { ppi: [string, string]; rows: Pipe[] }>;
  expect(final.ppi).toEqual(proposal.ppi);
  const costs = new Map(final.rows.map((r) => [r[0], r[1]]));
  const restated = proposal.rows.map((r): Pipe => [r[0], costs.get(r[0]) ?? r[1], r[2], r[3], r[4]]);
  const moved = engine.oilIndex(proposal.ppi, restated).differential - engine.oilIndex(proposal.ppi, proposal.rows).differential;
  expect(moved.toFixed(2)).toBe("0.47");
});

test("ceiling: a $12.50 rate is an exact tie in July 2021", () => {
  const tie = engine.ceiling(125_000, 994_188);
  expect([tie.lower, tie.upper, tie.single]).toEqual([124_273, 124_274, null]);
});

test("filing reader: a blank total is read, and only that year goes unchecked", async () => {
  const xml = await filed("page-700.xml").text();
  const blank = engine.filing(xml.replace(">237552</ferc:CostOfService>", "></ferc:CostOfService>"));
  expect(blank.checks.map((c) => c.year)).toEqual(["2024"]);
});

test("gas accounts: company, system and year name one row each", async () => {
  const gas = await filed("gas-accounts.json").json();
  const { rows } = engine.gasCensus(Date.parse("2027-01-01") / 1000, gas.files["ferc2-xbrl-2025.zip"], gas.rows);
  expect(new Set(rows.map((r) => `${r[0]}/${r[7]}/${r[1]}`)).size).toBe(rows.length);
  expect([...new Set(rows.map((r) => r[7]))].sort()).toEqual([1, 2]);
});

test("command line: a line is parsed before it is answered", () => {
  for (const line of ["fpline question list --bogus", 'fpline tariff search "unclosed', "fpline time gasday show --date 2027-13-45"]) expect(typed(line)).toMatchObject({ kind: "rejected", exit: 2 });
  expect(typed("fpline time gasday show --date=2027-03-13")).toMatchObject({ kind: "gasday", body: { hours: 23 } });
  for (const line of ["fpline robot-docs", "fpline robot-docs --noun tariff"]) expect(typed(line)).toMatchObject({ kind: "commands", exit: 0 });
  for (const id of ["", "--id ", "id --id "]) expect(typed(`fpline explain ${id}FPLINE-REF-403`)).toMatchObject({ kind: "refusal", body: { code: 403 } });
  expect(typed("fpline explain FPLINE-REF-381")).toMatchObject({ kind: "retired", body: { now: [301] } });
});

test("command line: every command the page shows is one the parser takes", () => {
  const html = page().replaceAll("&quot;", '"');
  const chips = [...html.matchAll(/data-run="(fpline[^"]*)"/g)].map((m) => m[1]!);
  const printed = [...html.matchAll(/<code>([\s\S]*?)<\/code>/g)].map((m) => m[1]!.replace(/<[^>]+>/g, "").replace(/^\$ /, "")).filter((line) => /^fpline( |$)/.test(line));
  const shown = new Set([...chips, ...printed]);
  expect(shown.size).toBeGreaterThan(8);
  for (const line of shown) {
    const { exit, body } = typed(line);
    // One example is misspelled to show what happens. A bare command name only lacks its arguments.
    const taken = line.includes("--yaer") ? exit === 2 : exit === 0 || body === "required argument is missing";
    expect([line, taken ? "taken" : body]).toEqual([line, "taken"]);
  }
});

test("terminal: JSON keeps its own quotes, and quotes inside a string are curled", () => {
  const html = lit({ 'a "b"': ["x:", 'say "yes"', "1 < 2"], n: 1 });
  expect(html.replace(/<[^>]+>/g, "").replaceAll("&quot;", '"').replace(/\s+/g, " ")).toBe('{ "a “b”": [ "x:", "say “yes”", "1 &lt; 2" ], "n": 1 }');
  expect(html.match(/class="k"/g)?.length).toBe(2);
});

test("quality bank: the light shipper is always due more, and the exact difference is within a cent of the two payments", () => {
  for (const density of [850, 900, 1000])
    for (const sulfur of [50, 200, 335, 400]) {
      const { settled } = engine.quality(50, true, [
        { id: "Light", barrels: 1000, density: 800, sulfur: 0 },
        { id: "Heavy", barrels: 1000, density, sulfur },
      ]);
      if ("code" in settled) throw Error(`refused with ${settled.code}`);
      const left = settled.entries.reduce((n, e) => n + e.cents, 0);
      expect(left).toBeGreaterThan(0);
      expect(Math.abs(left - settled.residual)).toBeLessThanOrEqual(1);
    }
});

test("station outage: the page states what the engine works out, and a longer stop is never kinder to the city", () => {
  const run = (hours: number, take: number) => shaped(engine.hydroDay(line(hours, take)));
  const day = run(2, 910);
  const wait = day.below! - 2;
  expect(page()).toContain(`<em class="g">${spell(wait)}</em> later`);
  expect(page()).toContain(`${Math.round(wait * 60)} min`);
  // The pipe gives up gas while the station is down, and the city is lowest after it has fallen below its contract.
  expect(day.drawn).toBeGreaterThan(0);
  expect(day.low.at).toBeGreaterThan(day.below!);
  // With the station running, nothing moves.
  const steady = run(0, 910);
  expect([steady.below, Math.round(steady.drawn * 1000)]).toEqual([null, 0]);
  for (const take of [700, 850, 1000]) {
    const lows = [0, 0.5, 2, 6, 12].map((hours) => run(hours, take).low.psi);
    expect(lows).toEqual([...lows].sort((a, b) => b - a));
  }
}, 60_000); // it solves 17 days, more than the usual 5 seconds on a busy machine

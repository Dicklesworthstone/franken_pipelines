/** The bridge against answers this repository already pins in its own tests. */
import { expect, test } from "bun:test";
import { join } from "node:path";
import { Engine, type Printed, Refused, type Settlement } from "./client/engine";

const engine = await Engine.fromBytes(await Bun.file(join(import.meta.dir, "../engine/dist/engine.wasm")).arrayBuffer());
const refusal = (f: () => unknown) => {
  try {
    f();
  } catch (e) {
    if (e instanceof Refused) return e.code;
    throw e;
  }
  return "answered";
};
const sum = (n: number[]) => n.reduce((x, y) => x + y, 0);

test("ceiling: crates/fpline-tariff/tests/ceiling.rs", () => {
  const c = engine.ceiling(13_906, 1_019_976);
  expect([c.single, c.remainder, c.denominator, c.tie]).toEqual([14_184, 786_256, 1_000_000, false]);
  expect(engine.ceiling(13_906, 1_019_955).single).toBe(14_183);
  expect(engine.ceiling(13_906, 1_020_028).single).toBe(14_185);
  const tie = engine.ceiling(1, 1_500_000);
  expect([tie.lower, tie.upper, tie.single, tie.tie]).toEqual([1, 2, null, true]);
  expect(refusal(() => engine.ceiling(13_906, 1_019_976, "CAD"))).toBe(182);
});

test("gas day: 23, 24 and 25 hours", () => {
  expect(["2026-03-07", "2026-03-08", "2026-10-31", "2026-11-01"].map((d) => engine.gasDay(d).hours)).toEqual([23, 24, 25, 24]);
  const day = engine.gasDay("2027-03-14");
  expect(day.cycles.map((c) => c.name)).toEqual(["Timely", "Evening", "Intraday 1", "Intraday 2", "Intraday 3"]);
  // crates/fpline-time/tests/time_core.rs: 2027-03-14 Timely nominations close at 19:00 UTC the day before.
  expect(new Date(day.cycles[0]!.nominations.unix * 1000).toISOString()).toBe("2027-03-13T19:00:00.000Z");
});

test("apportionment: ka_liq_04 in crates/fpline-batch/tests/ka_liq_bd_161.rs", () => {
  const shippers = [
    { id: "REG-1", regular: true, history: 60_000, nominated: 70_000 },
    { id: "REG-2", regular: true, history: 30_000, nominated: 50_000 },
    ...[1, 2, 3, 4, 5].map((i) => ({ id: `NEW-${i}`, regular: false, history: 0, nominated: 5_000 })),
  ];
  const a = engine.apportion(100_000, 100, 25, shippers);
  const got = Object.fromEntries(a.rows.map((r) => [r.id, r.awarded]));
  expect([got["REG-1"], got["REG-2"], got["NEW-3"]]).toEqual(["60000.00", "30000.00", "2000.00"]);
  expect([a.pct, a.awarded, a.swap_passed]).toEqual(["31.0345", "100000.00", true]);
  const b = engine.apportion(100_000, 100, 10, shippers);
  expect(b.rows.find((r) => r.id === "REG-1")!.awarded).toBe("63333.33");
});

test("quality bank: ka_liq_02 in the same file", () => {
  const tenders = [
    { id: "A", barrels: 1000, density: 800, sulfur: 0 },
    { id: "B", barrels: 1000, density: 1000, sulfur: 200 },
  ];
  const q = engine.quality(50, true, tenders);
  expect([q.density, q.api, q.sulfur, q.mean_api, q.mean_api_refusal, q.volume_sulfur, q.gap]).toEqual([
    "900.0", "25.57", "1.1111", "27.53", 765, "1.0000", "0.1111",
  ]);
  expect(q.settled).toMatchObject({ entries: [{ id: "A", cents: 55_556 }, { id: "B", cents: -44_444 }], residual: 11_111 });
  expect(engine.quality(50, false, tenders).settled).toMatchObject({ code: 155 });
});

test("allocation sums to the meter, and a correction posts only the difference", () => {
  for (const method of ["prorata", "ranked", "swing", "oba"]) {
    const a = engine.allocate({ method, measured: 100, corrected: 97, scheduled: [60, 25, 20] });
    expect(sum(a.first.rows)).toBe(100);
    const second = a.second as Settlement;
    expect(sum(second.rows)).toBe(97);
    expect(sum(second.deltas)).toBe(-3);
    expect(second.predecessor).toBe(a.first.digest);
  }
  const late = engine.allocate({ method: "prorata", measured: 100, corrected: 97, late: true, scheduled: [60, 40] });
  expect(late.second).toMatchObject({ code: 142 });
});

test("lost gas: a negative reading is about the meters, and no cause may be named", () => {
  expect([engine.lauf(1200, "screen"), engine.lauf(-400, "screen"), engine.lauf(null, "screen")]).toEqual([
    "NonNegative", "MeasurementDominated", "Missing",
  ]);
  expect(refusal(() => engine.lauf(1200, "cause"))).toBe(104);
  expect(refusal(() => engine.lauf(1200, "balance"))).toBe(146);
});

test("refund: worked_8a in crates/fpline-tariff/tests/refund_accrual.rs", () => {
  const [row] = engine.refund({
    collected: 46, low: 43, high: 43, daily: 500_000, bps: 700, reserve: 5_500_000, from: "2027-08-01", days: 366, cuts: ["2028-09-29"],
  });
  expect([row!.principal_low, row!.interest_low, row!.total_low, row!.short_low]).toEqual([
    549_000_000, 26_144_117, 575_144_117, "2028-07-20",
  ]);
});

test("batches: halfway through a 96-mile line, the tail is ten miles behind the head", () => {
  const [mid] = engine.train(96, 1000, 4000, 12 * 60, [{ id: "A", barrels: 10_000 }]);
  expect([mid!.head, mid!.tail]).toEqual(["48.000", "38.000"]);
});

test("evidence: the weakest input sets the ceiling, and a state replaces the number", () => {
  const ok = (source: string) => ({ source, condition: "current" });
  const not = (condition: string) => ({ source: "measured", condition });
  expect(engine.evidence("physical", [ok("measured"), ok("measured")])).toMatchObject({ ceiling: "Measured", knowledge: "Known", shown: "value" });
  expect(engine.evidence("physical", [ok("measured"), ok("assumed")])).toMatchObject({ ceiling: "Assumed", knowledge: "Estimated" });
  expect(engine.evidence("physical", [ok("measured"), not("withheld")])).toMatchObject({ shown: "state", blocking: "NotObservable", code: 202 });
  expect(engine.evidence("physical", [ok("measured"), not("stale")])).toMatchObject({ blocking: "Stale", code: 206 });
});

test("evidence: every source, condition and purpose has an answer", () => {
  for (const purpose of ["physical", "filed", "prediction"])
    for (const source of ["measured", "reported", "calibrated", "uncalibrated", "assumed", "assertion"])
      for (const condition of ["current", "stale", "withheld", "notyet"]) {
        const a = engine.evidence(purpose, [{ source, condition }]);
        // A bare assertion supports nothing, however fresh it is.
        const usable = condition === "current" && source !== "assertion";
        expect(a.shown).toBe(usable ? "value" : "state");
        if (!usable) expect(a.blocking).toBeString();
      }
  // A calibrated model counts for prediction, and a filing for what was filed.
  const ceiling = (purpose: string, source: string) => engine.evidence(purpose, [{ source, condition: "current" }]).ceiling;
  expect([ceiling("prediction", "calibrated"), ceiling("physical", "calibrated")]).toEqual(["ModelledCalibrated", "Uncalibrated"]);
  expect([ceiling("filed", "reported"), ceiling("physical", "reported")]).toEqual(["Reported", "Uncalibrated"]);
});

/* ---------- Public filings ---------- */

const filed = (name: string) => Bun.file(join(import.meta.dir, "../filings", name));
type Pipe = [id: number, cost0: string, cost1: string, miles0: string, miles1: string];
const index = (await filed("oil-index.json").json()) as Record<"proposal" | "final", { ppi: [string, string]; filed: string; rows: Pipe[] }>;

test("oil index: FERC's own workbook cells, digit for digit", () => {
  for (const [name, eligible, kept] of [["proposal", 196, 156], ["final", 195, 155]] as const) {
    const { ppi, rows, filed } = index[name];
    const a = engine.oilIndex(ppi, rows);
    expect([a.eligible, a.retained]).toEqual([eligible, kept]);
    expect(a.differential.toPrecision(15)).toBe((Number(filed) * 100).toPrecision(15));
  }
  // A changed cost has to change the answer.
  const { ppi, rows } = index.proposal;
  const nudged = rows.map((r, i): Pipe => (i ? r : [r[0], r[1], String(Number(r[2]) * 1.2), r[3], r[4]]));
  expect(engine.oilIndex(ppi, nudged).differential).not.toBe(engine.oilIndex(ppi, rows).differential);
});

test("ceiling chain: the worked example in FERC's October 2024 order, footnote 73", () => {
  const walk = (by: number[]) => by.reduce((units, m) => engine.ceiling(units, m).single!, 50_000);
  expect(walk([984_288, 1_087_107, 1_133_194, 1_012_647])).toBe(61_394); // FERC prints $6.13941
  expect(walk([994_188, 1_097_007, 1_143_094, 1_022_547])).toBe(63_739);
});

test("gas accounts: every Form 2 page 520 in the file", async () => {
  const gas = await filed("gas-accounts.json").json();
  const count = (cut: string) => engine.gasCensus(Date.parse(cut) / 1000, gas.files["ferc2-xbrl-2025.zip"], gas.rows);
  const all = count("2027-01-01T00:00:00Z");
  expect([all.filed_arithmetic, all.complete_receipts, all.missing_line_32, all.rows.length]).toEqual([[205, 205], [198, 205], 11, 216]);
  // Nothing filed after the cut may be counted.
  const early = count("2026-01-01T00:00:00Z");
  expect([early.filed_arithmetic, early.rows.length]).toEqual([[104, 104], 109]);
  expect(early.rows.every((r) => r[1] === 2024)).toBe(true);
});

test("filing reader: a whole Page 700, and three ways to break it", async () => {
  const xml = await filed("page-700.xml").text();
  const doc = engine.filing(xml);
  expect([doc.facts.length, doc.contexts, doc.units]).toEqual([46, 4, 3]);
  expect(doc.checks.map((c) => Math.abs(c.gap_cents) < 100)).toEqual([true, true]);
  for (const f of doc.facts) expect(xml.slice(f.at, f.at + f.raw.length)).toBe(f.raw);
  const edited = engine.filing(xml.replace(">166044<", ">266044<"));
  expect(edited.sha256).not.toBe(doc.sha256);
  expect(Math.round(Math.abs(edited.checks.find((c) => c.year === "2025")!.gap_cents) / 100)).toBe(100_000);
  const why = (text: string) => {
    try {
      engine.filing(text);
    } catch (e) {
      return (e as Refused).message.split("|")[1];
    }
    return "read";
  };
  expect(why(xml.replace("</ferc:CostOfService>", "</ferc:CostOfServise>"))).toBe("MalformedXml");
  expect(why(xml.replace(">166044<", ">16604x<"))).toBe("InvalidFact");
  expect(why(xml.replaceAll("OperatingAndMaintenanceExpenses", "OperatingCosts"))).toBe("UnknownConcept");
});

test("forecast seal: opens for the sealed forecast and for nothing else", () => {
  const f = { mean: 1.021, sd: 0.012, words: "purple otter" };
  const s = engine.seal(f);
  expect(engine.unseal(s, f, 1.021)!).toBeLessThan(engine.unseal(s, f, 1.06)!);
  for (const changed of [{ mean: 1.022 }, { sd: 0.013 }, { words: "purple otters" }]) expect(refusal(() => engine.unseal(s, { ...f, ...changed }, 1.0263))).not.toBe("answered");
});

test("command line: the CLI's own parser, with what it accepts and what it won't", async () => {
  const terminal = await Engine.fromBytes(await Bun.file(join(import.meta.dir, "../engine/dist/terminal.wasm")).arrayBuffer());
  const run = (line: string) => terminal.call<Printed>(line);
  expect((run("fpline").body as { verbs: unknown[] }).verbs.length).toBeGreaterThan(90);
  expect(run("fpline ratebase screen run --recipe pct_discovery --year 2026")).toMatchObject({ kind: "accepted", exit: 0, body: { arguments: { recipe: "pct_discovery", year: 2026 } } });
  expect(run("fpline ratebase screen run --recipe pct_discovery --yaer 2026")).toMatchObject({ kind: "rejected", exit: 2 });
  expect(run("fpline time gasday show --date 2027-03-13")).toMatchObject({ kind: "gasday", body: { hours: 23 } });
  expect(run("fpline tariff ceiling fly")).toMatchObject({ kind: "rejected", exit: 2 });

  // Every example the catalog prints works when it is typed here, and a flag it doesn't have is refused.
  const { verbs } = run("fpline robot-docs").body as { verbs: { examples: { argv: string[] }[] }[] };
  const quoted = (word: string) => (/[\s;"'{]/.test(word) ? JSON.stringify(word) : word);
  const typed = (argv: string[]) => run(argv.map(quoted).join(" ")).exit;
  const examples = verbs.flatMap((v) => v.examples.map((x) => x.argv));
  expect(examples.length).toBeGreaterThan(200);
  expect(examples.filter((argv) => typed(argv) !== 0)).toEqual([]);
  expect(examples.filter((argv) => typed([...argv, "--no-such-flag", "1"]) !== 2)).toEqual([]);

  // A value typed without its flag is read as the option it stands for, and the line is checked as usual.
  expect(run("fpline gate show GATE-CORE-02")).toMatchObject({ kind: "accepted", exit: 0, body: { verb: "gate.show", arguments: { gate_id: "GATE-CORE-02" } } });
  expect(run('fpline reg show "18 CFR 342.3" --as-of 2025-07-01')).toMatchObject({ kind: "accepted", body: { arguments: { cite: "18 CFR 342.3", as_of: "2025-07-01" } } });
  expect(run('fpline reg show "18 CFR 342.3"')).toMatchObject({ kind: "rejected", exit: 2, body: "required argument is missing" });
  expect(run("fpline gate show GATE-CORE-02 GATE-RB-01")).toMatchObject({ kind: "rejected", exit: 2 });
  expect(run("fpline world show --json --human")).toMatchObject({ kind: "rejected", exit: 2 });
  expect(run("fpline time gasday show 2027-03-13 --zone America/Chicago")).toMatchObject({ kind: "gasday", body: { hours: 23 } });
  expect(run("fpline world explain FPLINE-REF-182")).toMatchObject({ kind: "refusal", body: { code: 182 } });
});

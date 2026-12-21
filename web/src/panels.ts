/** Graphics drawn when the site is built: the chapter openers and the still figures. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { Engine } from "./client/engine";
import { commands, crates, plannedByLayer, plannedCrates, refusals, sources } from "./data";
import { escape, grouped, icon, panel } from "./parts";

const engine = await Engine.fromBytes(readFileSync(join(resolve(import.meta.dir, ".."), "engine/dist/engine.wasm")));

/* ---------- 01 What public filings already show ---------- */

const gauge = (share: number, big: string, what: string, how: string) =>
  `<li style="--v:${share}"><b>${big}</b><div><p>${what}</p><i></i><small>${how}</small></div></li>`;
export const filings = panel(
  "Three things the *public filings* already show",
  `<ul class="gauges">${[
    gauge(0.95, "95%", "of gas pipelines report lost gas that is simply receipts minus deliveries", "It balances however good the meters are"),
    gauge(79 / 123, "64%", "of oil company-years have a line missing from FERC’s cost export", "79 of 123 checked"),
    gauge(0.32, "1 in 3", "gas pipelines give two different station fuel totals in one annual form", "23 to 28 of 78 to 82 a year. In many, a subtotal row is counted twice"),
  ].join("")}</ul>`,
  "Counted from FERC Forms 2 and 6 for the project’s plan",
);

/* ---------- 02 Refusals by family ---------- */

export const FAMILIES: Record<string, [name: string, colour: string]> = {
  "1": ["Physics and accounting", "#ffe04a"],
  "2": ["Evidence", "#52e0a4"],
  "3": ["Authority and walls", "#86b6ff"],
  "4": ["Field operations", "#ff9466"],
  "5": ["The system itself", "#98adaa"],
  "6": ["The gym", "#ff86b8"],
  "7": ["Rates and contracts", "#b8a1ff"],
};
const familyOf = (code: number) => String(code)[0]!;
export const familyCount = (f: string) => refusals.filter((r) => familyOf(r.code) === f).length;
const most = Math.max(...Object.keys(FAMILIES).map(familyCount));
export const families = panel(
  `${refusals.length} reasons to refuse, *by subject*`,
  `<ul class="hbars">${Object.entries(FAMILIES)
    .map(([f, [name, colour]]) => `<li style="--v:${familyCount(f) / most};--c:${colour}"><code>${f}xx</code><span>${name}</span><i></i><b>${familyCount(f)}</b></li>`)
    .join("")}</ul>`,
  "Read from registries/refusals.toml when this page was built",
);

/* ---------- 03 Three years of ceilings ---------- */

const YEARS: [year: number, multiplier: number][] = [
  [2024, 1_022_547],
  [2025, 1_019_976],
  [2026, 1_014_290],
];
export const staircase = (() => {
  let units = 10_000;
  const steps = [{ year: 2023, units, by: 0 }];
  for (const [year, by] of YEARS) {
    const answer = engine.ceiling(units, by).single;
    if (answer === null) throw Error("The staircase landed on a tie");
    units = answer;
    steps.push({ year, units, by });
  }
  const rate = (u: number) => `$${(u / 10_000).toFixed(4)}`;
  const top = steps.at(-1)!.units;
  return panel(
    "A $1.0000 ceiling, *three Julys later*",
    `<ol class="stairs">${steps
      .map((s) => `<li style="--v:${(s.units - 9_700) / (top - 9_700)}"><b>${rate(s.units)}</b><i></i><span>${s.by ? `July ${s.year}` : "Before"}</span><small>${s.by ? `× ${(s.by / 1e6).toFixed(6)}` : "start"}</small></li>`)
      .join("")}</ol>`,
    "FERC’s published multipliers, worked through by fpline-tariff",
  );
})();

/* ---------- 04 Asked for and carried ---------- */

export const FLEET = ["#ff9466", "#ffc07a", "#ffe04a", "#a5e36b", "#3fd9c7", "#6bbcff", "#b8a1ff"];
export const overflow = (() => {
  const capacity = 100_000;
  const shippers = ["A", "B", "C", "D", "E", "F", "G"].map((id, i) =>
    i === 0 ? { id, regular: true, history: 60_000, nominated: 70_000 } : i === 1 ? { id, regular: true, history: 30_000, nominated: 50_000 } : { id, regular: false, history: 0, nominated: 5000 - (i - 2) * 700 },
  );
  const a = engine.apportion(capacity, 100, 25, shippers);
  const asked = shippers.reduce((n, s) => n + s.nominated, 0);
  const strip = (values: number[]) => values.map((v, i) => `<i style="flex:${v};--c:${FLEET[i]}"${v / asked > 0.08 ? ` data-id="${shippers[i]!.id}"` : ""}></i>`).join("");
  return panel(
    `Shippers asked for *${grouped(asked)} barrels*. The line holds ${grouped(capacity)}.`,
    `<div class="overflow" style="--full:${capacity / asked}"><p><span>Asked for</span><b>${grouped(asked)}</b></p><div class="pipe-strip">${strip(shippers.map((s) => s.nominated))}</div><div class="pipe-strip fits">${strip(a.rows.map((r) => Number(r.awarded)))}</div><p><span>Carried</span><b>${grouped(Math.round(Number(a.awarded)))}</b></p><small class="limit">Line capacity</small></div>`,
    "Seven synthetic shippers, shared out by fpline-batch",
  );
})();

/* ---------- 05 A year of gas days ---------- */

export const calendar = (() => {
  const months = Array.from({ length: 12 }, (_, m) => {
    const days = new Date(Date.UTC(2027, m + 1, 0)).getUTCDate();
    return Array.from({ length: days }, (_, d) => {
      const date = `2027-${String(m + 1).padStart(2, "0")}-${String(d + 1).padStart(2, "0")}`;
      return { date, hours: engine.gasDay(date).hours };
    });
  });
  const odd = months.flat().filter((d) => d.hours !== 24);
  const says = (d: { date: string; hours: number }) => `${new Date(d.date + "T12:00Z").toLocaleDateString("en-US", { month: "long", day: "numeric", timeZone: "UTC" })}: ${d.hours} hours`;
  return panel(
    `2027 has *one gas day of ${odd[0]!.hours} hours* and one of ${odd[1]!.hours}`,
    `<div class="year" role="img" aria-label="${odd.map(says).join(", ")}. Every other gas day in 2027 has 24 hours.">${months
      .map((days, m) => `<div><small>${"JFMAMJJASOND"[m]}</small>${days.map((d) => `<i${d.hours === 24 ? "" : ` data-h="${d.hours}" title="${says(d)}"`}></i>`).join("")}</div>`)
      .join("")}</div><ul class="year-key">${odd.map((d) => `<li data-h="${d.hours}"><b>${d.hours} hours</b><span>${says(d).split(":")[0]}</span></li>`).join("")}</ul>`,
    "All 365 computed by fpline-time when this page was built",
  );
})();

/* ---------- 06 What one correction touches ---------- */

export const ripple = panel(
  "One invoice falls by $5 and *five figures move*",
  `<div class="ripple"><div class="ripple-from"><small>Vendor invoice</small><b>$100 → $95</b></div><svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">${[10, 30, 50, 70, 90].map((y) => `<path d="M0 50C55 50 45 ${y} 100 ${y}"/>`).join("")}</svg><ul>${[
    ["Compressor maintenance, 864", "−$5", "down"],
    ["Accounts payable, 232", "−$5", "down"],
    ["Payment due April 22", "−$5", "down"],
    ["EBITDA", "+$5", "up"],
    ["After-tax income", "+$5", "up"],
  ]
    .map(([name, by, way]) => `<li class="${way}"><span>${name}</span><b>${by}</b></li>`)
    .join("")}</ul></div>`,
  "Synthetic March 2027 example from fpline-books",
);

/* ---------- 07 What the commands may do ---------- */

const KINDS: [name: string, count: number, what: string][] = [
  ["Read", commands.read, "look something up"],
  ["Calculate", commands.compute, "work something out"],
  ["Prepare", commands.prepare, "draft it for a person"],
  ["Record", commands.record, "write to the project’s own log"],
  ["Administer", commands.admin, "review, release and repair"],
  ["Operate equipment", 0, "never, in any mode"],
];
export const commandPanel = panel(
  `${KINDS.reduce((n, k) => n + k[1], 0)} commands, *mostly for reading and calculating*`,
  `<ul class="hbars words">${KINDS.map(([name, n, what]) => `<li${n ? "" : ' class="zero"'} style="--v:${n / commands.read}"><span>${name}<small>${what}</small></span><i></i><b>${n}</b></li>`).join("")}</ul>`,
  "Commands in registries/verbs.toml. Many are still to be built.",
);

/* ---------- 08 The sealed world ---------- */

export const sealed = panel(
  "The agent sees what *an operator would see*",
  `<div class="sealed"><div class="vault"><small>${icon("lock")}Sealed until the episode ends</small><ul><li>True meter errors</li><li>Tomorrow’s weather</li><li>Other companies’ plans</li><li>Hidden pipe defects</li></ul></div><div class="window"><i></i><span>Observations only</span><i></i></div><div class="players"><small>Playing the same world</small><ul><li class="agent">${icon("bot")}The AI agent</li><li>Does nothing</li><li>Rule of thumb</li><li>Scripted operator</li><li>Linear planner</li></ul></div></div>`,
  "Design of Hydrotest, planned for spring 2027",
);

/* ---------- 09 Crates by layer ---------- */

export const LAYERS: [id: string, name: string, members: string[], colour: string][] = [
  ["s0", "Foundations", ["S0"], "#ffe04a"],
  ["r", "Runtime and storage", ["R"], "#ffb547"],
  ["k", "Domain rules", ["K"], "#3fd9c7"],
  ["e", "Engines", ["E"], "#ff86b8"],
  ["v", "Readers of public data", ["V"], "#86b6ff"],
  ["u", "Service and command line", ["H", "U", "satellite"], "#b8a1ff"],
  ["t", "Test tools", ["T"], "#98adaa"],
];
export const written = (layers: string[]) => crates.filter((c) => layers.includes(c.layer)).length;
const widest = Math.max(...LAYERS.map(([, , m]) => plannedByLayer(m)));
// The workspace's own build helper is planned as a crate but lives outside crates/.
export const layers = panel(
  `${crates.length} of ${plannedCrates} planned crates *are written*`,
  `<ul class="hbars build">${LAYERS.map(([, name, m, colour]) => `<li style="--v:${written(m) / widest};--of:${plannedByLayer(m) / widest};--c:${colour}"><span>${name}</span><i></i><b>${written(m)}<small> of ${plannedByLayer(m)}</small></b></li>`).join("")}</ul>`,
  "Counted from Cargo.toml and registries/budgets.toml",
);

/* ---------- How old public data is ---------- */

const LABELS: Record<string, string> = {
  "ferc.ecollection": "Annual and quarterly financial forms",
  "ferc.elibrary": "Orders, notices and rate filings",
  "ferc.etariff": "Pipeline tariffs",
  "ferc.data_api": "FERC’s data service",
  "ferc.pudl": "FERC forms as a database",
  "ebb.ioc": "Index of customers",
  "reg.ecfr": "Federal regulations",
  "bls.ppi_fg": "Producer price index",
  "cer.throughput": "Canadian throughput",
  "cer.conditions": "Canadian project conditions",
  "eia.bulk": "Energy statistics, bulk files",
  "eia.api_v2": "Energy statistics, live queries",
  "phmsa.files": "Annual pipeline mileage reports",
  "phmsa.files.opid_list": "Operator registry",
  "phmsa.files.npms_county_mileage": "Mileage by county",
  "eia.files.ngqs_176": "Gas supply company list",
  "sec.edgar": "Company filings with the SEC",
};
const AGENCY: [test: RegExp, name: string, colour: string][] = [
  [/^ferc/, "FERC", "#ffe04a"],
  [/^ebb/, "Pipeline bulletin boards", "#3fd9c7"],
  [/^phmsa/, "PHMSA", "#ff9466"],
  [/^eia/, "EIA", "#52e0a4"],
  [/^cer/, "Canada Energy Regulator", "#86b6ff"],
  [/./, "SEC, BLS and eCFR", "#b8a1ff"],
];
const DELAYS: [seconds: number, says: string][] = [
  [3600, "1 hour"],
  [86400, "1 day"],
  [172800, "2 days"],
  [604800, "1 week"],
  [2592000, "1 month"],
  [4838400, "8 weeks"],
  [7776000, "3 months"],
  [31536000, "1 year"],
];
const agencyOf = (key: string) => AGENCY.find(([test]) => test.test(key))!;
const ACCESS: Record<string, string> = { public_keyless: "open to anyone", keyed: "needs a free key", walled: "terms not cleared, so not collected" };
export const delays = `<div class="delays">${DELAYS.map(([s, says]) => {
  const at = sources.filter((x) => x.latency.expected_seconds === s);
  return `<div class="delay"><ul>${at
    .map((x) => {
      const [, agency, colour] = agencyOf(x.source_key);
      const dataset = x.source_key.match(/^ferc\.data_api\.(\d+)/)?.[1];
      const name = LABELS[x.source_key] ?? (dataset ? `FERC data service, dataset ${dataset}` : "Daily gas pipeline postings");
      return `<li style="--c:${colour}" data-access="${x.access}" title="${escape(`${agency}: ${name}. ${ACCESS[x.access] ?? x.access}`)}"><span class="sr">${escape(`${agency}: ${name}`)}</span></li>`;
    })
    .join("")}</ul><b>${says}</b><small>${at.length} ${at.length === 1 ? "source" : "sources"}</small></div>`;
}).join("")}</div><ul class="legend">${AGENCY.map(([, name, colour]) => `<li style="--c:${colour}">${name}</li>`).join("")}<li class="walled">Not collected</li></ul>`;
const placed = DELAYS.reduce((n, [s]) => n + sources.filter((x) => x.latency.expected_seconds === s).length, 0);
if (placed !== sources.length) throw Error(`${sources.length - placed} sources have a delay the chart has no column for`);

/* ---------- The right number from the wrong list ---------- */

/** Two dot fields: every pipeline FERC counted as eligible, with the ones it kept filled in. */
const field = (eligible: number, kept: number, tone: string) =>
  `<div class="field-dots ${tone}" aria-hidden="true">${Array.from({ length: eligible }, (_, i) => `<i${i < kept ? "" : ' class="cut"'}></i>`).join("")}</div>`;
export const cohort = `<div class="cohort"><section><header><small>FERC’s proposal, November 2025</small><b>−1.4233 <span>points a year</span></b></header>${field(196, 156, "official")}<dl><div><dt>Eligible</dt><dd>196</dd></div><div><dt>Kept after trimming</dt><dd>156</dd></div></dl></section><div class="versus"><b>within 0.05</b><span>on the headline</span></div><section><header><small>Our first approximation</small><b>Close enough <span>to look right</span></b></header>${field(192, 154, "proxy")}<dl><div><dt>Eligible</dt><dd class="off">192</dd></div><div><dt>Kept after trimming</dt><dd class="off">154</dd></div></dl></section></div><ul class="faults"><li><small>Planted mistakes our checks must catch</small></li>${[
  "Per barrel, not barrel-mile",
  "Revenue used as cost",
  "Base year shifted",
  "End year shifted",
  "Later filing used",
  "Wrong column",
  "Exclusion dropped",
  "Filter dropped",
  "Companies mixed up",
  "Volumes 1,000× too big",
  "Rows left out",
  "Rows counted twice",
]
  .map((f) => `<li>${f}</li>`)
  .join("")}</ul>`;

/* ---------- Answers from the books ---------- */

const command = (id: string, rest: string) => `<pre class="cmd" tabindex="0"><code><i>$</i> fpline question run <b>${id}</b> ${rest.replace(/--\S+ \S+/g, "<span>$&</span>")}</code></pre>`;
export const askBooks = `<ol class="answers"><li>${command("Q-FA-01", "--account 254 --period 2024-08")}<h4>What hit account 254 in August?</h4><div class="postings"><div style="--v:.75"><b>$42M</b><i></i><small>First credit</small></div><div class="undo" style="--v:.75"><b>−$42M</b><i></i><small>Reversed</small></div><div class="new" style="--v:1"><b>$56M</b><i></i><small>Replaced</small></div></div><p>Balance: <strong>$56 million credit</strong>, with the workpaper behind each entry.</p></li><li>${command("Q-FA-03", "--period 2024-08")}<h4>What still blocks the August close?</h4><ul class="checks"><li class="done">${icon("test")}Corrected tax posting is active</li><li class="open">${icon("clock")}Gas balance for the period hasn’t closed</li></ul><p>The close stays <strong>provisional</strong> until the missing input arrives.</p></li><li>${command("Q-FA-04", "--definition metrics@1 --period 2024-08")}<h4>How did the month turn out?</h4><dl class="metrics"><div><dt>EBITDA</dt><dd>$14</dd></div><div><dt>Distributable cash</dt><dd>$12</dd></div><div><dt>Coverage</dt><dd>2.4×</dd></div><div><dt>Debt to EBITDA</dt><dd>2×</dd></div></dl><p>Each figure names its <strong>definition</strong> and keeps the exact fraction.</p></li></ol>`;

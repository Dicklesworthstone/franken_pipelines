/** What the page works out when it is built: the chapter openers, the still figures and the headline results. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { Engine, type Printed } from "./client/engine";
import { fmt } from "./client/lib";
import { icon, panel } from "./parts";

const web = resolve(import.meta.dir, "..");
const load = (name: string) => Engine.fromBytes(readFileSync(join(web, `engine/dist/${name}.wasm`)));
const [engine, terminal] = [await load("engine"), await load("terminal")];
const filed = (name: string) => readFileSync(join(web, "filings", name), "utf8");

/* ---------- 01 The headline results ---------- */

/** Run again on every build, so the page can't claim a match that has stopped being true. */
export const shown = (() => {
  const { final, proposal } = JSON.parse(filed("oil-index.json"));
  for (const r of [final, proposal])
    if (engine.oilIndex(r.ppi, r.rows).differential.toPrecision(15) !== (Number(r.filed) * 100).toPrecision(15)) throw Error("The oil index no longer matches FERC's workbook to 15 digits");
  const xml = filed("page-700.xml");
  const gas = JSON.parse(filed("gas-accounts.json"));
  const census = engine.gasCensus(Date.parse("2027-01-01") / 1000, gas.files["ferc2-xbrl-2025.zip"], gas.rows);
  const [adds, of] = census.filed_arithmetic;
  if (adds !== of) throw Error(`Only ${adds} of ${of} gas accounts match`);
  const latest = census.rows.filter((r) => r[1] === 2025 && r[6] && r[4] !== null);
  return {
    index: { eligible: proposal.rows.length as number },
    facts: engine.filing(xml).facts.length,
    bytes: xml.length,
    gas: { adds: [adds, of], systems: latest.length, gains: latest.filter((r) => r[4]! < 0).length, received: fmt(latest.reduce((n, r) => n + r[2]!, 0) / 1e9, 1) },
  };
})();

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
  "A sample March 2027 close from fpline-books",
);

/* ---------- 07 What the commands may do ---------- */

const verbs = (terminal.call<Printed>("fpline").body as { verbs: { class: string }[] }).verbs;
const kind = (name: string) => verbs.filter((v) => v.class === name).length;
/** The commands in the program itself, as its own catalog lists them. */
export const cli = { total: verbs.length };
const KINDS: [name: string, count: number, what: string][] = [
  ["Read", kind("read"), "look something up"],
  ["Calculate", kind("compute"), "work something out"],
  ["Record", kind("record"), "write to the project’s own log"],
  ["Prepare", kind("prepare"), "draft it for a person"],
  ["Administer", kind("admin"), "review, release and repair"],
];
if (KINDS.reduce((n, k) => n + k[1], 0) !== cli.total) throw Error("The command line has a kind of command this page does not describe");
export const commandPanel = panel(
  `${cli.total} commands, *mostly for reading and calculating*`,
  `<ul class="hbars words">${[...KINDS, ["Operate equipment", 0, "out of reach, by design"] as const].map(([name, n, what]) => `<li${n ? "" : ' class="zero"'} style="--v:${n / kind("read")}"><span>${name}<small>${what}</small></span><i></i><b>${n}</b></li>`).join("")}</ul>`,
  "Counted by asking the command line itself",
);

/* ---------- 08 The sealed world ---------- */

export const sealed = panel(
  "The agent sees what *an operator would see*",
  `<div class="sealed"><div class="vault"><small>${icon("lock")}Sealed until the episode ends</small><ul><li>True meter errors</li><li>Tomorrow’s weather</li><li>Other companies’ plans</li><li>Hidden pipe defects</li></ul></div><div class="window"><i></i><span>Observations only</span><i></i></div><div class="players"><small>Playing the same world</small><ul><li class="agent">${icon("bot")}The AI agent</li><li>Does nothing</li><li>Rule of thumb</li><li>Scripted operator</li><li>Linear planner</li></ul></div></div>`,
  "How Hydrotest works, due in spring 2027",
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

/* ---------- Answers from the books ---------- */

const command = (id: string, rest: string) => `<pre class="cmd" tabindex="0"><code><i>$</i> fpline question run <b>${id}</b> ${rest.replace(/--\S+ \S+/g, "<span>$&</span>")}</code></pre>`;
export const askBooks = `<ol class="answers"><li>${command("Q-FA-01", "--account 254 --period 2024-08")}<h4>What hit account 254 in August?</h4><div class="postings"><div style="--v:.75"><b>$42M</b><i></i><small>First credit</small></div><div class="undo" style="--v:.75"><b>−$42M</b><i></i><small>Reversed</small></div><div class="new" style="--v:1"><b>$56M</b><i></i><small>Replaced</small></div></div><p>Balance: <strong>$56 million credit</strong>, with the workpaper behind each entry.</p></li><li>${command("Q-FA-03", "--period 2024-08")}<h4>What still blocks the August close?</h4><ul class="checks"><li class="done">${icon("test")}Corrected tax posting is active</li><li class="open">${icon("clock")}Gas balance for the period hasn’t closed</li></ul><p>The close stays <strong>provisional</strong> until the missing input arrives.</p></li><li>${command("Q-FA-04", "--definition metrics@1 --period 2024-08")}<h4>How did the month turn out?</h4><dl class="metrics"><div><dt>EBITDA</dt><dd>$14</dd></div><div><dt>Distributable cash</dt><dd>$12</dd></div><div><dt>Coverage</dt><dd>2.4×</dd></div><div><dt>Debt to EBITDA</dt><dd>2×</dd></div></dl><p>Each figure names its <strong>definition</strong> and keeps the exact fraction.</p></li></ol>`;

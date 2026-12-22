/** The three stages that run on real public filings: FERC's index review, one oil filing, and every gas account. */
import type { Census, FilingRead, OilIndex } from "../client/engine";
import { $, $$, attempt, clamp, coalesce, crates, embedded, esc, filed, filedJson, finding, fmt, loop, range, read, reduced, Refused, seg, slot, usd } from "../client/lib";
import { type Dot, Swarm } from "../client/swarm";

/* ---------- FERC's oil index review ---------- */

/** A pipeline's legal name, then the companies its own filing says control it. */
type Named = [name: string, ...owners: string[]];
const ownedBy = ([, ...by]: Named) =>
  by.length ? `<small>${by.length > 1 ? "Owners" : "Owner"}: ${esc((by.length > 3 ? [...by.slice(0, 2), `${by.length - 2} more`] : by).join("; "))}</small>` : "";
/** Puts a dot's label above it, inside the figure. */
const pin = (tip: HTMLElement, html: string, at: { x: number; y: number }, width: number) => {
  tip.innerHTML = html;
  const half = tip.offsetWidth / 2 + 4;
  tip.style.left = clamp(at.x, half, width - half) + "px";
  tip.style.top = Math.max(at.y - 12, tip.offsetHeight + 4) + "px";
};

type Pipe = [id: number, cost19: string, cost24: string, miles19: string, miles24: string];
interface Review {
  accession: string;
  cell: string;
  filed: string;
  ppi: [string, string];
  rows: Pipe[];
}
const FASTER = "#ff9f5a";
const SLOWER = "#3fd9c7";
const log2 = Math.log2;
/** Dollars to the precision the estimate deserves. */
const about = (dollars: number) => (dollars >= 999_500 ? `$${fmt(dollars / 1e6, dollars < 9.95e6 ? 1 : 0)} million` : dollars >= 1000 ? `$${fmt(Math.round(dollars / 1000) * 1000)}` : "a few dollars");
/** Ratios either side of "no change", with the crowded middle opened up. */
const bend = (v: number) => Math.asinh(v * 1.15);
const [LOW, HIGH] = [bend(-4.9), bend(5.35)];
const side = (w: number) => (w < 600 ? 14 : 34);

export async function review(fig: HTMLElement) {
  const [engine, data] = await Promise.all([crates(), filedJson<{ proposal: Review; final: Review; names: Record<string, Named> }>("oil-index")]);
  const worth = embedded<{ revenue: number }>(fig, "worth").revenue;
  const finals = new Map(data.final.rows.map((r) => [r[0], r]));
  // The middle step: the proposal's pipelines with the 2019 costs FERC restated for the final rule.
  const restated = data.proposal.rows.map((r): Pipe => [r[0], finals.get(r[0])?.[1] ?? r[1], r[2], r[3], r[4]]);
  const steps = { proposal: { rows: data.proposal.rows, target: data.proposal }, restated: { rows: restated, target: null }, final: { rows: data.final.rows, target: data.final } };
  type Step = keyof typeof steps;
  /** What a step gives before the reader touches it. An edit is measured from here. */
  const plain = new Map<Step, number>();
  const before = (s: Step) => {
    if (!plain.has(s)) plain.set(s, engine.oilIndex(data.proposal.ppi, steps[s].rows).differential);
    return plain.get(s)!;
  };

  const out = new Set<number>();
  const moved = new Map<number, string>();
  let step: Step = "proposal";
  let answer: OilIndex;
  let ms = 0;
  let shownRows = new Map<number, [growth: number, kept: boolean]>();
  let pipes = new Map<number, Pipe>();

  const ours = slot(fig, "ours");
  const theirs = slot(fig, "theirs");
  const match = slot(fig, "match");
  const tip = slot(fig, "tip");
  const reads = { kept: read(fig, "kept"), pipes: read(fig, "pipes"), ppi: read(fig, "ppi"), time: read(fig, "time") };

  const x = (ratio: number, w: number) => side(w) + ((bend(ratio) - LOW) / (HIGH - LOW)) * (w - 2 * side(w));
  const swarm = new Swarm(slot(fig, "swarm"), {
    label: "One dot for each pipeline, placed by how its cost per barrel-mile changed from 2019 to 2024. Use the left and right arrow keys to move between pipelines and Enter to leave one out.",
    height: (w) => (w < 600 ? 400 : 470),
    largest: (w) => clamp(w / 27, 15, 46),
    scale: x,
    unscale: (px, w) => Math.sinh(LOW + ((px - side(w)) / (w - 2 * side(w))) * (HIGH - LOW)) / 1.15,
    under(ctx, { width: w, height: h }) {
      if (!answer) return;
      const phone = w < 600;
      const [a, b] = [x(log2(1 + answer.lower), w), x(log2(1 + answer.upper), w)];
      const band = ctx.createLinearGradient(0, 0, 0, h);
      band.addColorStop(0, "rgb(255 224 74 / 0)");
      band.addColorStop(0.5, "rgb(255 224 74 / .075)");
      band.addColorStop(1, "rgb(255 224 74 / .02)");
      ctx.fillStyle = band;
      ctx.fillRect(a, 34, b - a, h - 66);
      ctx.strokeStyle = "rgb(255 224 74 / .45)";
      ctx.setLineDash([3, 4]);
      ctx.beginPath();
      for (const v of [a, b]) {
        ctx.moveTo(v, 34);
        ctx.lineTo(v, h - 32);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.font = "500 12px Inter, sans-serif";
      ctx.textAlign = "center";
      for (const [r, text] of phone ? ([[-2, "¼"], [0, "same"], [1, "2×"], [3, "8×"], [5, "32×"]] as const) : ([[-4, "1⁄16"], [-2, "¼"], [-1, "½"], [0, "same cost"], [1, "2×"], [2, "4×"], [3, "8×"], [4, "16×"], [5, "32×"]] as const)) {
        const at = x(r, w);
        ctx.strokeStyle = r ? "rgb(170 226 220 / .08)" : "rgb(170 226 220 / .22)";
        ctx.beginPath();
        ctx.moveTo(at, 34);
        ctx.lineTo(at, h - 32);
        ctx.stroke();
        ctx.fillStyle = "#98adaa";
        ctx.fillText(text, at, h - 12);
      }
    },
    over(ctx, { width: w, height: h }) {
      if (!answer) return;
      // Five years of inflation and five years of pipeline costs. The space between them is the index.
      const [ppi, cost] = [x(5 * log2(1 + answer.ppi), w), x(5 * log2(1 + answer.composite), w)];
      ctx.lineWidth = 2;
      for (const [at, colour] of [[ppi, "#fff"], [cost, "#ffe04a"]] as const) {
        ctx.strokeStyle = colour;
        ctx.beginPath();
        ctx.moveTo(at, 26);
        ctx.lineTo(at, h - 32);
        ctx.stroke();
      }
      ctx.lineWidth = 1;
      ctx.font = "650 12.5px Inter, sans-serif";
      const gap = w < 600 ? 5 : 8;
      const rise = (v: number) => `+${fmt(((1 + v) ** 5 - 1) * 100, 1)}%`;
      ctx.textAlign = "left";
      ctx.fillStyle = "#fff";
      ctx.fillText(`${w < 600 ? "Prices" : "Inflation"} ${rise(answer.ppi)}`, Math.max(ppi, cost) + gap, 22);
      ctx.textAlign = "right";
      ctx.fillStyle = "#ffe04a";
      ctx.fillText(`${w < 600 ? "Costs" : "Pipeline costs"} ${rise(answer.composite)}`, Math.min(ppi, cost) - gap, 22);
    },
    hover(id, at) {
      const row = id === null ? undefined : shownRows.get(id);
      tip.hidden = !row;
      if (!row || id === null) return;
      const p = pipes.get(id)!;
      const each = (cost: string, miles: string) => `${fmt((Number(cost) / Number(miles)) * 1e5, 2)}¢`;
      const who = data.names[id]!;
      pin(tip, `<b>${esc(who[0])}</b>${ownedBy(who)}<span>${each(p[1], p[3])} → ${each(p[2], p[4])} per thousand barrel-miles</span><strong style="color:${row[0] > (1 + answer.ppi) ** 5 - 1 ? FASTER : SLOWER}">${row[0] >= 0 ? "+" : "−"}${fmt(Math.abs(row[0]) * 100, 1)}%</strong><small>${out.has(id) ? "left out by you" : row[1] ? "in the middle 80%" : "trimmed by FERC’s rule"}</small>`, at, slot(fig, "swarm").clientWidth);
    },
    pick(id) {
      if (out.has(id)) out.delete(id);
      // The review needs a middle 80%, so the last few pipelines stay in.
      else if ([...pipes.keys()].filter((p) => !out.has(p)).length > 10) out.add(id);
      run();
    },
    drag(id, ratio, done) {
      const p = pipes.get(id)!;
      const cost = (Number(p[1]) / Number(p[3])) * Number(p[4]) * 2 ** ratio;
      moved.set(id, cost.toFixed(2));
      run(!done);
    },
  });

  const digits = (v: number) => v.toPrecision(15).replace("-", "−");
  /** Rolls the answer into place, one digit after another. */
  let roll = 0;
  const reel = loop(ours, (dt) => {
    roll = Math.min(1, roll + dt * 1.5);
    paint();
    if (roll >= 1) reel.running = false;
  }, false);
  function paint() {
    const target = steps[step].target;
    const want = target ? digits(Number(target.filed) * 100) : "";
    const have = digits(answer.differential);
    const settled = Math.floor(roll * have.length);
    let same = true;
    ours.innerHTML = [...have]
      .map((c, i) => {
        if (c !== want[i]) same = false;
        const digit = /\d/.test(c);
        const shown = digit && i >= settled ? String(Math.floor(Math.random() * 10)) : c;
        return `<i${digit ? ` class="${i >= settled ? "spin" : !want ? "" : same ? "ok" : "off"}"` : ""}>${shown}</i>`;
      })
      .join("");
    ours.setAttribute("aria-label", have);
  }

  /** `quick` skips the reel while a dot is being dragged. */
  function run(quick = false) {
    const { rows, target } = steps[step];
    pipes = new Map(rows.map((r) => [r[0], moved.has(r[0]) ? ([r[0], r[1], moved.get(r[0])!, r[3], r[4]] as Pipe) : r]));
    const used = [...pipes.values()].filter((r) => !out.has(r[0]));
    const t = performance.now();
    answer = engine.oilIndex(data.proposal.ppi, used);
    ms = performance.now() - t;
    shownRows = new Map(answer.rows.map(([id, growth, kept]) => [id, [growth, !!kept]]));
    for (const id of out) {
      const p = pipes.get(id);
      if (p) shownRows.set(id, [(Number(p[2]) / Number(p[4])) / (Number(p[1]) / Number(p[3])) - 1, false]);
    }
    const inflation = (1 + answer.ppi) ** 5 - 1;
    const most = Math.max(...rows.map((r) => Number(r[3])));
    const dots = [...shownRows].map(([id, [growth, kept]]): Dot => ({ id, at: clamp(log2(1 + growth), -4.9, 5.35), size: Number(pipes.get(id)![3]) / most, colour: growth > inflation ? FASTER : SLOWER, hollow: !kept }));
    swarm.set(dots);
    if (swarm.hot !== null) swarm.show(swarm.hot);

    const filedAs = target ? Number(target.filed) * 100 : null;
    // The three steps don't cover quite the same pipelines, so only edits to this step's own count here.
    const edits = new Set([...out, ...moved.keys()].filter((id) => pipes.has(id))).size;
    const off = edits ? answer.differential - before(step) : 0;
    const restating = before("restated") - before("proposal");
    theirs.textContent = filedAs === null ? "No figure published for this step" : digits(filedAs);
    theirs.classList.toggle("none", filedAs === null);
    slot(fig, "cell").textContent = target ? `FERC’s workbook, cell ${target.cell}` : "FERC’s workbook";
    const exact = target && digits(filedAs!) === digits(answer.differential);
    match.className = exact ? "match ok" : "match";
    match.textContent = exact ? "All 15 digits match" : edits ? `${off >= 0 ? "+" : "−"}${fmt(Math.abs(off), 4)} points from your ${edits === 1 ? "change" : `${edits} changes`}` : `${fmt(Math.abs(restating), 2)} points ${restating < 0 ? "below" : "above"} the proposal`;
    const phrase = `inflation ${answer.differential < 0 ? "minus" : "plus"} *${fmt(Math.abs(answer.differential), 2)}%* a year`;
    finding(fig, edits ? `Your ${edits === 1 ? "change is" : `${edits} changes are`} worth up to *${about(Math.abs(off / 100) * worth)}* a year to shippers and pipelines` : step === "restated" ? `New 2019 costs alone moved the index *${fmt(Math.abs(restating), 2)} points*` : `${step === "final" ? "FERC’s final rule" : "FERC’s proposal"}: ${phrase}`);
    reads.kept(`${answer.retained}<small> of ${answer.eligible}</small>`, "pipelines in the middle 80%");
    reads.pipes(`+${fmt(answer.composite * 100, 2)}%<small> a year</small>`, "average of median, mean and weighted mean");
    reads.ppi(`+${fmt(answer.ppi * 100, 2)}%<small> a year</small>`, "producer prices, finished goods");
    reads.time(`${fmt(ms, 1)}<small> ms</small>`, "to run the whole review, on your device");
    slot(fig, "reset").hidden = !(out.size || moved.size);
    roll = quick || reduced ? 1 : roll >= 1 && edits ? 1 : 0;
    if (roll < 1) reel.running = true;
    paint();
  }

  const walk = seg(fig, "step", (v) => {
    step = v as Step;
    roll = 0;
    run();
  });
  $(fig, '[data-do="rerun"]').addEventListener("click", () => {
    swarm.gather(0);
    roll = 0;
    run();
  });
  $(fig, '[data-do="heaviest"]').addEventListener("click", () => {
    // Leaves each pipeline out in turn and keeps the one that moves the answer most: about 200 full reviews.
    out.clear();
    moved.clear();
    const { rows } = steps[step];
    const base = engine.oilIndex(data.proposal.ppi, rows).differential;
    let [best, most] = [rows[0]![0], 0];
    const t = performance.now();
    for (const r of rows) {
      const gap = Math.abs(engine.oilIndex(data.proposal.ppi, rows.filter((q) => q !== r)).differential - base);
      if (gap > most) [best, most] = [r[0], gap];
    }
    const spent = performance.now() - t;
    out.add(best);
    run();
    swarm.show(best);
    finding(fig, `Without ${data.names[best]![0]} the whole country’s index moves *${fmt(most, 2)} points*`);
    reads.time(`${fmt(spent / 1000, 1)}<small> s</small>`, `to run the review ${rows.length} times`);
  });
  slot(fig, "reset").addEventListener("click", () => {
    out.clear();
    moved.clear();
    run();
  });
  walk.set("proposal");
  run();
  if (!reduced) {
    // The first time the stage is seen, the pipelines start level and spread to where 2024 left them.
    const watch = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      watch.disconnect();
      swarm.gather(0);
      roll = 0;
      run();
    }, { threshold: 0.35 });
    watch.observe(slot(fig, "swarm"));
  }
}

/* ---------- One oil filing, to the byte ---------- */

const LINES: [line: string, label: string, concept: string, kind: "usd" | "pct" | "bbl" | "bm", strong?: true][] = [
  ["1", "Operating and maintenance", "OperatingAndMaintenanceExpenses", "usd"],
  ["2", "Depreciation", "DepreciationExpense", "usd"],
  ["3", "AFUDC depreciation", "AfudcDepreciationExpense", "usd"],
  ["4", "Deferred earnings", "AmortizationOfDeferredEarnings", "usd"],
  ["5d", "Rate base", "TrendedOriginalCostRateBase", "usd"],
  ["6e", "Weighted cost of capital", "WeightedAverageCostOfCapitalRateOfReturn", "pct"],
  ["7c", "Return on rate base", "ReturnOnRateBase", "usd"],
  ["8", "Income tax allowance", "IncomeTaxAllowance", "usd"],
  ["9", "Total cost of service", "CostOfService", "usd", true],
  ["10", "Interstate revenue", "InterstateOperatingRevenues", "usd"],
  ["11", "Barrels", "NumberOfBarrelsReceivedAndDeliveredOutInterstate", "bbl"],
  ["12", "Barrel-miles", "NumberOfBarrelMilesReceivedAndDeliveredOutInterstate", "bm"],
];
const PARTS = new Set(["1", "2", "3", "4", "7c", "8"]);
const WHY: Record<string, string> = {
  MalformedXml: "The markup is broken here, so nothing after it can be trusted.",
  InvalidFact: "This isn’t a value the form allows on this line.",
  UnknownConcept: "FERC’s dictionary for 2025 has no line with this name.",
};

export async function filing(fig: HTMLElement) {
  const [engine, original] = await Promise.all([crates(), filed("page-700").then((r) => r.text())]);
  let text = original;
  let doc: FilingRead;
  let picked: { concept: string; year: string } = { concept: "CostOfService", year: "2025" };
  const form = slot(fig, "form");
  const code = slot(fig, "code");
  const where = slot(fig, "where");
  const sum = slot(fig, "sum");
  const print = slot(fig, "print");
  const wire = slot(fig, "wire");
  const token = $<HTMLInputElement>(fig, "[data-slot=token]");
  /** Where the chosen value sits in `text`. It outlives a refusal, so a value can be typed back into shape. */
  let span = { at: 0, length: 0 };
  /** Every value as it was sent, by line and period. */
  let sent: Map<string, string> | undefined;

  const factOf = (concept: string, year: string) => doc.facts.find((f) => f.concept === concept && f.period.endsWith(`${year}-12-31`));
  const written = (raw: string, kind: string) => {
    const v = Number(raw);
    if (!raw.trim() || Number.isNaN(v)) return esc(raw.trim() || "blank");
    return kind === "pct" ? fmt(v * 100, 2) + "%" : (kind === "usd" ? "$" : "") + fmt(Math.round(v));
  };

  /** The document around one range, with the range lit. Offsets are bytes; this filing is plain ASCII. */
  function show(from: number, to: number, at: number, length: number, bad = false) {
    const lineStart = (i: number) => text.lastIndexOf("\n", i - 1) + 1;
    let start = lineStart(from);
    for (let i = 0; i < 4 && start > 0; i++) start = lineStart(start - 1);
    let end = to;
    for (let i = 0; i < 7; i++) end = Math.max(end, text.indexOf("\n", end + 1) < 0 ? text.length : text.indexOf("\n", end + 1));
    const paint = (s: string) => esc(s).replace(/(&lt;\/?)([\w:]+)/g, '$1<b>$2</b>').replace(/([\w:]+)=(&quot;[^&]*&quot;)/g, "<i>$1</i>=<u>$2</u>");
    const [head, body, tail] = [text.slice(start, from), text.slice(from, to), text.slice(to, end)];
    const inner = at >= from && at + length <= to && length ? `${paint(body.slice(0, at - from))}<mark data-slot="value">${esc(body.slice(at - from, at - from + length))}</mark>${paint(body.slice(at - from + length))}` : paint(body);
    code.innerHTML = `${paint(head)}<span class="lit${bad ? " bad" : ""}" data-slot="lit">${inner}</span>${paint(tail)}`;
    const lit = $(code, ".lit");
    code.scrollTop = lit.offsetTop - code.clientHeight / 2 + lit.offsetHeight / 2;
    code.scrollLeft = 0;
  }

  /** A line from the chosen number on the form to its bytes. */
  const connect = coalesce(() => {
    const box = wire.getBoundingClientRect();
    const a = $$(form, "button[aria-pressed=true]")[0]?.getBoundingClientRect();
    const b = code.querySelector(".lit")?.getBoundingClientRect();
    if (!a || !b || !box.width) return void (wire.innerHTML = "");
    const frame = code.getBoundingClientRect();
    const [x1, y1, x2, y2] = [form.getBoundingClientRect().right - box.left, a.top + a.height / 2 - box.top, frame.left - box.left, clamp(b.top + Math.min(b.height, 40) / 2, frame.top + 8, frame.bottom - 8) - box.top];
    wire.innerHTML = `<path d="M${x1} ${y1}C${x1 + 50} ${y1} ${x2 - 50} ${y2} ${x2} ${y2}"/><circle cx="${x1}" cy="${y1}" r="3.5"/><circle cx="${x2}" cy="${y2}" r="3.5"/>`;
  });

  function squares(hex: string, was: string) {
    print.innerHTML = [...hex].map((c, i) => `<i style="--v:${parseInt(c, 16) / 15}"${c !== was[i] ? ' class="new"' : ""}></i>`).join("");
    slot(fig, "sha").textContent = hex;
  }

  let first = "";
  /** `typing` says the reader broke the value by hand and can go on to mend it. */
  function render(typing = false) {
    slot(fig, "size").textContent = `${fmt(new TextEncoder().encode(text).length)} bytes`;
    const result = attempt(() => engine.filing(text));
    fig.toggleAttribute("data-refused", result instanceof Refused);
    if (result instanceof Refused) {
      const [offset, kind] = result.message.split("|") as [string, string];
      const at = Math.min(Number(offset), text.length - 1);
      const from = Math.max(text.lastIndexOf("<", at), 0);
      const to = Math.max(text.indexOf(">", at) + 1, at + 1);
      show(from, to, 0, 0, true);
      wire.innerHTML = "";
      finding(fig, `Refused at *byte ${fmt(at)}*. No total is given for a filing it can’t read.`);
      // The reader gives no fingerprint for a file it refuses, so the browser works this one out.
      const refused = text;
      void crypto.subtle?.digest("SHA-256", new TextEncoder().encode(refused)).then((d) => {
        if (text === refused) squares([...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, "0")).join(""), first);
      });
      where.innerHTML = `<b>${esc(kind.replace(/([a-z])([A-Z])/g, "$1 $2").replace("Xml", "XML"))}</b><span>${WHY[kind] ?? "The reader stops here and says where."}</span>`;
      sum.innerHTML = `<p class="gap"><b>No sum</b><span>until the file can be read</span></p>`;
      form.inert = true;
      token.disabled = !typing;
      return;
    }
    form.inert = false;
    token.disabled = false;
    doc = result;
    first ||= doc.sha256;
    sent ??= new Map(doc.facts.map((f) => [f.concept + f.period, f.raw]));
    form.innerHTML = `<div class="form-head"><small>FERC Form 6, page 700</small><strong>Annual cost of service</strong><span>${esc(doc.facts.find((f) => f.concept === "RespondentLegalName")?.raw ?? "")}</span></div><table><thead><tr><th>Line</th><th>Item</th><th>2025</th><th>2024</th></tr></thead><tbody>${LINES.map(
      ([line, label, concept, kind, strong]) =>
        `<tr${strong ? ' class="total"' : PARTS.has(line) ? ' class="part"' : ""}><td>${line}</td><th scope="row">${label}</th>${["2025", "2024"]
          .map((year) => {
            const f = factOf(concept, year);
            const on = picked.concept === concept && picked.year === year;
            const now = f && sent!.get(f.concept + f.period) !== f.raw;
            return `<td>${f ? `<button type="button" data-concept="${concept}" data-year="${year}" aria-pressed="${on}"${now ? " data-new" : ""}>${written(f.raw, kind)}</button>` : ""}</td>`;
          })
          .join("")}</tr>`,
    ).join("")}</tbody></table>`;
    const f = factOf(picked.concept, picked.year);
    if (f) {
      show(f.from, f.to, f.at, f.raw.length);
      span = { at: f.at, length: f.raw.length };
      if (token.value !== f.raw) token.value = f.raw;
      where.innerHTML = `<b>${esc(f.concept)}</b><span>bytes ${fmt(f.from)} to ${fmt(f.to)}</span><span>node ${esc(f.path)}</span><span>${f.period.length > 12 ? "for the year" : "at year end"} ${picked.year}</span>`;
    }
    squares(doc.sha256, first);
    const check = doc.checks.find((c) => c.year === picked.year);
    if (check) {
      const total = factOf("CostOfService", picked.year)!;
      const fits = Math.abs(check.gap_cents) < 100;
      sum.innerHTML = `<div class="adds"><p><small>Lines 1 to 8 add up to</small><b>${usd(check.sum_cents)}</b></p><p><small>Line 9 as filed</small><b>${written(total.raw, "usd")}</b></p></div><p class="gap ${fits ? "ok" : "bad"}"><b>${fits ? "It adds up" : usd(Math.abs(check.gap_cents), 0) + " apart"}</b><span>${fits ? "to the dollar" : `in ${picked.year}, found the moment it changed`}</span></p>`;
      finding(fig, text === original ? `${doc.facts.length} facts, each one *traced to its bytes*` : fits ? "The file changed, so its *fingerprint changed*" : `After that edit the total is *${usd(Math.abs(check.gap_cents), 0)} off*`);
    } else {
      sum.innerHTML = `<p class="gap"><b>No sum</b><span>A line is blank or too long to add up</span></p>`;
      finding(fig, "With that value the lines *can’t be added up*, so no total is checked");
    }
    connect();
  }

  form.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLElement>("[data-concept]");
    if (!b) return;
    picked = { concept: b.dataset.concept!, year: b.dataset.year! };
    render();
    $(form, "[aria-pressed=true]").focus({ preventScroll: true });
  });
  const edit = (next: string, typing = false) => {
    text = next;
    render(typing);
  };
  token.addEventListener("input", () => {
    const value = token.value.replace(/[<>&]/g, "");
    if (value !== token.value) token.value = value;
    const { at, length } = span;
    span = { at, length: value.length };
    edit(text.slice(0, at) + value + text.slice(at + length), true);
  });
  slot(fig, "tricks").addEventListener("click", (e) => {
    const trick = (e.target as Element).closest<HTMLElement>("[data-trick]")?.dataset.trick;
    if (!trick) return;
    picked = { concept: trick === "digit" || trick === "name" ? "OperatingAndMaintenanceExpenses" : "CostOfService", year: "2025" };
    // Each trick starts from the filing as it was sent.
    edit(original);
    if (trick === "digit") edit(original.replace(">166044<", ">266044<"));
    if (trick === "tag") edit(original.replace(">237552</ferc:CostOfService>", ">237552</ferc:CostOfServise>"));
    if (trick === "name") edit(original.replace(/OperatingAndMaintenanceExpenses/, "OperatingCosts").replace(/<\/ferc:OperatingAndMaintenanceExpenses>/, "</ferc:OperatingCosts>"));
  });
  new ResizeObserver(connect).observe(fig);
  code.addEventListener("scroll", connect, { passive: true });
  render();
}

/* ---------- Every gas pipeline's lost gas ---------- */

type Account = [company: number, system: number, year: number, filed: number, l16: string, l30: string, l32: string, l34: string];
const DAY = 86_400;
const squash = (pct: number) => Math.asinh(pct * 3);
const EDGE = [squash(-4.6), squash(6.2)] as const;

export async function accounts(fig: HTMLElement) {
  const [engine, data] = await Promise.all([crates(), filedJson<{ files: Record<string, string>; rows: Account[]; names: Record<string, Named>; systems: Record<string, string[]> }>("gas-accounts")]);
  const times = data.rows.map((r) => r[3]);
  const [start, end] = [Math.min(...times) - 3 * DAY, Math.max(...times) + DAY];
  const hash = data.files["ferc2-xbrl-2025.zip"]!;
  const tip = slot(fig, "tip");
  const reads = { count: read(fig, "count"), gas: read(fig, "gas"), net: read(fig, "net"), gain: read(fig, "gain") };
  let year = 2025;
  let census: Census;
  let shown = new Map<number, Census["rows"][number]>();
  const x = (pct: number, w: number) => side(w) + ((squash(pct) - EDGE[0]) / (EDGE[1] - EDGE[0])) * (w - 2 * side(w));
  const most = Math.max(...data.rows.map((r) => Number(r[4] || 0)));

  const swarm = new Swarm(slot(fig, "swarm"), {
    label: "One dot for each gas pipeline system, placed by lost gas as a share of the gas it received. Use the left and right arrow keys to move between them.",
    height: (w) => (w < 600 ? 360 : 460),
    largest: (w) => clamp(w / 34, 13, 34),
    scale: x,
    under(ctx, { width: w, height: h }) {
      const zero = x(0, w);
      for (const [from, to, colour] of [[0, zero, "63 217 199"], [zero, w, "255 181 71"]] as const) {
        const g = ctx.createLinearGradient(from, 0, to, 0);
        g.addColorStop(from ? 0 : 1, `rgb(${colour} / .1)`);
        g.addColorStop(from ? 1 : 0, `rgb(${colour} / 0)`);
        ctx.fillStyle = g;
        ctx.fillRect(from, 30, to - from, h - 62);
      }
      ctx.font = "500 12px Inter, sans-serif";
      ctx.textAlign = "center";
      for (const pct of w < 600 ? [-3, -1, 0, 1, 5] : [-4, -2, -1, -0.5, 0, 0.5, 1, 2, 5]) {
        ctx.strokeStyle = pct ? "rgb(170 226 220 / .08)" : "rgb(255 255 255 / .55)";
        ctx.beginPath();
        ctx.moveTo(x(pct, w), 30);
        ctx.lineTo(x(pct, w), h - 32);
        ctx.stroke();
        ctx.fillStyle = "#98adaa";
        ctx.fillText(`${pct < 0 ? "−" : ""}${Math.abs(pct)}%`, x(pct, w), h - 12);
      }
      ctx.font = "650 12.5px Inter, sans-serif";
      ctx.fillStyle = "#7fe8da";
      ctx.textAlign = "right";
      ctx.fillText(w < 600 ? "More out than in" : "Reported more gas out than in", zero - 12, 20);
      ctx.fillStyle = "#ffc46b";
      ctx.textAlign = "left";
      ctx.fillText("Reported a loss", zero + 12, 20);
    },
    hover(id, at) {
      const row = id === null ? undefined : shown.get(id);
      tip.hidden = !row;
      if (!row || id === null) return;
      const [, , received, delivered, lost, adds] = row;
      const share = Math.abs((lost! / received!) * 100);
      const who = data.names[row[0]]!;
      const part = data.systems[row[0]]?.[row[7] - 1];
      pin(tip, `<b>${esc(who[0])}</b>${part ? `<span>${esc(part)}</span>` : ""}${ownedBy(who)}<span>${fmt(received! / 1e6, 1)} million Dth in, ${delivered === null ? "deliveries not reported" : `${fmt(delivered! / 1e6, 1)} million out`}</span><strong style="color:${lost! < 0 ? "#7fe8da" : "#ffc46b"}">${lost! < 0 ? "−" : "+"}${fmt(share, share && share < 0.01 ? 4 : 2)}%</strong><small>${adds === 1 ? "its own total adds up" : "its own total doesn’t add up"}</small>`, at, slot(fig, "swarm").clientWidth);
    },
  });

  const run = () => {
    const cut = Math.round(asOf.value * DAY);
    census = engine.gasCensus(cut, hash, data.rows);
    const mine = census.rows.filter((r) => r[1] === year && r[6] && r[4] !== null);
    // Two companies file two systems each, so a dot is known by its system as well as its company.
    shown = new Map(mine.map((r) => [r[0] + 1000 * r[7], r]));
    swarm.set([...shown].map(([id, r]): Dot => ({ id, at: (r[4]! / r[2]!) * 100, size: r[2]! / most, colour: r[4]! < 0 ? "#3fd9c7" : "#ffb547" })));
    const [received, net, gains] = [mine.reduce((n, r) => n + r[2]!, 0), mine.reduce((n, r) => n + r[4]!, 0), mine.filter((r) => r[4]! < 0).length];
    reads.count(String(mine.length), `systems on file for ${year}`);
    reads.gas(`${fmt(received / 1e9, 1)}<small> billion Dth</small>`, "received by those systems");
    reads.net(`${fmt(net / 1e6, 0)}<small> million Dth</small>`, "net gas lost or unaccounted for", mine.length ? "warn" : "");
    reads.gain(`${gains}<small> of ${mine.length}</small>`, "reported more gas out than in", mine.length ? "ok" : "");
    finding(fig, mine.length ? `*${gains} of ${mine.length}* gas systems delivered more than they took in, on paper` : `Nobody had filed for ${year} by *${day(asOf.value)}*`);
  };
  const day = (days: number) => new Date(days * DAY * 1000).toLocaleDateString("en-US", { month: "long", day: "numeric", year: "numeric", timeZone: "UTC" });
  const input = $<HTMLInputElement>(fig, "[data-range=cut] input");
  [input.min, input.max] = [String(Math.floor(start / DAY)), String(Math.ceil(end / DAY))];
  input.value = input.max;
  const later = coalesce(run);
  const asOf = range(fig, "cut", day, later);

  const button = $(fig, '[data-do="play"]');
  const label = $(button, "span");
  let days = 0;
  const film = loop(slot(fig, "swarm"), (dt) => {
    // Filings bunch into two spring seasons, so the quiet months in between go by faster.
    const now = days * DAY;
    const busy = times.some((t) => t > now && t < now + 12 * DAY);
    days = Math.min(Number(input.max), days + dt * (busy ? 13 : 75));
    asOf.set(days);
    run();
    if (days >= Number(input.max)) stop();
  }, false);
  const stop = () => {
    film.running = false;
    label.textContent = "Replay the filing season";
  };
  button.addEventListener("click", () => {
    if (film.running) return stop();
    const season = data.rows.filter((r) => r[2] === year).map((r) => r[3]);
    days = Math.floor(Math.min(...season) / DAY) - 2;
    label.textContent = "Pause";
    film.running = true;
  });
  for (const touched of ["pointerdown", "input"]) input.addEventListener(touched, stop);
  seg(fig, "year", (v) => {
    year = Number(v);
    run();
  });
  run();
}

/** Chapters 01 and 02: what a number loses on its way, the two zeros, building a claim, and the refusals. */
import { $, $$, attempt, coalesce, crates, embedded, esc, finding, onPick, onWidth, range, Refused, rng, seg, slot } from "../client/lib";

/* ---------- Handoffs ---------- */

const FACTS: [name: string, value: string, colour: string][] = [
  ["Which meter", "M-12 at PT-240", "#ffe04a"],
  ["Correction", "Replaces the first reading", "#ff9466"],
  ["Gas day", "March 13, 23 hours", "#ff86b8"],
  ["Uncertainty", "± 0.6%", "#b8a1ff"],
  ["How it was read", "3 of 23 hours estimated", "#6bbcff"],
  ["Heating value", "1,030 Btu per cubic foot", "#3fd9c7"],
];
/** The systems in order, the reader at each, and the facts (by index) it stops passing on. */
const STOPS: [system: string, reader: string, drops: number[]][] = [
  ["Meter", "The measurement technician", []],
  ["Control room", "The controller", [5]],
  ["Measurement", "The scheduler", [4]],
  ["Billing", "The shipper", [3]],
  ["Accounting", "The controller’s office", [1, 2]],
  ["Annual filing", "The public", [0]],
];
const LOST_AT = FACTS.map((_, f) => STOPS.findIndex(([, , drops]) => drops.includes(f)));

export function handoffs(fig: HTMLElement) {
  const [stage, reader] = [slot(fig, "stage"), slot(fig, "reader")];
  let at = 3;
  let width = 0;
  const claim = () => lane.value === "claim";
  const kept = (f: number, stop: number) => claim() || LOST_AT[f]! > stop;

  const draw = () => {
    if (!width) return;
    const down = width < 760; // a phone reads the line from top to bottom
    const [w, h] = down ? [width, 660] : [width, 330];
    const [first, last] = down ? [48, h - 46] : [218, w - 64];
    const along = (stop: number) => first + ((last - first) * stop) / (STOPS.length - 1);
    const lane = (rank: number) => (down ? 116 + rank * 24 : 104 + rank * 25);
    const p = (t: number, s: number) => (down ? `${s.toFixed(1)} ${t.toFixed(1)}` : `${t.toFixed(1)} ${s.toFixed(1)}`);
    const rank = (f: number, stop: number) => FACTS.filter((_, g) => g < f && kept(g, stop)).length;
    const floor = down ? w - 16 : 318;

    const ribbons = FACTS.map(([name, , colour], f) => {
      let d = "";
      const end = claim() ? STOPS.length : LOST_AT[f]!;
      for (let s = 0; s < Math.min(end, STOPS.length) - (claim() ? 1 : 0); s++) {
        const [a, b] = [along(s), along(s + 1)];
        const from = lane(rank(f, s));
        if (s + 1 < end || claim()) {
          const to = lane(rank(f, s + 1));
          d += `${d ? "" : `M${p(a, from)}`}C${p(a + (b - a) * 0.5, from)} ${p(a + (b - a) * 0.5, to)} ${p(b, to)}`;
        }
      }
      const live = d ? `<path class="ribbon" d="${d}" stroke="${colour}"/>` : "";
      if (claim()) return live;
      // The last leg bends out of the bundle and fades before the next system.
      const [a, b] = [along(end - 1), along(end)];
      const from = lane(rank(f, end - 1));
      const twin = STOPS[end]![2].indexOf(f);
      const stop = b - (down ? 18 : 20) - twin * (down ? 20 : 34);
      const low = floor - twin * (down ? 0 : 22);
      const fall = `M${p(a, from)}C${p(a + (stop - a) * 0.62, from)} ${p(stop, from)} ${p(stop, down ? low - 8 : low - 16)}`;
      const g = down ? `x1="0" y1="${a}" x2="0" y2="${stop}"` : `x1="${a}" y1="0" x2="${stop}" y2="0"`;
      return `${live}<linearGradient id="fall${f}" gradientUnits="userSpaceOnUse" ${g}><stop offset="0" stop-color="${colour}"/><stop offset="1" stop-color="${colour}" stop-opacity=".12"/></linearGradient><path class="ribbon" d="${fall}" stroke="url(#fall${f})"/><text class="gone" x="${down ? low : stop + 8}" y="${down ? stop + 14 : low}" text-anchor="end" fill="${colour}">${name}</text>`;
    }).join("");

    const posts = STOPS.map((_, i) => {
      const t = along(i);
      return down
        ? `<path class="post${i === at ? " on" : ""}" d="M88 ${t}H${lane(FACTS.length - 1) + 14}"/>`
        : `<path class="post${i === at ? " on" : ""}" d="M${t} 46V${lane(FACTS.length - 1) + 16}"/>`;
    }).join("");
    const labels = down
      ? ""
      : FACTS.map(([name, value, colour], f) => `<text class="fact" x="${first - 22}" y="${lane(f) + 4}" text-anchor="end"><tspan fill="${colour}">${name}</tspan></text><title>${value}</title>`).join("");
    const spineS = down ? 96 : 70;
    stage.innerHTML = `<div class="sankey" style="height:${h}px"><svg viewBox="0 0 ${w} ${h}" role="img" aria-label="${claim() ? "All six facts reach the annual filing" : "Six facts leave the meter and drop away one system at a time until none is left at the annual filing"}">${posts}${ribbons}<path class="spine" d="M${p(along(0), spineS)}L${p(along(5), spineS)}"/>${labels}${down ? "" : `<text class="fact value" x="${first - 22}" y="${spineS + 5}" text-anchor="end">512,340 Dth</text>`}${claim() && !down ? `<text class="gone keep" x="${w - 64}" y="${floor}" text-anchor="end">Nothing dropped</text>` : ""}</svg>${STOPS.map(([name], i) => `<button type="button" data-step="${i}" style="${down ? `top:${along(i)}px` : `left:${along(i)}px`}"${i === at ? ' aria-current="step"' : ""}>${name}</button>`).join("")}</div>`;
  };
  const show = () => {
    draw();
    const [system, who] = STOPS[at]!;
    const left = FACTS.filter((_, f) => kept(f, at)).length;
    reader.innerHTML = `<p><small>${system}</small><strong>${who}</strong> ${left === 6 ? "has all six facts" : left ? `still has ${left} of 6` : "gets the number and nothing else"}</p><ul>${FACTS.map(([n, v, c], f) => `<li style="--c:${c}"${kept(f, at) ? "" : ' class="gone"'}><small>${n}</small><b>${kept(f, at) ? v : "not passed on"}</b></li>`).join("")}</ul>`;
    const where = ["the meter", "the control room", "measurement", "the billing desk", "accounting", "the annual filing"][at]!;
    finding(fig, claim() ? `Carried as a claim, *6 of 6 facts* reach ${where}` : `${at ? "At" : "Leaving"} ${where}, *${left} of 6 facts* ${left === 1 ? "is" : "are"} left`);
  };
  const lane = seg(fig, "lane", show);
  stage.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLButtonElement>("[data-step]");
    if (!b) return;
    at = Number(b.dataset.step);
    show();
    $(stage, `[data-step="${at}"]`).focus({ preventScroll: true });
  });
  onWidth(stage, (w) => {
    width = w;
    draw();
  });
  show();
}

/* ---------- Two zeros ---------- */

type Mile = { found: number; state: "found" | "clear" | "never" | "old" };
const STATE_NAMES: Record<Mile["state"], string> = { found: "Anomalies found", clear: "Inspected, none found", old: "Inspected too long ago", never: "Never inspected" };

export function zeros(fig: HTMLElement) {
  const draw = rng(41);
  const miles: Mile[] = Array.from({ length: 48 }, (_, i) => {
    if ((i >= 14 && i <= 19) || (i >= 33 && i <= 38) || i === 45) return { found: 0, state: "never" };
    if (i >= 26 && i <= 29) return { found: 0, state: "old" };
    const found = draw() < 0.24 ? 1 + Math.floor(draw() * 4) : 0;
    return { found, state: found ? "found" : "clear" };
  });
  const count = (s: Mile["state"]) => miles.filter((m) => m.state === s).length;
  const zeroes = miles.filter((m) => !m.found).length;
  const [map, tally, one] = [slot(fig, "map"), slot(fig, "tally"), slot(fig, "mile")];
  map.innerHTML = miles
    .map((m, i) => `<button type="button" class="mile" data-i="${i}" data-state="${m.state}" tabindex="${i ? -1 : 0}"><span>${"<i></i>".repeat(m.found)}</span><em></em><b></b></button>`)
    .join("");
  const cells = $$<HTMLButtonElement>(map, ".mile");
  let plain = true;
  const says = (i: number) => {
    const m = miles[i]!;
    return `Mile ${i + 1}: ${m.found ? `${m.found} ${m.found === 1 ? "anomaly" : "anomalies"}` : plain ? "0" : STATE_NAMES[m.state].toLowerCase()}`;
  };
  const show = (view: string) => {
    plain = view === "sheet";
    fig.dataset.view = view;
    cells.forEach((el, i) => {
      const m = miles[i]!;
      $(el, "b").textContent = plain || m.state === "found" || m.state === "clear" ? String(m.found) : m.state === "never" ? "?" : "~";
      el.setAttribute("aria-label", says(i));
    });
    const parts: [string, string, number][] = plain
      ? [["found", "More than 0", count("found")], ["zero", "0", zeroes]]
      : (["found", "clear", "old", "never"] as const).map((s) => [s, STATE_NAMES[s], count(s)]);
    tally.innerHTML = `<div class="split-bar">${parts.map(([s, , n]) => `<i data-state="${s}" style="flex:${n}"></i>`).join("")}</div><ul>${parts.map(([s, name, n]) => `<li data-state="${s}"><b>${n}</b> ${name}</li>`).join("")}</ul>`;
    one.textContent = "48 miles of pipe";
    finding(fig, plain ? `*${zeroes} miles* read 0, and the zeros all look the same` : `Of ${zeroes} zeros, *${count("never") + count("old")}* say nothing about the pipe`);
  };
  const point = (e: Event) => {
    const el = (e.target as Element).closest<HTMLElement>(".mile");
    if (el) one.textContent = says(Number(el.dataset.i));
  };
  map.addEventListener("pointerover", point);
  map.addEventListener("focusin", point);
  roving(map, cells, () => 1);
  seg(fig, "view", show);
  show("sheet");
}

/** One tab stop for a grid of cells; the arrow keys move inside it. */
function roving(host: HTMLElement, cells: HTMLElement[], columns: () => number) {
  host.addEventListener("focusin", (e) => {
    const at = cells.indexOf((e.target as Element).closest<HTMLElement>("button")!);
    if (at < 0) return;
    for (const c of cells) if (c.tabIndex === 0) c.tabIndex = -1;
    cells[at]!.tabIndex = 0;
  });
  host.addEventListener("keydown", (e) => {
    const at = cells.indexOf(document.activeElement as HTMLElement);
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns(), ArrowUp: -columns(), Home: -cells.length, End: cells.length }[e.key];
    if (at < 0 || !step) return;
    e.preventDefault();
    const list = cells.filter((c) => !c.hidden);
    list[Math.max(0, Math.min(list.length - 1, list.indexOf(cells[at]!) + step))]?.focus();
  });
}

/* ---------- Claims ---------- */

const SOURCES = ["assumed", "uncalibrated", "calibrated", "reported", "measured"];
const NAMES = ["Assumed", "Modeled, never checked", "Modeled and checked", "Reported in a filing", "Measured"];
const CEILINGS = ["Assumed", "Uncalibrated", "ModelledCalibrated", "Reported", "Measured"];
const RUNGS: [flag: string, tag: string, use: string, short: string][] = [
  ["assumed", "Assumed", "A what-if", "a what-if"],
  ["modelled", "Unchecked estimate", "Deciding what to check next", "deciding what to check next"],
  ["modelled", "Modeled and checked", "A forecast inside the checked range", "a forecast"],
  ["reported", "Reported", "Quoting it as filed", "quoting what was filed"],
  ["measured", "Measured", "A bill, an allocation or a filing draft", "a bill or a filing draft"],
];
const COLOURS = ["#ffb566", "#b8a1ff", "#a18bff", "#6bbcff", "#52e0a4"];
const BLOCKED: Record<string, [title: string, why: string, fix: string]> = {
  NotObservable: ["Not observed", "One input was never collected. That isn’t a zero, and it isn’t an estimate.", "Get the reading, or ask a question that doesn’t need it."],
  Stale: ["Out of date", "One input is past the period it was valid for, so the old number is withheld.", "Renew the marked input and ask again."],
  Unknown: ["Unknown", "The inputs don’t support an answer.", "Strengthen the marked input."],
};

export async function claims(fig: HTMLElement) {
  const engine = await crates();
  const givens = $$(fig, "[data-given]");
  const [card, wires] = [slot(fig, "card"), slot(fig, "wires")];
  const draw = coalesce(() => {
    const inputs = givens.map((_, i) => ({ source: SOURCES[levels[i]!.value]!, condition: states[i]!.value }));
    const a = engine.evidence(purpose.value, inputs);
    const ranks = a.inputs.map((x) => CEILINGS.indexOf(x.ceiling));
    const weakest = Math.min(...ranks);
    const blocked = inputs.map((x) => x.condition !== "current");
    const stopped = a.shown !== "value";
    const limits = inputs.map((_, i) => (stopped ? blocked[i]! || !blocked.some(Boolean) : ranks[i] === weakest && ranks.some((r) => r !== weakest)));
    givens.forEach((g, i) => {
      g.style.setProperty("--c", blocked[i] ? "#ff7474" : (COLOURS[ranks[i]!] ?? "#ffb566"));
      g.classList.toggle("limits", limits[i]!);
    });
    wires.innerHTML = inputs
      .map((_, i) => {
        const y = 50 + i * 100;
        const colour = blocked[i] ? "#ff7474" : (COLOURS[ranks[i]!] ?? "#ffb566");
        return `<path d="M0 ${y}C55 ${y} 45 150 100 150" stroke="${colour}" class="${limits[i] ? "limits" : ""}${blocked[i] ? " cut" : ""}"/>`;
      })
      .join("");
    const top = CEILINGS.indexOf(a.ceiling);
    const ladder = `<ol class="rungs">${RUNGS.map(([, tag, use], r) => `<li style="--c:${COLOURS[r]}" class="${!stopped && r <= top ? "on" : ""}${!stopped && r === top ? " peak" : ""}"><b>${tag}</b><span>${use}</span></li>`).reverse().join("")}</ol>`;
    if (!stopped && top >= 0) {
      const [kind, tag, , short] = RUNGS[top]!;
      card.innerHTML = `<div class="claim-card ${kind}"><div><small>Energy delivered, March 13</small><p class="figure-number">512,340 <small>Dth</small></p><span class="flag ${kind}">${a.knowledge === "Known" ? "" : "Estimated · "}${tag}</span></div><p class="label">Good enough for</p>${ladder}</div>`;
      const mixed = ranks.some((r) => r !== weakest);
      finding(fig, mixed ? `The weakest input sets the limit: this result is good for *${short}*` : `All three inputs agree, so the result is good for *${short}*`);
    } else {
      const [name, why, fix] = BLOCKED[a.blocking ?? "Unknown"] ?? BLOCKED.Unknown!;
      card.innerHTML = `<div class="claim-card refused"><div><small>Energy delivered, March 13</small><p class="figure-number none">${name}</p><span class="flag refused">Refused${a.code ? ` · ${a.code}` : ""}</span></div><p>${why} ${fix}</p><p class="label">Good enough for</p>${ladder}</div>`;
      finding(fig, `The answer is *refused${a.code ? `, ${a.code}` : ""}*, and the marked input says why`);
    }
  });
  const levels = givens.map((_, i) => range(fig, `level${i}`, (v) => NAMES[v]!, () => draw()));
  const states = givens.map((_, i) => seg(fig, `state${i}`, () => draw()));
  const purpose = seg(fig, "purpose", draw);
  const first = attempt(() => engine.evidence("physical", [{ source: "measured", condition: "current" }]));
  if (first instanceof Refused) throw first;
  draw();
}

/* ---------- Refusals ---------- */

export function refusals(fig: HTMLElement) {
  const all = embedded<[code: number, name: string, meaning: string, exit: number | string][]>(fig, "refusals");
  const families = embedded<Record<string, [name: string, colour: string]>>(fig, "families");
  const query = $<HTMLInputElement>(fig, '[data-slot="query"]');
  const [grid, detail, count] = [slot(fig, "grid"), slot(fig, "detail"), slot(fig, "count")];
  const chips = $$<HTMLButtonElement>(fig, "[data-word]");
  grid.innerHTML = Object.entries(families)
    .map(([f, [name, colour]]) => {
      const mine = all.filter(([code]) => String(code)[0] === f);
      return `<section style="--c:${colour}"><h4><code>${f}xx</code>${name}<span>${mine.length}</span></h4><div class="cells">${mine.map(([code, n]) => `<button type="button" data-code="${code}" tabindex="-1" aria-label="${code} ${esc(n)}"></button>`).join("")}</div></section>`;
    })
    .join("");
  const cells = $$<HTMLButtonElement>(grid, "[data-code]");
  let chosen = 0;
  const show = (code: number) => {
    const row = all.find(([c]) => c === code);
    if (!row) return;
    chosen = code;
    const [, name, meaning, exit] = row;
    const [family, colour] = families[String(code)[0]!]!;
    for (const c of cells) c.classList.toggle("on", Number(c.dataset.code) === code);
    detail.style.setProperty("--c", colour);
    detail.innerHTML = `<small>${family}</small><p class="code-number">${code}</p><strong>${esc(name)}</strong><p>${esc(meaning).replace(/`(.+?)`/g, "<code>$1</code>")}</p><dl><div><dt>Exit code</dt><dd>${esc(String(exit))}</dd></div><div><dt>Look it up</dt><dd><code>fpline explain ${code}</code></dd></div></dl>`;
  };
  const filter = () => {
    const words = query.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = new Set(all.filter(([code, name, meaning]) => words.every((w) => `${code} ${name} ${name.replaceAll(" ", "")} ${meaning}`.toLowerCase().includes(w))).map(([code]) => code));
    for (const c of cells) c.classList.toggle("dim", words.length > 0 && !hits.has(Number(c.dataset.code)));
    for (const c of chips) c.setAttribute("aria-pressed", String(c.dataset.word === query.value.trim().toLowerCase()));
    count.textContent = !words.length ? `All ${all.length} shown` : hits.size ? `${hits.size} of ${all.length} match` : "No refusal mentions that. Try a shorter word.";
    if (words.length && hits.size && !hits.has(chosen)) show([...hits][0]!);
  };
  const point = (e: Event) => {
    const el = (e.target as Element).closest<HTMLElement>("[data-code]");
    if (el) show(Number(el.dataset.code));
  };
  grid.addEventListener("pointerover", point);
  grid.addEventListener("focusin", point);
  grid.addEventListener("click", point);
  roving(grid, cells, () => {
    const box = $(grid, ".cells").getBoundingClientRect().width;
    return Math.max(1, Math.round(box / (cells[1]!.offsetLeft - cells[0]!.offsetLeft || box)));
  });
  query.addEventListener("input", filter);
  slot(fig, "chips").addEventListener("click", (e) => {
    const word = (e.target as Element).closest<HTMLElement>("[data-word]")?.dataset.word;
    if (!word) return;
    query.value = query.value === word ? "" : word;
    filter();
  });
  show(403);
  $(grid, '[data-code="403"]').tabIndex = 0;
  filter();
  onPick(fig, (id) => {
    query.value = "";
    filter();
    show(Number(id));
  });
}

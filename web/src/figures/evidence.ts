/** Chapter 06: building a claim from three inputs, and the refusals. */
import { $, $$, attempt, coalesce, crates, embedded, esc, finding, onPick, range, Refused, seg, slot } from "../client/lib";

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
    if (at < 0 || !step || e.altKey || e.ctrlKey || e.metaKey) return;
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
    detail.innerHTML = `<small>${family}</small><p class="code-number">${code}</p><strong>${esc(name)}</strong><p>${esc(meaning).replace(/`(.+?)`/g, "<code>$1</code>")}</p><dl><div><dt>Exit code</dt><dd>${esc(String(exit))}</dd></div><div><dt>Look it up</dt><dd><code>fpline explain FPLINE-REF-${code}</code></dd></div></dl>`;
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

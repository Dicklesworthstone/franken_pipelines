/** Chapters 01 and 02: what a number loses on its way, the two zeros, building a claim, and the refusal finder. */
import { $, $$, attempt, coalesce, crates, embedded, esc, Refused, rng, seg, slot } from "../client/lib";

/* ---------- Handoffs ---------- */

const FACTS: [name: string, value: string][] = [
  ["Meter", "M-12 at PT-240"],
  ["Gas day", "March 13, 23 hours"],
  ["Heating value", "1,030 Btu per cubic foot"],
  ["How it was read", "Measured, with 3 hours estimated"],
  ["Uncertainty", "± 0.6%"],
  ["Correction", "Replaces the first reading"],
];
/** The systems in order, and the facts (by index) each one stops passing on. */
const STOPS: [system: string, reader: string, drops: number[]][] = [
  ["Meter", "the measurement technician", []],
  ["Control room", "the controller", [2]],
  ["Measurement", "the scheduler", [3]],
  ["Billing", "the shipper", [4]],
  ["Accounting", "the controller’s office", [1, 5]],
  ["Annual filing", "the public", [0]],
];

export function handoffs(fig: HTMLElement) {
  const stage = slot(fig, "stage");
  stage.innerHTML = `<ol class="stops">${STOPS.map(([name], i) => `<li><button type="button" data-step="${i}"><i></i>${name}</button></li>`).join("")}</ol><div class="records"><section class="record" data-kind="usual"><h4>The usual record</h4><p class="figure-number">512,340 <small>Dth</small></p><ul>${FACTS.map(([n, v]) => `<li><span>${n}</span><b>${v}</b></li>`).join("")}</ul><p class="tally"></p></section><section class="record" data-kind="claim"><h4>The FrankenPipelines claim</h4><p class="figure-number">512,340 <small>Dth</small><span class="flag measured">Measured, partly estimated</span></p><ul>${FACTS.map(([n, v]) => `<li><span>${n}</span><b>${v}</b></li>`).join("")}</ul><p class="tally"></p></section></div>`;
  const buttons = $$<HTMLButtonElement>(stage, "[data-step]");
  const usual = $(stage, '[data-kind="usual"]');
  const claim = $(stage, '[data-kind="claim"]');
  const show = (at: number) => {
    buttons.forEach((b, i) => {
      b.classList.toggle("past", i < at);
      if (i === at) b.setAttribute("aria-current", "step");
      else b.removeAttribute("aria-current");
    });
    stage.style.setProperty("--at", String(at / (STOPS.length - 1)));
    const gone = new Set(STOPS.slice(0, at + 1).flatMap(([, , drops]) => drops));
    $$(usual, "li").forEach((li, i) => {
      li.classList.toggle("gone", gone.has(i));
      $(li, "b").textContent = gone.has(i) ? "not passed on" : FACTS[i]![1];
    });
    const left = FACTS.length - gone.size;
    const reader = STOPS[at]![1];
    $(usual, ".tally").textContent =
      left === FACTS.length ? `At the meter, ${reader} knows all six facts.` : left === 0 ? `By now ${reader} gets the number and nothing else.` : `Here ${reader} still knows ${left} of 6.`;
    $(claim, ".tally").textContent = `All six facts, and a list of the ${at + 1 === 1 ? "one system" : `${at + 1} systems`} that handled it.`;
  };
  stage.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLButtonElement>("[data-step]");
    if (b) show(Number(b.dataset.step));
  });
  show(3);
}

/* ---------- Two zeros ---------- */

type Mile = { found: number; state: "found" | "clear" | "never" | "old" };
export function zeros(fig: HTMLElement) {
  const draw = rng(41);
  const miles: Mile[] = Array.from({ length: 48 }, (_, i) => {
    if ((i >= 14 && i <= 19) || (i >= 33 && i <= 38) || i === 45) return { found: 0, state: "never" };
    if (i >= 26 && i <= 29) return { found: 0, state: "old" };
    const found = draw() < 0.24 ? 1 + Math.floor(draw() * 4) : 0;
    return { found, state: found ? "found" : "clear" };
  });
  const count = (s: Mile["state"]) => miles.filter((m) => m.state === s).length;
  const total = miles.reduce((n, m) => n + m.found, 0);
  const map = slot(fig, "map");
  map.innerHTML = miles.map((m, i) => `<span class="mile" data-state="${m.state}" title="Mile ${i + 1}"><b>${m.found}</b></span>`).join("");
  const WORD = { found: "", clear: "none found", never: "never inspected", old: "inspection out of date" };
  const show = (view: string) => {
    fig.dataset.view = view;
    $$(map, ".mile").forEach((el, i) => {
      const m = miles[i]!;
      const plain = view === "sheet";
      $(el, "b").textContent = plain || m.state === "found" || m.state === "clear" ? String(m.found) : m.state === "never" ? "?" : "~";
      el.title = `Mile ${i + 1}: ${plain ? m.found : m.state === "found" ? `${m.found} found` : WORD[m.state]}`;
    });
    const quiet = miles.filter((m) => !m.found).length;
    slot(fig, "says").innerHTML =
      view === "sheet"
        ? `<strong>${total} anomalies, and ${quiet} miles reading 0.</strong> The zeros all look the same.`
        : `<strong>Of those ${quiet} miles, ${count("clear")} were inspected and clear.</strong> <span class="key never">${count("never")} were never inspected</span> and <span class="key old">${count("old")} were inspected too long ago to rely on</span>.`;
  };
  seg(fig, "view", show);
  show("sheet");
}

/* ---------- Claims ---------- */

const CEILING: Record<string, [flag: string, tag: string, use: string]> = {
  Measured: ["measured", "Measured", "It can back a bill, an allocation or a filing draft."],
  Reported: ["reported", "Reported", "It can be quoted as filed, with the filing attached."],
  ModelledCalibrated: ["modelled", "Modeled and checked", "It can back a forecast in the range the model was checked on."],
  Uncalibrated: ["modelled", "Unchecked estimate", "It can tell you what to check next."],
  Assumed: ["assumed", "Assumed", "It can only back a what-if."],
  Assertion: ["assumed", "Asserted", "It supports nothing on its own."],
};
const STATE: Record<string, [title: string, why: string]> = {
  NotObservable: ["Not observed", "One input was never collected, so there is no number to show. It isn’t zero, and it isn’t an estimate."],
  Stale: ["Out of date", "One input is past the period it was valid for. The old number is withheld until it’s renewed."],
  Unknown: ["Unknown", "The inputs don’t support an answer."],
};

export async function claims(fig: HTMLElement) {
  const engine = await crates();
  const givens = $$(fig, "[data-given]");
  const card = slot(fig, "card");
  const draw = coalesce(() => {
    const inputs = givens.map((g) => ({ source: $<HTMLSelectElement>(g, "[data-source]").value, condition: $<HTMLSelectElement>(g, "[data-condition]").value }));
    const a = engine.evidence(purpose.value, inputs);
    const order = ["Assertion", "Assumed", "Uncalibrated", "ModelledCalibrated", "Reported", "Measured"];
    const weakest = Math.min(...a.inputs.map((i) => order.indexOf(i.ceiling)));
    const mixed = new Set(a.inputs.map((i) => i.ceiling)).size > 1;
    givens.forEach((g, i) => {
      const at = a.inputs[i]!.ceiling;
      const [kind, tag] = CEILING[at]!;
      const blocked = inputs[i]!.condition !== "current";
      g.classList.toggle("limits", blocked || (mixed && order.indexOf(at) === weakest && a.shown === "value"));
      $(g, "[data-verdict]").innerHTML = blocked
        ? `<span class="flag unseen">${inputs[i]!.condition === "stale" ? "Out of date" : "Not observed"}</span>`
        : `<span class="flag ${kind}">${tag}</span>`;
    });
    if (a.shown === "value") {
      const [kind, tag, use] = CEILING[a.ceiling]!;
      const known = a.knowledge === "Known" ? "Known" : "Estimated";
      card.innerHTML = `<div class="claim-card ${kind}"><small>Energy delivered, March 13</small><p class="figure-number">512,340 <small>Dth</small></p><span class="flag ${kind}">${tag}</span><dl><div><dt>State</dt><dd>${known}</dd></div><div><dt>What it can do</dt><dd>${use}</dd></div><div><dt>Limited by</dt><dd>${mixed ? "The marked input, the weakest of the three" : "All three inputs equally"}</dd></div></dl></div>`;
    } else {
      const [name, why] = STATE[a.blocking ?? "Unknown"] ?? STATE.Unknown!;
      card.innerHTML = `<div class="claim-card unseen"><small>Energy delivered, March 13</small><p class="figure-number none">${name}</p><span class="flag refused">Refused${a.code ? ` · ${a.code}` : ""}</span><dl><div><dt>Why</dt><dd>${why}</dd></div><div><dt>What to do</dt><dd>${a.blocking === "Stale" ? "Renew the marked input and ask again." : "Get the reading, or ask a question that doesn’t need it."}</dd></div></dl></div>`;
    }
  });
  const purpose = seg(fig, "purpose", draw);
  for (const s of $$(fig, "select")) s.addEventListener("change", draw);
  // Open on the point: one weak input among good ones.
  $<HTMLSelectElement>(givens[1]!, "[data-source]").value = "uncalibrated";
  const first = attempt(() => engine.evidence("physical", [{ source: "measured", condition: "current" }]));
  if (first instanceof Refused) throw first;
  draw();
}

/* ---------- Refusals ---------- */

export function refusals(fig: HTMLElement) {
  const all = embedded<[code: number, name: string, meaning: string, exit: number][]>(fig, "refusals");
  const query = $<HTMLInputElement>(fig, '[data-slot="query"]');
  const list = slot(fig, "list");
  const chips = $$<HTMLButtonElement>(fig, "[data-word]");
  const spaced = (name: string) => name.replace(/([a-z])([A-Z])/g, "$1 $2");
  const show = () => {
    const words = query.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = all.filter(([code, name, meaning]) => {
      const hay = `${code} ${spaced(name)} ${name} ${meaning}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
    for (const c of chips) c.setAttribute("aria-pressed", String(c.dataset.word === query.value.trim().toLowerCase()));
    slot(fig, "count").textContent = words.length ? `${hits.length} of ${all.length} match` : `All ${all.length}, in order`;
    list.innerHTML = hits.length
      ? hits.map(([code, name, meaning, exit]) => `<li><b>${code}</b><div><strong>${esc(spaced(name))}</strong><span>${esc(meaning).replace(/`(.+?)`/g, "<code>$1</code>")}</span></div><small>exit ${exit}</small></li>`).join("")
      : `<li class="none"><div><strong>No refusal mentions that.</strong><span>Try a shorter word, such as “meter” or “rate”.</span></div></li>`;
    list.scrollTop = 0;
  };
  query.addEventListener("input", show);
  slot(fig, "chips").addEventListener("click", (e) => {
    const word = (e.target as Element).closest<HTMLElement>("[data-word]")?.dataset.word;
    if (!word) return;
    query.value = query.value === word ? "" : word;
    show();
  });
  show();
}

/** Chapter 07: the response envelope and an approval bound to exact text. */
import { $, $$, attempt, coalesce, crates, embedded, esc, Refused, seg, slot } from "../client/lib";

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
const KEYS: Record<string, string> = {
  verb: "The command that ran",
  anchor: "The snapshot of the data it read. Ask again with the same anchor and you get the same answer.",
  mode: "Shadow means nothing outside the program was changed",
  data: "The answer. Text from outside sources is listed under untrusted, so an agent won’t take it for an instruction.",
  refusal: "Empty, or a numbered reason with the evidence, the fix and when to retry",
  next_actions: "Commands that make sense next, with their arguments filled in",
  flags: "Claims this software can never make. All false, every time.",
  warnings: "Things to know that didn’t stop the answer",
  certificate: "A pointer to a proof, when the answer has one",
};
const ORDER = ["v", "verb", "anchor", "mode", "event", "data", "refusal", "next_actions", "warnings", "certificate", "flags"];

function paint(v: Json, depth = 0): string {
  const pad = "  ".repeat(depth + 1);
  const end = "  ".repeat(depth);
  if (v === null) return '<i class="n">null</i>';
  if (typeof v === "boolean") return `<i class="b">${v}</i>`;
  if (typeof v === "number") return `<i class="d">${v}</i>`;
  if (typeof v === "string") return `<i class="s">"${esc(v)}"</i>`;
  if (Array.isArray(v)) return v.length ? `[\n${v.map((x) => pad + paint(x, depth + 1)).join(",\n")}\n${end}]` : "[]";
  const rows = Object.entries(v);
  return rows.length ? `{\n${rows.map(([k, x]) => `${pad}<i class="k">"${k}"</i>: ${paint(x, depth + 1)}`).join(",\n")}\n${end}}` : "{}";
}

export function envelope(fig: HTMLElement) {
  const all = embedded<Record<string, Record<string, Json>>>(fig, "envelopes");
  const [json, keys] = [slot(fig, "json"), slot(fig, "keys")];
  const START: Record<string, string> = { result: "data", plan: "next_actions", refusal: "refusal" };
  const pick = (key: string, scroll: boolean) => {
    for (const el of $$(json, "[data-key]")) el.classList.toggle("on", el.dataset.key === key);
    for (const el of $$(keys, "button")) el.setAttribute("aria-pressed", String(el.dataset.key === key));
    if (!scroll) return;
    const row = $(json, `[data-key="${key}"]`);
    json.scrollTo({ top: row.offsetTop - 24, behavior: "smooth" });
  };
  const show = (kind: string) => {
    const doc = all[kind]!;
    json.innerHTML = `{${ORDER.filter((k) => k in doc)
      .map((k, i, list) => `<span data-key="${k}">  <i class="k">"${k}"</i>: ${paint(doc[k]!, 1)}${i < list.length - 1 ? "," : ""}</span>`)
      .join("")}}`;
    keys.innerHTML = Object.entries(KEYS)
      .filter(([k]) => k in doc)
      .map(([k, what]) => `<li><button type="button" data-key="${k}"><code>${k}</code><span>${what}</span></button></li>`)
      .join("");
    json.scrollTop = 0;
    pick(START[kind]!, false);
  };
  seg(fig, "kind", show);
  keys.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLElement>("button");
    if (b) pick(b.dataset.key!, true);
  });
  json.addEventListener("click", (e) => {
    const row = (e.target as Element).closest<HTMLElement>("[data-key]");
    if (row && KEYS[row.dataset.key!]) pick(row.dataset.key!, false);
  });
  show("result");
}

export async function release(fig: HTMLElement) {
  const engine = await crates();
  const draft = $<HTMLTextAreaElement>(fig, '[data-slot="draft"]');
  const [print, state] = [slot(fig, "print"), slot(fig, "state")];
  const button = $<HTMLButtonElement>(fig, '[data-do="approve"]');
  let approved = "";
  const draw = coalesce(() => {
    const now = attempt(() => engine.digest(draft.value));
    if (now instanceof Refused) return;
    // Mark the characters that differ from the approved fingerprint.
    print.innerHTML = [...now].map((c, i) => (approved && approved[i] !== c ? `<u>${c}</u>` : c)).join("");
    const holds = approved === now;
    fig.dataset.state = !approved ? "open" : holds ? "approved" : "changed";
    state.innerHTML = !approved
      ? "Not approved yet"
      : holds
        ? '<span class="flag measured">Approved</span> The fingerprint matches.'
        : '<span class="flag refused">No longer approved</span> The text has changed since it was signed off.';
    button.textContent = approved && !holds ? "Approve this version" : "Approve this draft";
    button.disabled = holds && approved !== "";
  });
  draft.addEventListener("input", draw);
  button.addEventListener("click", () => {
    approved = engine.digest(draft.value);
    draw();
  });
  draw();
}

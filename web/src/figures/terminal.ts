/** The `fpline` command line itself: the real catalogue and parser, in a module of their own. */
import { $, commandLine, esc, finding, fmt, onPick, reduced, slot } from "../client/lib";
import type { Cycle, GasDay, Printed } from "../client/engine";
import { plain } from "../wording";

interface Verb {
  id: string;
  class: string;
  description: string;
}
/** What an agent might type to work out a ceiling, one wrong turn included. */
const SCRIPT: [thinks: string, line: string][] = [
  ["Which question is this, and what will the answer contain?", "fpline question show Q-RATES-02"],
  ["Run the ceiling for the 2026 index year.", "fpline tariff ceiling run --movement epping-2026 --index-yaer 2026"],
  ["Exit 2, a flag it doesn’t know. Read the help.", "fpline tariff ceiling run --help"],
  ["It’s --index-year. Try again.", "fpline tariff ceiling run --movement epping-2026 --index-year 2026"],
  ["Accepted. What would refusal 182 mean if it came back?", "fpline explain FPLINE-REF-182"],
];
const central = (at: Cycle["nominations"]) => new Date((at.unix + at.offset) * 1000).toLocaleString("en-US", { weekday: "short", hour: "numeric", minute: "2-digit", timeZone: "UTC" });
const words = (s: string) => esc(plain(s));
const pre = (s: string) => `<pre>${s}</pre>`;
const pairs = (rows: [string, string][]) => `<dl>${rows.map(([k, v]) => `<div><dt>${k}</dt><dd>${v}</dd></div>`).join("")}</dl>`;
const run = (line: string, text = line) => `<button type="button" data-run="${esc(line)}">${esc(text)}</button>`;
/** JSON, coloured. Each string is cleaned up by itself, so the quotes around it stay JSON's own. */
export const lit = (json: unknown) =>
  JSON.stringify(json, null, 2).replace(/("(?:[^"\\]|\\.)*")(:?)/g, (_, s: string, key: string) => `<i class="${key ? "k" : "s"}">${esc(JSON.stringify(plain(JSON.parse(s))))}</i>${key}`);
const kindOf = (v: unknown) => (typeof v === "string" ? "text" : Array.isArray(v) ? "list" : typeof v);

/** Lays out one answer. The words and numbers are the module's. */
const PRINT: Record<string, (body: any) => string> = {
  commands({ verbs }: { verbs: Verb[] }) {
    const groups = Map.groupBy(verbs, (v) => v.id.split(".")[0]!);
    return `<p>${verbs.length === 1 ? "1 command" : `${verbs.length} commands`}. Pick one to read its help.</p><div class="verbs">${[...groups]
      .map(([noun, list]) => `<div><b>${noun}</b>${list.map((v) => run(`fpline ${v.id.replaceAll(".", " ")} --help`, v.id.split(".").slice(1).join(" "))).join("")}</div>`)
      .join("")}</div>`;
  },
  help: (text: string) => pre(words(text.replaceAll(" (exit ", " [exit ").replace(/\[exit (\d)\)/g, "[exit $1]"))),
  schema: (body) => pre(lit(body)),
  docs: (body) => pre(lit(body)),
  questions: (list: { id: string; question: string }[]) => `<ul>${list.map((q) => `<li>${run(`fpline question show ${q.id}`, q.id)} ${words(q.question)}</li>`).join("")}</ul>`,
  question: (q: { question: string; answers: string[]; refusals: number[] }) =>
    `<strong>${words(q.question)}</strong>${pairs([
      ["answers with", q.answers.map(words).join(", ")],
      ["can be stopped by", q.refusals.map((c) => run(`fpline explain FPLINE-REF-${c}`, String(c))).join(" ")],
    ])}`,
  refusal: (r: { code: number; name: string; meaning: string }) => `<strong><span class="flag refused">${r.code}</span> ${esc(r.name.replace(/([a-z])([A-Z])/g, "$1 $2"))}</strong><p>${words(r.meaning)}</p>`,
  retired: (r: { code: number; now: number[] }) => `<strong><span class="flag refused">${r.code}</span> Retired</strong><p>The number isn’t reused. Look up ${r.now.map((c) => run(`fpline explain FPLINE-REF-${c}`, String(c))).join(" or ")} instead.</p>`,
  gasday: (d: GasDay) =>
    `<strong>${d.hours} hours, ${central(d.start)} to ${central(d.end)} Central</strong><table><thead><tr><th>Cycle</th><th>Nominate by</th><th>Scheduled</th><th>Flows from</th></tr></thead><tbody>${d.cycles
      .map((c) => `<tr><td>${c.name}</td><td>${central(c.nominations)}</td><td>${central(c.scheduled)}</td><td>${central(c.flow_start)}</td></tr>`)
      .join("")}</tbody></table>`,
  stack: ({ rows }: { rows: { name: string; pin: string; last_verified: string }[] }) =>
    `<table><thead><tr><th>Dependency</th><th>Pinned at</th><th>Last checked</th></tr></thead><tbody>${rows.map((r) => `<tr><td>${words(r.name)}</td><td>${words(r.pin)}</td><td>${words(r.last_verified)}</td></tr>`).join("")}</tbody></table>`,
  accepted(body: { verb: string; arguments: Record<string, unknown>; docs: { verbs: Verb[] } }) {
    const given = Object.entries(body.arguments);
    return `<strong class="ok">Accepted: ${words(body.verb)}</strong>${pairs([
      ...given.map(([k, v]): [string, string] => [esc(k), `${words(typeof v === "string" ? v : JSON.stringify(v))} <small>${kindOf(v)}</small>`]),
      ["kind of command", esc(body.docs.verbs[0]?.class ?? "")],
    ])}<p>Parsed, typed and checked. Installed, it goes to your local fpline service.</p>`;
  },
  documented: (body: { verb: string; docs: { verbs: Verb[] } }) =>
    `<strong class="ok">${words(body.verb)}</strong><p>${words(body.docs.verbs[0]?.description ?? "")}</p>${pairs([["kind of command", esc(body.docs.verbs[0]?.class ?? "")]])}<p>This is one of its documented forms. Installed, it goes to your local fpline service.</p>`,
};

const SAYS: Record<string, string> = {
  commands: "The real command line, *answering in your browser*",
  help: "Every command *explains its own flags*",
  question: "A saved question *lists the fields* its answer will have",
  questions: "The questions a pipeline company asks, *saved and numbered*",
  refusal: "Every refusal has *a number and a meaning*",
  retired: "A retired number still *points to its replacement*",
  unknown: "Every refusal has *a number and a meaning*",
  stack: "Every outside dependency is *pinned to one version*",
  accepted: "Typed, checked and *accepted* by the real parser",
  documented: "Every command *comes with working examples*",
};

export async function terminal(fig: HTMLElement) {
  const [screen, form, tries] = [slot(fig, "screen"), slot(fig, "form"), slot(fig, "tries")];
  const input = $<HTMLInputElement>(form, "input");
  const agent = $<HTMLButtonElement>(fig, '[data-do="agent"]');
  const engine = await commandLine();
  engine.call("fpline stack show"); // the catalogue is built on the first call
  const past: string[] = [];
  let at = 0;

  function type(line: string, thinks = "") {
    const typed = line.trim();
    const full = /^fpline(\s|$)/.test(typed) ? typed : `fpline ${typed}`;
    const t = performance.now();
    const answer = engine.call<Printed>(full);
    const ms = performance.now() - t;
    const show = PRINT[answer.kind];
    const entry = document.createElement("div");
    entry.className = `entry${answer.exit ? " no" : ""}`;
    entry.innerHTML = `${thinks ? `<p class="thinks"># ${esc(thinks)}</p>` : ""}<p class="typed"><i>$</i>${esc(full)}</p><div class="printed">${show ? show(answer.body) : `<strong class="bad">${words(String(answer.body))}</strong>`}</div><p class="exit">${answer.kind === "documented" ? "" : `exit ${answer.exit}, `}${fmt(ms, 1)} ms</p>`;
    screen.append(entry);
    while (screen.children.length > 24) screen.firstElementChild!.remove();
    const printed = $(entry, ".printed");
    if (printed.scrollHeight > 420 && answer.kind !== "commands") {
      printed.classList.add("long");
      const more = document.createElement("button");
      more.className = "more-lines";
      more.type = "button";
      more.textContent = "Show the rest";
      more.addEventListener("click", () => {
        printed.classList.remove("long");
        more.remove();
      });
      printed.after(more);
    }
    // A long answer opens at its command; a short one lands above the prompt, under what came before.
    const long = entry.offsetHeight > screen.clientHeight - 32;
    screen.scrollTo({ top: long ? entry.offsetTop - 14 : screen.scrollHeight, behavior: reduced ? "auto" : "smooth" });
    finding(fig, answer.exit === 2 ? "A mistake comes back as *exit 2*, before anything runs" : answer.exit ? `It can’t be answered, so it comes back as *exit ${answer.exit}*` : answer.kind === "gasday" ? `That gas day has *${(answer.body as GasDay).hours} hours*` : (SAYS[answer.kind] ?? SAYS.commands!));
    return answer;
  }
  const enter = (line: string) => {
    if (!line.trim()) return;
    stop();
    past.push(line);
    at = past.length;
    input.value = "";
    type(line);
  };
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    enter(input.value);
  });
  input.addEventListener("keydown", (e) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (!step || !past.length) return;
    e.preventDefault();
    at = Math.max(0, Math.min(past.length, at + step));
    input.value = past[at] ?? "";
  });
  for (const place of [screen, tries])
    place.addEventListener("click", (e) => {
      const line = (e.target as Element).closest<HTMLElement>("[data-run]")?.dataset.run;
      if (line) enter(line);
    });

  /* An agent's session, typed at a readable pace. */
  let playing = 0;
  const stop = () => {
    if (playing) input.value = "";
    playing = 0;
    agent.querySelector("span")!.textContent = "Watch an agent use it";
  };
  const wait = (ms: number) => new Promise((done) => setTimeout(done, reduced ? 0 : ms));
  agent.addEventListener("click", async () => {
    if (playing) return stop();
    const mine = (playing = Date.now());
    agent.querySelector("span")!.textContent = "Stop";
    screen.replaceChildren();
    for (const [thinks, line] of SCRIPT) {
      for (let i = 1; !reduced && i <= line.length; i += 2) {
        input.value = line.slice(0, i);
        await wait(16);
        if (playing !== mine) return;
      }
      await wait(220);
      if (playing !== mine) return;
      input.value = "";
      type(line, thinks);
      await wait(2600);
      if (playing !== mine) return;
    }
    stop();
    finding(fig, "One wrong flag, one look at the help, and *it’s through*");
  });
  // Clicking into the prompt takes it back from the agent.
  input.addEventListener("focus", () => playing && stop());
  type("fpline");
  screen.scrollTop = 0;
  onPick(fig, (id) => {
    stop();
    type(`fpline question show ${id}`);
  });
}

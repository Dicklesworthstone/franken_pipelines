/** Chapter 09: the workspace's crates and what depends on what. Also the job picker near the top of the page. */
import { $, $$, embedded, esc, fmt, onPick, onWidth, slot } from "../client/lib";

interface Crate {
  name: string;
  layer: number;
  lines: number;
  tests: number;
  uses: string[];
  does: string;
  here: boolean;
}
export function crates(fig: HTMLElement) {
  const all = embedded<Crate[]>(fig, "crates");
  const layers = embedded<[name: string, colour: string][]>(fig, "layers");
  const [graph, about] = [slot(fig, "graph"), slot(fig, "about")];
  const most = Math.max(...all.map((c) => c.lines));
  // Columns run from what everything uses to what people run. Empty layers are left out.
  const columns = [0, 1, 2, 4, 5, 6].map((layer) => ({ layer, crates: all.filter((c) => c.layer === layer).sort((a, b) => b.lines - a.lines) })).filter((c) => c.crates.length);
  graph.innerHTML = `<svg aria-hidden="true"></svg>${columns
    .map(({ layer, crates: mine }) => `<section style="--c:${layers[layer]![1]}"${mine.length > 8 ? ' class="wide"' : ""}><h4>${layers[layer]![0]}</h4><ul>${mine.map((c) => `<li><button type="button" data-crate="${c.name}" style="--s:${Math.sqrt(c.lines / most).toFixed(3)}"><i></i>${c.name}</button></li>`).join("")}</ul></section>`)
    .join("")}`;
  const svg = $<SVGSVGElement>(graph, "svg");
  const dots = new Map($$(graph, "[data-crate]").map((b) => [b.dataset.crate!, b]));
  let chosen = "tariff";
  const lines = () => {
    const box = graph.getBoundingClientRect();
    svg.setAttribute("viewBox", `0 0 ${box.width} ${box.height}`);
    const at = (name: string) => {
      const dot = $(dots.get(name)!, "i").getBoundingClientRect();
      return [dot.left + dot.width / 2 - box.left, dot.top + dot.height / 2 - box.top] as const;
    };
    svg.innerHTML = all
      .flatMap((c) =>
        c.uses
          .filter((u) => dots.has(u))
          .map((u) => {
            const [[x1, y1], [x0, y0]] = [at(c.name), at(u)];
            const bend = Math.abs(x1 - x0) < 40 ? 34 : (x1 - x0) * 0.45;
            const kind = c.name === chosen ? "needs" : u === chosen ? "needed" : "";
            return `<path class="${kind}" d="M${x0.toFixed(1)} ${y0.toFixed(1)}C${(x0 + bend).toFixed(1)} ${y0.toFixed(1)} ${(x1 - (Math.abs(x1 - x0) < 40 ? -34 : bend)).toFixed(1)} ${y1.toFixed(1)} ${x1.toFixed(1)} ${y1.toFixed(1)}"/>`;
          }),
      )
      .sort((a, b) => Number(a.includes('class=""')) * -1 + Number(b.includes('class=""')))
      .join("");
  };
  const show = (name: string) => {
    const c = all.find((x) => x.name === name);
    if (!c) return;
    chosen = name;
    const users = all.filter((x) => x.uses.includes(name));
    for (const [n, b] of dots) {
      b.classList.toggle("needs", c.uses.includes(n));
      b.classList.toggle("needed", users.some((u) => u.name === n));
      b.setAttribute("aria-pressed", String(n === name));
    }
    about.style.setProperty("--c", layers[c.layer]![1]);
    about.innerHTML = `<div><small>${layers[c.layer]![0]}</small><strong>fpline-${c.name}</strong><p>${esc(c.does)}.${c.here ? ' <span class="src live">Running in this page</span>' : ""}</p></div><dl><div><dt>Lines</dt><dd>${fmt(c.lines)}</dd></div><div><dt>Tests</dt><dd>${fmt(c.tests)}</dd></div><div class="needs"><dt>Uses</dt><dd>${c.uses.length}</dd></div><div class="needed"><dt>Used by</dt><dd>${users.length}</dd></div></dl>`;
    lines();
  };
  const point = (e: Event) => {
    const b = (e.target as Element).closest<HTMLElement>("[data-crate]");
    if (b && b.dataset.crate !== chosen) show(b.dataset.crate!);
  };
  graph.addEventListener("pointerover", (e) => (e as PointerEvent).pointerType === "mouse" && point(e));
  graph.addEventListener("click", point);
  graph.addEventListener("focusin", point);
  show(chosen);
  onWidth(graph, lines);
  onPick(fig, show);
}

export function jobs(root: HTMLElement) {
  const [tabs, panes] = [$$<HTMLButtonElement>(root, '[role="tab"]'), $$(root, '[role="tabpanel"]')];
  const pick = (at: number, focus = false) => {
    tabs.forEach((t, i) => {
      t.setAttribute("aria-selected", String(i === at));
      t.tabIndex = i === at ? 0 : -1;
    });
    panes.forEach((p, i) => p.toggleAttribute("data-off", i !== at));
    if (focus) tabs[at]!.focus();
  };
  tabs.forEach((t, i) => t.addEventListener("click", () => pick(i)));
  $(root, '[role="tablist"]').addEventListener("keydown", (e) => {
    const at = tabs.indexOf(document.activeElement as HTMLButtonElement);
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[(e as KeyboardEvent).key];
    if (at < 0 || !step) return;
    e.preventDefault();
    pick((at + step + tabs.length) % tabs.length, true);
  });
  pick(0);
}

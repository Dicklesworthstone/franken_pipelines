/** The search box: every section, question, crate and refusal on the page, opened with / or the header button. */
import { $, $$, esc } from "./lib";

declare const SEARCH_URL: string;
type Entry = [kind: string, name: string, detail: string, to: string, also?: string];

let entries: Promise<Entry[]> | undefined;
const load = () =>
  (entries ??= fetch(SEARCH_URL).then((r) => {
    if (!r.ok) throw Error(`The search list did not load (${r.status})`);
    return r.json() as Promise<Entry[]>;
  }));

/** Scrolls to a place on the page, or opens another page. `#refusals=206` also opens that record in the section's figure. */
function go(to: string, visited = false) {
  if (to.startsWith("/")) return location.assign(to);
  const [id, record] = to.slice(1).split("=") as [string, string?];
  const place = document.getElementById(id);
  if (!place) return;
  if (record) {
    const fig = place.querySelector<HTMLElement>("[data-fig]");
    if (fig) {
      fig.dataset.pick = record;
      fig.dispatchEvent(new CustomEvent("pick"));
    }
  }
  if (!visited) history.pushState(null, "", `/${to}`);
  place.scrollIntoView({ block: "start" });
}

export function search(box: HTMLDialogElement) {
  const [input, list, count] = [$<HTMLInputElement>(box, "input"), $(box, "ul"), $(box, ".count")];
  let hits: Entry[] = [];
  let at = 0;
  const mark = () => {
    $$(list, "li").forEach((li, i) => {
      li.setAttribute("aria-selected", String(i === at));
      if (i === at) li.scrollIntoView({ block: "nearest" });
    });
    if (hits.length) input.setAttribute("aria-activedescendant", `found-${at}`);
    else input.removeAttribute("aria-activedescendant");
  };
  const show = async () => {
    let all: Entry[];
    try {
      all = await load();
    } catch (error) {
      console.error(error);
      entries = undefined;
      list.innerHTML = "";
      count.textContent = "Search didn’t load. Close this and try again.";
      return;
    }
    const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
    const score = ([, name, detail, , also = ""]: Entry) => {
      const [n, d] = [name.toLowerCase(), `${detail} ${also}`.toLowerCase()];
      let s = 0;
      for (const w of words) {
        if (n.startsWith(w)) s += 6;
        else if (n.includes(` ${w}`)) s += 4;
        else if (n.includes(w)) s += 3;
        else if (d.includes(w)) s += 1;
        else return 0;
      }
      return s;
    };
    const found = words.length ? all.map((e) => [score(e), e] as const).filter(([s]) => s).sort((a, b) => b[0] - a[0]).map(([, e]) => e) : all.filter(([kind]) => kind === "Chapter");
    hits = found.slice(0, 40);
    at = 0;
    list.innerHTML = hits.map(([kind, name, detail], i) => `<li id="found-${i}" role="option" data-i="${i}" data-kind="${kind}"><small>${kind}</small><b>${esc(name)}</b><span>${esc(detail)}</span></li>`).join("");
    list.scrollTop = 0;
    count.textContent = !words.length ? `Search ${all.length} entries` : found.length ? `${found.length} ${found.length === 1 ? "match" : "matches"}${found.length > hits.length ? `, first ${hits.length} shown` : ""}` : "Nothing matches. Try one word, such as “meter”.";
    mark();
  };
  const open = () => {
    if (box.open) return;
    box.showModal();
    input.select();
    void show();
  };
  const choose = (i: number) => {
    const hit = hits[i];
    if (!hit) return;
    box.close();
    go(hit[3]);
  };
  for (const b of $$(document, "[data-find]")) b.addEventListener("click", open);
  addEventListener("keydown", (e: KeyboardEvent) => {
    const typing = (e.target as Element).closest?.("input:not([type=range]), textarea, select, [contenteditable]");
    if ((e.key === "/" && !typing && !e.metaKey && !e.ctrlKey) || (e.key.toLowerCase() === "k" && (e.metaKey || e.ctrlKey))) {
      e.preventDefault();
      open();
    }
  });
  input.addEventListener("input", () => void show());
  input.addEventListener("keydown", (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault(); // the browser would only empty the box
      box.close();
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      choose(at);
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step || !hits.length) return;
    e.preventDefault();
    at = (at + step + hits.length) % hits.length;
    mark();
  });
  list.addEventListener("click", (e) => {
    const li = (e.target as Element).closest<HTMLElement>("[data-i]");
    if (li) choose(Number(li.dataset.i));
  });
  list.addEventListener("pointermove", (e) => {
    const li = (e.target as Element).closest<HTMLElement>("[data-i]");
    if (!li || Number(li.dataset.i) === at) return;
    at = Number(li.dataset.i);
    for (const x of $$(list, "li")) x.setAttribute("aria-selected", String(x === li));
    input.setAttribute("aria-activedescendant", li.id);
  });
  box.addEventListener("click", (e) => {
    if (e.target === box) box.close();
  });
  // An address such as /#refusals=403 names a record, which the browser can't scroll to by itself.
  const named = () => {
    if (location.hash.includes("=")) go(location.hash, true);
  };
  addEventListener("hashchange", named);
  named();
}

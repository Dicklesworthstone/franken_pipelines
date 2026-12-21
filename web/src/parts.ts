/** The page's vocabulary: icons, copy, chapters, sections, figures and their controls. */

export const escape = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

const ICONS = {
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>',
  right: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  out: '<path d="M8 6h10v10M18 6 6 18"/>',
  menu: '<path d="M4 8h16M4 16h16"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z"/>',
  pause: '<path d="M9 5v14M15 5v14"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.6-3.6"/>',
} as const;
export const icon = (name: keyof typeof ICONS) =>
  `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;

/** A heading with one phrase picked out: `Rates that *show their work*`. */
export const title = (s: string) => escape(s).replace(/\*(.+?)\*/g, '<em class="g">$1</em>');

/** Inline copy: `code`, **bold** and [links](url). */
export const copy = (s: string) =>
  escape(s)
    .replace(/`(.+?)`/g, "<code>$1</code>")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\[(.+?)\]\((.+?)\)/g, (_, text, to) => `<a class="txt" href="${to}">${text}</a>`);

/** How a number is known. The page wears the same tags the project's claims carry. */
export type Known = "measured" | "reported" | "modelled" | "assumed" | "unseen" | "refused";
export const flag = (kind: Known, text: string) => `<span class="flag ${kind}">${escape(text)}</span>`;

export interface Chapter {
  id: string;
  label: string;
  colour: string;
  title: string;
  thesis: string;
  /** One plain sentence for search results and link previews of the chapter's own address. */
  blurb: string;
  sections: string[];
  /** The figure photographed for the chapter's share image. */
  shot?: { figure: string; steps?: [action: "click" | "wait", target: string][] };
}

const number = (i: number) => String(i + 1).padStart(2, "0");
export const chapter = (c: Chapter, i: number) => `
<article class="chapter" data-chapter="${c.id}" style="--chapter:${c.colour};--n:${i}" aria-labelledby="${c.id}-title">
<header class="opener" id="${c.id}"><div class="topo" aria-hidden="true"></div><div class="wrap">
<div class="opener-copy reveal"><p class="post"><b>${number(i)}</b>${escape(c.label)}</p>
<h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p></div>
<span class="numeral" aria-hidden="true">${number(i)}</span></div></header>
${c.sections.join("\n")}
</article>`;

export function section(o: {
  id: string;
  title: string;
  kicker?: string;
  more?: [text: string, href: string];
  body: string;
  /** The heading beside the figure on wide screens, or above it. */
  layout?: "split" | "stack";
}) {
  const more = o.more
    ? `<a class="more" href="${o.more[1]}">${escape(o.more[0])}${icon(o.more[1].startsWith("http") ? "out" : "right")}</a>`
    : "";
  return `<section class="sec ${o.layout ?? "stack"}" id="${o.id}" aria-labelledby="${o.id}-title"><div class="wrap"><div class="sec-head reveal"><h3 class="d3" id="${o.id}-title">${title(o.title)}</h3>${o.kicker ? `<p class="kicker">${copy(o.kicker)}</p>` : ""}${more}</div><div class="sec-body">${o.body}</div></div></section>`;
}

/** Where the numbers in a figure come from. A figure that runs the project's code names the crate. */
export type Source = "tariff" | "batch" | "time" | "prover" | "claim" | "core" | "registry" | "example" | "golden" | "page";
const SOURCE: Record<Source, [name: string, what: string, live: boolean]> = {
  tariff: ["fpline-tariff", "The project’s own Rust crate, compiled to WebAssembly and running in this page", true],
  batch: ["fpline-batch", "The project’s own Rust crate, compiled to WebAssembly and running in this page", true],
  time: ["fpline-time", "The project’s own Rust crate, compiled to WebAssembly and running in this page", true],
  prover: ["fpline-prover", "The project’s own Rust crate, compiled to WebAssembly and running in this page", true],
  claim: ["fpline-claim", "The project’s own Rust crate, compiled to WebAssembly and running in this page", true],
  core: ["fpline-core", "The project’s own Rust crate, compiled to WebAssembly and running in this page", true],
  registry: ["registries/", "Read from the repository when this page was built", false],
  example: ["Worked example", "Synthetic amounts from the repository’s own documentation", false],
  golden: ["Golden fixtures", "Taken from the repository’s test fixtures when this page was built", false],
  page: ["Made for this page", "A model or illustration written for this page, separate from the project’s code", false],
};

export function figure(o: { name: string; todo: string; source: Source[]; note?: string; body: string; room?: [phone: number, desktop: number] }) {
  const tags = o.source
    .map((s) => `<span class="src${SOURCE[s][2] ? " live" : ""}" title="${escape(SOURCE[s][1])}">${escape(SOURCE[s][0])}</span>`)
    .join("");
  const room = o.room ? ` style="--hp:${o.room[0]}px;--hd:${o.room[1]}px"` : "";
  return `<figure class="fig reveal" id="fig-${o.name}" data-fig="${o.name}"><div class="fig-head"><p class="todo">${escape(o.todo)}</p><div class="tags">${tags}</div></div><div class="fig-body"${room}>${o.body}<noscript><p class="fallback">This figure needs JavaScript to run.</p></noscript></div>${o.note ? `<figcaption>${copy(o.note)}</figcaption>` : ""}</figure>`;
}

export const seg = (name: string, label: string, options: [value: string, text: string][], on: string) =>
  `<div class="seg" role="group" aria-label="${escape(label)}" data-seg="${name}">${options
    .map(([v, text]) => `<button type="button" data-v="${v}" aria-pressed="${v === on}">${escape(text)}</button>`)
    .join("")}</div>`;

export const range = (name: string, label: string, min: number, max: number, step: number, value: number, shown: string) =>
  `<label class="range" data-range="${name}"><span><b>${escape(label)}</b><output>${escape(shown)}</output></span><input type="range" min="${min}" max="${max}" step="${step}" value="${value}" aria-label="${escape(label)}" aria-valuetext="${escape(shown)}" style="--p:${((value - min) / (max - min)) * 100}%"></label>`;

export const toggle = (name: string, label: string, on = false) =>
  `<button type="button" class="toggle" data-toggle="${name}" aria-pressed="${on}"><i></i>${escape(label)}</button>`;

export const read = (name: string, label: string, note = "") =>
  `<div class="read" data-read="${name}"><small>${escape(label)}</small><b>&nbsp;</b><span>${escape(note)}</span></div>`;

/** Data for a figure's script, carried in its markup. */
export const embed = (name: string, data: unknown) =>
  `<script type="application/json" data-embed="${name}">${JSON.stringify(data).replaceAll("<", "\\u003c")}</script>`;

export const grouped = (n: number) => n.toLocaleString("en-US");
const ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(" ");
const TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split(" ");
/** A count as a word, for headings built from the repository's own numbers. */
export function spell(n: number) {
  const s = n < 20 ? ONES[n]! : n < 100 ? TENS[Math.floor(n / 10) - 2]! + (n % 10 ? `-${ONES[n % 10]}` : "") : grouped(n);
  return s[0]!.toUpperCase() + s.slice(1);
}

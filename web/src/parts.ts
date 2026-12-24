/** The page's vocabulary: icons, copy, chapters, sections, figures and their controls. */
import marks from "../media/places/marks.json";

export const escape = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

const ICONS = {
  user: '<circle cx="12" cy="8" r="3.6"/><path d="M5 20c.6-4 3.4-6 7-6s6.4 2 7 6"/>',
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>',
  right: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  out: '<path d="M8 6h10v10M18 6 6 18"/>',
  menu: '<path d="M4 8h16M4 16h16"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z"/>',
  pause: '<path d="M9 5v14M15 5v14"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.6-3.6"/>',
  point: '<path d="M5 4.5 19 10l-6 2.4L10.500 19z"/>',
  share: '<path d="M12 15V4M8 7.500 12 3.500l4 4M5 12v7h14v-7"/>',
  stop: '<circle cx="12" cy="12" r="8.500"/><path d="m6.200 6.200 11.600 11.600"/>',
  ask: '<path d="M4 5h16v11h-8l-4.500 4v-4H4z"/><path d="M8.500 9h7M8.500 12h4.500"/>',
  source: '<path d="M4 7c0-1.700 3.600-3 8-3s8 1.300 8 3-3.600 3-8 3-8-1.300-8-3z"/><path d="M4 7v10c0 1.700 3.600 3 8 3s8-1.300 8-3V7M4 12c0 1.700 3.600 3 8 3s8-1.300 8-3"/>',
  lock: '<rect x="5" y="10.500" width="14" height="10" rx="2"/><path d="M8 10.500V7.500a4 4 0 0 1 8 0v3"/>',
  test: '<path d="m4.500 12.500 4.500 4.500L19.500 6.500"/>',
  crate: '<path d="m12 3.500 8 4.300v8.400l-8 4.300-8-4.300V7.800z"/><path d="m4 7.800 8 4.200 8-4.200M12 12v8.500"/>',
  gauge: '<path d="M4 16.500a8.500 8.500 0 1 1 16 0"/><path d="m12 15 4-5.500"/><circle cx="12" cy="15.500" r="1.200"/>',
  bill: '<path d="M6 3.500h12v17l-3-2-3 2-3-2-3 2z"/><path d="M9 8h6M9 12h6"/>',
  drop: '<path d="M12 3.500c3.500 4.200 6 7.300 6 10.500a6 6 0 0 1-12 0c0-3.200 2.500-6.300 6-10.500z"/>',
  clock: '<circle cx="12" cy="12" r="8.500"/><path d="M12 7v5.300l3.500 2"/>',
  book: '<path d="M12 6.500C10 5 7 4.500 4 4.800v13.700c3-.3 6 .2 8 1.700 2-1.500 5-2 8-1.700V4.800c-3-.3-6 .2-8 1.700zM12 6.500v13.700"/>',
  bot: '<rect x="4.500" y="8" width="15" height="11" rx="3"/><path d="M12 8V4.500M9 13v1.500M15 13v1.500"/><circle cx="12" cy="3.800" r="1"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.600 5.600 7 7M17 17l1.400 1.400M5.600 18.400 7 17M17 7l1.400-1.400"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
} as const;
export type Icon = keyof typeof ICONS;
export const icon = (name: Icon) =>
  `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;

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
export const eyebrow = (text: string) => `<p class="eyebrow"><i></i>${escape(text)}</p>`;

/* ---------- Pictures of the model company ---------- */

export interface Pinned {
  /** A labelled point from media/places/marks.json. */
  mark: string;
  label: string;
  value: string;
  known: Known;
  tag: string;
}
export interface Scenery {
  name: keyof typeof marks;
  alt: string;
  pins: Pinned[];
}
/** Where a labelled point falls in a picture, as percentages. */
export const spot = (name: keyof typeof marks, mark: string): [left: number, top: number] => {
  const at = (marks[name] as Record<string, number[]>)[mark];
  if (!at) throw Error(`${name}.webp has no point called ${mark}: run bun src/places.ts`);
  return [at[0]! * 100, at[1]! * 100];
};
/**
 * How much of a label lies left of its point on a phone, which shows a 375-pixel window of a 714-pixel picture
 * (.place in 3-places.css). In step with where the point falls in the window, so that the label never leaves it.
 */
const lean = (left: number) => Math.min(96, Math.max(4, ((left / 100 - 0.6) * (714 / 375) + 0.5) * 100));
export const scenery = (s: Scenery) =>
  `<div class="place"><div class="frame"><img src="/media/places/${s.name}.webp" alt="${escape(s.alt)}" width="1920" height="860" loading="lazy" decoding="async">${s.pins
    .map((p) => {
      const [left, top] = spot(s.name, p.mark);
      return `<div class="pin" data-kind="${p.known}" style="left:${left.toFixed(1)}%;top:${top.toFixed(1)}%;--lean:${lean(left).toFixed(0)}%"${left > 78 ? " data-left" : ""}${left < 50 ? ' data-tail="near"' : left > 58 ? ` data-tail="${left > 85 ? "edge" : left > 66 ? "far" : "mid"}"` : ""}${top < 24 ? " data-high" : ""}><i></i><div><small>${escape(p.label)}</small><b>${escape(p.value)}</b>${flag(p.known, p.tag)}</div></div>`;
    })
    .join("")}</div></div>`;

/* ---------- Chapters ---------- */

export interface Tile {
  label: string;
  value: string;
  says: string;
  to: string;
}
export interface Chapter {
  id: string;
  label: string;
  /** The label in the header, where room is short. */
  short: string;
  colour: string;
  title: string;
  thesis: string;
  /** One plain sentence for search results and link previews of the chapter's own address. */
  blurb: string;
  /** The picture the chapter opens on, with a few readings pinned to it. */
  place: Scenery;
  /** A graphic of the chapter's own, below the picture. */
  panel?: string;
  tiles: Tile[];
  sections: string[];
}

const number = (i: number) => String(i + 1).padStart(2, "0");
const tile = (t: Tile) =>
  `<li><a href="#${t.to}"><small>${escape(t.label)}${icon("down")}</small><b>${t.value}</b><span>${escape(t.says)}</span></a></li>`;
export const chapter = (c: Chapter, i: number) => `
<article class="chapter" data-chapter="${c.id}" style="--chapter:${c.colour};--n:${i}" aria-labelledby="${c.id}-title">
<header class="opener" id="${c.id}">${scenery(c.place)}<div class="wrap">
<div class="opener-top"><div class="opener-copy reveal">${eyebrow(`Chapter ${number(i)} · ${c.label}`)}
<h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p>
<button type="button" class="btn sm share" data-share="/${c.id}/" data-title="${escape(c.label)} · FrankenPipelines">${icon("share")}<span>Share this chapter</span></button></div>
</div>
<div class="opener-base reveal"${c.panel ? " data-panel" : ""}>${c.panel ?? ""}<ul class="tiles">${c.tiles.map(tile).join("")}</ul></div></div></header>
${c.sections.join("\n")}
</article>`;

/** A titled graphic for a chapter's opening. */
export const panel = (heading: string, body: string, source: string) =>
  `<div class="panel"><header><strong>${title(heading)}</strong></header>${body}<footer>${escape(source)}</footer></div>`;

/** Every section, for the search box. */
export const indexed: { id: string; text: string; under: string; also: string }[] = [];

export function section(o: { id: string; eyebrow: string; title: string; kicker?: string; more?: [text: string, href: string]; body: string }) {
  indexed.push({ id: o.id, text: o.title.replaceAll("*", "").replace(/\.$/, ""), under: o.eyebrow, also: o.kicker ?? "" });
  const more = o.more
    ? `<a class="more" href="${o.more[1]}">${escape(o.more[0])}${icon(o.more[1].startsWith("http") ? "out" : "right")}</a>`
    : "";
  return `<section class="sec" id="${o.id}" aria-labelledby="${o.id}-title"><div class="wrap"><div class="sec-head reveal"><div>${eyebrow(o.eyebrow)}<h3 class="d3" id="${o.id}-title">${title(o.title)}</h3></div>${o.kicker || more ? `<div class="aside">${o.kicker ? `<p class="kicker">${copy(o.kicker)}</p>` : ""}${more}</div>` : ""}</div>${o.body}</div></section>`;
}

/* ---------- Figures ---------- */

/** Where the numbers in a figure come from. A figure that runs the project's code names the crate. */
export type Source = "tariff" | "batch" | "time" | "prover" | "claim" | "core" | "ratebase" | "xbrl" | "forecast" | "verbs" | "hydro" | "ferc" | "registry" | "example" | "golden" | "page" | "plan" | "repo";
const RUNS = "The project’s own Rust crate, compiled to WebAssembly and running in this page";
const SOURCE: Record<Source, [name: string, what: string, live: boolean]> = {
  tariff: ["fpline-tariff", RUNS, true],
  batch: ["fpline-batch", RUNS, true],
  time: ["fpline-time", RUNS, true],
  prover: ["fpline-prover", RUNS, true],
  claim: ["fpline-claim", RUNS, true],
  core: ["fpline-core", RUNS, true],
  ratebase: ["fpline-ratebase", RUNS, true],
  xbrl: ["fpline-xbrl", RUNS, true],
  forecast: ["fpline-forecast", RUNS, true],
  verbs: ["fpline-verbs", RUNS, true],
  hydro: ["fpline-hydro", RUNS, true],
  ferc: ["Public FERC records", "Real numbers from FERC’s public records", false],
  registry: ["registries/", "Read from the repository when this page was built", false],
  repo: ["Cargo.toml", "Read from the repository when this page was built", false],
  example: ["Worked example", "Sample amounts from the repository’s own documentation", false],
  golden: ["Golden fixtures", "Taken from the repository’s test fixtures when this page was built", false],
  plan: ["The plan", "From the project’s plan", false],
  page: ["Made for this page", "Written for this page", false],
};

export interface Figure {
  name: string;
  /** What the figure shows, as a sentence. A figure's script may rewrite it as its controls move. */
  finding: string;
  hint?: string;
  source: Source[];
  body: string;
  /** Height to hold open until the figure's script has drawn it. */
  room?: [phone: number, desktop: number];
  /** One line at the foot, and short facts beside it. */
  foot: string;
  chips?: string[];
  /** How the figure is worked out, folded away. */
  how?: string;
  still?: boolean;
}
export function figure(o: Figure) {
  const tags = o.source
    .map((s) => `<span class="src${SOURCE[s][2] ? " live" : ""}" title="${escape(SOURCE[s][1])}">${escape(SOURCE[s][0])}</span>`)
    .join("");
  const live = o.source.some((s) => SOURCE[s][2]) ? '<span class="src runs">Runs in your browser</span>' : "";
  const room = o.room ? ` style="--hp:${o.room[0]}px;--hd:${o.room[1]}px"` : "";
  const chips = (o.chips ?? []).map((c) => `<span>${escape(c)}</span>`).join("");
  const how = o.how ? `<details class="how"><summary>How it’s worked out</summary><p>${copy(o.how)}</p></details>` : "";
  return `<figure class="fig reveal" id="fig-${o.name}"${o.still ? "" : ` data-fig="${o.name}"`}><div class="fig-head"><div><p class="finding" data-slot="finding">${title(o.finding)}</p>${o.hint ? `<p class="hint">${icon("point")}${escape(o.hint)}</p>` : ""}</div><div class="tags">${tags}${live}</div></div><div class="fig-body"${room}>${o.body}${o.still ? "" : '<noscript><p class="fallback">This figure needs JavaScript to run.</p></noscript>'}</div><figcaption><div class="foot"><p>${copy(o.foot)}</p>${chips ? `<div class="facts-row">${chips}</div>` : ""}</div>${how}</figcaption></figure>`;
}

/* ---------- Controls ---------- */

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

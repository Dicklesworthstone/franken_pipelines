import { escape, icon } from "./parts";

export const origin = "https://franken-pipelines.com";
export const repo = "https://github.com/Dicklesworthstone/franken_pipelines";
export const planUrl = `${repo}/blob/main/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`;
export const readmeUrl = `${repo}#readme`;
export const issuesUrl = `${repo}/issues`;

/** A marker post beside a buried line. site.js runs the pig along the pipe as the page scrolls. */
export const mark = `<svg class="mark" viewBox="0 0 40 32" aria-hidden="true"><path class="pipe" d="M3 25.5h34"/><path class="pole" d="M13 25V4"/><path class="pennant" d="M13 4.2h17.5l-4.6 5 4.6 5H13z"/><rect class="pig" x="4" y="23.6" width="7" height="3.8" rx="1.9"/></svg>`;

export const tagline =
  "An open-source engine for oil and gas pipeline rates, volumes, refunds and accounts. It matches FERC’s own oil index review to 15 digits, live in your browser.";

export interface Shell {
  title: string;
  path: string;
  body: string;
  description?: string;
  nav: string;
  /** False on a page the search doesn’t cover. */
  find?: boolean;
  /** The chapter the page opens at. */
  start?: string;
  /** Link previews: 1200x630 for most readers, 1200x600 for the ones that crop to 2:1. */
  share: { src: string; wide: string; alt: string };
  scripts?: string;
  /** What the counts on the page describe. */
  stamp: string;
  version: (file: string) => string;
}

/** The families this project belongs to, linked from the footer. */
const FAMILY: [name: string, what: string, url: string][] = [
  ["FrankenAccounting", "Double-entry books that can be verified offline", "https://frankenaccounting.com"],
  ["FrankenMining", "Mine to mill, with evidence on every number", "https://frankenmining.com"],
  ["FrankenSim", "One simulator for many kinds of physics", "https://frankensim.org"],
  ["FrankenRobotics", "A design lab for robots and AI agents", "https://frankenrobotics.com"],
];

export function shell(o: Shell) {
  const description = escape(o.description ?? tagline);
  const full = escape(o.path === "/" ? o.title : `${o.title} · FrankenPipelines`);
  const missing = o.path === "/404/", find = !missing && o.find !== false;
  const alt = escape(o.share.alt);
  const github = `<a class="btn go" href="${repo}">GitHub${icon("out")}</a>`;
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="theme-color" content="#040b0d"><script>document.documentElement.classList.add("js")</script>
<title>${full}</title><meta name="description" content="${description}">${missing ? '<meta name="robots" content="noindex">' : `<link rel="canonical" href="${origin + o.path}">`}
<meta property="og:type" content="website"><meta property="og:site_name" content="FrankenPipelines"><meta property="og:title" content="${full}"><meta property="og:description" content="${description}"><meta property="og:url" content="${origin + o.path}"><meta property="og:image" content="${origin + o.share.src}"><meta property="og:image:type" content="image/jpeg"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="${alt}"><meta name="twitter:card" content="summary_large_image"><meta name="twitter:title" content="${full}"><meta name="twitter:description" content="${description}"><meta name="twitter:image" content="${origin + o.share.wide}"><meta name="twitter:image:alt" content="${alt}">
<link rel="icon" href="/icon.svg" type="image/svg+xml"><link rel="apple-touch-icon" href="/apple-touch-icon.png"><link rel="preload" href="/fonts/inter-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="${o.version("/site.css")}">${o.scripts ?? ""}</head>
<body${o.start ? ` data-start="${o.start}"` : ""}><a class="skip" href="#${o.start ?? "main"}">Skip to content</a>
<header class="top"><div class="bar"><a href="/" class="brand">${mark}<span>FrankenPipelines</span></a><nav class="chapters" aria-label="Chapters">${o.nav}</nav><div class="tools">${!find ? "" : `<button type="button" class="find" data-find aria-haspopup="dialog" aria-label="Search">${icon("search")}<span>Search</span><kbd>/</kbd></button>`}${github}<details class="menu"><summary aria-label="Menu">${icon("menu")}</summary><nav aria-label="Chapters and links">${o.nav}<a class="plain" href="${planUrl}">Read the plan</a><a class="plain" href="${readmeUrl}">README</a>${github}</nav></details></div></div><span class="progress" aria-hidden="true"><i></i></span></header>
<main id="main">${o.body}</main>
<footer class="end"><div class="wrap"><div class="end-about"><a href="/" class="brand">${mark}<span>FrankenPipelines</span></a><p>Open source and written in Rust. The filings, company names and owners on this page come from public FERC records. MIT license with an OpenAI/Anthropic rider.</p><code class="stamp">${escape(o.stamp)}</code></div>
<nav aria-label="This page"><h2>This page</h2>${o.nav}</nav>
<nav aria-label="Project"><h2>The project</h2><a href="${repo}">Source code</a><a href="${readmeUrl}">README</a><a href="${planUrl}">The full plan</a><a href="${issuesUrl}">Issues</a></nav>
<nav class="family" aria-label="Related projects"><h2>Same family</h2>${FAMILY.map(([name, what, url]) => `<a href="${url}">${name}<small>${what}</small></a>`).join("")}</nav></div></footer>${!find ? "" : `<dialog class="palette" aria-label="Search this page"><form method="dialog"><label class="field">${icon("search")}<span class="sr">Search</span><input type="search" placeholder="Search sections, refusals, questions and crates" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="found" aria-autocomplete="list"><button type="submit" aria-label="Close search"><kbd>esc</kbd></button></label></form><ul id="found" role="listbox" aria-label="Results"></ul><p class="count" aria-live="polite"></p></dialog>`}</body></html>`;
}

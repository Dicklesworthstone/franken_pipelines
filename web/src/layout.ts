import { escape, icon } from "./parts";

export const origin = "https://franken-pipelines.com";
export const repo = "https://github.com/Dicklesworthstone/franken_pipelines";
export const planUrl = `${repo}/blob/main/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`;
export const readmeUrl = `${repo}#readme`;
export const issuesUrl = `${repo}/issues`;

/** A marker post beside a buried line. site.js runs the pig along the pipe as the page scrolls. */
export const mark = `<svg class="mark" viewBox="0 0 40 32" aria-hidden="true"><path class="pipe" d="M3 25.5h34"/><path class="pole" d="M13 25V4"/><path class="pennant" d="M13 4.2h17.5l-4.6 5 4.6 5H13z"/><rect class="pig" x="4" y="23.6" width="7" height="3.8" rx="1.9"/></svg>`;

export const tagline =
  "An open-source engine for oil and gas pipeline rates, volumes, refunds and accounts. Every number says how it is known and what it can support.";

export interface Shell {
  title: string;
  path: string;
  body: string;
  description?: string;
  nav: string;
  /** The chapter the page opens at. */
  start?: string;
  share: { src: string; alt: string };
  scripts?: string;
  version: (file: string) => string;
}

export function shell(o: Shell) {
  const description = escape(o.description ?? tagline);
  const full = escape(o.path === "/" ? o.title : `${o.title} · FrankenPipelines`);
  const missing = o.path === "/404/";
  const github = `<a class="btn go" href="${repo}">GitHub${icon("out")}</a>`;
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="theme-color" content="#050f11"><script>document.documentElement.classList.add("js")</script>
<title>${full}</title><meta name="description" content="${description}">${missing ? '<meta name="robots" content="noindex">' : `<link rel="canonical" href="${origin + o.path}">`}
<meta property="og:type" content="website"><meta property="og:site_name" content="FrankenPipelines"><meta property="og:title" content="${full}"><meta property="og:description" content="${description}"><meta property="og:url" content="${origin + o.path}"><meta property="og:image" content="${origin + o.share.src}"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="${escape(o.share.alt)}"><meta name="twitter:card" content="summary_large_image"><meta name="twitter:title" content="${full}"><meta name="twitter:description" content="${description}"><meta name="twitter:image" content="${origin + o.share.src}"><meta name="twitter:image:alt" content="${escape(o.share.alt)}">
<link rel="icon" href="/icon.svg" type="image/svg+xml"><link rel="apple-touch-icon" href="/apple-touch-icon.png"><link rel="preload" href="/fonts/inter-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="${o.version("/site.css")}">${o.scripts ?? ""}</head>
<body${o.start ? ` data-start="${o.start}"` : ""}><a class="skip" href="#${o.start ?? "main"}">Skip to content</a>
<header class="top"><div class="bar"><a href="/" class="brand">${mark}<span>FrankenPipelines</span></a><nav class="chapters" aria-label="Chapters">${o.nav}</nav><div class="tools">${github}<details class="menu"><summary aria-label="Menu">${icon("menu")}</summary><nav aria-label="Chapters and links">${o.nav}<a class="plain" href="${planUrl}">Read the plan</a><a class="plain" href="${readmeUrl}">README</a>${github}</nav></details></div></div><span class="progress" aria-hidden="true"><i></i></span></header>
<main id="main">${o.body}</main>
<footer class="end"><div class="wrap"><a href="/" class="brand">${mark}<span>FrankenPipelines</span></a><p>Early implementation, built in the open. Examples on this page use synthetic data. MIT license with an OpenAI/Anthropic rider.</p><nav aria-label="Project links"><a href="${planUrl}">Plan</a><a href="${readmeUrl}">README</a><a href="${repo}">GitHub</a></nav></div></footer></body></html>`;
}

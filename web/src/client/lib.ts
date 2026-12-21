/** Shared pieces for the figures: controls, sizing, a frame loop that sleeps off screen, and the engine. */
import { Engine, Refused } from "./engine";

declare const ENGINE_URL: string;
declare const TERMINAL_URL: string;
/** Where each public filing the figures run on is served. */
declare const FILINGS: Record<string, string>;

export const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const $ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T => {
  const el = root.querySelector<T>(selector);
  if (!el) throw Error("Missing " + selector);
  return el;
};
export const $$ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T[] => [...root.querySelectorAll<T>(selector)];
export const slot = (root: ParentNode, name: string) => $(root, `[data-slot="${name}"]`);

export const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
export const esc = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

/** Rewrites a figure's headline. One phrase can be picked out: `the bill is *$150,000* over`. */
export const finding = (fig: ParentNode, text: string) => {
  slot(fig, "finding").innerHTML = esc(text).replace(/\*(.+?)\*/g, '<em class="g">$1</em>');
};

/** Lets the search box open a figure at one record, whether or not the figure has started yet. */
export function onPick(fig: HTMLElement, pick: (id: string) => void) {
  if (fig.dataset.pick) pick(fig.dataset.pick);
  fig.addEventListener("pick", () => pick(fig.dataset.pick!));
}

/** Grouped digits with a real minus sign. */
export const fmt = (v: number, digits = 0) =>
  v.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits }).replace("-", "−");
/** Cents to dollars, dropping .00 only when asked for a short form. */
export const usd = (cents: number, digits = 2) => (cents < 0 ? "−" : "") + "$" + fmt(Math.abs(cents) / 100, digits);
export const signed = (v: number, text: (v: number) => string) => (v > 0 ? "+" : "") + text(v);

async function get(url: string) {
  const r = await fetch(url);
  if (!r.ok) throw Error(`${url} did not load (${r.status})`);
  return r;
}
let engine: Promise<Engine> | undefined;
/** The project's crates. Fetched once, by the first figure that needs them. */
export const crates = () => (engine ??= get(ENGINE_URL).then((r) => r.arrayBuffer()).then((b) => Engine.fromBytes(b)));
let terminal: Promise<Engine> | undefined;
/** The `fpline` command line: a second module, fetched only by the terminal. */
export const commandLine = () => (terminal ??= get(TERMINAL_URL).then((r) => r.arrayBuffer()).then((b) => Engine.fromBytes(b)));
/** One of the public filings in web/filings. */
export const filed = (name: string) => get(FILINGS[name]!);
export const filedJson = <T>(name: string) => filed(name).then((r) => r.json() as Promise<T>);

/** Runs a call that may refuse, and hands the refusal back as a value. */
export function attempt<T>(call: () => T): T | Refused {
  try {
    return call();
  } catch (e) {
    if (e instanceof Refused) return e;
    throw e;
  }
}
export { Refused };

export const refusedCard = (code: number | null, name: string, says: string) =>
  `<div class="refusal"><span class="flag refused">Refused${code === null ? "" : ` · ${code}`}</span><strong>${esc(name)}</strong><p>${says}</p></div>`;

export interface Slider {
  readonly value: number;
  set(v: number): void;
}
export function range(root: ParentNode, name: string, shown: (v: number) => string, onInput: () => void): Slider {
  const label = $(root, `[data-range="${name}"]`);
  const input = $<HTMLInputElement>(label, "input");
  const output = $<HTMLOutputElement>(label, "output");
  const paint = () => {
    const [lo, hi, v] = [Number(input.min), Number(input.max), Number(input.value)];
    input.style.setProperty("--p", `${((v - lo) / (hi - lo)) * 100}%`);
    const text = shown(v);
    output.textContent = text;
    input.setAttribute("aria-valuetext", text);
  };
  input.addEventListener("input", () => {
    paint();
    onInput();
  });
  paint();
  return {
    get value() {
      return Number(input.value);
    },
    set(v) {
      input.value = String(v);
      paint();
    },
  };
}

export function seg(root: ParentNode, name: string, onPick: (v: string) => void) {
  const group = $(root, `[data-seg="${name}"]`);
  const buttons = $$<HTMLButtonElement>(group, "button");
  const state = {
    value: buttons.find((b) => b.getAttribute("aria-pressed") === "true")?.dataset.v ?? "",
    set(v: string) {
      state.value = v;
      for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.v === v));
    },
  };
  group.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLButtonElement>("button");
    if (!button) return;
    state.set(button.dataset.v!);
    onPick(state.value);
  });
  return state;
}

export function toggle(root: ParentNode, name: string, onChange: () => void) {
  const button = $(root, `[data-toggle="${name}"]`);
  const state = {
    on: button.getAttribute("aria-pressed") === "true",
    set(v: boolean) {
      state.on = v;
      button.setAttribute("aria-pressed", String(v));
    },
  };
  button.addEventListener("click", () => {
    state.set(!state.on);
    onChange();
  });
  return state;
}

export function read(root: ParentNode, name: string) {
  const box = $(root, `[data-read="${name}"]`);
  const [value, note] = [$(box, "b"), $(box, "span")];
  return (v: string, n = "", tone = "") => {
    value.innerHTML = v;
    note.innerHTML = n;
    box.dataset.tone = tone;
  };
}

/** Draws now and whenever the element's width changes, so that drawn text keeps its size on a phone. */
export function onWidth(el: Element, draw: (w: number) => void) {
  let last = 0;
  const apply = () => {
    const w = Math.max(260, Math.round(el.clientWidth));
    if (w === last) return;
    last = w;
    draw(w);
  };
  new ResizeObserver(apply).observe(el);
  apply();
}

export interface Loop {
  running: boolean;
}
/** Calls draw on every frame while `el` is on screen, the page is visible and the loop is running. */
export function loop(el: Element, draw: (dt: number, now: number) => void, running = !reduced): Loop {
  let raf = 0;
  let last = 0;
  let shown = false;
  const tick = (now: number) => {
    raf = 0;
    const dt = clamp((now - last) / 1000, 0, 0.05);
    last = now;
    draw(dt, now);
    wake();
  };
  const wake = () => {
    if (raf || document.hidden || !shown || !running) return;
    if (performance.now() - last > 100) last = performance.now() - 16;
    raf = requestAnimationFrame(tick);
  };
  new IntersectionObserver(
    (entries) => {
      // The browser can deliver "left" and "came back" together, oldest first: only the last one is true now.
      shown = entries.at(-1)!.isIntersecting;
      if (!shown && raf) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      wake();
    },
    { rootMargin: "40px" },
  ).observe(el);
  document.addEventListener("visibilitychange", wake);
  return {
    get running() {
      return running;
    },
    set running(v) {
      running = v;
      wake();
    },
  };
}

/** One redraw per frame, however many inputs fire. */
export function coalesce(fn: () => void) {
  let queued = false;
  return () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      fn();
    });
  };
}

export function embedded<T>(root: ParentNode, name: string): T {
  return JSON.parse($(root, `script[data-embed="${name}"]`).textContent!) as T;
}

export function rng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export const path = (pts: [number, number][]) => pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join("");

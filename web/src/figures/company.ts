/** Six jobs, each at the place in the model company where it is done. */
import { $, $$, reduced, slot } from "../client/lib";
import type { Mark, Place } from "../client/world";
import type { Ask, Told } from "../client/world-worker";

/** The worker that draws the company, and the solver it runs. */
declare const WORLD_URL: string;
declare const SOLVER_URL: string;

/**
 * The photographs' own framing: src/places.ts takes them 1920 by 860 with the subject this far right of centre, clear
 * of the card. The live view frames every place the same, so that it comes up over its photograph without a second
 * picture showing through.
 */
const SHIFT = 0.17;
const FRAME = 1920 / 860;
/** How long the canvas takes to clear, in milliseconds: 3-places.css says the same. */
const CLEAR = 350;

export async function company(root: HTMLElement) {
  const [tabs, panes] = [$$<HTMLButtonElement>(root, '[role="tab"]'), $$(root, '[role="tabpanel"]')];
  const [still, host, spots, whole] = [$<HTMLImageElement>(root, ".still"), slot(root, "scene"), slot(root, "spots"), slot(root, "whole")];
  const pins = $$<HTMLButtonElement>(spots, "button");
  const place = (at: number) => (at < 0 ? "all" : (tabs[at]!.dataset.place as Place));
  let chosen = -1;
  /** Changes the photograph. Where the scene runs live, the same view then comes up over it, moving. */
  let show = (at: number) => {
    const next = new Image();
    next.src = `/media/places/${place(at)}.webp`;
    void next.decode().then(
      () => {
        if (at !== chosen) return;
        still.src = next.src;
        if (!reduced) still.animate([{ opacity: 0.2, transform: "scale(1.04)" }, { opacity: 1, transform: "none" }], { duration: 700, easing: "cubic-bezier(.19,1,.22,1)" });
      },
      () => console.error(`The picture ${next.src} did not load`),
    );
  };
  const pick = (at: number, focus = false) => {
    chosen = at;
    root.toggleAttribute("data-near", at >= 0);
    tabs.forEach((t, i) => {
      t.setAttribute("aria-selected", String(i === at));
      t.tabIndex = i === Math.max(0, at) ? 0 : -1;
    });
    panes.forEach((p, i) => p.toggleAttribute("data-off", i !== at));
    if (focus) tabs[at]!.focus();
    show(at);
  };
  tabs.forEach((t, i) => t.addEventListener("click", () => pick(i)));
  pins.forEach((p, i) => p.addEventListener("click", () => pick(i, true)));
  whole.addEventListener("click", () => {
    pick(-1);
    tabs[0]!.focus({ preventScroll: true });
  });
  $(root, '[role="tablist"]').addEventListener("keydown", (e) => {
    const at = tabs.indexOf(document.activeElement as HTMLButtonElement);
    const { key, altKey, ctrlKey, metaKey } = e as KeyboardEvent;
    const step = altKey || ctrlKey || metaKey ? 0 : { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[key];
    if (at < 0 || !step) return;
    e.preventDefault();
    pick((at + step + tabs.length) % tabs.length, true);
  });

  const roomy = matchMedia("(min-width: 900px)").matches;
  // A phone gets the photographs, which cost it far less than the scene, and starts on the first job.
  if (!roomy) return pick(0);
  pick(-1);
  // Older browsers can't draw from a worker, and keep the photographs.
  if (!("transferControlToOffscreen" in HTMLCanvasElement.prototype)) return;
  const canvas = document.createElement("canvas");
  host.append(canvas);
  const worker = new Worker(WORLD_URL, { type: "module" });
  const ask = (a: Ask, over: Transferable[] = []) => worker.postMessage(a, over);
  const surface = canvas.transferControlToOffscreen();
  const size = () => ask({ size: [Math.max(1, host.clientWidth), Math.max(1, host.clientHeight), Math.min(devicePixelRatio, 1.5)] });
  const pinned = pins.map((p) => [p.style.left, p.style.top] as const);
  /** How many times wider than the stage the photograph's frame is (3-places.css: .frame). */
  const wider = () => Math.max(1, (host.clientHeight * FRAME) / Math.max(1, host.clientWidth));
  // Over the photograph a pin is placed in its frame; over the live view, in the stage. Either way its label goes left
  // of it near the stage's right edge, so that the label stays put when the live view comes up.
  const put = (at: readonly (readonly [string, string])[], scale = 1) =>
    pins.forEach((p, i) => {
      [p.style.left, p.style.top] = at[i]!;
      p.toggleAttribute("data-left", 50 + (parseFloat(p.style.left) - 50) * scale > 80);
    });

  let timer = 0;
  const photograph = show;
  show = (at) => {
    delete root.dataset.live;
    put(pinned, wider());
    photograph(at);
    ask({ load: place(at) });
    // The canvas changes places while the photograph covers it.
    clearTimeout(timer);
    timer = window.setTimeout(() => ask({ show: place(at), right: SHIFT, frame: FRAME, marks: at < 0 ? pins.map((p) => p.dataset.mark as Mark) : [] }), root.dataset.ran === undefined ? 0 : CLEAR);
  };
  const photographs = (why: string) => {
    console.warn("The model company is shown as photographs", why);
    clearTimeout(timer);
    delete root.dataset.live;
    show = photograph;
    put(pinned, wider());
    worker.terminate();
  };
  worker.onmessage = ({ data }: MessageEvent<Told>) => {
    if ("lost" in data) return photographs("The graphics card dropped it");
    if ("failed" in data) return console.warn("This view stays a photograph:", data.failed);
    if ("shown" in data) {
      if (data.shown === place(chosen)) root.dataset.live = root.dataset.ran = "";
      return;
    }
    if (root.dataset.live !== undefined && chosen < 0) put(data.spots.map(([x, y]) => [`${(x * 100).toFixed(2)}%`, `${(y * 100).toFixed(2)}%`] as const));
  };
  worker.onerror = (e) => photographs(e.message);
  ask({ open: { canvas: surface, solver: SOLVER_URL, still: reduced } }, [surface]);
  new ResizeObserver(size).observe(host);
  size();
  show(chosen);

  // The scene runs only while it is on the screen of a page that is being looked at.
  let seen = false;
  const run = () => ask({ run: seen && !document.hidden });
  new IntersectionObserver((e) => ((seen = e.at(-1)!.isIntersecting), run()), { rootMargin: "40px" }).observe(root);
  document.addEventListener("visibilitychange", run);

  // The pointer leans the view a little; dragging walks round what stands there.
  if (!matchMedia("(hover: hover)").matches) return;
  const stage = $(root, ".stage");
  let held: { id: number; x: number; y: number } | undefined;
  root.addEventListener(
    "pointermove",
    (e) => {
      const box = root.getBoundingClientRect();
      if (held?.id === e.pointerId) {
        ask({ turn: [(-(e.clientX - held.x) / box.width) * 2.4, ((e.clientY - held.y) / box.height) * 1.4] });
        held = { id: e.pointerId, x: e.clientX, y: e.clientY };
      } else if (!reduced) ask({ point: [((e.clientX - box.left) / box.width) * 2 - 1, ((e.clientY - box.top) / box.height) * 2 - 1] });
    },
    { passive: true },
  );
  stage.addEventListener("pointerdown", (e) => {
    if (e.button || root.dataset.live === undefined || (e.target as Element).closest("button, a")) return;
    held = { id: e.pointerId, x: e.clientX, y: e.clientY };
    stage.setPointerCapture(e.pointerId);
    root.dataset.held = "";
  });
  for (const end of ["pointerup", "pointercancel"] as const)
    stage.addEventListener(end, () => {
      held = undefined;
      delete root.dataset.held;
    });
}

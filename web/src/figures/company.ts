/** Six jobs, each at the place in the model company where it is done. */
import { $, $$, loop, mix, reduced, slot } from "../client/lib";
import type { Mark, Place, Shot, World } from "../client/world";

const between = (a: Shot, b: Shot, t: number, lift: number): Shot => {
  const at = (p: Shot["eye"], q: Shot["eye"]) => p.map((v, i) => mix(v, q[i]!, t)) as Shot["eye"];
  const eye = at(a.eye, b.eye);
  eye[1] += Math.sin(t * Math.PI) * lift;
  return { eye, look: at(a.look, b.look), fov: mix(a.fov, b.fov, t), wide: mix(a.wide ?? 1.45, b.wide ?? 1.45, t) };
};
const FLIGHT = 1.5; // seconds
/** How far right of centre the subject sits, clear of the card. */
const SHIFT = { near: 0.17, all: 0 };

export async function company(root: HTMLElement) {
  const [tabs, panes] = [$$<HTMLButtonElement>(root, '[role="tab"]'), $$(root, '[role="tabpanel"]')];
  const [still, host, spots, whole] = [$<HTMLImageElement>(root, ".still"), slot(root, "scene"), slot(root, "spots"), slot(root, "whole")];
  const pins = $$<HTMLButtonElement>(spots, "button");
  const place = (at: number) => (at < 0 ? "all" : (tabs[at]!.dataset.place as Place));
  let chosen = -1;
  /** Moves the picture: a flight where the scene is live, a change of photograph where it isn't. */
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
  let view: World;
  const model = await import("../client/world");
  try {
    view = model.world();
  } catch (error) {
    console.warn("The model company is shown as photographs", error);
    return;
  }
  const { SHOTS } = model;
  host.append(view.canvas);
  let [from, to, now] = [SHOTS.all, SHOTS.all, SHOTS.all];
  let [shiftFrom, shiftTo, shift] = [SHIFT.all, SHIFT.all, SHIFT.all];
  let [flown, lift] = [1, 0];
  const [aim, look] = [{ x: 0, y: 0 }, { x: 0, y: 0 }];
  const draw = (dt: number) => {
    if (flown < 1) {
      flown = Math.min(1, flown + dt / FLIGHT);
      const t = flown < 0.5 ? 4 * flown ** 3 : 1 - (2 - 2 * flown) ** 3 / 2;
      now = between(from, to, t, lift);
      shift = mix(shiftFrom, shiftTo, t);
    }
    look.x = mix(look.x, aim.x, 0.05);
    look.y = mix(look.y, aim.y, 0.05);
    const reach = Math.hypot(...now.eye.map((v, i) => v - now.look[i]!)) * 0.035;
    view.aim({ ...now, eye: [now.eye[0] + look.x * reach, now.eye[1] - look.y * reach * 0.6, now.eye[2]] }, shift);
    view.draw(dt);
    const far = chosen < 0 && flown > 0.8;
    spots.toggleAttribute("data-off", !far);
    if (far)
      for (const pin of pins) {
        const { x, y } = view.spot(pin.dataset.mark as Mark);
        pin.style.left = `${(x * 100).toFixed(2)}%`;
        pin.style.top = `${(y * 100).toFixed(2)}%`;
      }
  };
  show = (at) => {
    from = now;
    to = SHOTS[place(at)];
    [shiftFrom, shiftTo] = [shift, at < 0 ? SHIFT.all : SHIFT.near];
    lift = Math.hypot(...to.eye.map((v, i) => v - from.eye[i]!)) * 0.12;
    flown = reduced ? 0.999 : 0;
    if (reduced) draw(1);
  };
  const fit = () => {
    view.size(host.clientWidth, host.clientHeight, Math.min(devicePixelRatio, 1.5));
    draw(0);
  };
  new ResizeObserver(fit).observe(host);
  fit();
  if (chosen >= 0) show(chosen); // picked while the scene was loading
  if (!reduced && matchMedia("(hover: hover)").matches)
    root.addEventListener(
      "pointermove",
      (e) => {
        const box = root.getBoundingClientRect();
        [aim.x, aim.y] = [((e.clientX - box.left) / box.width) * 2 - 1, ((e.clientY - box.top) / box.height) * 2 - 1];
      },
      { passive: true },
    );
  loop(root, draw);
  root.dataset.live = "";
}

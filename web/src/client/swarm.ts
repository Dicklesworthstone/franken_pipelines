/** A field of dots, one per company: packed so none overlap, moved on springs, and hit-tested for mouse, finger and keys. */
import { clamp, loop, type Loop, reduced } from "./lib";

export interface Dot {
  id: number;
  /** Where the dot belongs, in the units the caller's scale turns into pixels. */
  at: number;
  /** Share of the largest dot's area, 0 to 1. */
  size: number;
  colour: string;
  /** Drawn as an outline: counted out, or not in this view. */
  hollow?: boolean;
}
interface Placed extends Dot {
  r: number;
  x: number;
  y: number;
  tx: number;
  ty: number;
  vx: number;
  vy: number;
  born: number;
}
export interface Field {
  width: number;
  height: number;
  /** The line the dots gather on. */
  mid: number;
}
export interface SwarmOptions {
  label: string;
  height: (width: number) => number;
  /** Turns a dot's `at` into pixels, and back. */
  scale: (at: number, width: number) => number;
  unscale?: (px: number, width: number) => number;
  /** Drawn under the dots on every frame. */
  under: (ctx: CanvasRenderingContext2D, field: Field) => void;
  over?: (ctx: CanvasRenderingContext2D, field: Field) => void;
  hover: (id: number | null, at: { x: number; y: number }) => void;
  pick?: (id: number) => void;
  drag?: (id: number, at: number, done: boolean) => void;
  /** Biggest radius, in pixels. */
  largest?: (width: number) => number;
}

export class Swarm {
  private readonly canvas = document.createElement("canvas");
  private readonly ctx = this.canvas.getContext("2d")!;
  private dots: Placed[] = [];
  private readonly frames: Loop;
  private quiet = 0;
  private w = 0;
  private h = 0;
  hot: number | null = null;
  private held: { id: number; moved: boolean; from: number } | null = null;

  constructor(
    private readonly host: HTMLElement,
    private readonly o: SwarmOptions,
  ) {
    this.canvas.tabIndex = 0;
    this.canvas.setAttribute("role", "application");
    this.canvas.setAttribute("aria-label", o.label);
    host.prepend(this.canvas);
    this.frames = loop(this.canvas, (dt) => this.step(dt), true);
    new ResizeObserver(() => this.size()).observe(host);
    this.size();
    this.listen();
  }

  private size() {
    const w = Math.max(280, Math.round(this.host.clientWidth));
    if (w === this.w) return;
    this.w = w;
    this.h = Math.round(this.o.height(w));
    const dpr = Math.min(2, devicePixelRatio || 1);
    this.canvas.width = w * dpr;
    this.canvas.height = this.h * dpr;
    this.canvas.style.height = this.h + "px";
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (this.dots.length) {
      this.set(this.dots, true);
      // Sizing emptied the canvas, and the browser paints before the next frame.
      this.paint();
    } else this.wake();
  }

  /** Redraws until everything has come to rest. */
  wake() {
    this.quiet = 0;
    this.frames.running = true;
  }

  field(): Field {
    return { width: this.w, height: this.h, mid: Math.round(this.h * 0.52) };
  }

  /** Gives every dot its place. Dots already on show travel there; new ones grow in. */
  set(next: Dot[], jump = reduced) {
    const largest = this.o.largest?.(this.w) ?? clamp(this.w / 40, 11, 30);
    const old = new Map(this.dots.map((d) => [d.id, d]));
    const dots = next.map((d): Placed => {
      const was = old.get(d.id);
      const tx = this.o.scale(d.at, this.w);
      return { ...d, r: Math.max(this.w < 600 ? 2.6 : 3.6, Math.sqrt(d.size) * largest), tx, ty: 0, x: was?.x ?? tx, y: was?.y ?? 0, vx: was?.vx ?? 0, vy: was?.vy ?? 0, born: was?.born ?? 0 };
    });
    pack(dots);
    for (const d of dots) {
      if (jump) [d.x, d.y, d.vx, d.vy, d.born] = [d.tx, d.ty, 0, 0, 1];
      else if (!old.has(d.id)) d.y = d.ty;
    }
    this.dots = dots;
    this.wake();
  }

  /** Puts every dot on one point, to be released by the next `set`. */
  gather(at: number) {
    for (const d of this.dots) [d.x, d.y, d.vx, d.vy] = [this.o.scale(at, this.w), (d.ty || 0) * 0.35, 0, 0];
    this.wake();
  }

  private step(dt: number) {
    let moving = false;
    const h = Math.min(dt, 1 / 30);
    for (const d of this.dots) {
      const stiff = this.held?.id === d.id ? 420 : 74;
      const damp = this.held?.id === d.id ? 36 : 13.5;
      d.vx += ((d.tx - d.x) * stiff - d.vx * damp) * h;
      d.vy += ((d.ty - d.y) * stiff - d.vy * damp) * h;
      d.x += d.vx * h;
      d.y += d.vy * h;
      d.born = Math.min(1, d.born + h * 2.6);
      if (Math.abs(d.tx - d.x) + Math.abs(d.ty - d.y) + Math.abs(d.vx) + Math.abs(d.vy) > 0.4 || d.born < 1) moving = true;
    }
    this.paint();
    this.quiet = moving ? 0 : this.quiet + 1;
    if (this.quiet > 4) this.frames.running = false;
  }

  private paint() {
    const { ctx } = this;
    const field = this.field();
    ctx.clearRect(0, 0, this.w, this.h);
    this.o.under(ctx, field);
    for (const d of this.dots) {
      const grow = 1 - (1 - d.born) ** 3;
      const [x, y, r] = [d.x, field.mid + d.y, d.r * grow];
      const hot = d.id === this.hot;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, 7);
      if (d.hollow) {
        ctx.fillStyle = "rgb(12 28 32 / .82)";
        ctx.fill();
        ctx.lineWidth = 1.1;
        ctx.strokeStyle = hot ? "#fff" : "rgb(152 173 170 / .5)";
        ctx.stroke();
      } else {
        ctx.fillStyle = d.colour;
        ctx.globalAlpha = hot ? 1 : 0.88;
        ctx.fill();
        ctx.globalAlpha = 1;
        // A lit upper edge, so that packed dots read as beads.
        if (r > 5) {
          ctx.beginPath();
          ctx.arc(x, y, r - 1, Math.PI * 1.08, Math.PI * 1.72);
          ctx.lineWidth = 1.2;
          ctx.strokeStyle = "rgb(255 255 255 / .42)";
          ctx.stroke();
        }
      }
      if (hot) {
        ctx.beginPath();
        ctx.arc(x, y, r + 4, 0, 7);
        ctx.lineWidth = 2;
        ctx.strokeStyle = "#fff";
        ctx.stroke();
      }
    }
    this.o.over?.(ctx, field);
  }

  private find(x: number, y: number, slack: number): Placed | undefined {
    const mid = this.field().mid;
    let best: Placed | undefined;
    let near = Infinity;
    for (const d of this.dots) {
      const gap = Math.hypot(d.x - x, mid + d.y - y) - d.r;
      if (gap < slack && gap < near) [best, near] = [d, gap];
    }
    return best;
  }

  /** Marks one dot, from the pointer, the keyboard or the figure's own buttons. */
  show(id: number | null) {
    this.hot = id;
    const d = this.dots.find((q) => q.id === id);
    this.o.hover(d ? d.id : null, d ? { x: d.tx, y: this.field().mid + d.ty - d.r } : { x: 0, y: 0 });
    this.wake();
  }

  private listen() {
    const { canvas } = this;
    const at = (e: PointerEvent): [number, number] => {
      const box = canvas.getBoundingClientRect();
      return [((e.clientX - box.left) * this.w) / box.width, ((e.clientY - box.top) * this.h) / box.height];
    };
    canvas.addEventListener("pointermove", (e) => {
      const [x, y] = at(e);
      if (this.held) {
        if (!this.o.drag || !this.o.unscale) return;
        if (Math.abs(x - this.held.from) > 4) this.held.moved = true;
        if (this.held.moved) this.o.drag(this.held.id, this.o.unscale(clamp(x, 6, this.w - 6), this.w), false);
        return;
      }
      const hit = this.find(x, y, e.pointerType === "touch" ? 14 : 5);
      if ((hit?.id ?? null) !== this.hot) this.show(hit?.id ?? null);
      canvas.style.cursor = hit ? (this.o.drag ? "ew-resize" : "pointer") : "";
    });
    canvas.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      const [x, y] = at(e);
      const hit = this.find(x, y, e.pointerType === "touch" ? 14 : 5);
      this.show(hit?.id ?? null);
      if (!hit) return;
      this.held = { id: hit.id, moved: false, from: x };
      canvas.setPointerCapture(e.pointerId);
    });
    const drop = () => {
      const held = this.held;
      this.held = null;
      if (!held) return;
      const d = this.dots.find((q) => q.id === held.id);
      if (held.moved && d) this.o.drag?.(held.id, d.at, true);
      else this.o.pick?.(held.id);
    };
    canvas.addEventListener("pointerup", drop);
    canvas.addEventListener("pointercancel", () => (this.held = null));
    canvas.addEventListener("pointerleave", () => !this.held && this.show(null));
    canvas.addEventListener("keydown", (e) => {
      if (e.altKey || e.ctrlKey || e.metaKey) return;
      const order = [...this.dots].sort((a, b) => a.at - b.at);
      const i = order.findIndex((d) => d.id === this.hot);
      const go = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
      if (go) this.show(order[i < 0 ? 0 : clamp(i + go, 0, order.length - 1)]?.id ?? null);
      else if (e.key === "Enter" || e.key === " ") {
        if (this.hot !== null) this.o.pick?.(this.hot);
      } else if (e.key === "Escape") this.show(null);
      else return;
      e.preventDefault();
    });
  }
}

/** Places big dots first, each as near the middle line as it can sit without touching another. */
function pack(dots: Placed[]) {
  const placed: Placed[] = [];
  for (const d of [...dots].sort((a, b) => b.r - a.r)) {
    const near = placed.filter((p) => Math.abs(p.tx - d.tx) < p.r + d.r + 1.4);
    const spots = [0];
    for (const p of near) {
      const reach = Math.sqrt(Math.max(0, (p.r + d.r + 1.4) ** 2 - (p.tx - d.tx) ** 2));
      spots.push(p.ty + reach, p.ty - reach);
    }
    spots.sort((a, b) => Math.abs(a) - Math.abs(b));
    d.ty = spots.find((y) => near.every((p) => Math.hypot(p.tx - d.tx, p.ty - y) >= p.r + d.r + 1.3)) ?? 0;
    placed.push(d);
  }
}

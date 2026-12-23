/**
 * Runs the model company off the page's own thread, so that loading a place never holds up a scroll. The page
 * (src/figures/company.ts) hands over a canvas and says what to show; this draws it and says when it is there.
 */
import { SWING } from "../scene/places/valley-plan";
import { SHOTS, World, type Mark, type Place, type Shot } from "./world";

export type Ask =
  | { open: { canvas: OffscreenCanvas; solver: string; still: boolean } }
  /**
   * `right` is how far right of centre the subject sits, as a share of the width; `frame` is the shape of the photograph
   * the view comes up over (World.aim); `marks` are the points to report.
   */
  | { show: Place; right: number; frame: number; marks: Mark[] }
  | { load: Place }
  | { size: [w: number, h: number, ratio: number] }
  /** Where the pointer is, from -1 to 1 both ways. */
  | { point: [x: number, y: number] }
  /** How far a drag has turned the view since the last one, in radians. */
  | { turn: [yaw: number, pitch: number] }
  | { run: boolean };
/** `lost`: the graphics card has dropped the scene, and it cannot be drawn again. */
export type Told = { shown: Place } | { spots: [x: number, y: number][] } | { failed: string; place?: Place } | { lost: true };

const page = self as unknown as { postMessage(told: Told): void; onmessage: ((e: MessageEvent<Ask>) => void) | null };
const tell = (told: Told) => page.postMessage(told);

/** How far a drag may turn each view, in radians: either way round, up, and down. A camera indoors has less room. */
const FREE: Record<Place, readonly [round: number, up: number, down: number]> = {
  all: [...SWING, 0.02],
  model: [...SWING, 0.02],
  meter: [1.1, 0.5, 0.3],
  station: [0.35, 0.2, 0.15],
  trench: [0.7, 0.5, 0.15],
  power: [0.6, 0.4, 0.05],
  control: [0.22, 0.05, 0.08],
  office: [0.4, 0.3, 0.02],
  tanks: [0.7, 0.4, 0.15],
  rack: [0.7, 0.4, 0.1],
  spread: [0.7, 0.4, 0.1],
  town: [0.3, 0.3, 0.02],
};
/**
 * The page fades a new view in over 1.1 s (3-places.css), over a photograph taken from the same place. The view keeps
 * to the photograph's framing until it has come up, so that the fade shows no second picture; only then does the
 * pointer's lean come in, over a second.
 */
const LEAN = { from: 1.2, over: 1 };

let world: Promise<World> | undefined;
let still = false;
let wanted: { show: Place; right: number; frame: number; marks: Mark[] } | undefined;
let on: { show: Place; right: number; frame: number; marks: Mark[] } | undefined;
let box: [w: number, h: number, ratio: number] = [16, 9, 1];
/** Share of the asked-for sharpness that this graphics card keeps up with. */
let share = 1;
let running = false;
let frame = 0;
let last = 0;
let since = 0;
const [aim, look, turn, turned] = [[0, 0], [0, 0], [0, 0], [0, 0]] as [number, number][] as [[number, number], [number, number], [number, number], [number, number]];

function view(shot: Shot, round: number): Shot {
  const away = shot.eye.map((v, i) => v - shot.look[i]!) as [number, number, number];
  const reach = Math.hypot(...away);
  const flat = Math.hypot(away[0], away[2]);
  const t = still ? 1 : Math.min(1, Math.max(0, (since - LEAN.from) / LEAN.over));
  const lean = t * t * (3 - 2 * t);
  const yaw = Math.atan2(away[0], away[2]) + turned[0] + look[0] * 0.035 * Math.min(1, round * 3) * lean;
  const start = Math.atan2(away[1], flat);
  // Never under the ground, nor straight down.
  const pitch = Math.min(1.35, Math.max(Math.min(start, 0.04), start + turned[1] - look[1] * 0.02 * lean));
  const eye: Shot["eye"] = [shot.look[0] + Math.sin(yaw) * Math.cos(pitch) * reach, shot.look[1] + Math.sin(pitch) * reach, shot.look[2] + Math.cos(yaw) * Math.cos(pitch) * reach];
  return { ...shot, eye };
}

function draw(w: World, dt: number) {
  if (!on) return;
  since += dt;
  for (const i of [0, 1] as const) {
    look[i] += (aim[i] - look[i]) * Math.min(1, dt * 3);
    turned[i] += (turn[i] - turned[i]) * (still ? 1 : Math.min(1, dt * 9));
  }
  w.aim(view(SHOTS[on.show], FREE[on.show][0]), on.right, 0, on.frame);
  w.draw(dt);
  if (on.marks.length)
    tell({
      spots: on.marks.map((m) => {
        const { x, y } = w.spot(m);
        return [x, y];
      }),
    });
}

/**
 * Watches how long frames take. Where the card falls behind it is given fewer pixels, then less detail in the woods; one
 * that still cannot show motion gets the whole picture, held still.
 */
const pace = { n: 0, sum: 0 };
function keepUp(w: World, dt: number) {
  // The first second of a view compiles its shaders and says nothing about the rest.
  if (since < 1.5) return void Object.assign(pace, { n: 0, sum: 0 });
  pace.n++;
  pace.sum += dt;
  if (pace.n < 45) return;
  const each = pace.sum / pace.n;
  if (each > 0.027 && (share > 0.7 || (share > 0.5 && w.detail < 0.7))) {
    share *= 0.82;
    w.size(box[0], box[1], box[2] * share);
  } else if (each > 0.027 && w.detail > 0.7) w.detail -= 0.2;
  else if (each > 0.066) {
    still = true;
    share = w.detail = 1;
    w.size(box[0], box[1], box[2]);
  }
  Object.assign(pace, { n: 0, sum: 0 });
}

function wake(w: World) {
  if (frame || !running || still || !on) return;
  last = performance.now();
  const tick = (now: number) => {
    frame = 0;
    if (!running) return;
    const dt = Math.min(0.1, Math.max(0, now - last) / 1000);
    last = now;
    keepUp(w, dt);
    draw(w, dt);
    if (!still) frame = requestAnimationFrame(tick);
  };
  frame = requestAnimationFrame(tick);
}

async function show(w: World, ask: NonNullable<typeof wanted>) {
  wanted = ask;
  try {
    await w.ready(ask.show);
    if (wanted !== ask) return;
    await w.show(ask.show);
  } catch (error) {
    console.warn(`The ${ask.show} view did not load`, error);
    return tell({ failed: String(error), place: ask.show });
  }
  if (wanted !== ask) return;
  on = ask;
  since = 0;
  for (const v of [turn, turned]) v[0] = v[1] = 0;
  w.size(box[0], box[1], box[2] * share);
  draw(w, 0);
  // Said once the first picture is on the canvas, so that the page never uncovers an empty one.
  requestAnimationFrame(() => {
    draw(w, 1 / 60);
    tell({ shown: ask.show });
    wake(w);
  });
}

page.onmessage = async ({ data: ask }) => {
  if ("open" in ask) {
    still = ask.open.still;
    ask.open.canvas.addEventListener("webglcontextlost", () => {
      running = false;
      tell({ lost: true });
    });
    world = World.open(ask.open.solver, ask.open.canvas);
    await world.catch((error) => tell({ failed: String(error) }));
    return;
  }
  // What is only noted needs no world yet.
  if ("point" in ask) return void ([aim[0], aim[1]] = ask.point);
  if ("run" in ask) running = ask.run;
  if ("size" in ask) box = ask.size;
  if ("turn" in ask && on) {
    const [round, up, down] = FREE[on.show];
    turn[0] = Math.min(round, Math.max(-round, turn[0] + ask.turn[0]));
    turn[1] = Math.min(up, Math.max(-down, turn[1] + ask.turn[1]));
  }
  const w = await world?.catch(() => undefined);
  if (!w) return;
  if ("show" in ask) return show(w, ask);
  if ("load" in ask) return void w.ready(ask.load).catch((error) => console.warn(`The ${ask.load} view did not load`, error));
  if ("run" in ask) wake(w);
  if ("size" in ask) {
    w.size(box[0], box[1], box[2] * share);
    // Sizing a canvas empties it.
    if (on) draw(w, 0);
  }
  if ("turn" in ask && still) draw(w, 0);
};

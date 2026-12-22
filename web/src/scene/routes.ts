/** The way by road from one place to another, over the country's own roads. Country metres in and out. */
import type { Land } from "../land/land";

type P = readonly [number, number];
/** How far short of another road one may end and still meet it, in metres. */
const REACH = 12;

/**
 * The quickest way between the ends of `through`, by way of every place in it. Each place is taken to the nearest point
 * a road has a corner at; narrow roads are slower.
 */
export function route(land: Land, through: readonly P[], most = 4): [number, number][] {
  const at: [number, number][] = [];
  const next: { to: number; cost: number }[][] = [];
  const known = new Map<string, number>();
  // Two roads that meet share a corner to within the map's own rounding.
  const node = (x: number, z: number) => {
    const key = `${Math.round(x / 2)}/${Math.round(z / 2)}`;
    let n = known.get(key);
    if (n === undefined) {
      known.set(key, (n = at.length));
      at.push([x, z]);
      next.push([]);
    }
    return n;
  };
  const ends = new Set<number>();
  for (const { width, line } of land.roads) {
    if (width < most) continue;
    const pace = width > 9 ? 1.8 : width > 6 ? 1.2 : 1;
    let before = node(line[0]!, line[1]!);
    ends.add(before);
    for (let i = 2; i < line.length; i += 2) {
      const here = node(line[i]!, line[i + 1]!);
      if (here === before) continue;
      const cost = Math.hypot(at[here]![0] - at[before]![0], at[here]![1] - at[before]![1]) / pace;
      next[before]!.push({ to: here, cost });
      next[here]!.push({ to: before, cost });
      before = here;
    }
    ends.add(before);
  }
  // Many a road ends against the side of another, where that one has no corner: it is joined to the nearer end there. One
  // that leads nowhere else may stop a little short.
  const link = (a: number, b: number) => {
    const cost = Math.hypot(at[a]![0] - at[b]![0], at[a]![1] - at[b]![1]);
    next[a]!.push({ to: b, cost });
    next[b]!.push({ to: a, cost });
  };
  const spans = at.flatMap((_, a) => next[a]!.filter(({ to }) => to > a).map(({ to }) => [a, to] as const));
  for (const e of ends) {
    const [x, z] = at[e]!;
    let [best, end] = [next[e]!.length === 1 ? REACH : 2, -1];
    for (const [a, b] of spans) {
      if (a === e || b === e) continue;
      const [[ax, az], [bx, bz]] = [at[a]!, at[b]!];
      const l = (bx - ax) ** 2 + (bz - az) ** 2 || 1;
      const s = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (z - az) * (bz - az)) / l));
      const d = Math.hypot(ax + s * (bx - ax) - x, az + s * (bz - az) - z);
      if (d < best) [best, end] = [d, s < 0.5 ? a : b];
    }
    if (end >= 0) link(e, end);
  }
  const nearest = ([x, z]: P) => at.reduce((best, p, i) => (next[i]!.length && Math.hypot(p[0] - x, p[1] - z) < Math.hypot(at[best]![0] - x, at[best]![1] - z) ? i : best), next.findIndex((n) => n.length));
  const stops = through.map(nearest);
  const out: [number, number][] = [at[stops[0]!]!];
  for (let leg = 0; leg + 1 < stops.length; leg++) {
    const [from, to] = [stops[leg]!, stops[leg + 1]!];
    const cost = new Float64Array(at.length).fill(Infinity);
    const back = new Int32Array(at.length).fill(-1);
    cost[from] = 0;
    // A heap of [cost, corner].
    const heap: [number, number][] = [[0, from]];
    const push = (v: [number, number]) => {
      let i = heap.push(v) - 1;
      for (let up = (i - 1) >> 1; i && heap[up]![0] > heap[i]![0]; i = up, up = (i - 1) >> 1) [heap[up], heap[i]] = [heap[i]!, heap[up]!];
    };
    const pop = () => {
      const top = heap[0]!;
      const last = heap.pop()!;
      if (heap.length) {
        heap[0] = last;
        for (let i = 0; ; ) {
          let least = i;
          for (const k of [2 * i + 1, 2 * i + 2]) if (k < heap.length && heap[k]![0] < heap[least]![0]) least = k;
          if (least === i) break;
          [heap[least], heap[i]] = [heap[i]!, heap[least]!];
          i = least;
        }
      }
      return top;
    };
    while (heap.length) {
      const [c, n] = pop();
      if (n === to) break;
      if (c > cost[n]!) continue;
      for (const { to: k, cost: more } of next[n]!)
        if (c + more < cost[k]!) {
          cost[k] = c + more;
          back[k] = n;
          push([c + more, k]);
        }
    }
    if (from !== to && back[to]! < 0) throw new Error(`No road leads from ${through[leg]} to ${through[leg + 1]}`);
    const way: [number, number][] = [];
    for (let n = to; n !== from; n = back[n]!) way.push(at[n]!);
    out.push(...way.reverse());
  }
  return out;
}

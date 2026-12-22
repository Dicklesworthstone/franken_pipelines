/**
 * What a laser survey says about a town: where its buildings stand, the shape of every roof, and where its trees are and
 * how tall. Used only while baking (src/land/town.ts); the page reads the result.
 *
 * A roof is a patch of returns that lie on a plane. Patches that meet without a step in height are one roof; each roof is
 * laid along its own axes, cut into rectangles, and over each rectangle the returns choose between a flat roof, a gable, a
 * hip and a lean-to by whichever lies closest to them.
 */

/** `cross` is two gables of one height, square to each other. */
export type RoofKind = "flat" | "gable" | "cross" | "hip" | "lean";
export interface Block {
  /** Middle of the rectangle, and half its length (along `turn`, which is along the ridge) and half its width. */
  x: number;
  z: number;
  long: number;
  wide: number;
  /** Bearing of the length: the angle from +x toward +z, radians. A lean-to falls toward the width's + side. */
  turn: number;
  roof: RoofKind;
  /** Height of the ground beside the building, of the eaves above it, and how far the roof climbs from there. */
  base: number;
  eave: number;
  rise: number;
  /** Middle distance between the returns and the roof chosen, metres. */
  miss: number;
  /** Blocks of one building share a number. */
  house: number;
}
export interface Tree {
  x: number;
  z: number;
  tall: number;
  /** Radius of the crown. */
  crown: number;
}
/** What the laser saw above the ground, in the page's metres. A pulse comes back in up to seven parts, counted from the top. */
export interface Returns {
  x: Float32Array;
  y: Float32Array;
  z: Float32Array;
  nth: Uint8Array;
  of: Uint8Array;
}
export type Box = readonly [x0: number, z0: number, x1: number, z1: number];
export type Ground = (x: number, z: number) => number;

const STEP = 0.5;
const median = (v: number[]) => (v.length ? [...v].sort((a, b) => a - b)[v.length >> 1]! : NaN);
const round = (x: number, by = 100) => Math.round(x * by) / by;

/** Numbers of the points in each cell of a grid, for looking round a place quickly. */
class Cells {
  private first: Int32Array;
  private next: Int32Array;
  private nx: number;
  private nz: number;
  constructor(
    private x: Float32Array,
    private z: Float32Array,
    private box: Box,
    private size: number,
  ) {
    this.nx = Math.ceil((box[2] - box[0]) / size) + 1;
    this.nz = Math.ceil((box[3] - box[1]) / size) + 1;
    this.first = new Int32Array(this.nx * this.nz).fill(-1);
    this.next = new Int32Array(x.length);
    for (let k = 0; k < x.length; k++) {
      const at = Math.floor((z[k]! - box[1]) / size) * this.nx + Math.floor((x[k]! - box[0]) / size);
      this.next[k] = this.first[at]!;
      this.first[at] = k;
    }
  }
  each(x: number, z: number, reach: number, take: (k: number) => void) {
    const { box, size, nx, nz } = this;
    const [i0, i1] = [Math.max(0, Math.floor((x - reach - box[0]) / size)), Math.min(nx - 1, Math.floor((x + reach - box[0]) / size))];
    const [j0, j1] = [Math.max(0, Math.floor((z - reach - box[1]) / size)), Math.min(nz - 1, Math.floor((z + reach - box[1]) / size))];
    for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) for (let k = this.first[j * nx + i]!; k >= 0; k = this.next[k]!) if ((this.x[k]! - x) ** 2 + (this.z[k]! - z) ** 2 <= reach * reach) take(k);
  }
}

/** The returns that lie on a roof: on a plane with their neighbours, clear of the ground, and not too steep. */
function onRoofs(all: Returns, box: Box, ground: Ground) {
  const kept: number[] = [];
  for (let k = 0; k < all.x.length; k++) {
    if (all.nth[k] !== all.of[k]) continue;
    const [x, y, z] = [all.x[k]!, all.y[k]!, all.z[k]!];
    if (x <= box[0] || x >= box[2] || z <= box[1] || z >= box[3] || y < ground(x, z) + 1.9) continue;
    kept.push(k);
  }
  const [x, y, z] = [all.x, all.y, all.z].map((from) => Float32Array.from(kept, (k) => from[k]!)) as [Float32Array, Float32Array, Float32Array];
  const single = Uint8Array.from(kept, (k) => (all.of[k] === 1 ? 1 : 0));
  const cells = new Cells(x, z, box, 1.5);
  /** The plane's slope along x and z, or none. */
  const lean = new Float32Array(2 * x.length).fill(NaN);
  for (let k = 0; k < x.length; k++) {
    let [n, sx, sy, sz, xx, xz, zz, xy, zy, yy, whole] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    cells.each(x[k]!, z[k]!, 1.35, (i) => {
      const [a, b, c] = [x[i]! - x[k]!, y[i]! - y[k]!, z[i]! - z[k]!];
      if (Math.abs(b) > 2) return;
      if (single[i]) whole++;
      (n++, (sx += a), (sy += b), (sz += c), (xx += a * a), (xz += a * c), (zz += c * c), (xy += a * b), (zy += c * b), (yy += b * b));
    });
    // A roof sends a beam back whole; a tree splits it.
    if (n < 7 || whole < 0.75 * n) continue;
    const [cxx, cxz, czz, cxy, czy, cyy] = [xx - (sx * sx) / n, xz - (sx * sz) / n, zz - (sz * sz) / n, xy - (sx * sy) / n, zy - (sz * sy) / n, yy - (sy * sy) / n];
    const det = cxx * czz - cxz * cxz;
    if (det < 0.02 * n) continue;
    const [p, q] = [(cxy * czz - czy * cxz) / det, (czy * cxx - cxy * cxz) / det];
    const off = Math.sqrt(Math.max(0, cyy - p * cxy - q * czy) / n);
    // Square to the plane, where a beam's error along the ground does not grow with the slope.
    const steep = Math.hypot(p, q);
    if (off / Math.sqrt(1 + steep * steep) < 0.1 + 0.07 * Math.min(1, steep) && steep < 1.9) ((lean[2 * k] = p), (lean[2 * k + 1] = q));
  }
  // A ridge or a valley lies on no one plane: whole returns right beside a proven plane, and level with it, are roof too.
  const roof = Uint8Array.from({ length: x.length }, (_, k) => (Number.isNaN(lean[2 * k]!) ? 0 : 1));
  const crease: number[] = [];
  for (let k = 0; k < x.length; k++) {
    if (roof[k] || !single[k]) continue;
    let n = 0;
    cells.each(x[k]!, z[k]!, 1.2, (i) => {
      if (roof[i] && Math.abs(y[i]! - y[k]!) < 0.35 + 1.1 * Math.hypot(x[i]! - x[k]!, z[i]! - z[k]!)) n++;
    });
    if (n >= 3) crease.push(k);
  }
  for (const k of crease) roof[k] = 1;
  return { x, y, z, lean, roof };
}

/** The line h = eave + slope * d nearest to the points, giving stray ones (a branch, a chimney) little say. */
function fit(d: number[], h: number[], level = false): { eave: number; slope: number; miss: number } {
  let [eave, slope] = [median(h), 0];
  let w = h.map(() => 1);
  for (let turn = 0; turn < 12; turn++) {
    let [n, sd, sh, sdd, sdh] = [0, 0, 0, 0, 0];
    d.forEach((x, i) => ((n += w[i]!), (sd += w[i]! * x), (sh += w[i]! * h[i]!), (sdd += w[i]! * x * x), (sdh += w[i]! * x * h[i]!)));
    const det = n * sdd - sd * sd;
    slope = level || det < 1e-6 ? 0 : (n * sdh - sd * sh) / det;
    eave = (sh - slope * sd) / n;
    w = h.map((y, i) => 1 / (0.03 + (y - eave - slope * d[i]!) ** 2));
  }
  return { eave, slope, miss: median(h.map((y, i) => Math.abs(y - eave - slope * d[i]!))) };
}

export function buildings(all: Returns, box: Box, ground: Ground): Block[] {
  const { x, y, z, lean, roof } = onRoofs(all, box, ground);
  const [nx, nz] = [Math.ceil((box[2] - box[0]) / STEP), Math.ceil((box[3] - box[1]) / STEP)];
  // The height of the roof over each half metre: the middle of the returns on it, spread to neighbours the beams missed.
  const held = new Map<number, number[]>();
  for (let k = 0; k < x.length; k++) {
    if (!roof[k]) continue;
    const at = Math.floor((z[k]! - box[1]) / STEP) * nx + Math.floor((x[k]! - box[0]) / STEP);
    const cell = held.get(at);
    if (cell) cell.push(k);
    else held.set(at, [k]);
  }
  const top = new Float32Array(nx * nz).fill(NaN);
  for (const [at, ks] of held) top[at] = median(ks.map((k) => y[k]!));
  for (let again = 0; again < 2; again++) {
    const thin = top.slice();
    for (let j = 1; j < nz - 1; j++)
      for (let i = 1; i < nx - 1; i++) {
        if (!Number.isNaN(thin[j * nx + i]!)) continue;
        const beside = [-nx - 1, -nx, -nx + 1, -1, 1, nx - 1, nx, nx + 1].map((o) => thin[j * nx + i + o]!).filter((v) => !Number.isNaN(v));
        if (beside.length >= 4) top[j * nx + i] = beside.reduce((a, b) => a + b) / beside.length;
      }
  }
  // Cells that meet without a step belong to one roof.
  const group = new Int32Array(nx * nz).fill(-1);
  const roofs: number[][] = [];
  for (let start = 0; start < top.length; start++) {
    if (group[start] !== -1 || Number.isNaN(top[start]!)) continue;
    const [name, mine] = [roofs.length, [start]];
    group[start] = name;
    for (let n = 0; n < mine.length; n++)
      for (const o of [-1, 1, -nx, nx]) {
        const to = mine[n]! + o;
        if (to < 0 || to >= top.length || group[to] !== -1 || Number.isNaN(top[to]!) || Math.abs(top[to]! - top[mine[n]!]!) > 0.8) continue;
        group[to] = name;
        mine.push(to);
      }
    roofs.push(mine);
  }
  const out: Block[] = [];
  for (const mine of roofs) {
    if (mine.length * STEP * STEP < 7) continue;
    const pts = mine.flatMap((at) => held.get(at) ?? []);
    if (pts.length < 14) continue;
    // Its axes: the way its slopes fall, or for a flat roof the turn that gives it the smallest box.
    let [c, s, tilt] = [0, 0, 0];
    for (const k of pts) {
      const [p, q] = [lean[2 * k]!, lean[2 * k + 1]!];
      if (Number.isNaN(p)) continue;
      const t = Math.min(1, Math.hypot(p, q));
      if (t < 0.12) continue;
      const a = Math.atan2(q, p) * 4;
      (c += t * Math.cos(a)), (s += t * Math.sin(a)), (tilt += t);
    }
    const spread = (a: number) => {
      const [ca, sa] = [Math.cos(a), Math.sin(a)];
      const u = pts.map((k) => x[k]! * ca + z[k]! * sa).sort((m, n) => m - n);
      const v = pts.map((k) => z[k]! * ca - x[k]! * sa).sort((m, n) => m - n);
      const cut = Math.floor(pts.length * 0.01);
      return (u[u.length - 1 - cut]! - u[cut]!) * (v[v.length - 1 - cut]! - v[cut]!);
    };
    let turn = Math.atan2(s, c) / 4;
    if (tilt < 0.12 * pts.length || Math.hypot(c, s) < 0.55 * tilt) {
      let least = Infinity;
      for (let d = 0; d < 90; d += 1.5) {
        const area = spread((d * Math.PI) / 180);
        if (area < least) (least = area), (turn = (d * Math.PI) / 180);
      }
    }
    const [ca, sa] = [Math.cos(turn), Math.sin(turn)];
    const own = pts.map((k) => ({ u: x[k]! * ca + z[k]! * sa, v: z[k]! * ca - x[k]! * sa, h: y[k]! }));
    // The roof on its own axes, as cells a quarter of a metre on a side would be too thin for the returns: half a metre.
    const [u0, v0] = [Math.min(...own.map((p) => p.u)), Math.min(...own.map((p) => p.v))];
    const [mu, mv] = [Math.floor((Math.max(...own.map((p) => p.u)) - u0) / STEP) + 1, Math.floor((Math.max(...own.map((p) => p.v)) - v0) / STEP) + 1];
    const full = new Uint8Array(mu * mv);
    for (const p of own) full[Math.floor((p.v - v0) / STEP) * mu + Math.floor((p.u - u0) / STEP)] = 1;
    for (let again = 0; again < 2; again++) {
      const seen = full.slice();
      for (let j = 0; j < mv; j++)
        for (let i = 0; i < mu; i++) {
          if (seen[j * mu + i]) continue;
          let n = 0;
          for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) if (i + a >= 0 && i + a < mu && j + b >= 0 && j + b < mv) n += seen[(j + b) * mu + i + a]!;
          if (n >= 4) full[j * mu + i] = 1;
        }
    }
    // Rectangles, each the one that covers most roof for the least bare ground, until what is left is trim.
    const house = out.length;
    for (let go = 0; go < 7; go++) {
      const sum = new Int32Array((mu + 1) * (mv + 1));
      for (let j = 0; j < mv; j++) for (let i = 0; i < mu; i++) sum[(j + 1) * (mu + 1) + i + 1] = full[j * mu + i]! + sum[j * (mu + 1) + i + 1]! + sum[(j + 1) * (mu + 1) + i]! - sum[j * (mu + 1) + i]!;
      const held_ = (i0: number, j0: number, i1: number, j1: number) => sum[j1 * (mu + 1) + i1]! - sum[j0 * (mu + 1) + i1]! - sum[j1 * (mu + 1) + i0]! + sum[j0 * (mu + 1) + i0]!;
      const worth = (r: number[]) => (r[2]! - r[0]! < 3 || r[3]! - r[1]! < 3 ? -1 : held_(r[0]!, r[1]!, r[2]!, r[3]!) * 3.4 - (r[2]! - r[0]!) * (r[3]! - r[1]!) * 2.4);
      let [best, most] = [[0, 0, 0, 0], 0];
      // From a few seeds, push each side out or in while that helps.
      for (let seed = 0; seed < 24; seed++) {
        const at = Math.floor(((seed * 0.6180339 + 0.13) % 1) * mu * mv);
        const [i, j] = [at % mu, Math.floor(at / mu)];
        if (!full[at]) continue;
        let r = [Math.max(0, i - 1), Math.max(0, j - 1), Math.min(mu, i + 2), Math.min(mv, j + 2)];
        let w = -1e9;
        for (let again = 0; again < 400; again++) {
          let [to, gain] = [r, w];
          for (let side = 0; side < 4; side++)
            for (const by of [-6, -3, -1, 1, 3, 6]) {
              const n = [...r];
              n[side] = Math.max(0, Math.min(side % 2 ? mv : mu, n[side]! + by));
              if (n[2]! <= n[0]! || n[3]! <= n[1]!) continue;
              const v = worth(n);
              if (v > gain) (to = n), (gain = v);
            }
          if (to === r) break;
          (r = to), (w = gain);
        }
        if (w > most) (best = r), (most = w);
      }
      const [i0, j0, i1, j1] = best as [number, number, number, number];
      const cover = held_(i0, j0, i1, j1);
      if (most <= 0 || cover * STEP * STEP < 5) break;
      for (let j = j0; j < j1; j++) for (let i = i0; i < i1; i++) full[j * mu + i] = 0;
      const within = own.filter((p) => p.u >= u0 + i0 * STEP - 0.01 && p.u <= u0 + i1 * STEP + 0.01 && p.v >= v0 + j0 * STEP - 0.01 && p.v <= v0 + j1 * STEP + 0.01);
      if (within.length < 12) continue;
      // Edges where the returns end, not where the cells do.
      const ends = (l: number[]) => (l.sort((a, b) => a - b), [l[Math.floor(l.length * 0.004)]!, l[Math.ceil(l.length * 0.996) - 1]!] as const);
      const [[ua, ub], [va, vb]] = [ends(within.map((p) => p.u)), ends(within.map((p) => p.v))];
      const [u, v, hu, hv] = [(ua + ub) / 2, (va + vb) / 2, (ub - ua) / 2 + 0.12, (vb - va) / 2 + 0.12];
      const [mx, mz] = [u * ca - v * sa, u * sa + v * ca];
      const beside = [-1, 1].flatMap((a) => [-1, 1].map((b) => ground(mx + a * (hu + 1) * ca - b * (hv + 1) * sa, mz + a * (hu + 1) * sa + b * (hv + 1) * ca)));
      const base = median(beside);
      const h = within.map((p) => p.h - base);
      const at = within.map((p) => ({ u: p.u - u, v: p.v - v }));
      const attempt = (roof: RoofKind, way: number, d: (p: { u: number; v: number }) => number, run: number, level = false) => {
        const f = fit(at.map(d), h, level);
        return { roof, way, eave: f.eave, rise: f.slope * run, miss: f.miss };
      };
      const flat = attempt("flat", 0, () => 0, 1, true);
      const cost = { flat: 1, gable: 1, cross: 1.25, hip: 1.1, lean: 1.15 };
      const pitched = [
        attempt("gable", 0, (p) => hv - Math.abs(p.v), hv),
        attempt("gable", 1, (p) => hu - Math.abs(p.u), hu),
        attempt("cross", hv > hu ? 1 : 0, (p) => 1 - Math.min(Math.abs(p.v) / hv, Math.abs(p.u) / hu), 1),
        attempt("hip", hv > hu ? 1 : 0, (p) => Math.min(hv - Math.abs(p.v), hu - Math.abs(p.u)), Math.min(hu, hv)),
        ...[0, 1, 2, 3].map((way) => attempt("lean", way, (p) => [hv - p.v, hu + p.u, hv + p.v, hu - p.u][way]!, [2 * hv, 2 * hu][way % 2]!)),
      ]
        .filter((r) => r.rise > 0.25 && r.eave > 1.3)
        .sort((a, b) => a.miss * cost[a.roof] - b.miss * cost[b.roof])[0];
      const r = pitched && pitched.miss < flat.miss * 0.7 ? pitched : flat;
      const across = r.way % 2 === 1;
      // A van or a trailer standing by itself is not a building.
      if (house === out.length && r.eave < (hu * hv < 5 ? 2.7 : 2.1)) continue;
      out.push({ x: round(mx), z: round(mz), long: round(across ? hv : hu), wide: round(across ? hu : hv), turn: round(turn + (r.way * Math.PI) / 2, 1e4), roof: r.roof, base: round(base), eave: round(r.eave), rise: round(r.roof === "flat" ? 0 : r.rise), miss: round(r.miss), house });
    }
  }
  return out;
}

/** Trees clear of the buildings: the tops of a map of the highest return in each half metre. */
export function trees(all: Returns, box: Box, ground: Ground, built: (x: number, z: number) => boolean): Tree[] {
  const [nx, nz] = [Math.ceil((box[2] - box[0]) / STEP), Math.ceil((box[3] - box[1]) / STEP)];
  const [h, many] = [new Float32Array(nx * nz), new Uint16Array(nx * nz)];
  for (let k = 0; k < all.x.length; k++) {
    const [i, j] = [Math.floor((all.x[k]! - box[0]) / STEP), Math.floor((all.z[k]! - box[1]) / STEP)];
    if (i < 0 || j < 0 || i >= nx || j >= nz) continue;
    const up = all.y[k]! - ground(all.x[k]!, all.z[k]!);
    if (up > 1.5 && up < 42) (h[j * nx + i] = Math.max(h[j * nx + i]!, up)), many[j * nx + i]!++;
  }
  for (let j = 0; j < nz; j++) for (let i = 0; i < nx; i++) if (h[j * nx + i] && built(box[0] + (i + 0.5) * STEP, box[1] + (j + 0.5) * STEP)) (h[j * nx + i] = 0), (many[j * nx + i] = 0);
  // Twice blurred over about two metres, so that one crown has one top.
  const blur = (from: ArrayLike<number>) => {
    const to = new Float32Array(from.length);
    for (let j = 2; j < nz - 2; j++)
      for (let i = 2; i < nx - 2; i++) {
        let sum = 0;
        for (let b = -2; b <= 2; b++) for (let a = -2; a <= 2; a++) sum += from[(j + b) * nx + i + a]!;
        to[j * nx + i] = sum / 25;
      }
    return to;
  };
  const soft = blur(blur(h));
  const thick = blur(blur(many));
  const found: Tree[] = [];
  for (let j = 8; j < nz - 8; j++)
    for (let i = 8; i < nx - 8; i++) {
      const v = soft[j * nx + i]!;
      // A wire or a pole gives a few returns; a crown gives many in every cell.
      if (v < 1.4 || thick[j * nx + i]! < 0.55) continue;
      const wide = Math.round(Math.min(9, 3 + v * 0.45));
      let peak = true;
      for (let b = -wide; b <= wide && peak; b++) for (let a = -wide; a <= wide && peak; a++) if (a * a + b * b <= wide * wide && (soft[(j + b) * nx + i + a] ?? 0) > v) peak = false;
      if (!peak) continue;
      let tall = 0;
      for (let b = -4; b <= 4; b++) for (let a = -4; a <= 4; a++) tall = Math.max(tall, h[(j + b) * nx + i + a] ?? 0);
      if (tall < 3) continue;
      // The crown reaches out to where the canopy has dropped to a third, on the middle of twelve bearings.
      const reach = median(
        Array.from({ length: 12 }, (_, k) => {
          const [ca, sa] = [Math.cos((k * Math.PI) / 6), Math.sin((k * Math.PI) / 6)];
          let r = 1;
          while (r < 20 && (soft[Math.round(j + r * sa) * nx + Math.round(i + r * ca)] ?? 0) > v * 0.34) r++;
          return r * STEP;
        }),
      );
      found.push({ x: round(box[0] + (i + 0.5) * STEP, 10), z: round(box[1] + (j + 0.5) * STEP, 10), tall: round(tall, 10), crown: round(Math.max(1, reach), 10) });
    }
  return found;
}

/** Height of a block's roof over a place, or -1 off it. */
export function roofOver(b: Block, x: number, z: number): number {
  const [c, s] = [Math.cos(b.turn), Math.sin(b.turn)];
  const [u, v] = [(x - b.x) * c + (z - b.z) * s, (z - b.z) * c - (x - b.x) * s];
  if (Math.abs(u) > b.long || Math.abs(v) > b.wide) return -1;
  const up = {
    flat: 0,
    gable: 1 - Math.abs(v) / b.wide,
    cross: 1 - Math.min(Math.abs(v) / b.wide, Math.abs(u) / b.long),
    hip: Math.min(b.wide - Math.abs(v), b.long - Math.abs(u)) / Math.min(b.wide, b.long),
    lean: (b.wide - v) / (2 * b.wide),
  }[b.roof];
  return b.base + b.eave + b.rise * up;
}
/** Chimneys: small knots of whole returns that stand up out of a roof, where no branch hangs over it. */
export function chimneys(all: Returns, blocks: readonly Block[], box: Box): { x: number; z: number; top: number }[] {
  const cells = new Cells(all.x, all.z, box, 2);
  const out: { x: number; z: number; top: number }[] = [];
  for (const b of blocks) {
    if (b.long * b.wide < 9 || b.miss > 0.4) continue;
    const up: { x: number; z: number; y: number; over: number; whole: boolean }[] = [];
    cells.each(b.x, b.z, Math.hypot(b.long, b.wide), (k) => {
      const roof = roofOver(b, all.x[k]!, all.z[k]!);
      const over = all.y[k]! - roof;
      if (roof > 0 && over > 0.45 && over < 9) up.push({ x: all.x[k]!, z: all.z[k]!, y: all.y[k]!, over, whole: all.of[k] === 1 });
    });
    for (const p of [...up].sort((m, n) => n.over - m.over)) {
      if (!p.whole || p.over > 2.6 || out.some((c) => Math.hypot(c.x - p.x, c.z - p.z) < 1.6)) continue;
      const by = up.filter((q) => Math.hypot(q.x - p.x, q.z - p.z) < 2.2);
      const knot = by.filter((q) => Math.hypot(q.x - p.x, q.z - p.z) < 0.62);
      // A branch or a dormer spreads; a chimney does not.
      if (knot.length < 2 || by.length > knot.length + 1) continue;
      out.push({ x: round(knot.reduce((n, q) => n + q.x, 0) / knot.length), z: round(knot.reduce((n, q) => n + q.z, 0) / knot.length), top: round(p.y) });
    }
  }
  return out;
}

/** Leaves out what cannot be a building: a small patch high up that touches nothing larger is the top of a tree. */
export function real(blocks: readonly Block[]): Block[] {
  const area = (b: Block) => 4 * b.long * b.wide;
  const beside = (a: Block, b: Block) => {
    // Whether any of a's edge points, moved half a metre out, lies over b.
    const [c, s] = [Math.cos(a.turn), Math.sin(a.turn)];
    for (const [p, q] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 0.8], [1, -0.8], [-1, 0.8], [-1, -0.8]] as const) {
      const [u, v] = [p * (a.long + (Math.abs(p) === 1 ? 0.6 : 0)), q * (a.wide + (Math.abs(q) === 1 ? 0.6 : 0))];
      if (roofOver(b, a.x + u * c - v * s, a.z + u * s + v * c) > 0) return true;
    }
    return false;
  };
  const large = blocks.filter((b) => area(b) >= 45 && b.eave < 16 && Math.min(b.long, b.wide) > 1.8);
  return blocks.filter((b) => {
    if (large.includes(b)) return true;
    if (large.some((l) => l !== b && Math.hypot(l.x - b.x, l.z - b.z) < Math.hypot(l.long, l.wide) + Math.hypot(b.long, b.wide) + 1 && (beside(b, l) || beside(l, b)) && b.eave + b.rise < l.eave + l.rise + 2.5)) return true;
    return area(b) >= 9 && b.eave + b.rise < 5.2 && b.miss < 0.16;
  });
}

export interface Car {
  x: number;
  z: number;
  turn: number;
  long: number;
  tall: number;
}
/** Vehicles standing on the day of the flight: solid shapes of a car's length, width and height, clear of the buildings. */
export function cars(all: Returns, box: Box, ground: Ground, built: (x: number, z: number) => boolean): Car[] {
  const [nx, nz] = [Math.ceil((box[2] - box[0]) / STEP), Math.ceil((box[3] - box[1]) / STEP)];
  const held = new Map<number, number[]>();
  for (let k = 0; k < all.x.length; k++) {
    const [x, z] = [all.x[k]!, all.z[k]!];
    const up = all.y[k]! - ground(x, z);
    if (up < 0.45 || up > 2.4 || x <= box[0] || x >= box[2] || z <= box[1] || z >= box[3]) continue;
    const at = Math.floor((z - box[1]) / STEP) * nx + Math.floor((x - box[0]) / STEP);
    const cell = held.get(at);
    if (cell) cell.push(k);
    else held.set(at, [k]);
  }
  const done = new Set<number>();
  const out: Car[] = [];
  for (const start of held.keys()) {
    if (done.has(start)) continue;
    const mine = [start];
    done.add(start);
    for (let n = 0; n < mine.length && mine.length < 200; n++)
      for (const o of [-nx - 1, -nx, -nx + 1, -1, 1, nx - 1, nx, nx + 1]) {
        const to = mine[n]! + o;
        if (held.has(to) && !done.has(to)) (done.add(to), mine.push(to));
      }
    if (mine.length < 14 || mine.length > 70) continue;
    const pts = mine.flatMap((at) => held.get(at)!);
    if (pts.length < 20 || pts.filter((k) => all.of[k] === 1).length < 0.9 * pts.length) continue;
    let [best, turn, sides] = [Infinity, 0, [0, 0, 0, 0] as [number, number, number, number]];
    for (let d = 0; d < 90; d += 2) {
      const [c, s] = [Math.cos((d * Math.PI) / 180), Math.sin((d * Math.PI) / 180)];
      const [u, v] = [pts.map((k) => all.x[k]! * c + all.z[k]! * s), pts.map((k) => all.z[k]! * c - all.x[k]! * s)];
      const r = [Math.min(...u), Math.max(...u), Math.min(...v), Math.max(...v)] as [number, number, number, number];
      const area = (r[1] - r[0]) * (r[3] - r[2]);
      if (area < best) ((best = area), (turn = (d * Math.PI) / 180), (sides = r));
    }
    const [u, v] = [(sides[0] + sides[1]) / 2, (sides[2] + sides[3]) / 2];
    const [x, z] = [u * Math.cos(turn) - v * Math.sin(turn), u * Math.sin(turn) + v * Math.cos(turn)];
    let [long, wide] = [sides[1] - sides[0], sides[3] - sides[2]];
    if (wide > long) ([long, wide] = [wide, long]), (turn += Math.PI / 2);
    const tall = median(pts.map((k) => all.y[k]! - ground(all.x[k]!, all.z[k]!)).sort((a, b) => b - a).slice(0, 7));
    if (long < 3.5 || long > 6.2 || wide < 1.25 || wide > 2.35 || tall < 1.15 || tall > 2.2 || built(x, z)) continue;
    // A car fills its box; a hedge or a sign does not.
    if (pts.length < 2.6 * long * wide) continue;
    out.push({ x: round(x), z: round(z), turn: round(turn, 1e3), long: round(long), tall: round(tall) });
  }
  return out;
}

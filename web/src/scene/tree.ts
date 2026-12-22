/**
 * Grows a tree. Nothing here draws; it returns the wood as tapering strands and the foliage as sprays to be drawn.
 *
 * A hardwood's stem and main limbs follow its species' habit, and the finer branches then grow the way Runions, Lane and
 * Prusinkiewicz described in 2007: towards open light, each new shoot leaving from the nearest wood. A conifer's limbs
 * leave one straight stem in whorls or a spiral and carry their laterals flat. Every branch is as thick as the branches
 * it feeds need (da Vinci's rule, with the exponent that gives the species' trunk), there are as many leaves as the
 * species carries over that much ground, and each spray's shade is the light left after the leaves above it.
 */
import { envelope, leafArea, SPECIES, type Name, type Stand } from "./species";
import { rng } from "./material";

type V = [number, number, number];
const GOLDEN = 2.399963;
/** A leaf-bearing twig's radius in metres. */
const TWIG = 0.004;

export interface Tree {
  name: Name;
  stand: Stand;
  /** Chains of points from thick to thin: x, y, z, radius for each, longest-lived first. */
  strands: Float32Array[];
  /** The radius of the wood each strand grows from, or 0 for the stem's own. */
  joints: number[];
  /** {@link SPRAY} numbers for each: place, turn (x, y, z, w), size, light, the way its mass of leaves faces, chance. */
  sprays: Float32Array;
  /** Leaves on the whole tree. */
  leaves: number;
}
export const SPRAY = 13;

const unit = ([x, y, z]: V): V => {
  const l = Math.hypot(x, y, z) || 1;
  return [x / l, y / l, z / l];
};
const cross = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

class Wood {
  readonly at: V[] = [];
  readonly from: number[] = [];
  readonly kids: number[] = [];
  add(p: V, from: number): number {
    this.at.push(p);
    this.from.push(from);
    this.kids.push(0);
    if (from >= 0) this.kids[from]!++;
    return this.at.length - 1;
  }
  heading(i: number): V {
    const f = this.from[i]!;
    if (f < 0) return [0, 1, 0];
    const [a, b] = [this.at[f]!, this.at[i]!];
    return unit([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
  }
}

export function grow(name: Name, seed: number, where: "wood" | "open" = "wood"): Tree {
  const s = SPECIES[name];
  const next = rng(seed * 7919 + name.length * 104729);
  const vary = (a: number, b: number) => a + (b - a) * next();
  const size = vary(0.93, 1.07);
  const stand: Stand = { height: s[where].height * size, trunk: s[where].trunk * size, crown: s[where].crown * vary(0.94, 1.06), base: s[where].base * vary(0.92, 1.08) };
  const { height, trunk, crown, base } = stand;
  const deep = height - base;
  const reach = crown / 2;
  const wood = new Wood();
  const conifer = s.masses[0] === 0;

  /* ---------- Stem ---------- */
  const lean = [vary(-0.012, 0.012), vary(-0.012, 0.012)];
  const top = conifer ? height : base + s.limbs.lead * deep;
  const pace = conifer ? 0.4 : 0.5;
  let last = wood.add([0, 0, 0], -1);
  const stem = [last];
  let [dx, dz] = lean as [number, number];
  while (wood.at[last]![1] < top - pace * 0.5) {
    const [x, y, z] = wood.at[last]!;
    // A stem wanders a little, and more among its own limbs, but always turns back towards the light.
    const wild = conifer ? 0.006 : y > base ? 0.085 : 0.012;
    dx += vary(-wild, wild) - (dx + x * 0.02) * 0.12;
    dz += vary(-wild, wild) - (dz + z * 0.02) * 0.12;
    const nod = name === "hemlock" && y > height - 0.9 ? (y - height + 0.9) * 0.9 : 0;
    last = wood.add([x + (dx + nod) * pace, y + pace * (1 - nod * 0.5), z + dz * pace], last);
    stem.push(last);
  }
  const stemAt = (h: number) => stem[Math.min(stem.length - 1, Math.max(1, Math.round(h / pace)))]!;
  const slope = (t: number) => {
    const [low, mid, high] = s.limbs.angle;
    return ((t < 0.5 ? low + (mid - low) * t * 2 : mid + (high - mid) * (t * 2 - 1)) * Math.PI) / 180;
  };
  /** Runs a limb out from a node: `angle` from upright, turning by `sweep` over its length. */
  const limb = (from: number, turn: number, angle: number, long: number, sweep: number, step: number, wild: number): number[] => {
    const out: number[] = [];
    let [at, a, w] = [from, angle, turn];
    const n = Math.max(1, Math.round(long / step));
    for (let i = 0; i < n; i++) {
      const [x, y, z] = wood.at[at]!;
      a += (-sweep * (i / n) * 2.4) / n + vary(-wild, wild);
      w += vary(-wild, wild);
      at = wood.add([x + Math.sin(a) * Math.cos(w) * step, y + Math.cos(a) * step, z + Math.sin(a) * Math.sin(w) * step], at);
      out.push(at);
    }
    return out;
  };

  /** Middles of the masses the foliage gathers in. */
  const masses: V[] = [];
  /** Nodes that can carry sprays, with the plane their foliage lies in for a conifer. */
  const bearing: number[] = [];

  if (!conifer) {
    /* ---------- Main limbs ---------- */
    const pairs = s.limbs.set === "opposite";
    const { count, lead, sweep } = s.limbs;
    for (let i = 0; i < count; i++) {
      if (pairs && i % 2 && next() < 0.3) continue;
      const rung = pairs ? Math.floor(i / 2) * 2 + 0.5 : i;
      const t = Math.min(0.98, ((rung + vary(0.1, 0.9)) / count) ** 0.9) * lead * 0.97;
      const turn = pairs ? Math.floor(i / 2) * (Math.PI / 2) + (i % 2) * Math.PI : i * GOLDEN;
      const spread = envelope(s, Math.min(0.9, t + 0.12)) * reach;
      limb(stemAt(base + t * deep), turn + vary(-0.35, 0.35), slope(t) + vary(-0.12, 0.12), spread * vary(0.42, 0.62), sweep * 0.5, 0.4, 0.075);
    }
    // Where the stem can no longer be followed it divides.
    if (lead < 0.85) for (let i = 0, first = next() * 6.3; i < 3; i++) limb(last, first + (i * Math.PI * 2) / 3 + vary(-0.4, 0.4), vary(0.3, 0.55), (height - top) * vary(0.35, 0.55), 0.1, 0.4, 0.07);

    /* ---------- Light to grow towards ---------- */
    const [many, share] = s.masses;
    const lights: V[] = [];
    for (let j = 0; j < many; j++) {
      // Even over the crown's surface, from just above the lowest limb to the top.
      const t = j === 0 ? 0.93 : 0.07 + 0.84 * ((j - 0.5) / many) ** 0.92;
      const out = j === 0 ? 0 : envelope(s, t) * reach * vary(0.52, 0.8);
      const a = j * GOLDEN + vary(-0.3, 0.3);
      const c: V = [Math.cos(a) * out, base + t * deep, Math.sin(a) * out];
      masses.push(c);
      const r = share * crown * vary(0.42, 0.68);
      for (let k = 0; k < 2300 / many; k++) {
        const u = unit([vary(-1, 1), vary(-0.75, 1), vary(-1, 1)]);
        const d = r * next() ** 0.42;
        const p: V = [c[0] + u[0] * d, c[1] + u[1] * d * 0.72, c[2] + u[2] * d];
        const h = (p[1] - base) / deep;
        // Nothing grows far outside the shape the species keeps.
        if (h < 1.02 && Math.hypot(p[0], p[2]) < envelope(s, Math.min(0.97, Math.max(0.04, h))) * reach * 1.08) lights.push(p);
      }
    }

    /* ---------- Finer branches ---------- */
    const step = 0.34;
    const near = new Int32Array(lights.length);
    const far = new Float32Array(lights.length).fill(1e9);
    const stale = new Uint8Array(lights.length);
    const seek = (i: number) => {
      const [x, y, z] = wood.at[i]!;
      if (y < base) return;
      for (let l = 0; l < lights.length; l++) {
        const p = lights[l]!;
        const d = (p[0] - x) ** 2 + (p[1] - y) ** 2 + (p[2] - z) ** 2;
        if (d < far[l]!) [far[l], near[l], stale[l]] = [d, i, 0];
      }
    };
    const first = wood.at.length;
    for (let i = 0; i < first; i++) seek(i);
    for (let round = 0; round < 90; round++) {
      const pull = new Map<number, V>();
      for (let l = 0; l < lights.length; l++) {
        if (far[l]! < (step * 1.1) ** 2 || stale[l]! > 2) continue;
        stale[l]!++;
        const [i, p] = [near[l]!, lights[l]!];
        const q = wood.at[i]!;
        const u = unit([p[0] - q[0], p[1] - q[1], p[2] - q[2]]);
        const sum = pull.get(i);
        if (sum) for (let k = 0; k < 3; k++) sum[k]! += u[k]!;
        else pull.set(i, u);
      }
      if (!pull.size) break;
      const from = wood.at.length;
      for (const [i, sum] of pull) {
        if (wood.kids[i]! > 3) continue;
        const u = unit(sum);
        const h = wood.heading(i);
        const d = unit([u[0] + h[0] * 0.5 + vary(-0.18, 0.18), u[1] + h[1] * 0.5 + 0.12 + vary(-0.18, 0.18), u[2] + h[2] * 0.5 + vary(-0.18, 0.18)]);
        const q = wood.at[i]!;
        wood.add([q[0] + d[0] * step, q[1] + d[1] * step, q[2] + d[2] * step], i);
      }
      for (let i = from; i < wood.at.length; i++) seek(i);
    }
    for (let i = stem.length; i < wood.at.length; i++) bearing.push(i);
  } else {
    /* ---------- Limbs off one stem, with flat laterals ---------- */
    const { set, count: apart, sweep } = s.limbs;
    const whorl = set === "whorl";
    let turn = next() * 6.3;
    let h = base;
    const kind = name as "hemlock" | "whitePine" | "redcedar";
    const grown = { hemlock: 0.24, whitePine: 0.3, redcedar: 0.2 }[kind];
    // How far out a limb is bare. A redcedar is a shell of foliage round dead twigs; hemlock keeps its leaves in the shade.
    const bare = { hemlock: 0.18, whitePine: 0.45, redcedar: 0.55 }[kind];
    while (h < height - 0.25) {
      const t = (h - base) / deep;
      const here = whorl ? 3 + Math.floor(next() * 3) : 1;
      for (let i = 0; i < here; i++) {
        turn += whorl ? (Math.PI * 2) / here + vary(-0.25, 0.25) : GOLDEN;
        // White pine's crown is ragged: some limbs of a whorl run far out and their neighbours stop short.
        const a = slope(t) + (name === "hemlock" ? vary(-0.2, 0.2) : vary(-0.08, 0.08));
        // The limb is as long as takes its tip, wherever up the crown that comes, to the crown's edge.
        let long = 0;
        for (let k = 0; k < 12; k++) long += ((envelope(s, Math.min(1, Math.max(0.03, t + (long * Math.cos(a)) / deep))) * reach) / Math.sin(a) - long) * 0.4;
        long = Math.max(0.15, long * (whorl ? vary(0.55, 1.1) : vary(name === "hemlock" ? 0.66 : 0.8, 1.08)));
        const main = limb(stemAt(h), turn, a, long, sweep, grown, 0.03);
        bearing.push(...main.slice(Math.floor(main.length * bare)));
        main.forEach((node, k) => {
          const along = (k + 1) * grown;
          if (along < long * (whorl ? 0.16 : bare) || k === main.length - 1) return;
          for (const side of k % 2 || name === "redcedar" ? [1, -1] : [1]) {
            const short = (long - along) * (whorl ? 0.42 : 0.5) + 0.12;
            const [fx, fy, fz] = wood.heading(node);
            const flat = Math.atan2(fz, fx) + side * (k % 4 < 2 ? 1 : 0.9) * vary(0.75, 1.0);
            bearing.push(...limb(node, flat, Math.acos(Math.max(-1, Math.min(1, fy))) + (name === "redcedar" ? vary(-0.7, 0.35) : 0.04), short, sweep * 0.6, grown, 0.05));
          }
        });
      }
      h += apart * (whorl ? vary(0.75, 1.25) * (1.15 - 0.45 * t) : 1);
    }
    bearing.push(last);
    // Limbs that died in the shade leave stubs down the stem for decades.
    if (whorl && where === "wood") for (let y = base - 7; y < base - 0.3; y += vary(0.5, 0.9)) for (let i = 0; i < 2; i++) limb(stemAt(y), next() * 6.3, vary(1.4, 1.75), vary(0.25, 0.9), -0.1, 0.25, 0.08);
  }

  /* ---------- Thickness ---------- */
  const n = wood.at.length;
  const ends = new Float64Array(n);
  for (let i = n - 1; i >= 0; i--) {
    if (!wood.kids[i]) ends[i] = 1;
    if (wood.from[i]! >= 0) ends[wood.from[i]!]! += ends[i]!;
  }
  // The stem below the crown carries every branch, and still loses about a sixth of its thickness on the way up.
  const taper = 0.84;
  const power = Math.log(ends[0]!) / Math.log((trunk / 2) * taper / TWIG);
  const thick = Float32Array.from(ends, (e) => TWIG * e ** (1 / power));
  for (const i of stem) {
    const y = wood.at[i]![1];
    if (y < base) thick[i]! *= 1 + ((1 / taper - 1) * (base - y)) / Math.max(1, base - 1.37);
    // The roots spread from its foot.
    thick[i]! *= 1 + 0.55 * Math.exp(-y / 0.3);
  }

  /* ---------- Strands ---------- */
  const heir = new Int32Array(n).fill(-1);
  for (let i = 1; i < n; i++) {
    const f = wood.from[i]!;
    if (heir[f]! < 0 || thick[i]! > thick[heir[f]!]!) heir[f] = i;
  }
  const grown: { flat: Float32Array; joint: number }[] = [];
  for (let i = 0; i < n; i++) {
    const f = wood.from[i]!;
    if (f >= 0 && heir[f] === i) continue;
    const chain = f >= 0 ? [f, i] : [i];
    for (let k = heir[i]!; k >= 0; k = heir[k]!) chain.push(k);
    if (chain.length < 2) continue;
    const flat = new Float32Array(chain.length * 4);
    chain.forEach((node, k) => {
      // A branch leaves its parent at its own thickness, from inside the parent's wood.
      flat.set([...wood.at[node]!, k === 0 && f >= 0 ? thick[i]! * 1.15 : thick[node]!], k * 4);
    });
    grown.push({ flat, joint: f >= 0 ? thick[f]! : 0 });
  }
  grown.sort((a, b) => b.flat[7]! - a.flat[7]!);
  const [strands, joints] = [grown.map((g) => g.flat), grown.map((g) => g.joint)];

  /* ---------- Foliage ---------- */
  const each = leafArea(s.leaf) * s.leaf.spray.leaves;
  const want = Math.round((s.cover * (Math.PI / 4) * crown * crown) / each);
  // Shoots end in leaves; the rest sit along the thinnest wood.
  const tips = bearing.filter((i) => !wood.kids[i]);
  for (let i = tips.length - 1; i > 0; i--) {
    const j = Math.floor(next() * (i + 1));
    [tips[i], tips[j]] = [tips[j]!, tips[i]!];
  }
  const thin = bearing.filter((i) => wood.kids[i] && thick[i]! < (conifer ? 0.03 : 0.014));
  const seat = (k: number) => (k < tips.length ? tips[k]! : (thin.length ? thin : tips)[Math.floor(next() * (thin.length || tips.length))]!);
  const middle = base + deep * 0.42;
  const made: number[][] = [];
  for (let k = 0; k < want; k++) {
    const i = seat(k);
    const [x, y, z] = wood.at[i]!;
    const h = wood.heading(i);
    const side = k < tips.length ? 0 : (k % 2 ? 1 : -1) * vary(0.7, 1.15);
    const out = unit([x, conifer ? 0 : (y - middle) * 0.7, z]);
    let d: V;
    let up: V;
    if (conifer) {
      // Flat sprays, each turned out along its branch; hemlock's hang at the ends and pine's stand up.
      const a = Math.atan2(h[2], h[0]) + side;
      const lift = name === "hemlock" ? vary(-0.75, 0.08) : name === "whitePine" ? vary(0.05, 0.75) : vary(0.5, 1.6);
      d = unit([Math.cos(a), lift, Math.sin(a)]);
      // Hemlock's lie flat, pine's tufts stand every way round their twig, redcedar's face outwards.
      const loose = { hemlock: 0.42, whitePine: 1.3, redcedar: 0.7 }[name as "hemlock" | "whitePine" | "redcedar"];
      up = unit([vary(-loose, loose) + (name === "redcedar" ? out[0] : 0), 1, vary(-loose, loose) + (name === "redcedar" ? out[2] : 0)]);
    } else {
      const a = next() * Math.PI * 2;
      const b = unit(cross(h, Math.abs(h[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]));
      const c = cross(h, b);
      const w = Math.sin(side);
      d = unit([0, 1, 2].map((m) => h[m]! * Math.cos(side) + (b[m]! * Math.cos(a) + c[m]! * Math.sin(a)) * w + out[m]! * 0.35 + (m === 1 ? -0.12 : 0)) as V);
      // Leaves turn their faces to the light: up, and out from the crown.
      up = unit([out[0] * 0.95 + vary(-0.65, 0.65), 0.62 + vary(-0.45, 0.45), out[2] * 0.95 + vary(-0.65, 0.65)]);
    }
    const across = unit(cross(d, up));
    const face = cross(across, d);
    let mass: V = out;
    if (!conifer) {
      let best = 1e9;
      for (const m of masses) {
        const far = (m[0] - x) ** 2 + (m[1] - y) ** 2 + (m[2] - z) ** 2;
        if (far < best) [best, mass] = [far, unit([x - m[0], y - m[1] + 0.35, z - m[2]])];
      }
    }
    const faces = conifer ? unit([out[0] * 0.6, 0.75, out[2] * 0.6]) : unit([mass[0] + out[0] * 0.8, mass[1] + out[1] * 0.8 + 0.25, mass[2] + out[2] * 0.8]);
    made.push([x, y, z, ...turnOf(across, d, face), vary(0.84, 1.16), 1, ...faces, next()]);
  }
  // Any first part of the list is an even sample of the whole, which the distant levels of detail draw.
  for (let i = made.length - 1; i > 0; i--) {
    const j = Math.floor(next() * (i + 1));
    [made[i], made[j]] = [made[j]!, made[i]!];
  }
  light(made, each);
  const sprays = new Float32Array(want * SPRAY);
  made.forEach((m, i) => sprays.set(m, i * SPRAY));
  return { name, stand, strands, joints, sprays, leaves: want * s.leaf.spray.leaves };
}

/** The quaternion that turns x, y and z to these three directions. */
function turnOf(x: V, y: V, z: V): [number, number, number, number] {
  const trace = x[0] + y[1] + z[2];
  if (trace > 0) {
    const k = 0.5 / Math.sqrt(trace + 1);
    return [(y[2] - z[1]) * k, (z[0] - x[2]) * k, (x[1] - y[0]) * k, 0.25 / k];
  }
  if (x[0] > y[1] && x[0] > z[2]) {
    const k = 2 * Math.sqrt(1 + x[0] - y[1] - z[2]);
    return [k / 4, (y[0] + x[1]) / k, (z[0] + x[2]) / k, (y[2] - z[1]) / k];
  }
  if (y[1] > z[2]) {
    const k = 2 * Math.sqrt(1 + y[1] - x[0] - z[2]);
    return [(y[0] + x[1]) / k, k / 4, (z[1] + y[2]) / k, (z[0] - x[2]) / k];
  }
  const k = 2 * Math.sqrt(1 + z[2] - x[0] - y[1]);
  return [(z[0] + x[2]) / k, (z[1] + y[2]) / k, k / 4, (x[1] - y[0]) / k];
}

/**
 * How much of the sky each spray sees: the leaf area in every half-metre of crown is counted, and light coming down each
 * of thirteen ways is dimmed by what it passes (Beer and Lambert's law, half of each leaf's area facing the light).
 */
function light(sprays: number[][], each: number) {
  const cell = 0.6;
  const field = new Map<number, number>();
  const key = (x: number, y: number, z: number) => (Math.floor(x / cell) + 512) * 1048576 + (Math.floor(y / cell) + 512) * 1024 + Math.floor(z / cell) + 512;
  for (const m of sprays) {
    const k = key(m[0]!, m[1]!, m[2]!);
    field.set(k, (field.get(k) ?? 0) + each / cell ** 3);
  }
  const ways: [V, number][] = [[[0, 1, 0], 1]];
  for (let i = 0; i < 6; i++) for (const lift of [0.75, 0.3]) ways.push([unit([Math.cos(i * 1.047 + lift), lift * 1.4, Math.sin(i * 1.047 + lift)]), lift]);
  const whole = ways.reduce((a, [, w]) => a + w, 0);
  const seen = new Map<number, number>();
  for (const m of sprays) {
    const [x, y, z] = m as [number, number, number];
    const k = key(x, y, z);
    let sky = seen.get(k);
    if (sky === undefined) {
      sky = 0;
      for (const [d, w] of ways) {
        let through = 0.5 * (field.get(k) ?? 0) * cell * 0.5;
        for (let s = 1; s < 16; s++) through += (field.get(key(x + d[0] * s * cell, y + d[1] * s * cell, z + d[2] * s * cell)) ?? 0) * cell * 0.5;
        sky += w * Math.exp(-through);
      }
      seen.set(k, (sky /= whole));
    }
    m[8] = sky;
  }
}

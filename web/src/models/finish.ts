/**
 * Turns solids into what the page draws: triangles with smooth normals where a surface is smooth, shade where parts
 * crowd each other, and the places dust and mud settle, packed small.
 */
import { MeshoptEncoder } from "meshoptimizer/encoder";
import { nature, type Material } from "../scene/material";
import type { ModelFile, PieceFile } from "../scene/model";
import { gather } from "./light";
import { materialOf, type Model, type Skin, type Solid } from "./shop";

/** Edges sharper than this stay sharp. */
const CREASE = Math.cos((38 * Math.PI) / 180);
/** How far away a surface can be and still shade another, in metres. */
const REACH = 1.4;
const RAYS = 48;

interface Mesh {
  pos: number[];
  tri: number[];
  mat: number[];
}

function mesh(solid: Solid): Mesh {
  const m = solid.getMesh();
  const same = new Map<number, number>();
  m.mergeFromVert?.forEach((from, i) => same.set(from, m.mergeToVert![i]!));
  const place = new Map<number, number>();
  const out: Mesh = { pos: [], tri: [], mat: [] };
  const vertex = (v: number) => {
    let root = v;
    while (same.has(root)) root = same.get(root)!;
    let at = place.get(root);
    if (at === undefined) {
      at = out.pos.length / 3;
      place.set(root, at);
      for (let k = 0; k < 3; k++) out.pos.push(m.vertProperties[root * m.numProp + k]!);
    }
    return at;
  };
  for (let run = 0; run < m.numRun; run++) {
    const name = materialOf(m.runOriginalID[run]!);
    if (!name) throw new Error("A solid reached the finish without paint");
    for (let t = m.runIndex[run]! / 3; t < m.runIndex[run + 1]! / 3; t++) {
      const [a, b, c] = [0, 1, 2].map((k) => vertex(m.triVerts[t * 3 + k]!)) as [number, number, number];
      if (a === b || b === c || a === c) continue;
      out.tri.push(a, b, c);
      out.mat.push(paintNumber(name));
    }
  }
  return out;
}
const paints: Material[] = [];
const paintNumber = (name: Material) => {
  const at = paints.indexOf(name);
  return at >= 0 ? at : paints.push(name) - 1;
};

/** A skin as a mesh. Its corners already face the right way, so they are only gathered, never smoothed again. */
function woven(skin: ReadonlyMap<Material, Skin>): { mesh: Mesh; smooth: Smooth } {
  const mesh: Mesh = { pos: [], tri: [], mat: [] };
  const smooth: Smooth = { vert: [], normal: [], tri: [] };
  const points = new Map<string, number>();
  const corners = new Map<string, number>();
  for (const [name, { at, facing }] of skin) {
    const paint = paintNumber(name);
    for (let i = 0; i < at.length; i += 9) {
      const spots = [0, 3, 6].map((k) => {
        const key = [0, 1, 2].map((j) => Math.round(at[i + k + j]! * 2e4)).join();
        let v = points.get(key);
        if (v === undefined) {
          points.set(key, (v = mesh.pos.length / 3));
          mesh.pos.push(at[i + k]!, at[i + k + 1]!, at[i + k + 2]!);
        }
        return v;
      }) as [number, number, number];
      if (new Set(spots).size < 3) continue;
      mesh.tri.push(...spots);
      mesh.mat.push(paint);
      spots.forEach((v, k) => {
        const n = [0, 1, 2].map((j) => facing[i + k * 3 + j]!) as [number, number, number];
        const key = [v, paint, ...n.map((c) => Math.round(c * 200))].join();
        let c = corners.get(key);
        if (c === undefined) {
          corners.set(key, (c = smooth.vert.length));
          smooth.vert.push(v);
          smooth.normal.push(...n, paint);
        }
        smooth.tri.push(c);
      });
    }
  }
  return { mesh, smooth };
}

/* ---------- Rays ---------- */

/** Boxes within boxes round a set of triangles, for asking how far a ray goes before it meets one. */
export class Rays {
  /** The triangle the last ray met, counted through the meshes in order, and where on it. */
  met = -1;
  u = 0;
  v = 0;
  private readonly source: Uint32Array;
  private readonly box: Float32Array;
  private readonly kids: Int32Array;
  private readonly tri: Float32Array;
  private readonly stack = new Int32Array(96);
  constructor(meshes: Mesh[]) {
    const count = meshes.reduce((n, m) => n + m.tri.length / 3, 0);
    const corner = new Float32Array(count * 9);
    let at = 0;
    for (const m of meshes) for (const v of m.tri) for (let k = 0; k < 3; k++) corner[at++] = m.pos[v * 3 + k]!;
    const order = Uint32Array.from({ length: count }, (_, i) => i);
    const mid = new Float32Array(count * 3);
    for (let i = 0; i < count; i++) for (let k = 0; k < 3; k++) mid[i * 3 + k] = (corner[i * 9 + k]! + corner[i * 9 + 3 + k]! + corner[i * 9 + 6 + k]!) / 3;
    const box: number[] = [];
    const kids: number[] = [];
    const build = (from: number, to: number): number => {
      const node = kids.length / 2;
      kids.push(0, 0);
      const [low, high, ml, mh] = [[1e9, 1e9, 1e9], [-1e9, -1e9, -1e9], [1e9, 1e9, 1e9], [-1e9, -1e9, -1e9]];
      for (let i = from; i < to; i++) {
        const t = order[i]!;
        for (let k = 0; k < 3; k++) {
          for (let c = 0; c < 3; c++) {
            const v = corner[t * 9 + c * 3 + k]!;
            if (v < low[k]!) low[k] = v;
            if (v > high[k]!) high[k] = v;
          }
          const v = mid[t * 3 + k]!;
          if (v < ml[k]!) ml[k] = v;
          if (v > mh[k]!) mh[k] = v;
        }
      }
      box.push(...low, ...high);
      const wide = [0, 1, 2].map((k) => mh[k]! - ml[k]!);
      const axis = wide.indexOf(Math.max(...wide));
      if (to - from <= 4 || wide[axis]! < 1e-7) {
        kids[node * 2] = -from - 1;
        kids[node * 2 + 1] = to;
        return node;
      }
      const split = ml[axis]! + wide[axis]! / 2;
      let [i, j] = [from, to - 1];
      while (i <= j) {
        if (mid[order[i]! * 3 + axis]! < split) i++;
        else {
          [order[i], order[j]] = [order[j]!, order[i]!];
          j--;
        }
      }
      if (i === from || i === to) i = (from + to) >> 1;
      const first = build(from, i);
      const second = build(i, to);
      kids[node * 2] = first;
      kids[node * 2 + 1] = second;
      return node;
    };
    if (count) build(0, count);
    this.box = Float32Array.from(box);
    this.kids = Int32Array.from(kids);
    this.tri = new Float32Array(count * 9);
    order.forEach((t, i) => this.tri.set(corner.subarray(t * 9, t * 9 + 9), i * 9));
    this.source = order;
  }
  /** Distance to the first triangle a ray meets, or `reach`. Written out plainly: a bake asks this tens of millions of times. */
  first(ox: number, oy: number, oz: number, dx: number, dy: number, dz: number, reach: number): number {
    const { box, kids, tri, stack } = this;
    if (!kids.length) return reach;
    const ix = 1 / (dx || 1e-12);
    const iy = 1 / (dy || 1e-12);
    const iz = 1 / (dz || 1e-12);
    const [fx, fy, fz] = [ix < 0 ? 3 : 0, iy < 0 ? 4 : 1, iz < 0 ? 5 : 2];
    const [gx, gy, gz] = [3 - fx, 5 - fy, 7 - fz];
    let best = reach;
    /** Where the ray enters a box, or a distance past any answer. */
    const enter = (n: number) => {
      const b = n * 6;
      let near = (box[b + fx]! - ox) * ix;
      let far = (box[b + gx]! - ox) * ix;
      const y0 = (box[b + fy]! - oy) * iy;
      const y1 = (box[b + gy]! - oy) * iy;
      const z0 = (box[b + fz]! - oz) * iz;
      const z1 = (box[b + gz]! - oz) * iz;
      if (y0 > near) near = y0;
      if (z0 > near) near = z0;
      if (y1 < far) far = y1;
      if (z1 < far) far = z1;
      return far < near || far < 0 ? 1e9 : near;
    };
    let top = 0;
    let n = 0;
    if (enter(0) >= best) return reach;
    for (;;) {
      const a = kids[n * 2]!;
      const c = kids[n * 2 + 1]!;
      if (a >= 0) {
        const na = enter(a);
        const nc = enter(c);
        // The nearer box first: what it holds often rules out the other.
        if (na < best && nc < best) {
          stack[top++] = na < nc ? c : a;
          n = na < nc ? a : c;
          continue;
        }
        if (na < best) {
          n = a;
          continue;
        }
        if (nc < best) {
          n = c;
          continue;
        }
      } else
        for (let q = (-a - 1) * 9; q < c * 9; q += 9) {
          const ax = tri[q]!;
          const ay = tri[q + 1]!;
          const az = tri[q + 2]!;
          const ex = tri[q + 3]! - ax;
          const ey = tri[q + 4]! - ay;
          const ez = tri[q + 5]! - az;
          const hx = tri[q + 6]! - ax;
          const hy = tri[q + 7]! - ay;
          const hz = tri[q + 8]! - az;
          const px = dy * hz - dz * hy;
          const py = dz * hx - dx * hz;
          const pz = dx * hy - dy * hx;
          const det = ex * px + ey * py + ez * pz;
          if (det < 1e-14 && det > -1e-14) continue;
          const inv = 1 / det;
          const sx = ox - ax;
          const sy = oy - ay;
          const sz = oz - az;
          const u = (sx * px + sy * py + sz * pz) * inv;
          if (u < 0 || u > 1) continue;
          const qx = sy * ez - sz * ey;
          const qy = sz * ex - sx * ez;
          const qz = sx * ey - sy * ex;
          const v = (dx * qx + dy * qy + dz * qz) * inv;
          if (v < 0 || u + v > 1) continue;
          const d = (hx * qx + hy * qy + hz * qz) * inv;
          if (d > 1e-5 && d < best) {
            best = d;
            this.met = this.source[q / 9]!;
            this.u = u;
            this.v = v;
          }
        }
      if (!top) return best;
      n = stack[--top]!;
    }
  }
}

/** Directions over a hemisphere, thickest overhead, the same for every point so that shade varies smoothly. */
const fanOf = (count: number) =>
  Array.from({ length: count }, (_, i) => {
    const [u, a] = [(i + 0.5) / count, i * 2.399_963];
    return [Math.sqrt(u) * Math.cos(a), Math.sqrt(1 - u), Math.sqrt(u) * Math.sin(a)] as const;
  });
const FAN = fanOf(RAYS);
/** A quicker look, for deciding where the shade needs more detail. */
const GLANCE = fanOf(14);
/** Where a ray starts over the surface it leaves: past weld beads and straps, on a model that is seen from far off. */
let lift = 1.5e-3;
/** How much of the sky over a point its neighbours hide: 0 in the open, 1 in a closed corner. */
function shade(rays: Rays, floor: number | undefined, x: number, y: number, z: number, nx: number, ny: number, nz: number, fan = FAN): number {
  const s = Math.sign(nz) || 1;
  const a = -1 / (s + nz);
  const b = nx * ny * a;
  const [tx, ty, tz] = [1 + s * nx * nx * a, s * b, -s * nx];
  const [bx, by, bz] = [b, s + ny * ny * a, -ny];
  const [ox, oy, oz] = [x + nx * lift, y + ny * lift, z + nz * lift];
  let hidden = 0;
  for (const [u, v, w] of fan) {
    const [dx, dy, dz] = [tx * u + nx * v + bx * w, ty * u + ny * v + by * w, tz * u + nz * v + bz * w];
    let d = rays.first(ox, oy, oz, dx, dy, dz, REACH);
    if (floor !== undefined && dy < 0) d = Math.min(d, Math.max(0, (floor - oy) / dy));
    // Close surfaces hide the most; one at arm's length still returns some light.
    if (d < REACH) hidden += (1 - d / REACH) ** 1.5;
  }
  return hidden / fan.length;
}

/* ---------- Smoothing ---------- */

interface Smooth {
  /** One record for each distinct corner: vertex, normal and paint. */
  vert: number[];
  normal: number[];
  tri: number[];
}
function faces(m: Mesh) {
  const n = m.tri.length / 3;
  const normal = new Float32Array(n * 3);
  const size = new Float32Array(n);
  for (let t = 0; t < n; t++) {
    const [a, b, c] = [m.tri[t * 3]! * 3, m.tri[t * 3 + 1]! * 3, m.tri[t * 3 + 2]! * 3];
    const [ex, ey, ez] = [m.pos[b]! - m.pos[a]!, m.pos[b + 1]! - m.pos[a + 1]!, m.pos[b + 2]! - m.pos[a + 2]!];
    const [fx, fy, fz] = [m.pos[c]! - m.pos[a]!, m.pos[c + 1]! - m.pos[a + 1]!, m.pos[c + 2]! - m.pos[a + 2]!];
    const [x, y, z] = [ey * fz - ez * fy, ez * fx - ex * fz, ex * fy - ey * fx];
    const l = Math.hypot(x, y, z);
    size[t] = l;
    if (l > 0) normal.set([x / l, y / l, z / l], t * 3);
  }
  return { normal, size };
}
function smooth(m: Mesh): Smooth {
  const { normal, size } = faces(m);
  const n = m.tri.length / 3;
  const verts = m.pos.length / 3;
  const start = new Uint32Array(verts + 1);
  for (const v of m.tri) start[v + 1]!++;
  for (let v = 0; v < verts; v++) start[v + 1]! += start[v]!;
  const fill = start.slice();
  const touch = new Uint32Array(m.tri.length);
  m.tri.forEach((v, i) => (touch[fill[v]!++] = i));
  const angle = new Float32Array(m.tri.length);
  for (let t = 0; t < n; t++)
    for (let k = 0; k < 3; k++) {
      const [a, b, c] = [m.tri[t * 3 + k]! * 3, m.tri[t * 3 + ((k + 1) % 3)]! * 3, m.tri[t * 3 + ((k + 2) % 3)]! * 3];
      const [ux, uy, uz] = [m.pos[b]! - m.pos[a]!, m.pos[b + 1]! - m.pos[a + 1]!, m.pos[b + 2]! - m.pos[a + 2]!];
      const [vx, vy, vz] = [m.pos[c]! - m.pos[a]!, m.pos[c + 1]! - m.pos[a + 1]!, m.pos[c + 2]! - m.pos[a + 2]!];
      const l = Math.hypot(ux, uy, uz) * Math.hypot(vx, vy, vz);
      angle[t * 3 + k] = l > 0 ? Math.acos(Math.max(-1, Math.min(1, (ux * vx + uy * vy + uz * vz) / l))) : 0;
    }
  const out: Smooth = { vert: [], normal: [], tri: new Array<number>(m.tri.length) };
  const seen: number[] = [];
  for (let v = 0; v < verts; v++) {
    seen.length = 0;
    for (let i = start[v]!; i < start[v + 1]!; i++) {
      const corner = touch[i]!;
      const t = (corner / 3) | 0;
      let [x, y, z] = [0, 0, 0];
      const [nx, ny, nz] = [normal[t * 3]!, normal[t * 3 + 1]!, normal[t * 3 + 2]!];
      for (let j = start[v]!; j < start[v + 1]!; j++) {
        const other = touch[j]!;
        const o = (other / 3) | 0;
        const [ox, oy, oz] = [normal[o * 3]!, normal[o * 3 + 1]!, normal[o * 3 + 2]!];
        // A sliver has no say of its own, and lies in whatever surface it splits.
        if (size[t]! > 1e-11 && nx * ox + ny * oy + nz * oz < CREASE) continue;
        const w = angle[other]! * Math.min(1, size[o]! * 1e7);
        x += ox * w;
        y += oy * w;
        z += oz * w;
      }
      const l = Math.hypot(x, y, z);
      if (l > 0) [x, y, z] = [x / l, y / l, z / l];
      else [x, y, z] = [nx, ny, nz || 1];
      const paint = m.mat[t]!;
      let at = seen.find((s) => out.normal[s * 4 + 3] === paint && out.normal[s * 4]! * x + out.normal[s * 4 + 1]! * y + out.normal[s * 4 + 2]! * z > 0.9998);
      if (at === undefined) {
        at = out.vert.length;
        out.vert.push(v);
        out.normal.push(x, y, z, paint);
        seen.push(at);
      }
      out.tri[corner] = at;
    }
  }
  return out;
}

/** Splits long edges where the shade changes along them, so that a corner's shadow doesn't smear across a whole wall. */
function refine(m: Mesh, rays: Rays, floor: number | undefined, usual: number, most = Infinity, fine?: (x: number, y: number, z: number) => number | undefined): Mesh {
  // Vertices keep their numbers from pass to pass, so an edge found even once needs no second look.
  const settled = new Set<number>();
  // Seen from metres away, a slight change of shade is lost; and grating and ribbed sheet are too fine to show any.
  const bare = new Set((["grate", "siding", "roofing"] as const).map((name) => paints.indexOf(name)));
  const known = new Map<string, number>();
  const key = (a: number, b: number) => (a < b ? a * 0x4000000 + b : b * 0x4000000 + a);
  for (let pass = 0; pass < (fine ? 9 : 6); pass++) {
    const { normal } = faces(m);
    const wants = new Map<number, number>();
    const at = (x: number, y: number, z: number, t: number) => {
      const [nx, ny, nz] = [normal[t * 3]!, normal[t * 3 + 1]!, normal[t * 3 + 2]!];
      const k = `${x.toFixed(4)},${y.toFixed(4)},${z.toFixed(4)},${nx.toFixed(1)},${ny.toFixed(1)},${nz.toFixed(1)}`;
      let v = known.get(k);
      if (v === undefined) known.set(k, (v = shade(rays, floor, x, y, z, nx, ny, nz, GLANCE)));
      return v;
    };
    for (let t = 0; t < m.tri.length / 3; t++)
      for (let k = 0; k < (bare.has(m.mat[t]!) ? 0 : 3); k++) {
        const [a, b] = [m.tri[t * 3 + k]!, m.tri[t * 3 + ((k + 1) % 3)]!];
        const e = key(a, b);
        if (settled.has(e) || wants.has(e)) continue;
        const [pa, pb] = [m.pos.slice(a * 3, a * 3 + 3) as [number, number, number], m.pos.slice(b * 3, b * 3 + 3) as [number, number, number]];
        const long = Math.hypot(pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]);
        // Where a model asks for finer shade, no edge stays longer than three grains, so that the shade has corners to lie on.
        const mid = [0, 1, 2].map((i) => (pa[i]! + pb[i]!) / 2) as [number, number, number];
        const close = fine?.(...mid) ?? (long > usual ? (fine?.(...pa) ?? fine?.(...pb)) : undefined);
        const [grain, longest] = close === undefined ? [usual, most] : [Math.min(usual, close), Math.min(most, close * 3)];
        const slight = grain > 0.1 ? 0.13 : 0.07;
        if (long < grain) {
          settled.add(e);
          continue;
        }
        if (long > longest) {
          wants.set(e, -1);
          continue;
        }
        // The ends of an edge sit in corners, so look a little way in from them.
        const third = [0, 1, 2].map((i) => (m.pos[m.tri[t * 3]! * 3 + i]! + m.pos[m.tri[t * 3 + 1]! * 3 + i]! + m.pos[m.tri[t * 3 + 2]! * 3 + i]!) / 3) as [number, number, number];
        const here = at(...pa, t);
        const there = at(...pb, t);
        const between = at(...mid, t);
        const inside = at(...third, t);
        if (Math.abs(between - (here + there) / 2) > slight || (long > grain * 2.8 && Math.abs(inside - (here + there + between) / 3) > slight * 2.3)) wants.set(e, -1);
        else settled.add(e);
      }
    if (!wants.size) return m;
    const out: Mesh = { pos: m.pos, tri: [], mat: [] };
    const middle = (a: number, b: number) => {
      const e = key(a, b);
      let v = wants.get(e);
      if (v === undefined) return -1;
      if (v < 0) {
        v = out.pos.length / 3;
        for (let k = 0; k < 3; k++) out.pos.push((out.pos[a * 3 + k]! + out.pos[b * 3 + k]!) / 2);
        wants.set(e, v);
      }
      return v;
    };
    const far = (a: number, b: number) => Math.hypot(...[0, 1, 2].map((k) => out.pos[a * 3 + k]! - out.pos[b * 3 + k]!));
    for (let t = 0; t < m.tri.length / 3; t++) {
      const c = [m.tri[t * 3]!, m.tri[t * 3 + 1]!, m.tri[t * 3 + 2]!];
      const s = [middle(c[0]!, c[1]!), middle(c[1]!, c[2]!), middle(c[2]!, c[0]!)];
      const put = (...v: number[]) => {
        for (let i = 0; i < v.length; i += 3) {
          out.tri.push(v[i]!, v[i + 1]!, v[i + 2]!);
          out.mat.push(m.mat[t]!);
        }
      };
      const n = s.filter((v) => v >= 0).length;
      if (n === 0) put(c[0]!, c[1]!, c[2]!);
      else if (n === 3) put(c[0]!, s[0]!, s[2]!, s[0]!, c[1]!, s[1]!, s[2]!, s[1]!, c[2]!, s[0]!, s[1]!, s[2]!);
      else {
        // Turn the triangle so that its first side is split, and with two splits so that its last is not.
        let r = 0;
        while (s[r]! < 0 || (n === 2 && s[(r + 2) % 3]! >= 0)) r++;
        const [A, B, C] = [c[r]!, c[(r + 1) % 3]!, c[(r + 2) % 3]!];
        const [p, q] = [s[r]!, s[(r + 1) % 3]!];
        if (n === 1) put(A, p, C, p, B, C);
        else if (far(A, q) < far(p, C)) put(p, B, q, A, p, q, A, q, C);
        else put(p, B, q, A, p, C, p, q, C);
      }
    }
    m = out;
  }
  return m;
}

/** How far in from a corner its light is looked for, in metres. */
const INTO = 0.035;
/** On walls and ceilings the edge of each thin panel would darken half a metre, so their light is taken in front of it. */
const OFF: Partial<Record<Material, number>> = { plaster: 0.12, acoustic: 0.05 };
/** The light on every corner of a room's pieces, and the most of it that is worth telling apart. */
function room(cut: { m: Mesh; s: Smooth }[]): { of: Float32Array[]; most: number } {
  // Glass lets light by.
  const solid = cut.map(({ m }) => ({ ...m, keep: m.mat.map((p) => !nature(paints[p]!).clear) }));
  const meshes = solid.map((m) => ({ pos: m.pos, mat: m.mat.filter((_, t) => m.keep[t]), tri: m.tri.filter((_, k) => m.keep[Math.floor(k / 3)]) }));
  const rays = new Rays(meshes);
  const starts = cut.map(((n) => ({ s }: { s: Smooth }) => (n += s.vert.length) - s.vert.length)(0));
  // A corner is where things meet, and its own dark is only an inch or so deep, but would be drawn over the whole of the
  // triangles it belongs to. So its light is taken a little way in, toward the middle of those triangles.
  const at = Float32Array.from(
    cut.flatMap(({ m, s }) => {
      const sum = new Float64Array(s.vert.length * 4);
      for (let t = 0; t < s.tri.length; t += 3)
        for (let k = 0; k < 3; k++) {
          const c = s.tri[t + k]!;
          for (let j = 0; j < 3; j++) for (let a = 0; a < 3; a++) sum[c * 4 + a]! += m.pos[s.vert[s.tri[t + j]!]! * 3 + a]! / 3;
          sum[c * 4 + 3]!++;
        }
      return s.vert.flatMap((v, c) => {
        const own = [0, 1, 2].map((a) => m.pos[v * 3 + a]!);
        const way = own.map((p, a) => sum[c * 4 + a]! / (sum[c * 4 + 3]! || 1) - p);
        const far = Math.hypot(...way);
        const step = far > 1e-6 ? Math.min(INTO / far, 0.4) : 0;
        return own.map((p, a) => p + way[a]! * step);
      });
    }),
  );
  const facing = Float32Array.from(cut.flatMap(({ s }) => s.vert.flatMap((_, c) => [s.normal[c * 4]!, s.normal[c * 4 + 1]!, s.normal[c * 4 + 2]!])));
  const off = Float32Array.from(
    cut.flatMap(({ m, s }) => {
      const far = new Array<number>(s.vert.length).fill(2e-3);
      s.tri.forEach((c, k) => (far[c] = OFF[paints[m.mat[Math.floor(k / 3)]!]!] ?? 2e-3));
      return far;
    }),
  );
  const corners = Int32Array.from(cut.flatMap(({ s }, i) => s.tri.filter((_, k) => solid[i]!.keep[Math.floor(k / 3)]).map((c) => c + starts[i]!)));
  const mats = meshes.flatMap((m) => m.mat);
  const lamps: number[] = [];
  let t = 0;
  for (const m of meshes)
    m.mat.forEach((p, k) => {
      t++;
      const [a, b, c] = [0, 1, 2].map((j) => m.pos.slice(m.tri[k * 3 + j]! * 3, m.tri[k * 3 + j]! * 3 + 3)) as [number[], number[], number[]];
      if (!nature(paints[p]!).glow) return;
      // Only the lamps' faces that look down.
      const down = (b[2]! - a[2]!) * (c[0]! - a[0]!) - (b[0]! - a[0]!) * (c[2]! - a[2]!);
      if (down < -1e-6) lamps.push(...a, ...b, ...c);
    });
  const all = gather(rays, { at, facing, off, corners, sends: Float32Array.from(mats, (p) => nature(paints[p]!).albedo), glows: Float32Array.from(mats, (p) => nature(paints[p]!).glow) }, Float32Array.from(lamps));
  const sorted = all.slice().sort();
  console.log("light:", lamps.length / 9, "lamp faces;", all.length, "corners; middling", sorted[sorted.length >> 1]!.toFixed(3), "bright", sorted[Math.floor(sorted.length * 0.99)]!.toFixed(3));
  return { most: sorted[Math.floor(sorted.length * 0.998)]!, of: cut.map(({ s }, i) => all.subarray(starts[i]!, starts[i]! + s.vert.length)) };
}

/* ---------- Packing ---------- */

await MeshoptEncoder.ready;
const bytes = (a: ArrayBufferView) => new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
const oct = (x: number, y: number, z: number): [number, number] => {
  const l = Math.abs(x) + Math.abs(y) + Math.abs(z);
  let [u, v] = [x / l, y / l];
  if (z < 0) [u, v] = [(1 - Math.abs(v)) * (Math.sign(u) || 1), (1 - Math.abs(u)) * (Math.sign(v) || 1)];
  return [Math.round(u * 32767), Math.round(v * 32767)];
};

export interface Finished {
  file: Uint8Array;
  triangles: number;
  corners: number;
}
/**
 * Finishes a model. `floor` is the height of the ground that shades its underside, `grain` the finest detail in its shade.
 * With `lit`, the longest edge its light may cross, the model is a room and carries its lamps' light.
 */
export function finish(model: Model, o: { floor?: number; grain?: number; lit?: number; given?: number; flex?: (piece: string, x: number, y: number, z: number) => number } = {}): Finished {
  lift = (o.grain ?? 0) > 0.1 ? 0.014 : 1.5e-3;
  const skins = model.pieces.map((p) => p.skin && woven(p.skin));
  const raw = model.pieces.map((p, i) => skins[i]?.mesh ?? mesh(p.solid!));
  const standing = new Rays(raw.filter((_, i) => !model.pieces[i]!.moves));
  const chunks: Uint8Array[] = [];
  let length = 0;
  const store = (chunk: Uint8Array) => {
    const at = length;
    const padded = new Uint8Array(Math.ceil(chunk.length / 4) * 4);
    padded.set(chunk);
    chunks.push(padded);
    length += padded.length;
    return [at, chunk.length] as [number, number];
  };
  let [triangles, corners] = [0, 0];
  const cut = model.pieces.map((piece, i) => {
    const rays = piece.moves ? new Rays([raw[i]!]) : standing;
    const floor = piece.moves ? undefined : o.floor;
    const m = skins[i]?.mesh ?? refine(raw[i]!, rays, floor, o.grain ?? 0.09, o.lit, model.fine && ((x, y, z) => model.fine!(piece.name, x, y, z)));
    return { rays, floor, m, s: skins[i]?.smooth ?? smooth(m) };
  });
  const light = o.lit === undefined ? undefined : room(cut);
  const pieces: PieceFile[] = model.pieces.map((piece, i) => {
    const { rays, floor, m, s } = cut[i]!;
    const count = s.vert.length;
    // Triangles by paint, then in the order a graphics card likes.
    const order = Array.from({ length: m.mat.length }, (_, t) => t).sort((a, b) => m.mat[a]! - m.mat[b]!);
    const index = new Uint32Array(order.flatMap((t) => [s.tri[t * 3]!, s.tri[t * 3 + 1]!, s.tri[t * 3 + 2]!]));
    const groups: PieceFile["groups"] = [];
    order.forEach((t, k) => {
      const name = paints[m.mat[t]!]!;
      const last = groups[groups.length - 1];
      if (last?.[0] === name) last[2] += 3;
      else groups.push([name, k * 3, 3]);
    });
    const parts = groups.map(([, start, n]) => index.slice(start, start + n));
    const remap = new Uint32Array(count).fill(0xffffffff);
    let next = 0;
    const packed = new Uint32Array(index.length);
    let at = 0;
    for (const part of parts) {
      // No corner is shared between paints, so each paint's triangles are ordered by themselves.
      const own = new Map<number, number>();
      const local = part.map((v) => own.get(v) ?? (own.set(v, own.size), own.size - 1));
      const [move, unique] = MeshoptEncoder.reorderMesh(local, true, false);
      for (const [v, l] of own) remap[v] = next + move[l]!;
      for (const v of local) packed[at++] = next + v;
      next += unique;
    }
    const low = [Infinity, Infinity, Infinity];
    const high = [-Infinity, -Infinity, -Infinity];
    for (const v of s.vert)
      for (let k = 0; k < 3; k++) {
        low[k] = Math.min(low[k]!, m.pos[v * 3 + k]!);
        high[k] = Math.max(high[k]!, m.pos[v * 3 + k]!);
      }
    const span = Math.max(...high.map((h, k) => h - low[k]!)) || 1;
    const place = new Uint16Array(next * 4);
    const turned = new Int16Array(next * 2);
    const wear = new Uint8Array(next * 4);
    for (let c = 0; c < count; c++) {
      const to = remap[c]!;
      if (to === 0xffffffff) continue;
      const v = s.vert[c]! * 3;
      const [x, y, z] = [m.pos[v]!, m.pos[v + 1]!, m.pos[v + 2]!];
      const [nx, ny, nz] = [s.normal[c * 4]!, s.normal[c * 4 + 1]!, s.normal[c * 4 + 2]!];
      for (let k = 0; k < 3; k++) place[to * 4 + k] = Math.round(((m.pos[v + k]! - low[k]!) / span) * 65535);
      turned.set(oct(nx, ny, nz), to * 2);
      const dark = shade(rays, floor, x, y, z, nx, ny, nz);
      const open = 1 - dark;
      const step = (a: number, b: number, t: number) => {
        const k = Math.max(0, Math.min(1, (t - a) / (b - a)));
        return k * k * (3 - 2 * k);
      };
      const dust = piece.moves ? 0 : model.wear * (step(0.35, 0.95, ny) * (0.35 + 0.65 * open) + 0.05);
      const mud = piece.moves || o.floor === undefined ? 0 : Math.max(0, model.wear * 1.6 - 0.6) * step(1.1, 0.1, y - o.floor);
      const flex = light ? Math.sqrt(light.of[i]![c]! / light.most) : o.given ? open : (o.flex?.(piece.name, x, y, z) ?? 0);
      wear.set([mud, dust, dark, flex].map((w) => Math.round(Math.max(0, Math.min(1, w)) * 255)), to * 4);
    }
    triangles += packed.length / 3;
    corners += next;
    return {
      name: piece.name,
      low: low as [number, number, number],
      span,
      vertices: next,
      indices: packed.length,
      groups,
      place: store(MeshoptEncoder.encodeVertexBuffer(bytes(place), next, 8)),
      turned: store(MeshoptEncoder.encodeVertexBuffer(bytes(turned), next, 4)),
      wear: store(MeshoptEncoder.encodeVertexBuffer(bytes(wear), next, 4)),
      index: store(MeshoptEncoder.encodeIndexBuffer(bytes(packed), packed.length, 4)),
    };
  });
  const head = new TextEncoder().encode(JSON.stringify({ name: model.name, marks: model.marks, pieces, lit: light?.most ?? o.given } satisfies ModelFile));
  const lead = Math.ceil((4 + head.length) / 4) * 4;
  const file = new Uint8Array(lead + length);
  new DataView(file.buffer).setUint32(0, head.length, true);
  file.fill(32, 4, lead);
  file.set(head, 4);
  let at = lead;
  for (const c of chunks) {
    file.set(c, at);
    at += c.length;
  }
  return { file, triangles, corners };
}

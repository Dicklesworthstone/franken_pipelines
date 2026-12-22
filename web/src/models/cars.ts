/**
 * Parked cars: a saloon, a small sport utility, a pickup and an estate, at their real sizes. A body is one surface, lofted
 * through cross-sections along its length and closed by a rounded nose and tail; windows, shut lines, wheel arches and
 * lamps are then cut out of that surface along exact curves, so a highlight runs unbroken from panel to panel.
 *
 * The builder began in franken_deathcare's vehicle kit. Metres, y up, the car faces +z, origin on the ground at the middle
 * of its wheelbase, its left side toward +x.
 */
import * as THREE from "three";
import type { Material } from "../scene/material";
import { Model, type Skin } from "./shop";

type V3 = [x: number, y: number, z: number];
type P2 = [number, number];
const TAU = Math.PI * 2;
/** The bodywork is white here: each car on the page is tinted its own colour. */
const PAINT: Material = "bodywork";
const m = { trim: "black", rubber: "rubber", chrome: "chrome", alloy: "aluminium", steel: "iron", plate: "white", glass: "glass", lens: "pane", lamp: "polished", strip: "white", tail: "tailLens", amber: "amber" } as const satisfies Record<string, Material>;

/* ---------- Shapes ---------- */

const flat = (g: THREE.BufferGeometry) => (g.index ? g.toNonIndexed() : g);
/** Smooths shading across edges gentler than `angle` and keeps the rest sharp. */
function shaded(g: THREE.BufferGeometry, angle = 0.6) {
  const out = flat(g);
  const p = out.getAttribute("position").array as Float32Array;
  const faces = p.length / 9;
  const normals = new Float32Array(p.length);
  const face = new Float32Array(faces * 3);
  const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  const at = new Map<string, number[]>();
  const key = (i: number) => [0, 1, 2].map((k) => Math.round(p[i + k]! * 2e4)).join();
  for (let f = 0; f < faces; f++) {
    a.fromArray(p, f * 9);
    b.fromArray(p, f * 9 + 3).sub(a);
    c.fromArray(p, f * 9 + 6).sub(a);
    // The length is twice the area, which is the weight wanted below.
    b.cross(c).toArray(face, f * 3);
    for (let k = 0; k < 3; k++) {
      const s = key(f * 9 + k * 3);
      const list = at.get(s);
      if (list) list.push(f);
      else at.set(s, [f]);
    }
  }
  const limit = Math.cos(angle);
  for (let f = 0; f < faces; f++) {
    a.fromArray(face, f * 3);
    const la = a.length() || 1;
    for (let k = 0; k < 3; k++) {
      c.set(0, 0, 0);
      for (const other of at.get(key(f * 9 + k * 3))!) {
        b.fromArray(face, other * 3);
        if (b.dot(a) >= limit * la * b.length()) c.add(b);
      }
      if (c.lengthSq() < 1e-24) c.copy(a);
      c.normalize().toArray(normals, f * 9 + k * 3);
    }
  }
  out.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
  return out;
}
/** A box with broken edges, centred. */
function box(w: number, h: number, d: number, edge = Math.min(w, h, d) * 0.06) {
  const e = Math.min(edge, w / 2.01, h / 2.01, d / 2.01);
  if (e <= 0) return flat(new THREE.BoxGeometry(w, h, d));
  const s = new THREE.Shape();
  const [x, y] = [w / 2, h / 2];
  s.moveTo(-x + e, -y).lineTo(x - e, -y).lineTo(x, -y + e).lineTo(x, y - e).lineTo(x - e, y).lineTo(-x + e, y).lineTo(-x, y - e).lineTo(-x, -y + e).closePath();
  const g = new THREE.ExtrudeGeometry(s, { depth: d - 2 * e, bevelSize: e, bevelThickness: e, bevelOffset: -e, bevelSegments: 1, steps: 1 });
  return shaded(g.translate(0, 0, -(d - 2 * e) / 2), 0.5);
}
/** A profile of `[radius, height]` points turned about y. */
const turned = (profile: P2[], segments: number) => shaded(new THREE.LatheGeometry(profile.map(([r, y]) => new THREE.Vector2(Math.max(r, 0), y)), segments), 0.62);

/** Collects parts, by what they are made of. */
class Assembly {
  readonly skins = new Map<Material, { at: number[]; facing: number[] }>();
  add(material: Material, g: THREE.BufferGeometry, at: V3 = [0, 0, 0], turn: V3 = [0, 0, 0]) {
    const part = flat(g).clone().applyMatrix4(new THREE.Matrix4().makeRotationFromEuler(new THREE.Euler(...turn)).setPosition(...at));
    let skin = this.skins.get(material);
    if (!skin) this.skins.set(material, (skin = { at: [], facing: [] }));
    for (const v of part.getAttribute("position").array) skin.at.push(v);
    for (const v of part.getAttribute("normal").array) skin.facing.push(v);
  }
}

const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const ease = (t: number) => {
  const c = clamp(t, 0, 1);
  return c * c * (3 - 2 * c);
};
/** A smooth curve through [at, value] pairs that never overshoots them (Fritsch and Carlson). */
function curve(list: P2[]) {
  const n = list.length;
  const slope = list.slice(1).map((p, i) => (p[1] - list[i]![1]) / (p[0] - list[i]![0]));
  const m = list.map((_, i) => (i === 0 ? slope[0]! : i === n - 1 ? slope[n - 2]! : slope[i - 1]! * slope[i]! <= 0 ? 0 : (2 * slope[i - 1]! * slope[i]!) / (slope[i - 1]! + slope[i]!)));
  return (x: number) => {
    if (x <= list[0]![0]) return list[0]![1];
    if (x >= list[n - 1]![0]) return list[n - 1]![1];
    let i = 0;
    while (x > list[i + 1]![0]) i++;
    const [x0, y0] = list[i]!;
    const [x1, y1] = list[i + 1]!;
    const h = x1 - x0;
    const t = (x - x0) / h;
    return y0 * (1 + 2 * t) * (1 - t) ** 2 + m[i]! * h * t * (1 - t) ** 2 + y1 * t * t * (3 - 2 * t) + m[i + 1]! * h * t * t * (t - 1);
  };
}
/** Signed distance to a polygon: negative inside. */
function inside(poly: P2[], a: number, b: number) {
  let d = Infinity;
  let odd = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [ax, ay] = poly[j]!;
    const [bx, by] = poly[i]!;
    const [ex, ey] = [bx - ax, by - ay];
    const t = clamp(((a - ax) * ex + (b - ay) * ey) / (ex * ex + ey * ey || 1), 0, 1);
    d = Math.min(d, Math.hypot(a - ax - ex * t, b - ay - ey * t));
    if (ay > b !== by > b && a < ax + ((b - ay) / (by - ay)) * ex) odd = !odd;
  }
  return odd ? -d : d;
}
/** A round bar through the points, with only as many rings along it as its bends need. */
function tube(points: V3[], r: number, sides = 8, closed = false, tension = 0.5, per = 2) {
  const list = points.map((p) => new THREE.Vector3(...p));
  const path = list.length === 2 ? new THREE.LineCurve3(list[0]!, list[1]!) : new THREE.CatmullRomCurve3(list, closed, "catmullrom", tension);
  const g = new THREE.TubeGeometry(path, list.length === 2 ? 1 : (list.length - 1) * per, r, sides, closed);
  return flat(g.toNonIndexed());
}
/** A rounded pod: a ball squared off toward a box. */
function pod(w: number, h: number, d: number, rings: number) {
  const g = new THREE.SphereGeometry(1, rings * 2, rings);
  const p = g.getAttribute("position") as THREE.BufferAttribute;
  const square = (v: number) => Math.sign(v) * Math.abs(v) ** 0.55;
  for (let i = 0; i < p.count; i++) p.setXYZ(i, (square(p.getX(i)) * w) / 2, (square(p.getY(i)) * h) / 2, (square(p.getZ(i)) * d) / 2);
  g.computeVertexNormals();
  const flat = g.toNonIndexed();
  g.dispose();
  return shaded(flat, 1.2);
}
interface Spec {
  wheelbase: number;
  track: [front: number, rear: number];
  tyre: { radius: number; width: number; rim: number };
  /** Where the cross-sections stop; the nose and tail bulge on from there. */
  ends: [rear: number, front: number];
  /** How far the nose and tail stand out, by height. */
  nose: P2[];
  tail: P2[];
  /** By position along the length: roof line, lower edge, window sill, top of the side glass, half width. */
  top: P2[];
  sill: P2[];
  belt: P2[];
  cant: P2[];
  half: P2[];
  /** Side windows as outlines in [z, y]; `dark` ones are privacy glass. */
  windows: { at: P2[]; dark?: boolean }[];
  /** Screens seen from above, as outlines in [x, z]. */
  screens: { at: P2[]; dark?: boolean }[];
  /** Door shut lines on the sides, [z, y]. */
  doors: P2[][];
  handles: P2[];
  /** Bonnet or boot lids seen from above, [x, z]. */
  lids: P2[][];
  /** Front features in [x, y] for the left side; the right is its mirror. */
  head: P2[];
  grille: P2[];
  /** Rear features in [x, y] for the left side. */
  tailLamp: P2[];
  rearGlass?: P2[];
  /** Painted black below this height. */
  apron: number;
  mirror: [z: number, y: number];
  fuel?: P2;
}
interface Detail {
  /** Spacing of the cross-sections along the length. */
  step: number;
  /** Points along each of the seven spans of the half section. */
  spans: number[];
  /** Divisions across the nose and tail, per side. */
  across: number;
}
const medium: Detail = { step: 0.095, spans: [2, 3, 2, 2, 4, 3, 5], across: 8 };
const parked: Detail = { step: 0.22, spans: [1, 2, 1, 2, 3, 2, 2], across: 4 };
function shapeOf(s: Spec) {
  const [top, sill, belt, cant, half] = [s.top, s.sill, s.belt, s.cant, s.half].map(curve) as [ReturnType<typeof curve>, ReturnType<typeof curve>, ReturnType<typeof curve>, ReturnType<typeof curve>, ReturnType<typeof curve>];
  const arches = [s.wheelbase / 2, -s.wheelbase / 2];
  const arch = s.tyre.radius + 0.072;
  /** The eight points that fix a half section, from the lower edge to the middle of the roof. */
  const keys = (z: number): P2[] => {
    const t = top(z);
    const w = half(z);
    const low = sill(z);
    const b = Math.min(belt(z), t - 0.075);
    const c = clamp(cant(z), b + 0.022, t - 0.032);
    const shoulder = b - 0.13;
    // How far this section has a glasshouse, as against a bonnet.
    const f = ease((c - b - 0.04) / 0.34);
    const x5 = lerp(w * 0.8, w - 0.045 - (c - b) * 0.23, f);
    const x6 = lerp(w * 0.55, x5 - 0.1, f);
    const y6 = clamp(lerp(t - 0.013, c + 0.062, f), c + 0.008, t - 0.006);
    return [[w - 0.105, low], [w - 0.026, low + 0.1], [w, lerp(low, shoulder, 0.56)], [w - 0.008, shoulder], [w - 0.036, b], [x5, c], [x6, y6], [0, t]];
  };
  const flare = (x: number, y: number, z: number) => {
    let out = 0;
    for (const a of arches) out = Math.max(out, Math.exp(-(((Math.hypot(z - a, y - s.tyre.radius) - arch - 0.028) / 0.045) ** 2)));
    return x + 0.012 * out * ease((x - 0.6) / 0.2);
  };
  /** The half section at z: points from the lower edge up and over to the middle. */
  const section = (z: number, spans: number[]): P2[] => {
    const k = keys(z);
    const out: P2[] = [];
    const tangent = (i: number): P2 => {
      const a = k[Math.max(0, i - 1)]!;
      const b = k[Math.min(k.length - 1, i + 1)]!;
      // The roof arrives level at the middle.
      if (i === k.length - 1) return [(b[0] - a[0]) * 1.1, 0];
      return [(b[0] - a[0]) / 2, (b[1] - a[1]) / 2];
    };
    for (let i = 0; i + 1 < k.length; i++) {
      const [p, q] = [k[i]!, k[i + 1]!];
      const chord = Math.hypot(q[0] - p[0], q[1] - p[1]);
      const unit = (v: P2): P2 => {
        const l = Math.hypot(...v) || 1;
        const keep = Math.min(l, chord * 1.1);
        return [(v[0] / l) * keep, (v[1] / l) * keep];
      };
      const [m, n] = [unit(tangent(i)), unit(tangent(i + 1))];
      const count = spans[i]!;
      for (let j = i ? 1 : 0; j <= count; j++) {
        const u = j / count;
        const [h0, h1, h2, h3] = [2 * u ** 3 - 3 * u * u + 1, u ** 3 - 2 * u * u + u, -2 * u ** 3 + 3 * u * u, u ** 3 - u * u];
        const y = h0 * p[1] + h1 * m[1] + h2 * q[1] + h3 * n[1];
        const x = h0 * p[0] + h1 * m[0] + h2 * q[0] + h3 * n[0];
        out.push([flare(Math.max(0, x), y, z), y]);
      }
    }
    return out;
  };
  const full = [6, 8, 8, 6, 10, 8, 14];
  /** Half width of the body at a height. */
  const sideAt = (z: number, y: number) => {
    const list = section(z, full);
    for (let i = 1; i < list.length; i++) if (list[i]![1] >= y) return lerp(list[i - 1]![0], list[i]![0], clamp((y - list[i - 1]![1]) / (list[i]![1] - list[i - 1]![1] || 1), 0, 1));
    return list.at(-1)![0];
  };
  /** Height of the upper surface at a distance from the middle. */
  const roofAt = (x: number, z: number) => {
    const list = section(z, full).reverse();
    for (let i = 1; i < list.length; i++) if (list[i]![0] >= Math.abs(x)) return lerp(list[i - 1]![1], list[i]![1], clamp((Math.abs(x) - list[i - 1]![0]) / (list[i]![0] - list[i - 1]![0] || 1), 0, 1));
    return list.at(-1)![1];
  };
  const bulge = { front: curve(s.nose), back: curve(s.tail) };
  /** How far along z the nose (or tail) reaches at a point of its face. */
  const faceAt = (front: boolean, x: number, y: number) => {
    let z = s.ends[front ? 1 : 0];
    const w = sideAt(z, y) || 0.01;
    // Wider than the last section: the point is round the corner, on the side of the body.
    if (Math.abs(x) >= w * 0.985) {
      let [near, far] = [z, front ? z - 0.7 : z + 0.7];
      for (let i = 0; i < 14; i++) {
        const mid = (near + far) / 2;
        if (sideAt(mid, y) * 0.985 > Math.abs(x)) far = mid;
        else near = mid;
      }
      return far;
    }
    const out = (front ? bulge.front : bulge.back)(y) * Math.sqrt(Math.max(0, 1 - Math.min(1, Math.abs(x) / w) ** 3));
    return front ? z + out : z - out;
  };
  /** A point of the nose (or tail), either side of the middle, and which way the surface faces there. */
  const onFace = (front: boolean, x: number, y: number): { at: V3; out: V3 } => {
    const d = 0.012;
    const w = Math.abs(x);
    const z = faceAt(front, w, y);
    const way = front ? 1 : -1;
    const n = [(-way * (faceAt(front, w + d, y) - faceAt(front, w - d, y))) / (2 * d), (-way * (faceAt(front, w, y + d) - faceAt(front, w, y - d))) / (2 * d), way] as const;
    const l = Math.hypot(...n);
    return { at: [x, y, z], out: [(Math.sign(x) * n[0]) / l, n[1] / l, n[2] / l] };
  };
  return { section, sideAt, roofAt, faceAt, onFace, bulge, top, arches, arch };
}
type Shape = ReturnType<typeof shapeOf>;
interface Corner {
  p: V3;
  n: V3;
}
type Tri = [Corner, Corner, Corner];
type Field = (c: Corner) => number;
function skin(s: Spec, shape: Shape, d: Detail): Tri[] {
  const [rear, front] = s.ends;
  const count = Math.ceil((front - rear) / d.step);
  // Sections crowd toward both ends, where the body turns fastest.
  const zs = Array.from({ length: count + 1 }, (_, i) => {
    const t = i / count;
    return lerp(rear, front, lerp(t, ease(t), 0.35));
  });
  const rows = zs.map((z) => shape.section(z, d.spans));
  const out: number[] = [];
  const tri = (a: V3, b: V3, c: V3) => {
    const [ux, uy, uz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const [vx, vy, vz] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    if (Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx) > 2e-8) out.push(...a, ...b, ...c);
  };
  const quad = (a: V3, b: V3, c: V3, e: V3, side: number) => {
    const m = (p: V3): V3 => [p[0] * side, p[1], p[2]];
    if (side > 0) (tri(a, b, c), tri(a, c, e));
    else (tri(m(a), m(c), m(b)), tri(m(a), m(e), m(c)));
  };
  const n = rows[0]!.length;
  for (const side of [1, -1]) {
    for (let i = 0; i + 1 < rows.length; i++) {
      const at = (k: number, j: number): V3 => [rows[k]![j]![0], rows[k]![j]![1], zs[k]!];
      for (let j = 0; j + 1 < n; j++) quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), side);
    }
    for (const end of [1, -1]) {
      const section = end > 0 ? rows.at(-1)! : rows[0]!;
      const z = end > 0 ? front : rear;
      const out = end > 0 ? shape.bulge.front : shape.bulge.back;
      const at = (i: number, j: number): V3 => {
        const [x, y] = section[j]!;
        const q = ((i / d.across) * Math.PI) / 2;
        return [x * Math.cos(q) ** (2 / 3), y, z + end * out(y) * Math.sin(q)];
      };
      for (let i = 0; i < d.across; i++)
        for (let j = 0; j + 1 < n; j++) {
          if (end > 0) quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), side);
          else quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1), side);
        }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(out), 3));
  const smooth = shaded(g, 1.25);
  const p = smooth.getAttribute("position").array as Float32Array;
  const nn = smooth.getAttribute("normal").array as Float32Array;
  const corner = (i: number): Corner => ({ p: [p[i]!, p[i + 1]!, p[i + 2]!], n: [nn[i]!, nn[i + 1]!, nn[i + 2]!] });
  return Array.from({ length: p.length / 9 }, (_, i) => [corner(i * 9), corner(i * 9 + 3), corner(i * 9 + 6)] as Tri);
}
/** Splits triangles where `f` changes sign. The rim is the line between the two sides. */
function cut(tris: Tri[], f: Field): { in: Tri[]; out: Tri[]; rim: [Corner, Corner][] } {
  const inner: Tri[] = [];
  const outer: Tri[] = [];
  const rim: [Corner, Corner][] = [];
  const between = (a: Corner, b: Corner, t: number): Corner => ({ p: [0, 1, 2].map((i) => lerp(a.p[i]!, b.p[i]!, t)) as V3, n: [0, 1, 2].map((i) => lerp(a.n[i]!, b.n[i]!, t)) as V3 });
  for (const tri of tris) {
    const v = tri.map(f);
    const below = v.map((x) => x < 0);
    if (below.every(Boolean)) inner.push(tri);
    else if (!below.some(Boolean)) outer.push(tri);
    else {
      // Turn the triangle so that the corner on its own comes first.
      const lone = below.filter(Boolean).length === 1 ? below.indexOf(true) : below.indexOf(false);
      const [a, b, c] = [tri[lone]!, tri[(lone + 1) % 3]!, tri[(lone + 2) % 3]!];
      const [va, vb, vc] = [v[lone]!, v[(lone + 1) % 3]!, v[(lone + 2) % 3]!];
      const ab = between(a, b, va / (va - vb));
      const ac = between(a, c, va / (va - vc));
      const [mine, theirs] = below[lone] ? [inner, outer] : [outer, inner];
      mine.push([a, ab, ac]);
      theirs.push([ab, b, c], [ab, c, ac]);
      rim.push([ab, ac]);
    }
  }
  return { in: inner, out: outer, rim };
}
/** Halves the triangles along a curve until none is longer than `size`, so that the cut follows it. */
function refine(tris: Tri[], f: Field, size: number): Tri[] {
  const out: Tri[] = [];
  const long = (a: Corner, b: Corner) => Math.hypot(a.p[0] - b.p[0], a.p[1] - b.p[1], a.p[2] - b.p[2]);
  const todo = [...tris];
  while (todo.length) {
    const t = todo.pop()!;
    const edges = [long(t[0], t[1]), long(t[1], t[2]), long(t[2], t[0])];
    const i = edges.indexOf(Math.max(...edges));
    const centre: Corner = { p: [0, 1, 2].map((k) => (t[0].p[k]! + t[1].p[k]! + t[2].p[k]!) / 3) as V3, n: [0, 1, 2].map((k) => (t[0].n[k]! + t[1].n[k]! + t[2].n[k]!) / 3) as V3 };
    if (edges[i]! <= size || Math.abs(f(centre)) > edges[i]! * 0.6) {
      out.push(t);
      continue;
    }
    const [a, b, c] = [t[i]!, t[(i + 1) % 3]!, t[(i + 2) % 3]!];
    const mid: Corner = { p: [0, 1, 2].map((k) => (a.p[k]! + b.p[k]!) / 2) as V3, n: [0, 1, 2].map((k) => (a.n[k]! + b.n[k]!) / 2) as V3 };
    todo.push([a, mid, c], [mid, b, c]);
  }
  return out;
}
/** The wall of a recess: a band from its rim inward by `depth`, seen from either side. */
function walls(rim: [Corner, Corner][], depth: number) {
  const sunk = (c: Corner): Corner => ({ p: [0, 1, 2].map((i) => c.p[i]! - c.n[i]! * depth) as V3, n: c.n });
  return rim.flatMap(([a, b]): Tri[] => {
    const [c, d] = [sunk(b), sunk(a)];
    return [[a, b, c], [a, c, d], [a, c, b], [a, d, c]];
  });
}
/** Geometry from cut triangles, moved `off` along the normals. */
function geometry(tris: Tri[], off = 0) {
  const p = new Float32Array(tris.length * 9);
  const n = new Float32Array(tris.length * 9);
  let used = 0;
  const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  for (const tri of tris) {
    a.fromArray(tri[0].p);
    b.fromArray(tri[1].p).sub(a);
    c.fromArray(tri[2].p).sub(a);
    // A cut through a corner leaves slivers with no area.
    if (!(b.cross(c).lengthSq() > 4e-16)) continue;
    for (const k of tri) {
      const l = Math.hypot(...k.n) || 1;
      for (let i = 0; i < 3; i++) {
        n[used + i] = k.n[i]! / l;
        p[used + i] = k.p[i]! + (k.n[i]! / l) * off;
      }
      used += 3;
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(p.slice(0, used), 3));
  g.setAttribute("normal", new THREE.BufferAttribute(n.slice(0, used), 3));
  return flat(g);
}
/** Parts of one wheel about the y axis, the outer face toward +y. */
function wheelParts(tyre: Spec["tyre"], near: boolean) {
  const half = tyre.width / 2;
  const { radius, rim } = tyre;
  const around = near ? 36 : 16;
  const h = radius - rim;
  // Bead, rim protector, the sidewall's bulge and the shoulder.
  const side: P2[] = near
    ? [[rim, half * 0.8], [rim + 0.012, half * 0.91], [rim + 0.022, half * 0.99], [rim + 0.03, half * 0.9], [rim + h * 0.34, half * 0.97], [rim + h * 0.55, half], [rim + h * 0.76, half * 0.97], [radius - 0.012, half * 0.9], [radius - 0.003, half * 0.8]]
    : [[rim, half * 0.8], [rim + h * 0.55, half], [radius, half * 0.82]];
  const profile: P2[] = [...side.map(([r, y]) => [r, -y] as P2), [radius, -half * 0.66], [radius, half * 0.66], ...side.map(([r, y]) => [r, y] as P2).reverse()];
  const rubber = [turned(profile, around)];
  // The rim: flanges, well, and the dark inside of the barrel.
  const barrel: P2[] = [[rim - 0.02, -half * 0.8], [rim + 0.008, -half * 0.82], [rim + 0.008, -half * 0.7], [rim - 0.022, -half * 0.55], [rim - 0.022, half * 0.55], [rim - 0.012, half * 0.68], [rim + 0.008, half * 0.82], [rim - 0.014, half * 0.84], [rim - 0.028, half * 0.62]];
  const alloy = [turned(barrel.reverse(), around)];
  const face = half * 0.66;
  // Spokes, each running out from the hub and dishing outward to the rim.
  const spoke = (turn: number, lean: number, wide: number) => {
    const out: number[] = [];
    const stations = near ? 4 : 1;
    const ring = (t: number): V3[] => {
      const r = lerp(0.058, rim - 0.02, t);
      const y = lerp(face - 0.02, face + 0.004, ease(t * 1.3));
      const w = lerp(wide * 1.3, wide, t);
      const z = lean * t * r;
      return [[r, y - 0.022, z - w / 2], [r, y - 0.004, z - w / 2], [r, y + 0.004, z - w * 0.25], [r, y + 0.004, z + w * 0.25], [r, y - 0.004, z + w / 2], [r, y - 0.022, z + w / 2]];
    };
    for (let i = 0; i < stations; i++) {
      const [a, b] = [ring(i / stations), ring((i + 1) / stations)];
      for (let k = 0; k + 1 < a.length; k++) out.push(...a[k]!, ...a[k + 1]!, ...b[k + 1]!, ...a[k]!, ...b[k + 1]!, ...b[k]!);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(out), 3));
    return shaded(g, 0.7).rotateY(turn);
  };
  for (let i = 0; i < 5; i++) {
    const q = (i / 5) * TAU;
    // Five pairs close by; one broad spoke for each pair from across a street.
    if (near) alloy.push(spoke(q - 0.17, -0.07, 0.022), spoke(q + 0.17, 0.07, 0.022));
    else alloy.push(spoke(q, 0, 0.05));
  }
  const cap: P2[] = [[0, face + 0.008], [0.03, face + 0.006], [0.036, face - 0.004], [0.074, face - 0.006], [0.082, face - 0.028], [0, face - 0.028]];
  alloy.push(turned(cap.reverse(), near ? 24 : 10));
  const steel: THREE.BufferGeometry[] = [];
  if (near) {
    for (let i = 0; i < 5; i++) {
      const q = ((i + 0.5) / 5) * TAU;
      const nut: P2[] = [[0, face + 0.012], [0.007, face + 0.012], [0.0105, face + 0.006], [0.0105, face - 0.006], [0, face - 0.006]];
      steel.push(turned(nut.reverse(), 6).translate(0.054 * Math.cos(q), 0, 0.054 * Math.sin(q)));
    }
    // The brake disc with its hat, behind the spokes.
    steel.push(turned([[0, -0.045], [0.07, -0.045], [0.074, -0.02], [0.152, -0.02], [0.152, -0.008], [0.08, -0.008], [0.07, face - 0.03], [0, face - 0.03]], 32));
  }
  return { rubber, alloy, steel };
}

/* ---------- Dressing the body ---------- */

/** Where the glass is: side windows, screens and the back light. */
function glazing(s: Spec): Field[] {
  const onSide = (at: P2[]): Field => (c) => Math.max(inside(at, c.p[2], c.p[1]), (0.42 - Math.abs(c.n[0])) * 0.3);
  const onTop = (at: P2[]): Field => (c) => Math.max(inside(at, c.p[0], c.p[2]), (0.25 - c.n[1]) * 0.3, 1 - c.p[1]);
  const onBack = (at: P2[]): Field => (c) => Math.max(inside(at, Math.abs(c.p[0]), c.p[1]), c.p[2] - (s.ends[0] + 0.16));
  return [...s.windows.map((w) => onSide(w.at)), ...s.screens.map((w) => onTop(w.at)), ...(s.rearGlass ? [onBack(s.rearGlass)] : [])];
}
/** A car a hundred metres off and more, where it covers a few dozen pixels: its true outline, painted and glazed, on four tyres. */
function small(s: Spec): Assembly {
  const body = new Assembly();
  let rest = skin(s, shapeOf(s), { step: 0.42, spans: [1, 1, 1, 1, 1, 1, 1], across: 2 });
  const take = (material: Material, f: Field) => {
    const r = cut(rest, f);
    rest = r.out;
    if (r.in.length) body.add(material, geometry(r.in));
  };
  for (const field of glazing(s)) take(m.glass, field);
  for (const [z, front] of [[s.wheelbase / 2, true], [-s.wheelbase / 2, false]] as const) {
    take(m.trim, (c) => Math.max(Math.hypot(c.p[2] - z, c.p[1] - s.tyre.radius) - s.tyre.radius - 0.06, 0.5 - Math.abs(c.p[0])));
    const half = s.track[front ? 0 : 1] / 2;
    const tyre: P2[] = [[0, 0.1], [s.tyre.rim, 0.1], [s.tyre.radius, 0.08], [s.tyre.radius, -0.1]];
    for (const side of [1, -1]) body.add(m.rubber, turned([...tyre].reverse(), 10), [side * half, s.tyre.radius, z], [0, 0, (-side * Math.PI) / 2]);
  }
  take(m.trim, (c) => c.p[1] - s.apron);
  take(m.tail, (c) => Math.max(inside(s.tailLamp, Math.abs(c.p[0]), c.p[1]), c.p[2] - (s.ends[0] + 0.19)));
  body.add(PAINT, geometry(rest));
  return body;
}
/** Everything but the wheels. A car seen `near` has all its parts; one across a street has fewer and coarser ones. */
function dress(s: Spec, near: boolean): Assembly {
  const shape = shapeOf(s);
  const body = new Assembly();
  /** The longest edge left where lamps, glass and arches are cut out of the body. */
  const sharp = near ? 0.06 : 0.17;
  const put = (material: Material, tris: Tri[], off = 0) => {
    if (tris.length) body.add(material, geometry(tris, off));
  };
  let rest = skin(s, shape, near ? medium : parked);
  const open = (f: Field) => {
    const r = cut(rest, f);
    rest = r.out;
    return r;
  };
  const take = (f: Field) => open(f).in;
  const [rearEnd, frontEnd] = s.ends;

  // Wheel arches are holes in the sides.
  for (const a of shape.arches) {
    const field: Field = (c) => Math.max(Math.hypot(c.p[2] - a, c.p[1] - s.tyre.radius) - shape.arch, 0.55 - Math.abs(c.p[0]));
    rest = refine(rest, field, near ? 0.09 : 0.3);
    take(field);
  }

  // Windows: glass set in a little, with a black surround.
  for (const field of glazing(s)) {
    // Cut finely enough to have clean edges, then ringed with its black seal.
    rest = refine(rest, field, sharp * 1.1);
    put(m.glass, take(field), -0.004);
    if (near) put(m.trim, take((c) => field(c) - 0.014), 0.0012);
  }

  // Shut lines: a dark gap either side of each outline.
  const gapLine = (f: (c: Corner) => number, wide = 0.0023) => {
    const near = cut(rest, (c) => f(c) - wide);
    const within = cut(near.in, (c) => f(c) + wide);
    rest = [...near.out, ...within.in];
    put(m.rubber, within.out, -0.0015);
  };
  for (const d of s.doors) gapLine((c) => (Math.abs(c.n[0]) > 0.15 ? inside(d, c.p[2], c.p[1]) : 1));
  for (const l of s.lids) gapLine((c) => (c.n[1] > 0.3 && c.p[1] > 0.7 ? inside(l, c.p[0], c.p[2]) : 1));
  if (s.fuel) gapLine((c) => (c.p[0] > 0.6 ? Math.hypot(c.p[2] - s.fuel![0], c.p[1] - s.fuel![1]) - 0.082 : 1));

  // Head lamps: a hole in the skin, a bowl behind, the lens over it.
  const headField: Field = (c) => Math.max(inside(s.head, Math.abs(c.p[0]), c.p[1]), frontEnd - 0.22 - c.p[2]);
  rest = refine(rest, headField, sharp);
  const { in: lens, rim: lensRim } = open(headField);
  put(m.trim, take((c) => headField(c) - 0.012), 0.0015);
  put(m.trim, lens, near ? -0.035 : -0.006);
  if (near) put(m.trim, walls(lensRim, 0.035));
  if (near) put(m.lens, lens, 0.002);
  const xs = s.head.map((p) => p[0]);
  const ys = s.head.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  for (const side of [1, -1]) {
    for (const [u, r] of [[0.3, 0.036], [0.62, 0.028]] as const) {
      const x = lerp(x0, x1, u);
      const y = lerp(y0, y1, 0.46 + u * 0.16);
      const z = shape.faceAt(true, x, y) - 0.022;
      const bowl = turned([[0, -0.012], [r * 0.6, -0.008], [r, 0.012], [r * 1.15, 0.014]], near ? 16 : 8).rotateX(Math.PI / 2);
      if (near) {
        body.add(m.chrome, bowl.translate(side * x, y, z));
        body.add(m.chrome, flat(new THREE.TorusGeometry(r * 1.18, 0.004, 6, 20).toNonIndexed()), [side * x, y, z + 0.015]);
      }
      body.add(m.lamp, turned([[0, -0.006], [r * 0.45, -0.002], [r * 0.36, 0.008], [0, 0.012]], 10).rotateX(Math.PI / 2), [side * x, y, z + 0.004]);
    }
    // The daytime strip along the lamp's lower edge, and the indicator at its outer end. Both lie
    // on the lens, inside its outline, as far round the corner as the lamp goes.
    const middle: P2 = [(x0 + x1) / 2, (y0 + y1) / 2];
    const onLens = ([x, y]: P2, off: number): V3 => {
      const [dx, dy] = [middle[0] - x, middle[1] - y];
      const l = Math.hypot(dx, dy) || 1;
      const q: P2 = [x + (dx / l) * 0.026, y + (dy / l) * 0.026];
      while (shape.faceAt(true, q[0], q[1]) < frontEnd - 0.2 && q[0] > x0) q[0] -= 0.01;
      const { at, out } = shape.onFace(true, side * q[0], q[1]);
      return [0, 1, 2].map((i) => at[i]! + out[i]! * off) as V3;
    };
    const strip = s.head.slice(0, 4).flatMap((p, i, low) => (!i ? [1] : near ? [0.25, 0.5, 0.75, 1] : [0.5, 1]).map((k) => {
      const from = low[Math.max(0, i - 1)]!;
      return onLens([lerp(from[0], p[0], k), lerp(from[1], p[1], k)], 0.003);
    }));
    body.add(m.strip, tube(strip, 0.006, near ? 5 : 3, false, 0.5, 1));
    const at = [0.66, 0.74, 0.82].map((u) => onLens([lerp(x0, x1, u), y1 - 0.02 - (1 - u) * 0.03], 0.003));
    body.add(m.amber, tube(at, 0.008, 6));
  }

  // Grille: a recess with bars across it.
  const grilleField: Field = (c) => Math.max(inside(s.grille, Math.abs(c.p[0]), c.p[1]), frontEnd - 0.1 - c.p[2]);
  rest = refine(rest, grilleField, sharp);
  const { in: grille, rim: grilleRim } = open(grilleField);
  put(m.trim, grille, -0.035);
  put(m.trim, walls(grilleRim, 0.035));
  put(m.chrome, take((c) => grilleField(c) - 0.012), 0.002);
  const tall = s.grille.map((p) => p[1]);
  const [lo, hi] = [Math.min(...tall), Math.max(...tall)];
  const bars = near ? 4 : 3;
  for (let i = 1; i <= bars; i++) {
    const y = lo + ((hi - lo) * i) / (bars + 1);
    const band = cut(cut(grille, (c) => c.p[1] - y - 0.008).in, (c) => y - 0.008 - c.p[1]).in;
    put(m.chrome, band, -0.008);
  }

  // Tail lamps, divided between running, stop and turn lights.
  const tailField: Field = (c) => Math.max(inside(s.tailLamp, Math.abs(c.p[0]), c.p[1]), c.p[2] - (rearEnd + 0.19));
  if (near) rest = refine(rest, tailField, sharp);
  let cluster = take(tailField);
  put(m.trim, take((c) => tailField(c) - 0.008), 0.0015);
  {
    const ys = s.tailLamp.map((p) => p[1]);
    const [lo, hi] = [Math.min(...ys), Math.max(...ys)];
    const above = (share: number) => {
      const r = cut(cluster, (c) => lo + (hi - lo) * share - c.p[1]);
      cluster = r.out;
      return r.in;
    };
    put(m.tail, above(0.56), 0.004);
    put(m.tail, above(0.3), 0.004);
    const turn = above(0.13);
    put(m.amber, turn, 0.004);
    put(m.plate, cluster, 0.003);
  }

  // Black apron round the foot of the body; the rest is paint.
  put(m.trim, take((c) => c.p[1] - s.apron), 0.001);
  put(PAINT, rest);

  // Under the floor and inside the arches.
  const floorY = (z: number) => curve(s.sill)(z) + 0.012;
  const soffit: number[] = [];
  const stations = 24;
  const clearOfArch = (z: number) => shape.arches.every((a) => Math.abs(z - a) > shape.arch);
  const zs = [...new Set([...Array.from({ length: stations + 1 }, (_, i) => lerp(rearEnd, frontEnd, i / stations)), ...shape.arches.flatMap((a) => [a - shape.arch, a + shape.arch])])].sort((a, b) => a - b);
  for (let i = 0; i + 1 < zs.length; i++) {
    const [a, b] = [zs[i]!, zs[i + 1]!];
    const edge = (z: number) => (clearOfArch((a + b) / 2) ? shape.sideAt(z, curve(s.sill)(z) + 0.001) : 0.56);
    const [xa, xb] = [edge(a), edge(b)];
    soffit.push(-xa, floorY(a), a, xa, floorY(a), a, xb, floorY(b), b, -xa, floorY(a), a, xb, floorY(b), b, -xb, floorY(b), b);
  }
  const under = new THREE.BufferGeometry();
  under.setAttribute("position", new THREE.BufferAttribute(new Float32Array(soffit), 3));
  body.add(m.trim, shaded(under, 0.5));
  const steps = near ? 20 : 7;
  for (const a of shape.arches)
    for (const side of [1, -1]) {
      const rim: V3[] = [];
      for (let i = 0; i <= steps; i++) {
        const q = lerp(-0.22, Math.PI + 0.22, i / steps);
        const z = a + shape.arch * Math.cos(q);
        const y = s.tyre.radius + shape.arch * Math.sin(q);
        rim.push([side * shape.sideAt(z, y), y, z]);
      }
      const liner: number[] = [];
      const deep = side * 0.56;
      const middle: V3 = [deep, s.tyre.radius, a];
      for (let i = 0; i < steps; i++) {
        const [p, q] = side > 0 ? [rim[i]!, rim[i + 1]!] : [rim[i + 1]!, rim[i]!];
        const [p1, q1] = [[deep, p[1], p[2]], [deep, q[1], q[2]]] as [V3, V3];
        liner.push(...p, ...p1, ...q1, ...p, ...q1, ...q, ...middle, ...q1, ...p1);
      }
      // Both faces: the liner is also seen from inside the bay.
      const back: number[] = [];
      for (let i = 0; i < liner.length; i += 9) back.push(...liner.slice(i, i + 3), ...liner.slice(i + 6, i + 9), ...liner.slice(i + 3, i + 6));
      for (const faces of [liner, back]) {
        const g = new THREE.BufferGeometry();
        g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(faces), 3));
        body.add(m.trim, flat(shaded(g, 0.6)));
      }
      // The flare's lip.
      body.add(m.trim, tube(rim.map(([x, y, z]) => [x - side * 0.002, y, z] as V3), near ? 0.014 : 0.012, near ? 6 : 3, false, 0.5, near ? 2 : 1));
    }

  // Door handles, mirrors, wipers, plates.
  for (const [z, y] of s.handles)
    for (const side of [1, -1]) {
      const x = side * (shape.sideAt(z, y) + 0.012);
      body.add(m.trim, box(0.008, 0.052, 0.19, near ? 0.003 : 0), [x - side * 0.01, y, z]);
      body.add(m.chrome, box(0.024, 0.028, 0.14, near ? 0.01 : 0), [x + side * 0.004, y, z]);
    }
  const [mz, my] = s.mirror;
  for (const side of [1, -1]) {
    const root = shape.sideAt(mz, my - 0.02);
    body.add(m.trim, tube([[side * (root - 0.02), my - 0.03, mz], [side * (root + 0.07), my + 0.01, mz - 0.03]], near ? 0.022 : 0.018, near ? 8 : 5));
    // A rounded shell with the glass let into its back.
    const turn: V3 = [0, side * 0.12, 0];
    const [wide, tall] = [0.21, 0.14];
    const at: V3 = [side * (root + 0.15), my + tall / 2 - 0.07, mz - 0.01];
    body.add(PAINT, pod(wide, tall, 0.14, near ? 12 : 5), at, turn);
    body.add(m.trim, box(wide * 0.82, tall * 0.82, 0.02, near ? 0.01 : 0), [at[0], at[1], at[2] - 0.064], turn);
    body.add(m.chrome, box(wide * 0.72, tall * 0.72, 0.006, 0), [at[0], at[1], at[2] - 0.075], turn);
  }
  const screen = s.screens[0]!.at;
  const cowl = Math.max(...screen.map((p) => p[1]));
  for (const [x0, x1] of [[0.55, 0.02], [-0.03, -0.55]] as const) {
    const at = (x: number, z: number) => [x, shape.roofAt(x, z) + 0.022, z] as V3;
    body.add(m.rubber, tube(Array.from({ length: 6 }, (_, i) => at(lerp(x0, x1, i / 5), cowl - 0.05 - 0.07 * (i / 5))), 0.008, near ? 5 : 3, false, 0.5, near ? 2 : 1));
    body.add(m.trim, tube([at(x0 + 0.04, cowl + 0.02), at((x0 + x1) / 2, cowl - 0.085)], 0.007, 5));
  }
  const plate = (front: boolean, y: number) => {
    const z = shape.faceAt(front, 0, y);
    const d = front ? 1 : -1;
    body.add(m.trim, box(0.4, 0.21, 0.024, near ? 0.006 : 0), [0, y, z + d * 0.01]);
    body.add(m.plate, box(0.31, 0.156, 0.008, 0), [0, y, z + d * 0.022]);
  };
  plate(true, Math.min(0.56, Math.min(...s.grille.map((p) => p[1])) - 0.12));
  plate(false, 0.86);
  // Fog lamps and the lower air intake.
  for (const side of [1, -1]) {
    const { at, out } = shape.onFace(true, side * 0.62, s.apron + 0.07);
    const turn: V3 = [Math.atan2(-out[1], out[2]), Math.asin(out[0]), 0];
    const set = (off: number) => [0, 1, 2].map((i) => at[i]! + out[i]! * off) as V3;
    body.add(m.trim, turned([[0, 0], [0.062, 0], [0.056, 0.014], [0, 0.014]], near ? 20 : 8).rotateX(Math.PI / 2), set(-0.01), turn);
    body.add(m.lamp, turned([[0, 0], [0.032, 0], [0.026, 0.01], [0, 0.012]], near ? 16 : 8).rotateX(Math.PI / 2), set(0.001), turn);
  }
  for (let i = 0; i < 3; i++) {
    const y = s.apron - 0.085 + i * 0.038;
    body.add(m.rubber, tube(Array.from({ length: 7 }, (_, k) => [-0.45 + k * 0.15, y, shape.faceAt(true, -0.45 + k * 0.15, y) + 0.004] as V3), 0.011, near ? 5 : 3, false, 0.5, near ? 2 : 1));
  }
  return body;
}
const rounded = (z0: number, z1: number, y0: number, y1: number, r = 0.05): P2[] => [[z0, y0 + r], [z0 + r, y0], [z1 - r, y0], [z1, y0 + r], [z1, y1 - r], [z1 - r, y1], [z0 + r, y1], [z0, y1 - r]];
const screen = (cowl: number, cowlHalf: number, roof: number, roofHalf: number): P2[] => [[0, cowl], [cowlHalf * 0.6, cowl - 0.012], [cowlHalf, cowl - 0.06], [roofHalf, roof + 0.03], [roofHalf * 0.6, roof], [0, roof - 0.01], [-roofHalf * 0.6, roof], [-roofHalf, roof + 0.03], [-cowlHalf, cowl - 0.06], [-cowlHalf * 0.6, cowl - 0.012]];
const lid = (z0: number, z1: number, half: number): P2[] => [[half, z0], [half * 0.94, z1 - 0.05], [half * 0.7, z1], [-half * 0.7, z1], [-half * 0.94, z1 - 0.05], [-half, z0], [-half * 0.85, z0 - 0.03], [half * 0.85, z0 - 0.03]];
const carSpecs: Spec[] = [
  // Saloon: 4.72 by 1.83 by 1.45.
  {
    wheelbase: 2.78,
    track: [1.57, 1.58],
    tyre: { radius: 0.325, width: 0.215, rim: 0.216 },
    ends: [-2.3, 2.21],
    nose: [[0.2, 0.05], [0.32, 0.12], [0.55, 0.13], [0.68, 0.09], [0.78, 0]],
    tail: [[0.3, 0.05], [0.45, 0.12], [0.65, 0.11], [0.85, 0.09], [1.02, 0]],
    top: [[-2.3, 1.0], [-2.15, 1.07], [-1.6, 1.13], [-1.45, 1.16], [-0.95, 1.4], [-0.4, 1.45], [0.1, 1.44], [0.35, 1.39], [1.15, 0.99], [1.5, 0.93], [1.9, 0.86], [2.21, 0.76]],
    sill: [[-2.3, 0.34], [-1.8, 0.24], [1.6, 0.22], [2.21, 0.24]],
    belt: [[-2.3, 0.98], [-1.4, 1.02], [-0.2, 0.96], [1.15, 0.91], [1.7, 0.83], [2.21, 0.68]],
    cant: [[-2.3, 0.95], [-1.4, 1.08], [-0.9, 1.33], [-0.3, 1.37], [0.3, 1.33], [1.15, 0.94], [2.21, 0.72]],
    half: [[-2.3, 0.79], [-1.9, 0.89], [-1.0, 0.915], [1.2, 0.915], [1.9, 0.87], [2.21, 0.76]],
    windows: [{ at: [[0.02, 0.99], [1.0, 0.955], [0.32, 1.31], [0.02, 1.335]] }, { at: [[-1.19, 1.05], [-0.07, 0.995], [-0.07, 1.335], [-0.45, 1.345], [-0.86, 1.3]] }],
    screens: [{ at: screen(1.14, 0.72, 0.32, 0.6) }, { at: [[0, -1.43], [0.66, -1.39], [0.58, -0.96], [0, -0.92], [-0.58, -0.96], [-0.66, -1.39]] }],
    doors: [[[-0.04, 0.34], [0.93, 0.34], [1.03, 0.6], [1.14, 0.93], [0.35, 1.36], [-0.04, 1.38]], [[-0.95, 0.34], [-0.05, 0.34], [-0.05, 1.38], [-0.7, 1.35], [-1.3, 1.05], [-1.05, 0.7]]],
    handles: [[0.1, 0.87], [-0.85, 0.9]],
    lids: [lid(1.22, 2.15, 0.7), lid(-1.5, -2.22, 0.66).map(([x, z]) => [x, z] as P2)],
    head: [[0.46, 0.62], [0.8, 0.63], [0.9, 0.73], [0.74, 0.745], [0.48, 0.71]],
    grille: [[-0.2, 0.55], [0.36, 0.55], [0.42, 0.7], [-0.2, 0.71]],
    tailLamp: [[0.5, 0.8], [1.1, 0.8], [1.1, 0.95], [0.52, 0.95]],
    apron: 0.34,
    mirror: [0.95, 0.98],
  },
  // Small SUV: 4.5 by 1.86 by 1.68.
  {
    wheelbase: 2.68,
    track: [1.59, 1.6],
    tyre: { radius: 0.355, width: 0.225, rim: 0.229 },
    ends: [-2.17, 2.09],
    nose: [[0.3, 0.05], [0.42, 0.12], [0.68, 0.13], [0.82, 0.08], [0.95, 0]],
    tail: [[0.4, 0.05], [0.52, 0.11], [0.75, 0.09], [1.2, 0.08], [1.55, 0.02], [1.7, 0]],
    top: [[-2.17, 1.48], [-1.95, 1.62], [-1.0, 1.665], [0.0, 1.655], [0.32, 1.59], [1.08, 1.15], [1.45, 1.09], [1.85, 1.01], [2.09, 0.9]],
    sill: [[-2.17, 0.45], [-1.7, 0.33], [1.6, 0.31], [2.09, 0.33]],
    belt: [[-2.17, 1.2], [-1.0, 1.12], [0.2, 1.08], [1.1, 1.05], [1.6, 0.97], [2.09, 0.83]],
    cant: [[-2.17, 1.38], [-1.9, 1.51], [-0.8, 1.565], [0.2, 1.54], [1.08, 1.09], [2.09, 0.87]],
    half: [[-2.17, 0.82], [-1.8, 0.915], [-1.0, 0.93], [1.2, 0.93], [1.8, 0.9], [2.09, 0.8]],
    windows: [{ at: [[0.0, 1.14], [0.95, 1.11], [0.27, 1.51], [0.0, 1.52]] }, { at: rounded(-1.02, -0.09, 1.16, 1.52) }, { at: [[-1.82, 1.23], [-1.12, 1.18], [-1.12, 1.515], [-1.62, 1.49]], dark: true }],
    screens: [{ at: screen(1.06, 0.72, 0.3, 0.62) }],
    doors: [[[-0.06, 0.44], [0.86, 0.44], [1.0, 0.75], [1.08, 1.08], [0.32, 1.565], [-0.06, 1.575]], [[-1.0, 0.44], [-0.07, 0.44], [-0.07, 1.575], [-1.08, 1.57], [-1.08, 0.82]]],
    handles: [[0.08, 1.02], [-0.92, 1.05]],
    lids: [lid(1.16, 2.02, 0.72)],
    head: [[0.48, 0.76], [0.82, 0.77], [0.91, 0.87], [0.72, 0.885], [0.5, 0.85]],
    grille: [[-0.2, 0.62], [0.4, 0.62], [0.46, 0.85], [-0.2, 0.86]],
    tailLamp: [[0.68, 1.02], [1.1, 1.02], [1.1, 1.36], [0.68, 1.36]],
    rearGlass: [[-0.2, 1.22], [0.6, 1.22], [0.55, 1.48], [-0.2, 1.5]],
    apron: 0.52,
    mirror: [0.9, 1.11],
  },
  // Pickup: 5.36 by 1.96 by 1.9.
  {
    wheelbase: 3.35,
    track: [1.65, 1.65],
    tyre: { radius: 0.39, width: 0.255, rim: 0.229 },
    ends: [-2.71, 2.5],
    nose: [[0.35, 0.05], [0.5, 0.14], [0.75, 0.15], [1.05, 0.09], [1.2, 0]],
    tail: [[0.45, 0.02], [0.55, 0.08], [0.66, 0.08], [0.72, 0.02], [1.3, 0.02], [1.4, 0]],
    top: [[-2.71, 1.36], [-0.82, 1.38], [-0.62, 1.82], [-0.3, 1.895], [0.6, 1.885], [0.85, 1.82], [1.5, 1.36], [1.85, 1.3], [2.3, 1.23], [2.5, 1.14]],
    sill: [[-2.71, 0.56], [-2.2, 0.48], [1.9, 0.46], [2.5, 0.48]],
    belt: [[-2.71, 1.29], [-0.85, 1.31], [0.4, 1.3], [1.5, 1.27], [2.0, 1.17], [2.5, 1.05]],
    cant: [[-2.71, 1.31], [-0.85, 1.33], [-0.62, 1.73], [-0.3, 1.79], [0.6, 1.775], [1.5, 1.31], [2.5, 1.09]],
    half: [[-2.71, 0.93], [-2.3, 0.975], [1.8, 0.975], [2.3, 0.94], [2.5, 0.88]],
    windows: [{ at: [[0.34, 1.36], [1.36, 1.33], [0.73, 1.74], [0.34, 1.75]] }, { at: rounded(-0.55, 0.24, 1.37, 1.75), dark: true }],
    screens: [{ at: screen(1.48, 0.8, 0.82, 0.7) }, { at: [[0, -0.8], [0.62, -0.79], [0.6, -0.65], [0, -0.64], [-0.6, -0.65], [-0.62, -0.79]], dark: true }],
    doors: [[[0.29, 0.6], [1.22, 0.6], [1.42, 0.95], [1.47, 1.32], [0.8, 1.8], [0.29, 1.81]], [[-0.64, 0.6], [0.27, 0.6], [0.27, 1.81], [-0.64, 1.81]]],
    handles: [[0.42, 1.2], [-0.5, 1.2]],
    lids: [lid(1.55, 2.42, 0.8)],
    head: [[0.56, 0.9], [0.9, 0.9], [0.96, 1.06], [0.58, 1.05]],
    grille: [[-0.2, 0.74], [0.5, 0.74], [0.52, 1.07], [-0.2, 1.08]],
    tailLamp: [[0.8, 0.92], [1.1, 0.92], [1.1, 1.27], [0.8, 1.27]],
    apron: 0.66,
    mirror: [1.35, 1.34],
  },
  // Estate: 4.76 by 1.83 by 1.48.
  {
    wheelbase: 2.8,
    track: [1.57, 1.58],
    tyre: { radius: 0.325, width: 0.215, rim: 0.216 },
    ends: [-2.31, 2.23],
    nose: [[0.2, 0.05], [0.32, 0.12], [0.55, 0.13], [0.68, 0.09], [0.78, 0]],
    tail: [[0.32, 0.05], [0.45, 0.11], [0.68, 0.09], [1.0, 0.09], [1.3, 0.03], [1.45, 0]],
    top: [[-2.31, 1.27], [-2.05, 1.43], [-1.2, 1.475], [0.0, 1.47], [0.35, 1.41], [1.16, 0.99], [1.5, 0.93], [1.92, 0.86], [2.23, 0.76]],
    sill: [[-2.31, 0.36], [-1.8, 0.24], [1.6, 0.22], [2.23, 0.24]],
    belt: [[-2.31, 1.03], [-1.4, 1.01], [-0.2, 0.96], [1.15, 0.91], [1.7, 0.83], [2.23, 0.68]],
    cant: [[-2.31, 1.18], [-2.0, 1.34], [-1.0, 1.39], [0.2, 1.37], [1.15, 0.94], [2.23, 0.72]],
    half: [[-2.31, 0.8], [-1.9, 0.895], [-1.0, 0.915], [1.2, 0.915], [1.9, 0.87], [2.23, 0.76]],
    windows: [{ at: [[0.02, 0.99], [1.0, 0.955], [0.32, 1.33], [0.02, 1.35]] }, { at: rounded(-1.02, -0.07, 1.02, 1.345) }, { at: [[-2.0, 1.07], [-1.12, 1.04], [-1.12, 1.345], [-1.82, 1.31]], dark: true }],
    screens: [{ at: screen(1.15, 0.72, 0.33, 0.6) }],
    doors: [[[-0.04, 0.34], [0.93, 0.34], [1.03, 0.6], [1.14, 0.93], [0.35, 1.38], [-0.04, 1.4]], [[-0.95, 0.34], [-0.05, 0.34], [-0.05, 1.4], [-1.08, 1.39], [-1.08, 0.72]]],
    handles: [[0.1, 0.87], [-0.92, 0.91]],
    lids: [lid(1.23, 2.17, 0.7)],
    head: [[0.46, 0.62], [0.8, 0.63], [0.9, 0.73], [0.74, 0.745], [0.48, 0.71]],
    grille: [[-0.2, 0.55], [0.36, 0.55], [0.42, 0.7], [-0.2, 0.71]],
    tailLamp: [[0.66, 0.9], [1.1, 0.9], [1.1, 1.18], [0.66, 1.18]],
    rearGlass: [[-0.2, 1.06], [0.6, 1.06], [0.54, 1.3], [-0.2, 1.32]],
    apron: 0.36,
    mirror: [0.95, 0.98],
  },
];
/** A pickup's load bed: a lined floor laid just above the body's closed top, within raised rails. */
function loadBed(s: Spec, body: Assembly) {
  const [from, to] = [-0.9, s.ends[0] + 0.09];
  const [z, len] = [(from + to) / 2, from - to];
  body.add(m.trim, box(1.62, 0.02, len, 0), [0, 1.388, z]);
  for (const side of [1, -1]) {
    body.add(PAINT, box(0.075, 0.19, len + 0.06, 0.008), [side * 0.845, 1.38, z]);
    body.add(m.trim, box(0.085, 0.016, len + 0.07, 0), [side * 0.845, 1.482, z]);
  }
  body.add(PAINT, box(1.66, 0.17, 0.075, 0.008), [0, 1.39, to]);
  body.add(PAINT, box(1.66, 0.17, 0.075, 0.008), [0, 1.39, from]);
  for (let i = -3; i <= 3; i++) body.add(m.alloy, box(0.07, 0.014, len - 0.12, 0), [i * 0.22, 1.404, z]);
}

export const CARS = ["saloon", "sport", "pickup", "estate"] as const;
/**
 * Four cars, each cut three times over. `<name> body` is the paint, which the page tints, and `<name> rest` the glass,
 * lamps and trim; `<name> wheel` is one wheel about its axle, its outer face toward +x. The same with `far` and `small`
 * in between, wheels and all, for a car across a street and one a hundred metres off.
 */
export function cars(): Model {
  const out = new Model("cars", 0.12);
  const put = (label: string, all: Assembly) => {
    const paint = all.skins.get(PAINT)!;
    all.skins.delete(PAINT);
    out.skin(`${label} body`, new Map<Material, Skin>([[PAINT, paint]]));
    out.skin(`${label} rest`, all.skins);
  };
  CARS.forEach((name, i) => {
    const s = carSpecs[i]!;
    const [front, rear] = [s.track[0] / 2, s.track[1] / 2];
    out.marks[`${name} front`] = [front, s.tyre.radius, s.wheelbase / 2];
    out.marks[`${name} rear`] = [rear, s.tyre.radius, -s.wheelbase / 2];
    /** One wheel, turned from the y axis onto its axle to face the side it is on. */
    const wheel = (near: boolean, to: Assembly, at: V3) => {
      const { rubber, alloy, steel } = wheelParts(s.tyre, near);
      const turn: V3 = [0, 0, ((at[0] < 0 ? 1 : -1) * Math.PI) / 2];
      for (const [material, parts] of [[m.rubber, rubber], [m.alloy, alloy], [m.steel, steel]] as const) for (const g of parts) to.add(material, g, at, turn);
    };
    for (const near of [true, false]) {
      const all = dress(s, near);
      if (name === "pickup") loadBed(s, all);
      if (near) {
        const one = new Assembly();
        wheel(true, one, [0, 0, 0]);
        out.skin(`${name} wheel`, one.skins);
      } else
        for (const side of [1, -1]) {
          wheel(false, all, [side * front, s.tyre.radius, s.wheelbase / 2]);
          wheel(false, all, [side * rear, s.tyre.radius, -s.wheelbase / 2]);
        }
      put(near ? name : `${name} far`, all);
    }
    put(`${name} small`, small(s));
  });
  return out;
}

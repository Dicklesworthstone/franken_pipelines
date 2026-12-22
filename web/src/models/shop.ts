/**
 * The model shop: true solids, made the way the parts are made. A casting is a solid, a bore is cut out of it, and a
 * section is a cut whose faces keep their own paint. Everything here runs when the models are baked (src/models/bake.ts),
 * never in the page.
 *
 * Metres, y up. A solid is unpainted until {@link paint} gives it a material; faces keep the material of the solid they
 * came from through every later cut and joint.
 */
import Module, { type Box, type Manifold as Solid, type SimplePolygon, type Vec2, type Vec3 } from "manifold-3d";
import type { Material } from "../scene/material";

const shop = await Module();
shop.setup();
export const { Manifold, CrossSection } = shop;
export type { Solid, Vec2, Vec3 };
export type Axis = "x" | "y" | "z";
export type Outline = Vec2[];

export const TAU = Math.PI * 2;
export const deg = (d: number) => (d * Math.PI) / 180;

/** How far a curve may stray from its true line, in metres: a third of a millimetre, for parts seen close to. */
let stray = 0.000_33;
/** Makes something that is only ever seen from several metres away to a looser measure. */
export function loosely<T>(off: number, make: () => T): T {
  const was = stray;
  stray = off;
  try {
    return make();
  } finally {
    stray = was;
  }
}
const loose = () => stray > 0.0008;
/** A chamfer too fine for the measure in use is left off. */
const broken = (edge: number) => (loose() && edge < stray * 3 ? 0 : edge);
/** Sides that keep a circle of this radius true to the measure in use. */
export const sides = (r: number, off = stray) => Math.min(144, Math.max(off > 0.0008 ? 8 : 12, 4 * Math.ceil(Math.PI / Math.acos(1 - Math.min(0.5, off / r)) / 4)));

/* ---------- Placing ---------- */

/** Column-major matrices taking (u, v, w) to world axes, where w is the direction a shape is drawn out along. */
const AXES: Record<Axis, [Vec3, Vec3, Vec3]> = {
  z: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
  x: [[0, 0, 1], [0, 1, 0], [1, 0, 0]],
  y: [[1, 0, 0], [0, 0, 1], [0, 1, 0]],
};
const frame = ([u, v, w]: [Vec3, Vec3, Vec3], at: Vec3 = [0, 0, 0]) => [...u, 0, ...v, 0, ...w, 0, ...at, 1] as Parameters<Solid["transform"]>[0];

export const add = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a: Vec3, k: number): Vec3 => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (a: Vec3): Vec3 => scale(a, 1 / (Math.hypot(...a) || 1));

/** Stands a solid that was made along +y on a point, facing `to`. */
export function face(solid: Solid, at: Vec3, to: Vec3): Solid {
  const v = unit(to);
  const u = unit(cross(Math.abs(v[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], v));
  return solid.transform(frame([u, v, cross(u, v)], at));
}

/* ---------- Joining and cutting ---------- */

export const fuse = (...solids: (Solid | Solid[])[]): Solid => Manifold.union(solids.flat());
export const cut = (from: Solid, ...tools: (Solid | Solid[])[]): Solid => {
  const list = tools.flat();
  return list.length ? Manifold.difference([from, ...list]) : from;
};
/** The tightest solid without a hollow round a set of points. */
export const hull = (points: Vec3[]): Solid => Manifold.hull(points);
/** Copies at every offset, as separate solids. */
export const at = (solid: Solid, places: Vec3[]): Solid[] => places.map((p) => solid.translate(p));
export const around = (solid: Solid, n: number, axis: Axis, first = 0): Solid[] =>
  Array.from({ length: n }, (_, i) => {
    const a = first + (360 * i) / n;
    return solid.rotate([axis === "x" ? a : 0, axis === "y" ? a : 0, axis === "z" ? a : 0]);
  });

const names = new Map<number, Material>();
/** Gives every face of a solid one material. */
export function paint(material: Material, ...solids: (Solid | Solid[])[]): Solid {
  const whole = fuse(...solids).asOriginal();
  names.set(whole.originalID(), material);
  return whole;
}
export const materialOf = (id: number) => names.get(id);

/** What a section shows of each material. Castings are painted, as on a display engine; the rest is left as it was cut. */
const LAID: Partial<Record<Material, Material>> = { enamel: "cut", frame: "cut", iron: "cut", hot: "cut", forged: "steel" };
/** Lays parts open: takes a shape away from each, and finishes the new faces to suit what the part is made of. */
export function section(parts: Solid[], shape: Solid): Solid[] {
  return parts.map((part) => {
    const m = part.getMesh();
    const area = new Map<Material, number>();
    for (let run = 0; run < m.numRun; run++) {
      const name = materialOf(m.runOriginalID[run]!);
      if (!name || m.backside(run)) continue;
      for (let t = m.runIndex[run]!; t < m.runIndex[run + 1]!; t += 3) {
        const [a, b, c] = [0, 1, 2].map((k) => [...m.position(m.triVerts[t + k]!)] as Vec3) as [Vec3, Vec3, Vec3];
        area.set(name, (area.get(name) ?? 0) + Math.hypot(...cross(sub(b, a), sub(c, a))));
      }
    }
    const [main] = [...area].sort((a, b) => b[1] - a[1])[0] ?? [undefined];
    return main ? cut(part, paint(LAID[main] ?? main, shape)) : part;
  });
}

/* ---------- Outlines ---------- */

/** A rectangle with its corners rounded, centred on a point. */
export function pane(w: number, h: number, r = 0, [x, y]: Vec2 = [0, 0]): Outline {
  if (r <= 0) return [[x - w / 2, y - h / 2], [x + w / 2, y - h / 2], [x + w / 2, y + h / 2], [x - w / 2, y + h / 2]];
  return round([[x - w / 2, y - h / 2], [x + w / 2, y - h / 2], [x + w / 2, y + h / 2], [x - w / 2, y + h / 2]], r);
}

/** Rounds the corners of an outline, each by `r` or as far as its sides allow. */
export function round(outline: Outline, r: number | number[], steps?: number): Outline {
  const out: Outline = [];
  const n = outline.length;
  outline.forEach((p, i) => {
    const [a, b] = [outline[(i + n - 1) % n]!, outline[(i + 1) % n]!];
    const [la, lb] = [Math.hypot(a[0] - p[0], a[1] - p[1]), Math.hypot(b[0] - p[0], b[1] - p[1])];
    const [ua, ub]: [Vec2, Vec2] = [[(a[0] - p[0]) / la, (a[1] - p[1]) / la], [(b[0] - p[0]) / lb, (b[1] - p[1]) / lb]];
    const half = Math.acos(Math.max(-1, Math.min(1, ua[0] * ub[0] + ua[1] * ub[1]))) / 2;
    let want = Array.isArray(r) ? r[i]! : r;
    let back = want / Math.tan(half);
    const room = Math.min(la, lb) * 0.49;
    if (back > room) {
      back = room;
      want = back * Math.tan(half);
    }
    if (want < 1e-5 || half > Math.PI / 2 - 1e-3) {
      out.push(p);
      return;
    }
    const mid = Math.hypot(ua[0] + ub[0], ua[1] + ub[1]);
    const c: Vec2 = [p[0] + (((ua[0] + ub[0]) / mid) * want) / Math.sin(half), p[1] + (((ua[1] + ub[1]) / mid) * want) / Math.sin(half)];
    const from = Math.atan2(p[1] + ua[1] * back - c[1], p[0] + ua[0] * back - c[0]);
    let sweep = Math.atan2(p[1] + ub[1] * back - c[1], p[0] + ub[0] * back - c[0]) - from;
    sweep = ((((sweep + Math.PI) % TAU) + TAU) % TAU) - Math.PI;
    const k = steps ?? Math.max(1, Math.round((sides(want) * Math.abs(sweep)) / TAU));
    for (let s = 0; s <= k; s++) out.push([c[0] + want * Math.cos(from + (sweep * s) / k), c[1] + want * Math.sin(from + (sweep * s) / k)]);
  });
  return out;
}

export const disc = (r: number, [x, y]: Vec2 = [0, 0], n = sides(r)): Outline => Array.from({ length: n }, (_, i) => [x + r * Math.cos((TAU * i) / n), y + r * Math.sin((TAU * i) / n)]);
/** The smallest outline round a set of circles, as a belt goes round pulleys. */
export const belt = (...circles: [r: number, at: Vec2][]): Outline => CrossSection.hull(circles.map(([r, p]) => [disc(r, p)])).toPolygons()[0]!;

/** An outline as one clean region, with holes cut out. */
const region = (outline: Outline | Outline[], holes: Outline[] = []) => {
  const outers = (Array.isArray(outline[0]![0]) ? outline : [outline]) as Outline[];
  const whole = CrossSection.union(outers.map((o) => CrossSection.evenOdd([o])));
  return holes.length ? CrossSection.difference([whole, ...holes.map((h) => CrossSection.evenOdd([h]))]) : whole;
};

/* ---------- Solids from outlines ---------- */

/** Pulls every corner of a closed path into the material by `b`, keeping the number of corners. */
const inset = (path: SimplePolygon, b: number): SimplePolygon =>
  path.map((p, i) => {
    const [a, c] = [path[(i + path.length - 1) % path.length]!, path[(i + 1) % path.length]!];
    const [d1, d2] = [Math.hypot(p[0] - a[0], p[1] - a[1]) || 1, Math.hypot(c[0] - p[0], c[1] - p[1]) || 1];
    const [n1, n2]: [Vec2, Vec2] = [[-(p[1] - a[1]) / d1, (p[0] - a[0]) / d1], [-(c[1] - p[1]) / d2, (c[0] - p[0]) / d2]];
    const k = b / Math.max(0.3, 1 + n1[0] * n2[0] + n1[1] * n2[1]);
    return [p[0] + (n1[0] + n2[0]) * k, p[1] + (n1[1] + n2[1]) * k];
  });

/**
 * A plate or bar: an outline drawn out along an axis from one place to another, its edges broken by a chamfer. The
 * outline's two numbers are (x, y) for z, (z, y) for x and (x, z) for y.
 */
export function prism(axis: Axis, outline: Outline | Outline[], from: number, to: number, o: { edge?: number; holes?: Outline[] } = {}): Solid {
  const [low, high] = [Math.min(from, to), Math.max(from, to)];
  const shape = region(outline, o.holes);
  const edge = Math.min(broken(o.edge ?? 0.002), (high - low) * 0.3);
  let solid: Solid;
  if (edge <= 0) solid = shape.extrude(high - low);
  else {
    const paths = shape.simplify(1e-5).toPolygons();
    const layers = [0, edge, high - low - edge, high - low].map((z, i) => paths.map((p) => (i % 3 ? p : inset(p, edge))).map((p) => p.map(([x, y]): Vec3 => [x, y, z])));
    const verts = layers.flat(2);
    const count = paths.reduce((n, p) => n + p.length, 0);
    const tris: number[] = [];
    let start = 0;
    for (const p of paths) {
      for (let i = 0; i < p.length; i++) {
        const [a, b] = [start + i, start + ((i + 1) % p.length)];
        for (let l = 0; l < 3; l++) tris.push(a + l * count, b + l * count, b + (l + 1) * count, a + l * count, b + (l + 1) * count, a + (l + 1) * count);
      }
      start += p.length;
    }
    for (const [a, b, c] of shop.triangulate(paths.map((p) => inset(p, edge)))) tris.push(c, b, a, a + 3 * count, b + 3 * count, c + 3 * count);
    solid = new Manifold(new shop.Mesh({ numProp: 3, vertProperties: new Float32Array(verts.flat()), triVerts: new Uint32Array(tris) }));
  }
  const place: Vec3 = axis === "x" ? [low, 0, 0] : axis === "y" ? [0, low, 0] : [0, 0, low];
  return solid.transform(frame(AXES[axis], place));
}

/** A block centred on a point, with broken edges and, if asked, rounded upright corners. */
export function block([w, h, d]: Vec3, [x, y, z]: Vec3 = [0, 0, 0], o: { edge?: number; round?: number; up?: Axis } = {}): Solid {
  const up = o.up ?? "y";
  const [a, b, c] = up === "y" ? [w, d, h] : up === "x" ? [d, h, w] : [w, h, d];
  return prism(up, pane(a, b, o.round), -c / 2, c / 2, { edge: o.edge }).translate([x, y, z]);
}

/**
 * Many square bars in one solid, each `[size, centre]`, that may cross without being joined: for grating and racks,
 * where cutting every crossing would cost a hundred times what the bars do and show nothing.
 */
export function bars(list: [size: Vec3, at: Vec3][]): Solid {
  const verts = new Float32Array(list.length * 24);
  const tris = new Uint32Array(list.length * 36);
  const quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] as const;
  list.forEach(([size, p], i) => {
    for (let c = 0; c < 8; c++) for (let k = 0; k < 3; k++) verts[i * 24 + c * 3 + k] = p[k]! + (size[k]! / 2) * (c & (1 << k) ? 1 : -1);
    quads.forEach(([a, b, c, d], q) => tris.set([a, b, c, a, c, d].map((v) => v + i * 8), i * 36 + q * 6));
  });
  return new Manifold(new shop.Mesh({ numProp: 3, vertProperties: verts, triVerts: tris }));
}

/** Turned work: a closed profile of (radius, distance along) spun about an axis through the origin. */
export function turn(axis: Axis, profile: Outline, o: { arc?: number; from?: number; n?: number } = {}): Solid {
  const widest = Math.max(...profile.map(([r]) => r));
  const n = o.n ?? sides(widest);
  const shape = CrossSection.evenOdd([profile]);
  const whole = o.arc === undefined ? shape.revolve(n) : shape.revolve(n, o.arc).rotate([0, 0, o.from ?? 0]);
  // Revolving leaves the axis along z; stand it along the one asked for without a mirror image.
  return axis === "z" ? whole : axis === "x" ? whole.rotate([0, 90, 0]) : whole.rotate([-90, 0, 0]);
}

/** A round bar from one place to another along an axis, hollow if given an inner radius, its rims chamfered. */
export function rod(axis: Axis, r: number, from: number, to: number, o: { inner?: number; edge?: number; at?: Vec3; n?: number } = {}): Solid {
  const [a, b] = [Math.min(from, to), Math.max(from, to)];
  const e = Math.min(broken(o.edge ?? 0.0015), r * 0.3, (b - a) * 0.3);
  const i = o.inner ?? 0;
  const profile: Outline = i > 0 ? [[i, a], [r - e, a], [r, a + e], [r, b - e], [r - e, b], [i, b]] : [[0, a], [r - e, a], [r, a + e], [r, b - e], [r - e, b], [0, b]];
  const solid = turn(axis, e > 0 ? profile : [[i, a], [r, a], [r, b], [i, b]], { n: o.n });
  return o.at ? solid.translate(o.at) : solid;
}

/** A bore: a plain cylinder to cut with, a little longer than asked so that it breaks through cleanly. */
export const bore = (axis: Axis, r: number, from: number, to: number, place: Vec3 = [0, 0, 0]): Solid => rod(axis, r, Math.min(from, to) - 1e-4, Math.max(from, to) + 1e-4, { edge: 0 }).translate(place);

export const ball = (r: number, place: Vec3 = [0, 0, 0], n = sides(r)): Solid => Manifold.sphere(r, n).translate(place);

/** Smooth points along a path of corners, with each corner bent to a radius, as a pipe fitter would. */
export function bend(points: Vec3[], radius: number, step = 9): Vec3[] {
  const out: Vec3[] = [points[0]!];
  for (let i = 1; i < points.length - 1; i++) {
    const [a, p, b] = [points[i - 1]!, points[i]!, points[i + 1]!];
    const [ua, ub] = [unit(sub(a, p)), unit(sub(b, p))];
    const half = Math.acos(Math.max(-1, Math.min(1, dot(ua, ub)))) / 2;
    if (half > Math.PI / 2 - 1e-3) continue;
    const back = Math.min(radius / Math.tan(half), Math.hypot(...sub(a, p)) * 0.499, Math.hypot(...sub(b, p)) * 0.499);
    const r = back * Math.tan(half);
    const c = add(p, scale(unit(add(ua, ub)), r / Math.sin(half)));
    const [from, to] = [sub(add(p, scale(ua, back)), c), sub(add(p, scale(ub, back)), c)];
    const whole = Math.acos(Math.max(-1, Math.min(1, dot(unit(from), unit(to)))));
    const n = Math.max(2, Math.ceil(whole / deg(step)));
    for (let s = 0; s <= n; s++) {
      const t = (whole * s) / n;
      out.push(add(c, add(scale(from, Math.sin(whole - t) / Math.sin(whole)), scale(to, Math.sin(t) / Math.sin(whole)))));
    }
  }
  out.push(points[points.length - 1]!);
  return out;
}

/** A solid whose skin passes through rings of points, each ring of as many points as the last, its ends closed flat. */
export function skin(rings: Vec3[][]): Solid {
  const n = rings[0]!.length;
  const verts = rings.flat(2);
  const tris: number[] = [];
  for (let i = 0; i + 1 < rings.length; i++)
    for (let k = 0; k < n; k++) {
      const [a, b] = [i * n + k, i * n + ((k + 1) % n)];
      tris.push(a, b, b + n, a, b + n, a + n);
    }
  const last = (rings.length - 1) * n;
  for (const [from, turned] of [[0, true], [last, false]] as const) {
    const middle = verts.length / 3;
    const ends = from ? rings[rings.length - 1]! : rings[0]!;
    verts.push(...[0, 1, 2].map((k) => ends.reduce((t, p) => t + p[k]!, 0) / n));
    for (let k = 0; k < n; k++) tris.push(middle, from + (turned ? (k + 1) % n : k), from + (turned ? k : (k + 1) % n));
  }
  const made = new Manifold(new shop.Mesh({ numProp: 3, vertProperties: new Float32Array(verts), triVerts: new Uint32Array(tris) }));
  // Rings that run the other way round make it inside out.
  return made.volume() < 0 ? skin(rings.map((r) => [...r].reverse())) : made;
}

/** A round section swept along points: pipe, hose, wire or bar. `r` may change along the way. */
export function sweep(points: Vec3[], r: number | ((t: number) => number), o: { closed?: boolean; n?: number } = {}): Solid {
  const radius = typeof r === "number" ? () => r : r;
  const n = o.n ?? sides(Math.max(radius(0), radius(1)));
  const count = points.length;
  const heading = points.map((p, i) => {
    const before = o.closed ? points[(i + count - 1) % count]! : points[Math.max(0, i - 1)]!;
    const after = o.closed ? points[(i + 1) % count]! : points[Math.min(count - 1, i + 1)]!;
    const [a, b] = [sub(p, before), sub(after, p)];
    return unit(add(Math.hypot(...a) > 1e-9 ? unit(a) : [0, 0, 0], Math.hypot(...b) > 1e-9 ? unit(b) : [0, 0, 0]));
  });
  let side = unit(cross(heading[0]!, Math.abs(heading[0]![1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]));
  const verts: number[] = [];
  points.forEach((p, i) => {
    const h = heading[i]!;
    side = unit(sub(side, scale(h, dot(side, h))));
    const other = cross(h, side);
    const size = radius(i / (count - 1));
    // On a bend the ring is a slanted cut through the pipe, so it stretches to keep the pipe's own width.
    const before = i && !o.closed ? unit(sub(p, points[i - 1]!)) : h;
    const stretch = 1 / Math.max(0.5, dot(before, h));
    const lean = sub(before, scale(h, dot(before, h)));
    const slant = Math.hypot(...lean) > 1e-6 ? unit(lean) : undefined;
    for (let k = 0; k < n; k++) {
      const a = (TAU * k) / n;
      let off = add(scale(side, size * Math.cos(a)), scale(other, size * Math.sin(a)));
      if (slant) off = add(off, scale(slant, dot(off, slant) * (stretch - 1)));
      verts.push(...add(p, off));
    }
  });
  const tris: number[] = [];
  for (let i = 0; i < (o.closed ? count : count - 1); i++)
    for (let k = 0; k < n; k++) {
      const [a, b] = [i * n + k, i * n + ((k + 1) % n)];
      const [c, d] = [((i + 1) % count) * n + k, ((i + 1) % count) * n + ((k + 1) % n)];
      tris.push(a, b, d, a, d, c);
    }
  if (!o.closed) {
    const [first, last] = [verts.length / 3, verts.length / 3 + 1];
    verts.push(...points[0]!, ...points[count - 1]!);
    for (let k = 0; k < n; k++) {
      tris.push(first, (k + 1) % n, k);
      tris.push(last, (count - 1) * n + k, (count - 1) * n + ((k + 1) % n));
    }
  }
  return new Manifold(new shop.Mesh({ numProp: 3, vertProperties: new Float32Array(verts), triVerts: new Uint32Array(tris) }));
}

/** A coil spring along +y with closed, ground ends. */
export function coil(r: number, wire: number, turns: number, length: number): Solid {
  const steps = Math.round(turns * 28);
  const points: Vec3[] = [];
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    // The end turns lie flat against each other; the working turns share out the rest of the length.
    const [dead, k] = [1 / turns, t * turns];
    const lift = k < 1 ? k * wire * 2 : k > turns - 1 ? length - 2 * wire - (turns - k) * wire * 2 : 2 * wire + ((t - dead) / (1 - 2 * dead)) * (length - 6 * wire);
    points.push([r * Math.cos(TAU * k), wire + lift, r * Math.sin(TAU * k)]);
  }
  return sweep(points, wire, { n: 10 }).trimByPlane([0, 1, 0], wire * 0.35).trimByPlane([0, -1, 0], -(length - wire * 0.35));
}

/** A solid from a distance function, positive inside: for castings whose walls blend into one another. */
export const cast = (inside: (p: Vec3) => number, bounds: Box, size: number): Solid => Manifold.levelSet(inside, bounds, size, 0, size * 0.01).simplify(size * 0.025);
/** Blends two distances with a fillet about `r` wide. */
export const blend = (a: number, b: number, r: number) => {
  const h = Math.max(r - Math.abs(a - b), 0) / r;
  return Math.max(a, b) + h * h * h * r * (1 / 6);
};
/** Where all the distances overlap, with the edges between them rounded about `r` wide, as a moulded edge is. */
export const meet = (r: number, ...d: number[]) => -d.reduce((a, b) => blend(a, -b, r), -1e3);
/** Distance inside a bar with round ends that tapers from one radius to another. */
export const limb = (p: Vec3, a: Vec3, b: Vec3, r1: number, r2 = r1) => {
  const [ab, ap] = [sub(b, a), sub(p, a)];
  const t = Math.max(0, Math.min(1, dot(ap, ab) / dot(ab, ab)));
  return r1 + (r2 - r1) * t - Math.hypot(...sub(ap, scale(ab, t)));
};

/* ---------- Fasteners and flanges ---------- */

const HEADS = new Map<string, Solid>();
/** A hexagon nut or bolt head standing on y = 0, with its washer and the end of its stud, for a thread of diameter `d`. */
export function nut(d: number, o: { stud?: number; washer?: boolean } = {}): Solid {
  const plain = loose();
  const key = `${d}:${o.stud}:${o.washer}:${plain}`;
  let made = HEADS.get(key);
  if (!made) {
    // Heavy hex proportions, ASME B18.2.2: width across flats 1.5 d + 3 mm, height d.
    const [flat, tall] = [1.5 * d + 0.003, 0.98 * d];
    const across = flat / Math.sqrt(3);
    const hex: Outline = Array.from({ length: 6 }, (_, i) => [across * Math.cos((TAU * i) / 6), across * Math.sin((TAU * i) / 6)]);
    const bar = prism("y", hex, 0, tall, { edge: 0 });
    const cone = turn("y", [[0, -0.01], [across * 1.2, -0.01], [across * 1.2, tall - across * 0.32], [flat / 2, tall], [0, tall]], { n: 24 });
    const base = o.washer === false || plain ? 0 : 0.14 * d;
    made = (plain ? bar : Manifold.intersection(bar, cone)).translate([0, base, 0]);
    if (base) made = fuse(made, rod("y", flat * 0.6, 0, base, { edge: 0, n: 20 }));
    if (o.stud) made = fuse(made, rod("y", d / 2, 0, tall + base + o.stud, { edge: d * 0.1, n: plain ? 8 : 12 }));
    HEADS.set(key, made);
  }
  return made;
}
/** Nuts on a ring round `axis` through a point, facing along it (`to` is +1 or -1). */
export function ring(d: number, count: number, r: number, axis: Axis, place: Vec3, to: 1 | -1, o: { stud?: number; washer?: boolean; first?: number } = {}): Solid[] {
  const dir: Vec3 = axis === "x" ? [to, 0, 0] : axis === "y" ? [0, to, 0] : [0, 0, to];
  return Array.from({ length: count }, (_, i) => {
    const a = deg(o.first ?? 180 / count) + (TAU * i) / count;
    const [c, s] = [r * Math.cos(a), r * Math.sin(a)];
    return face(nut(d, o), add(place, axis === "x" ? [0, c, s] : axis === "y" ? [c, 0, s] : [c, s, 0]), dir);
  });
}

/** ASME B16.5 class 600 weld-neck flanges by nominal size in inches, in metres. */
export const FLANGES: Record<number, { od: number; pipe: number; thick: number; circle: number; bolts: number; bolt: number; neck: number; long: number; raised: number }> = {
  2: { od: 0.165, pipe: 0.0603, thick: 0.0254, circle: 0.127, bolts: 8, bolt: 0.0159, neck: 0.084, long: 0.0731, raised: 0.0921 },
  4: { od: 0.273, pipe: 0.1143, thick: 0.0381, circle: 0.2159, bolts: 8, bolt: 0.0222, neck: 0.1524, long: 0.1016, raised: 0.1572 },
  6: { od: 0.3556, pipe: 0.1683, thick: 0.0478, circle: 0.2921, bolts: 12, bolt: 0.0254, neck: 0.2223, long: 0.1173, raised: 0.2159 },
  8: { od: 0.4191, pipe: 0.2191, thick: 0.0556, circle: 0.3493, bolts: 12, bolt: 0.0286, neck: 0.273, long: 0.1334, raised: 0.2699 },
  10: { od: 0.508, pipe: 0.273, thick: 0.0635, circle: 0.4318, bolts: 16, bolt: 0.0318, neck: 0.3429, long: 0.1524, raised: 0.3239 },
  12: { od: 0.5588, pipe: 0.3239, thick: 0.0667, circle: 0.489, bolts: 20, bolt: 0.0318, neck: 0.4, long: 0.1556, raised: 0.381 },
  16: { od: 0.6858, pipe: 0.4064, thick: 0.0762, circle: 0.6033, bolts: 20, bolt: 0.0381, neck: 0.4953, long: 0.1778, raised: 0.4699 },
  20: { od: 0.8128, pipe: 0.508, thick: 0.0889, circle: 0.7239, bolts: 24, bolt: 0.0413, neck: 0.6096, long: 0.1905, raised: 0.5842 },
  24: { od: 0.9398, pipe: 0.6096, thick: 0.1016, circle: 0.8382, bolts: 24, bolt: 0.0476, neck: 0.7176, long: 0.2032, raised: 0.6922 },
};
/** A weld-neck flange along +y: its raised face at y = 0, its neck ending `long` below. */
export function flange(inches: number): Solid {
  const f = FLANGES[inches]!;
  const wall = f.pipe / 2;
  const body = turn("y", [
    [0, 0], [f.raised / 2, 0], [f.raised / 2, -0.0064], [f.od / 2 - 0.002, -0.0064], [f.od / 2, -0.0084],
    [f.od / 2, -f.thick - 0.0044], [f.od / 2 - 0.002, -f.thick - 0.0064], [f.neck / 2, -f.thick - 0.0064], [wall + 0.004, -f.long * 0.85], [wall, -f.long], [0, -f.long],
  ]);
  // The studs fill their holes, so from a distance there is nothing to see of them.
  if (loose()) return body;
  return cut(body, ...Array.from({ length: f.bolts }, (_, i) => {
    const a = TAU * ((i + 0.5) / f.bolts);
    return bore("y", f.bolt / 2 + 0.0016, -f.thick - 0.02, 0.01, [(f.circle / 2) * Math.cos(a), 0, (f.circle / 2) * Math.sin(a)]);
  }));
}
/** Two flanges bolted face to face at a point, along a direction, with their gasket, studs and nuts. */
export function joint(inches: number, place: Vec3, along: Vec3): { steel: Solid; studs: Solid } {
  const f = FLANGES[inches]!;
  const gap = 0.0045;
  const one = flange(inches).translate([0, -gap / 2, 0]);
  const steel = fuse(one, one.mirror([0, 1, 0]), rod("y", f.raised / 2 - 0.004, -gap, gap, { edge: 0 }));
  const reach = gap / 2 + 0.0064 + f.thick;
  const studs: Solid[] = [];
  for (let i = 0; i < f.bolts; i++) {
    const a = TAU * ((i + 0.5) / f.bolts);
    const [x, z] = [(f.circle / 2) * Math.cos(a), (f.circle / 2) * Math.sin(a)];
    studs.push(nut(f.bolt, { washer: false, stud: f.bolt * 0.3 }).translate([x, reach, z]), nut(f.bolt, { washer: false, stud: f.bolt * 0.3 }).mirror([0, 1, 0]).translate([x, -reach, z]));
    studs.push(rod("y", f.bolt / 2, -reach, reach, { edge: 0, n: loose() ? 6 : 12, at: [x, 0, z] }));
  }
  return { steel: face(steel, place, along), studs: face(fuse(studs), place, along) };
}

/* ---------- Models ---------- */

/** Triangles that enclose nothing, such as a car's bodywork: nine numbers each, and the way every corner faces. */
export interface Skin {
  at: ArrayLike<number>;
  facing: ArrayLike<number>;
}
/** One piece of a model: solids fused into one, or left loose where they only touch. Or a skin, by what it is made of. */
export interface Piece {
  name: string;
  solid?: Solid;
  skin?: ReadonlyMap<Material, Skin>;
  /** Other pieces that shade this one. */
  shade: string[];
  /** Skips the shading of neighbours for a piece that moves. */
  moves: boolean;
}
export class Model {
  readonly pieces: Piece[] = [];
  /** Points other code needs, such as where a label goes. */
  readonly marks: Record<string, Vec3> = {};
  /** Where a piece's shade is finer than elsewhere, such as round a fitting on a wide plate: its grain there, metres. */
  fine?: (piece: string, x: number, y: number, z: number) => number | undefined;
  constructor(
    readonly name: string,
    /** How dirty the model is: 0 for a museum piece, 1 for a machine in a field. */
    readonly wear = 0.3,
  ) {}
  /** A piece that stands still. */
  still(name: string, ...solids: (Solid | Solid[])[]) {
    this.pieces.push({ name, solid: fuse(...solids), shade: [], moves: false });
    return this;
  }
  /** A piece the page moves or puts in several places: it is made about its own pivot at the origin. */
  moving(name: string, ...solids: (Solid | Solid[])[]) {
    this.pieces.push({ name, solid: fuse(...solids), shade: [], moves: true });
    return this;
  }
  /** A piece made of skins, which the page may put in several places. */
  skin(name: string, skin: ReadonlyMap<Material, Skin>) {
    this.pieces.push({ name, skin, shade: [], moves: true });
    return this;
  }
}

/**
 * Runs in the browser for afar.ts. Stands every place of the company at its own site with all its machines, and the town
 * and the farms round them; thins each shape as far as a mile's distance hides; then draws the lot from where the view
 * over the valley is seen, and from the sun, and keeps only the faces that show.
 */
import { MeshoptSimplifier } from "meshoptimizer/simplifier";
import * as THREE from "three";
import { farms } from "../land/farms";
import { fetchLand, SITES } from "../land/land";
import { CARS } from "../scene/cars";
import { fetchModel } from "../scene/model";
import type { Machines } from "../scene/machines";
import { allCrossings, bridges } from "../scene/bridges";
import { office, OFFICE } from "../scene/office";
import { gate } from "../scene/places/gate";
import { power } from "../scene/places/power";
import { station } from "../scene/places/station";
import { terminal } from "../scene/places/terminal";
import { BASE, EYES, SHOWN } from "../scene/places/valley-plan";
import { YARDS } from "../scene/places/yards";
import { V, type Kit, type Place } from "../scene/set";
import { SUN } from "../land/sun";
import { buildTown } from "../scene/town";

/** How far a shape may stray, metres: a tenth of a pixel at the nearest place. */
const STRAY = 0.12;
/** The same for a truck or a car, which is seen in no more detail but moves, so that a flaw would catch the eye. */
const CLOSE = 0.08;
/** Corners this different in the way they face are kept apart. */
const CREASE = Math.cos((40 * Math.PI) / 180);

/** The room the station's first engine and compressor take up, from its hall's own middle: along, up, across. */
const UNIT = [
  [-8.7, 4.1],
  [0.02, 4.9],
  [-3.2, 3.2],
] as const;
interface Soup {
  /** Nine numbers a triangle, in metres from the base place's middle; the same for the way each corner faces. */
  at: number[];
  out: number[];
  /** Three numbers a triangle: the square root of its colour. */
  colour: number[];
}

/** A shape thinned: its corners' places, and the way they face, triangle by triangle. */
function thinned(g: THREE.BufferGeometry, start: number, count: number, stray: number): { at: Float32Array; out: Float32Array } {
  const position = g.getAttribute("position") as THREE.BufferAttribute;
  const n = position.count;
  const place = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) place.set([position.getX(i), position.getY(i), position.getZ(i)], i * 3);
  const same = MeshoptSimplifier.generatePositionRemap(place, 3);
  const index = new Uint32Array(count);
  for (let i = 0; i < count; i++) index[i] = same[g.index ? g.index.getX(start + i) : start + i]!;
  const [kept] = MeshoptSimplifier.simplify(index, place, 3, 0, stray, ["ErrorAbsolute", "Prune"]);
  const at = new Float32Array(kept.length * 3);
  kept.forEach((v, i) => at.set(place.subarray(v * 3, v * 3 + 3), i * 3));
  // Faces about each corner, then each corner turned the way those round it lie, unless an edge comes between.
  const t = kept.length / 3;
  const face = new Float32Array(t * 3);
  const round = new Map<number, number[]>();
  const [a, b, c] = [V(), V(), V()];
  for (let i = 0; i < t; i++) {
    a.fromArray(at, i * 9);
    b.fromArray(at, i * 9 + 3).sub(a);
    c.fromArray(at, i * 9 + 6).sub(a);
    b.cross(c).toArray(face, i * 3);
    for (let k = 0; k < 3; k++) {
      const v = kept[i * 3 + k]!;
      const list = round.get(v);
      if (list) list.push(i);
      else round.set(v, [i]);
    }
  }
  const out = new Float32Array(kept.length * 3);
  for (let i = 0; i < t; i++) {
    a.fromArray(face, i * 3);
    const own = a.clone().normalize();
    for (let k = 0; k < 3; k++) {
      const sum = V();
      for (const f of round.get(kept[i * 3 + k]!)!) {
        b.fromArray(face, f * 3);
        if (own.dot(c.copy(b).normalize()) > CREASE) sum.add(b);
      }
      sum.normalize().toArray(out, (i * 3 + k) * 3);
    }
  }
  return { at, out };
}

const cache = new Map<string, { at: Float32Array; out: Float32Array }>();
function gather(root: THREE.Object3D, to: Soup, stray = STRAY) {
  root.updateWorldMatrix(true, true);
  const [m, one, normal, p] = [new THREE.Matrix4(), new THREE.Matrix4(), new THREE.Matrix3(), V()];
  const left = new Map<string, number>();
  root.traverseVisible((o) => {
    if (!(o instanceof THREE.Mesh) || o instanceof THREE.SkinnedMesh) return;
    const g = o.geometry as THREE.BufferGeometry;
    const paints = (Array.isArray(o.material) ? o.material : [o.material]) as THREE.MeshStandardMaterial[];
    const copies = o instanceof THREE.InstancedMesh ? o.count : 1;
    const groups = Array.isArray(o.material) && g.groups.length ? g.groups : [{ start: 0, count: g.index?.count ?? g.getAttribute("position").count, materialIndex: 0 }];
    const tint = g.getAttribute("tint") as THREE.BufferAttribute | undefined;
    for (const { start, count, materialIndex = 0 } of groups) {
      const paint = paints[materialIndex]!;
      // Wire, chain link, steam and people are finer than a pixel from here, or are not solid.
      if (!paint?.color || (paint.transparent && paint.opacity < 0.95) || paint.alphaTest > 0 || (!tint && !paint.name)) {
        left.set(paint?.name || paint?.type || "?", (left.get(paint?.name || paint?.type || "?") ?? 0) + (count / 3) * copies);
        continue;
      }
      const key = `${g.uuid} ${start} ${stray}`;
      let shape = cache.get(key);
      if (!shape && tint) {
        // Buildings' faces are flat and few, and every one has its own colour.
        const [position, facing, index] = [g.getAttribute("position"), g.getAttribute("normal"), g.index!];
        const read = (of: THREE.BufferAttribute | THREE.InterleavedBufferAttribute) => Float32Array.from({ length: count * 3 }, (_, i) => of.getComponent(index.getX(start + Math.floor(i / 3)), i % 3));
        shape = { at: read(position), out: read(facing) };
      }
      if (!shape) shape = thinned(g, start, count, stray);
      cache.set(key, shape);
      const flat = paint.color.clone().multiplyScalar(1 - 0.45 * (paint.metalness ?? 0));
      const own = new THREE.Color();
      for (let i = 0; i < copies; i++) {
        m.copy(o.matrixWorld);
        if (o instanceof THREE.InstancedMesh) {
          o.getMatrixAt(i, one);
          m.multiply(one);
        }
        normal.getNormalMatrix(m);
        own.copy(flat);
        if (o instanceof THREE.InstancedMesh && o.instanceColor) own.multiply(new THREE.Color().fromBufferAttribute(o.instanceColor, i));
        const root3 = [own.r, own.g, own.b].map(Math.sqrt);
        for (let k = 0; k < shape.at.length; k += 3) {
          p.fromArray(shape.at, k).applyMatrix4(m);
          if (!Number.isFinite(p.x + p.y + p.z)) {
            const chain: string[] = [];
            for (let up: THREE.Object3D | null = o; up; up = up.parent) chain.unshift(up.name || up.type);
            throw Error(`${chain.join(" / ")}, painted ${paint.name}, copy ${i}: a corner stands nowhere`);
          }
          to.at.push(p.x, p.y, p.z);
          p.fromArray(shape.out, k).applyMatrix3(normal).normalize();
          to.out.push(p.x, p.y, p.z);
          if (k % 9) continue;
          if (tint) {
            const v = g.index!.getX(start + k / 3);
            to.colour.push(tint.getX(v), tint.getY(v), tint.getZ(v));
          } else to.colour.push(root3[0]!, root3[1]!, root3[2]!);
        }
      }
    }
  });
  if (left.size) console.log("left out:", [...left].map(([k, v]) => `${k} ${Math.round(v)}`).join(", "));
}

/** Looks at one thing from all round it, level and from above, about as finely as it is ever drawn. */
function around(soup: Soup, fine = 64): [THREE.Camera, number, number][] {
  const box = new THREE.Box3().setFromArray(soup.at);
  const [middle, half] = [box.getCenter(V()), box.getSize(V()).length() / 2];
  return [8, 24, 50].flatMap((up) =>
    Array.from({ length: 16 }, (_, i): [THREE.Camera, number, number] => {
      const [a, e] = [(i / 16) * 2 * Math.PI, THREE.MathUtils.degToRad(up)];
      const c = new THREE.OrthographicCamera(-half, half, half, -half, 1, 6 * half);
      c.position.set(Math.cos(e) * Math.cos(a), Math.sin(e), Math.cos(e) * Math.sin(a)).multiplyScalar(3 * half).add(middle);
      c.lookAt(middle);
      return [c, fine, fine];
    }),
  );
}
/** Draws every triangle in a colour that is its number, and marks those that show. */
function showing(soup: Soup, cameras: [THREE.Camera, number, number][]): Uint8Array {
  const count = soup.at.length / 9;
  const seen = new Uint8Array(count);
  const renderer = new THREE.WebGLRenderer({ antialias: false });
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(soup.at), 3));
  const material = new THREE.ShaderMaterial({
    side: THREE.DoubleSide,
    glslVersion: THREE.GLSL3,
    vertexShader: "flat out int number;\nvoid main() { number = gl_VertexID / 3 + 1; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
    fragmentShader: "flat in int number;\nout vec4 colour;\nvoid main() { colour = vec4(float(number & 255), float((number >> 8) & 255), float((number >> 16) & 255), float((number >> 24) & 255)) / 255.0; }",
  });
  const mesh = new THREE.Mesh(g, material);
  mesh.frustumCulled = false;
  const scene = new THREE.Scene();
  scene.add(mesh);
  renderer.setClearColor(0, 0);
  for (const [camera, w, h] of cameras) {
    const target = new THREE.WebGLRenderTarget(w, h, { minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, depthTexture: new THREE.DepthTexture(w, h, THREE.FloatType) });
    camera.updateMatrixWorld();
    renderer.setRenderTarget(target);
    renderer.clear();
    renderer.render(scene, camera);
    const row = new Uint8Array(w * 256 * 4);
    for (let y = 0; y < h; y += 256) {
      const rows = Math.min(256, h - y);
      renderer.readRenderTargetPixels(target, 0, y, w, rows, row);
      const ids = new Uint32Array(row.buffer, 0, w * rows);
      for (const id of ids) if (id) seen[id - 1] = 1;
    }
    target.depthTexture!.dispose();
    target.dispose();
  }
  renderer.dispose();
  renderer.forceContextLoss();
  return seen;
}

interface Packed {
  name: string;
  low: number[];
  span: number[];
  place: string;
  look: string;
  index: string;
}
/** Sixteen bits for a place, five and a sign for a direction, six for a colour. Corners that agree in all of it are one. */
function pack(name: string, soup: Soup, seen: ArrayLike<number> = new Uint8Array(soup.at.length / 9).fill(1)): Packed {
  const span = [0, 1, 2].map((k) => {
    let [low, high] = [Infinity, -Infinity];
    for (let i = 0; i < seen.length; i++) if (seen[i]) for (let j = k; j < 9; j += 3) ((low = Math.min(low, soup.at[i * 9 + j]!)), (high = Math.max(high, soup.at[i * 9 + j]!)));
    return [low, high - low || 1] as const;
  });
  const known = new Map<string, number>();
  const place: number[] = [];
  const look: number[] = [];
  const index: number[] = [];
  for (let i = 0; i < seen.length; i++) {
    if (!seen[i]) continue;
    const three = [0, 1, 2].map((c) => {
      const at = [0, 1, 2].map((k) => Math.round(((soup.at[i * 9 + c * 3 + k]! - span[k]![0]) / span[k]![1]) * 65535));
      const out = [0, 1, 2].map((k) => Math.round(soup.out[i * 9 + c * 3 + k]! * 31) * 4);
      const colour = [0, 1, 2].map((k) => Math.round(soup.colour[i * 3 + k]! * 51) * 5);
      const key = [...at, ...out, ...colour].join();
      let v = known.get(key);
      if (v === undefined) {
        known.set(key, (v = place.length / 4));
        place.push(...at, 0);
        look.push(...out.map((n) => n & 255), 0, ...colour, 0);
      }
      return v;
    });
    if (new Set(three).size === 3) index.push(...three);
  }
  console.log(`${name}: ${seen.length.toLocaleString("en-US")} triangles, ${(index.length / 3).toLocaleString("en-US")} kept`);
  const text = (a: ArrayBufferView) => {
    const bytes = new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
    let s = "";
    for (let i = 0; i < bytes.length; i += 8192) s += String.fromCharCode(...bytes.subarray(i, i + 8192));
    return btoa(s);
  };
  return { name, low: span.map((s) => s[0]), span: span.map((s) => s[1]), place: text(Uint16Array.from(place)), look: text(Uint8Array.from(look)), index: text(Uint32Array.from(index)) };
}

export async function start(machines: Machines) {
  await MeshoptSimplifier.ready;
  const land = await fetchLand();
  const kit: Kit = { land, machines, wind: machines.open("wind"), model: fetchModel, settle: true };
  const base = SITES[BASE].at;
  const places: Place[] = [await terminal(kit), await power(kit, { whole: true }), await station(kit, { whole: true }), await gate(kit)];
  const level: Record<string, number> = {};
  for (const p of places) {
    p.grade!(await land.approach(p.site));
    level[p.site] = p.level;
  }
  const pieces: Packed[] = [];
  // One truck, its tractor and its trailer each about its own rear axles. None stands in the still picture.
  for (const name of ["tractor", "trailer"]) {
    const all = places[0]!.group.getObjectsByProperty("name", name);
    const [one, stage] = [all[0]!.clone(), new THREE.Group()];
    one.position.set(0, 0, 0);
    one.rotation.set(0, 0, 0);
    stage.add(one);
    const own: Soup = { at: [], out: [], colour: [] };
    gather(stage, own, CLOSE);
    pieces.push(pack(name, own, showing(own, around(own))));
    for (const o of all) o.visible = false;
  }
  // One of the station's engines with its compressor, by itself: the opening scene stands it on the map.
  const [small, whole] = [0, 1].map((): Soup => ({ at: [], out: [], colour: [] })) as [Soup, Soup];
  const hall = places[2]!.group;
  gather(hall, whole, 0.09);
  for (let t = 0; t < whole.at.length; t += 9) {
    if (![0, 1, 2].every((k) => [0, 3, 6].every((c) => whole.at[t + c + k]! - hall.position.getComponent(k) > UNIT[k]![0] && whole.at[t + c + k]! - hall.position.getComponent(k) < UNIT[k]![1]))) continue;
    for (let i = t; i < t + 9; i++) small.at.push(whole.at[i]!), small.out.push(whole.out[i]!);
    small.colour.push(...whole.colour.slice(t / 3, t / 3 + 3));
  }
  const mini = [pack("station", small, showing(small, around(small, 150)))];
  const models = await fetchModel("cars");
  for (const kind of CARS)
    for (const part of ["body", "rest"]) {
      const own: Soup = { at: [], out: [], colour: [] };
      gather(models.mesh(`${kind} small ${part}`), own, CLOSE);
      // Each car is painted as it is put on the road.
      if (part === "body") own.colour.fill(1);
      pieces.push(pack(`${kind} small ${part}`, own));
    }
  const marks = Object.fromEntries(CARS.flatMap((kind) => ["front", "rear"].map((end) => [`${kind} ${end}`, models.marks[`${kind} ${end}`]!.toArray()])));
  const soup: Soup = { at: [], out: [], colour: [] };
  const count = () => soup.at.length / 9;
  for (const p of places) {
    const at = SITES[p.site].at;
    p.group.position.set(at[0] - base[0], p.level - level[BASE]!, at[1] - base[1]);
    const before = count();
    gather(p.group, soup);
    console.log(`${p.site}: ${(count() - before).toLocaleString("en-US")} triangles thinned`);
  }
  const [data, plant, things, ground] = await Promise.all([land.town(), fetchModel("office-yard"), fetchModel("furniture"), land.approach("town")]);
  // The company's own building takes the lot of three that the survey found.
  const [ox, oz] = [SITES.town.at[0] + OFFICE.at[0], SITES.town.at[1] + OFFICE.at[1]];
  const home = office(plant, things);
  home.group.position.set(ox - base[0], ground.height(ox, oz) - level[BASE]! + 0.02, oz - base[1]);
  home.group.rotation.y = -OFFICE.turn;
  gather(home.group, soup);
  for (const p of places) for (const [name, v] of Object.entries(p.marks)) marks[name] = v.clone().add(p.group.position).toArray();
  for (const [name, v] of Object.entries(home.marks)) marks[name] = home.group.localToWorld(v.clone()).toArray();
  // The control room is in the office, a floor below its roof.
  marks.screens = [marks.roof![0], marks.roof![1] - 4, marks.roof![2]];
  const crossed = allCrossings(land);
  gather(bridges(land, crossed, base, level[BASE]!).mesh(), soup);
  console.log(`${crossed.length} bridges`);
  const free = (x: number, z: number) => !Object.values(YARDS).some((y) => y.keep(x, z));
  const all = { ...data, blocks: [...data.blocks.filter((b) => !(OFFICE.houses as readonly number[]).includes(b.house)), ...farms(land, free)] };
  const before = count();
  const town = buildTown(land, all, { at: base, level: level[BASE]!, eye: [1e6, 1e6], reach: 9000 });
  gather(town.group, soup);
  console.log(`${all.blocks.length} buildings: ${(count() - before).toLocaleString("en-US")} triangles`);

  const cameras: [THREE.Camera, number, number][] = [];
  for (const { eye, look, fov } of EYES)
    for (const [dx, dy] of [[0, 0], [60, 10], [-60, -10]] as const) {
      const c = new THREE.PerspectiveCamera(fov, 2.4, 30, 12_000);
      c.position.set(eye[0] + dx, eye[1] + dy, eye[2] - dx);
      c.lookAt(...look);
      cameras.push([c, 5120, Math.round(5120 / 2.4)]);
    }
  const [h, b] = [THREE.MathUtils.degToRad(SUN.height), THREE.MathUtils.degToRad(SUN.bearing)];
  const sun = V(Math.cos(h) * Math.sin(b), Math.sin(h), -Math.cos(h) * Math.cos(b));
  const from = (at: THREE.Vector3, half: number) => {
    const c = new THREE.OrthographicCamera(-half, half, half, -half, 10, 12_000);
    c.position.copy(at).addScaledVector(sun, 6000);
    c.lookAt(at);
    cameras.push([c, 4096, 4096]);
  };
  for (const p of places) from(p.group.position, 190);
  from(V(...SHOWN.at), SHOWN.reach);
  const seen = showing(soup, cameras);

  pieces.push(pack("still", soup, seen));
  const files: Record<string, { pieces: Packed[]; marks: typeof marks }> = { valley: { pieces, marks }, mini: { pieces: mini, marks: {} } };
  return files;
}
export const open = async () => {
  const { Machines } = await import("../scene/machines");
  const r = await fetch("/machines/dist/machines.wasm");
  if (!r.ok) throw new Error(`machines.wasm: ${r.status}`);
  return start(await Machines.from(await r.arrayBuffer()));
};

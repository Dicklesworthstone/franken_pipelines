/**
 * Chain-link fence: 2.1 m of 2 in mesh on 2 3/8 in posts every 3 m, a top rail, and three strands of barbed wire on arms
 * that lean out (ASTM F567 and F2611). The mesh is a picture of the weave, which up close shows each wire and from far
 * off thins to the share of the view that the wire really covers.
 */
import * as THREE from "three";
import { material } from "./material";

const HIGH = 2.13;
let weave: THREE.MeshStandardMaterial | undefined;
function mesh(): THREE.MeshStandardMaterial {
  if (weave) return weave;
  const n = 128;
  const levels: { data: Uint8Array; width: number; height: number }[] = [];
  // Wire of 3.8 mm in a 50 mm diamond; each smaller picture is the average of the one before.
  let last = new Float32Array(n * n * 4);
  for (let j = 0; j < n; j++)
    for (let i = 0; i < n; i++) {
      const [u, v] = [(i + 0.5) / n, (j + 0.5) / n];
      const a = Math.abs(((u + v + 0.5) % 1) - 0.5);
      const b = Math.abs(((u - v + 1.5) % 1) - 0.5);
      const d = Math.min(a, b) * Math.SQRT1_2 * 0.0707;
      const over = a < b === (u + v) % 2 < 1;
      const o = (j * n + i) * 4;
      const round = Math.sqrt(Math.max(0, 1 - (d / 0.0019) ** 2));
      const lit = 0.42 + 0.5 * round * (over ? 1 : 0.85);
      last.set([lit, lit, lit * 1.02, d < 0.0019 ? 1 : 0], o);
    }
  for (let w = n; w >= 1; w >>= 1) {
    levels.push({ data: Uint8Array.from(last, (x) => Math.round(Math.min(1, x) * 255)), width: w, height: w });
    if (w === 1) break;
    const half = w >> 1;
    const next = new Float32Array(half * half * 4);
    for (let j = 0; j < half; j++)
      for (let i = 0; i < half; i++) {
        const sum = [0, 0, 0, 0];
        for (const [x, y] of [[0, 0], [1, 0], [0, 1], [1, 1]] as const) {
          const o = ((2 * j + y) * w + 2 * i + x) * 4;
          const alpha = last[o + 3]!;
          for (let c = 0; c < 3; c++) sum[c] = sum[c]! + last[o + c]! * (alpha + 1e-4);
          sum[3] = sum[3]! + alpha;
        }
        const at = (j * half + i) * 4;
        for (let c = 0; c < 3; c++) next[at + c] = sum[c]! / (sum[3]! + 4e-4);
        next[at + 3] = sum[3]! / 4;
      }
    last = next;
  }
  const map = new THREE.DataTexture(levels[0]!.data, n, n);
  map.mipmaps = levels as unknown as typeof map.mipmaps;
  map.wrapS = map.wrapT = THREE.RepeatWrapping;
  map.magFilter = THREE.LinearFilter;
  map.minFilter = THREE.LinearMipmapLinearFilter;
  map.anisotropy = 8;
  map.needsUpdate = true;
  weave = new THREE.MeshStandardMaterial({ map, transparent: true, metalness: 0.55, roughness: 0.5, side: THREE.DoubleSide, depthWrite: false });
  return weave;
}

type P = readonly [x: number, z: number];
/** A fence along a line of corners. `ground` answers its height; gaps are left by giving more than one line. */
export function fence(lines: readonly (readonly P[])[], ground: (x: number, z: number) => number = () => 0): THREE.Group {
  const out = new THREE.Group();
  const posts: { x: number; z: number; big: boolean; way: P }[] = [];
  const place: number[] = [];
  const uv: number[] = [];
  const normal: number[] = [];
  const index: number[] = [];
  const rods: { a: THREE.Vector3; b: THREE.Vector3; r: number }[] = [];
  for (const line of lines)
    for (let i = 0; i + 1 < line.length; i++) {
      const [a, b] = [line[i]!, line[i + 1]!];
      const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
      const n = Math.max(1, Math.round(long / 3));
      const way: P = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
      for (let k = 0; k <= n; k++) {
        const [x, z] = [a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n];
        if (k < n || i + 2 === line.length) posts.push({ x, z, big: k === 0 || k === n, way });
        if (k === n) continue;
        const [x2, z2] = [a[0] + ((b[0] - a[0]) * (k + 1)) / n, a[1] + ((b[1] - a[1]) * (k + 1)) / n];
        const [y, y2] = [ground(x, z), ground(x2, z2)];
        const at = place.length / 3;
        place.push(x, y + 0.04, z, x2, y2 + 0.04, z2, x2, y2 + HIGH, z2, x, y + HIGH, z);
        const [s, t] = [(k * long) / n / 0.0707, ((k + 1) * long) / n / 0.0707];
        uv.push(s, 0, t, 0, t, HIGH / 0.0707, s, HIGH / 0.0707);
        for (let c = 0; c < 4; c++) normal.push(-way[1], 0, way[0]);
        index.push(at, at + 1, at + 2, at, at + 2, at + 3);
        rods.push({ a: new THREE.Vector3(x, y + HIGH, z), b: new THREE.Vector3(x2, y2 + HIGH, z2), r: 0.021 });
        // Out is to the right of the way the line runs.
        for (const h of [0.12, 0.22, 0.32]) rods.push({ a: new THREE.Vector3(x - way[1] * h * 0.9, y + HIGH + h, z + way[0] * h * 0.9), b: new THREE.Vector3(x2 - way[1] * h * 0.9, y2 + HIGH + h, z2 + way[0] * h * 0.9), r: 0.0028 });
      }
    }
  for (const p of posts) {
    const y = ground(p.x, p.z);
    rods.push({ a: new THREE.Vector3(p.x, y - 0.1, p.z), b: new THREE.Vector3(p.x, y + HIGH + 0.03, p.z), r: p.big ? 0.037 : 0.03 });
    rods.push({ a: new THREE.Vector3(p.x, y + HIGH, p.z), b: new THREE.Vector3(p.x - p.way[1] * 0.31, y + HIGH + 0.345, p.z + p.way[0] * 0.31), r: 0.012 });
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(place, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(normal, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setIndex(index);
  const links = new THREE.Mesh(g, mesh());
  links.renderOrder = 2;
  links.receiveShadow = true;
  const bar = new THREE.CylinderGeometry(1, 1, 1, 8).translate(0, 0.5, 0);
  bar.deleteAttribute("uv");
  bar.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(bar.attributes.position!.count * 4), 4, true));
  const all = new THREE.InstancedMesh(bar, material("galvanized"), rods.length);
  const [m, q, up, d] = [new THREE.Matrix4(), new THREE.Quaternion(), new THREE.Vector3(0, 1, 0), new THREE.Vector3()];
  rods.forEach(({ a, b, r }, i) => {
    d.subVectors(b, a);
    const l = d.length();
    all.setMatrixAt(i, m.compose(a, q.setFromUnitVectors(up, d.divideScalar(l)), new THREE.Vector3(r, l, r)));
  });
  all.castShadow = all.receiveShadow = true;
  all.computeBoundingSphere();
  out.add(all, links);
  return out;
}

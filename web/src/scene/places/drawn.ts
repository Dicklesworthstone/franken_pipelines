/**
 * The same valley as a drawing: the survey's contours every ten metres over a grid of a hundred, the company's places and
 * the buildings round them by their edges, and its lines bright. What the gym's simulated company looks like.
 */
import * as THREE from "three";
import { ROUTES, SITES, SQUARE, WIDE, type Heights, type Land } from "../../land/land";
import { fetchAfar } from "../afar";
import { BASE } from "./valley-plan";
import { YARDS } from "./yards";

/** The dark behind the lines. */
export const INK = 0x05080c;

function sheet(h: Heights, side: number, at: readonly [number, number], level: number, inner = 0): THREE.BufferGeometry {
  const n = h.count;
  const g = new THREE.BufferGeometry();
  const place = new Float32Array(n * n * 3);
  // Contours are drawn over the lie of the land, not over its last foot of bumps.
  let eased: ArrayLike<number> = h.h;
  for (const [a, b] of [[1, 0], [0, 1]] as const) {
    const from = eased;
    const at = (i: number, j: number) => from[Math.min(n - 1, Math.max(0, j)) * n + Math.min(n - 1, Math.max(0, i))]!;
    eased = Float32Array.from({ length: n * n }, (_, k) => {
      const [i, j] = [k % n, Math.floor(k / n)];
      return [1, 4, 7, 8, 7, 4, 1].reduce((s, w, q) => s + w * at(i + a * (q - 3), j + b * (q - 3)), 0) / 32;
    });
  }
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) place.set([(i / (n - 1) - 0.5) * side - at[0], eased[j * n + i]! - level, (j / (n - 1) - 0.5) * side - at[1]], (j * n + i) * 3);
  const index: number[] = [];
  const out = (i: number, j: number) => Math.max(Math.abs(i / (n - 1) - 0.5), Math.abs(j / (n - 1) - 0.5)) * side;
  for (let j = 0; j + 1 < n; j++)
    for (let i = 0; i + 1 < n; i++) {
      if (inner && Math.max(out(i, j), out(i + 1, j + 1)) < inner / 2) continue;
      const k = j * n + i;
      index.push(k, k + n, k + 1, k + 1, k + n, k + n + 1);
    }
  g.setAttribute("position", new THREE.BufferAttribute(place, 3));
  g.setIndex(index);
  return g;
}
function ruled(colour: THREE.Color): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    uniforms: { uInk: { value: new THREE.Color(INK) }, uLine: { value: colour } },
    vertexShader: "varying vec3 vAt;\nvarying float vFar;\nvoid main() { vAt = position; vec4 p = modelViewMatrix * vec4(position, 1.0); vFar = length(p.xyz); gl_Position = projectionMatrix * p; }",
    fragmentShader: `uniform vec3 uInk, uLine;
varying vec3 vAt;
varying float vFar;
float rule(float v, float wide) {
  float w = fwidth(v);
  float d = abs(fract(v - 0.5) - 0.5) / max(w, 1e-6);
  return (1.0 - smoothstep(wide - 0.6, wide + 0.6, d)) * (1.0 - smoothstep(0.25, 0.6, w));
}
void main() {
  float grid = max(rule(vAt.x / 100.0, 0.5), rule(vAt.z / 100.0, 0.5)) * 0.26;
  float level = rule(vAt.y / 10.0, 0.7) * 0.62 + rule(vAt.y / 50.0, 1.0) * 0.5;
  float fade = exp(-vFar * 0.00019);
  gl_FragColor = vec4(uInk + uLine * min(1.0, grid + level) * fade + uLine * 0.004, 1.0);
  #include <colorspace_fragment>
}`,
    polygonOffset: true,
    polygonOffsetFactor: 1,
    polygonOffsetUnits: 1,
  });
}

export async function drawn(land: Land, hue = 0xff86b8): Promise<{ group: THREE.Group; marks: Record<string, THREE.Vector3> }> {
  const at = SITES[BASE].at;
  const [afar, near] = await Promise.all([fetchAfar(), land.approach(BASE)]);
  const level = YARDS[BASE].grade(near);
  const group = new THREE.Group();
  const colour = new THREE.Color(hue);
  const ground = ruled(colour);
  // Everything built stands on finer ground than this sheet, so the sheet is let down a little and hides none of it.
  const inner = new THREE.Mesh(sheet(land.far, SQUARE.side, at, level), ground);
  inner.position.y = -1.2;
  const outer = new THREE.Mesh(sheet(land.horizon, WIDE, at, level, SQUARE.side * 0.99), ground);
  outer.position.y = -3;
  group.add(inner, outer);

  const still = afar.mesh("still");
  still.material = new THREE.MeshBasicMaterial({ color: INK, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1, side: THREE.DoubleSide });
  group.add(still, new THREE.LineSegments(new THREE.EdgesGeometry(still.geometry, 28), new THREE.LineBasicMaterial({ color: colour, toneMapped: false, transparent: true, opacity: 0.8 })));

  // The company's lines, a ribbon wide enough to be seen from here.
  const bright = new THREE.MeshBasicMaterial({ color: colour.clone().lerp(new THREE.Color(0xffffff), 0.35), toneMapped: false });
  for (const { line } of Object.values(ROUTES)) {
    const points: THREE.Vector3[] = [];
    for (let i = 0; i + 1 < line.length; i++) {
      const [a, b] = [line[i]!, line[i + 1]!];
      const n = Math.max(1, Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / 20));
      for (let k = 0; k < n; k++) {
        const [x, z] = [a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n];
        points.push(new THREE.Vector3(x - at[0], land.height(x, z) - level + 4, z - at[1]));
      }
    }
    if (points.length > 1) group.add(new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points), points.length * 2, 3, 6), bright));
  }
  return { group, marks: afar.marks };
}

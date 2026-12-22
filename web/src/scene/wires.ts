/**
 * Wires, and the overhead line they make. A wire is a ribbon that faces the eye. It is never drawn thinner than a pixel;
 * where it really covers less of one it is fainter by as much, so a line two miles off looks as it does from a hill.
 */
import * as THREE from "three";
import { lattice, sag, TOWER } from "../models/power-plan";
import type { Machine } from "./machines";
import type { Model } from "./model";

const SPANS = 6;
export interface Strand {
  points: THREE.Vector3[];
  /** Radius, metres. */
  r: number;
  /** For a wire that swings: how far each point hangs below the line it swings about, which of the solver's spans moves it, and the next one, with its share. */
  hang?: { below: number; span: number; next: number; share: number }[];
}
/** Many strands in one draw. `swing` is shared by all that hang. */
export function strands(list: readonly Strand[], colour: string, swing = { value: new Float32Array(SPANS) }, metal = 0.6): THREE.Mesh {
  const place: number[] = [];
  const along: number[] = [];
  const more: number[] = [];
  const hung: number[] = [];
  const index: number[] = [];
  const d = new THREE.Vector3();
  for (const { points, r, hang } of list)
    points.forEach((p, i) => {
      d.subVectors(points[Math.min(points.length - 1, i + 1)]!, points[Math.max(0, i - 1)]!).normalize();
      const h = hang?.[i];
      const at = place.length / 3;
      for (const side of [-1, 1]) {
        place.push(p.x, p.y, p.z);
        along.push(d.x, d.y, d.z);
        more.push(side, r);
        hung.push(h?.below ?? 0, h?.span ?? 0, h?.next ?? 0, h?.share ?? 0);
      }
      if (i) index.push(at - 2, at - 1, at + 1, at - 2, at + 1, at);
    });
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(place, 3));
  g.setAttribute("along", new THREE.Float32BufferAttribute(along, 3));
  g.setAttribute("more", new THREE.Float32BufferAttribute(more, 2));
  g.setAttribute("hung", new THREE.Float32BufferAttribute(hung, 4));
  g.setIndex(index);
  g.computeBoundingSphere();
  const size = { value: new THREE.Vector2(1, 1) };
  const uniforms = { ...THREE.UniformsUtils.clone(THREE.UniformsLib.lights), ...THREE.UniformsUtils.clone(THREE.UniformsLib.fog), uColour: { value: new THREE.Color(colour) }, uMetal: { value: metal }, uSwing: swing, uSize: size };
  const m = new THREE.ShaderMaterial({
    uniforms,
    lights: true,
    fog: true,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    vertexShader: `
attribute vec3 along; attribute vec2 more; attribute vec4 hung;
uniform float uSwing[${SPANS}]; uniform vec2 uSize;
varying vec3 vAcross; varying vec3 vEye; varying float vSide; varying float vCover;
#include <fog_pars_vertex>
void main() {
  float a = mix(uSwing[int(hung.y)], uSwing[int(hung.z)], hung.w);
  vec3 p = position + hung.x * vec3(sin(a), 1.0 - cos(a), 0.0);
  vec4 mvPosition = modelViewMatrix * vec4(p, 1.0);
  vec3 d = normalize(normalMatrix * along);
  vec3 across = cross(d, normalize(mvPosition.xyz));
  across /= max(1e-4, length(across));
  float pixel = 2.0 * max(0.01, -mvPosition.z) / (projectionMatrix[1][1] * uSize.y);
  float half_ = max(more.y, 0.62 * pixel);
  vCover = more.y / half_;
  mvPosition.xyz += across * more.x * half_;
  vAcross = across; vSide = more.x; vEye = normalize(-mvPosition.xyz);
  gl_Position = projectionMatrix * mvPosition;
  #include <fog_vertex>
}`,
    fragmentShader: `
uniform vec3 uColour; uniform float uMetal;
varying vec3 vAcross; varying vec3 vEye; varying float vSide; varying float vCover;
#include <common>
#include <lights_pars_begin>
#include <fog_pars_fragment>
void main() {
  vec3 light = vec3(0.0);
  // The round of the wire, taken at three places across it so that a hair-thin one is lit as the whole of it would be.
  for (int i = -1; i <= 1; i++) {
    float s = clamp(mix(float(i) * 0.7, vSide, smoothstep(0.7, 1.0, vCover)), -0.98, 0.98);
    vec3 n = normalize(vAcross * s + vEye * sqrt(1.0 - s * s));
    #if NUM_DIR_LIGHTS > 0
      vec3 to = directionalLights[0].direction;
      float lit = max(0.0, dot(n, to));
      float glint = pow(max(0.0, dot(n, normalize(to + vEye))), 24.0) * uMetal;
      light += directionalLights[0].color * (lit * RECIPROCAL_PI + glint * 0.5);
    #endif
    // Sky from above, ground from below.
    float up = (viewMatrix * vec4(0.0, 1.0, 0.0, 0.0)).y * n.y * 0.5 + 0.5;
    light += mix(vec3(0.17, 0.16, 0.12), vec3(0.42, 0.52, 0.68), up);
  }
  gl_FragColor = vec4(uColour * light / 3.0, vCover);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
  #include <fog_fragment>
}`,
  });
  const mesh = new THREE.Mesh(g, m);
  mesh.renderOrder = 3;
  mesh.frustumCulled = false;
  mesh.onBeforeRender = (renderer) => void renderer.getDrawingBufferSize(size.value);
  // Uniforms from the lights library are copied when made, so point the shared one back at its owner.
  m.uniforms.uSwing = swing;
  return mesh;
}
/** A wire hung slack between two points, `drop` metres below their middle. */
export function slack(a: THREE.Vector3, b: THREE.Vector3, drop: number, r: number = TOWER.wire.r, n = 14): Strand {
  return { r, points: Array.from({ length: n + 1 }, (_, i) => a.clone().lerp(b, i / n).setY(a.y + ((b.y - a.y) * i) / n - drop * 4 * (i / n) * (1 - i / n))) };
}

/** Where a phase of the line begins, on the yard's last frame. */
export type Start = THREE.Vector3;
const ALUMINIUM = "#a4a8a9";
const STEEL = "#8d9395";
const L = TOWER.string.long;

/**
 * The line over the country: towers where the ground lets them stand, wires that hang as their weight and pull make them,
 * and the wind's swing in both wires and strings. Near towers are the real steelwork; far ones are the same bars, thinner
 * than a pixel.
 */
export class Line {
  readonly group = new THREE.Group();
  private readonly swing = { value: new Float32Array(SPANS) };
  private readonly at: number[];
  private strings: { mesh: THREE.InstancedMesh; hung: { i: number; at: THREE.Vector3; before: number; after: number }[] } | undefined;
  private readonly m = new THREE.Matrix4();
  private readonly q = new THREE.Quaternion();
  constructor(
    private readonly model: Model,
    private readonly route: readonly (readonly [number, number])[],
    private readonly starts: readonly Start[],
    private readonly wind: Machine,
    /** Towers further from the middle than this are drawn as thin bars. */
    private readonly near = 620,
  ) {
    this.at = Array.from({ length: SPANS }, (_, i) => wind.index(`span${i}`));
  }
  /** Sets the towers on the ground and strings the wires. */
  stand(ground: (x: number, z: number) => number) {
    const { group, route, starts, model } = this;
    group.clear();
    const towers: { x: number; z: number; y: number; ends: boolean; turn: number }[] = [];
    route.forEach(([x, z], i) => {
      const next = route[i + 1];
      const last = route[i - 1];
      const way = (a: readonly [number, number], b: readonly [number, number]) => new THREE.Vector2(b[0] - a[0], b[1] - a[1]).normalize();
      // At a corner the tower faces half way round it.
      const facing = new THREE.Vector2();
      if (next) facing.add(way([x, z], next));
      if (last) facing.add(way(last, [x, z]));
      towers.push({ x, z, y: ground(x, z), ends: true, turn: Math.atan2(-facing.y, facing.x) });
      if (!next) return;
      const long = Math.hypot(next[0] - x, next[1] - z);
      const n = Math.ceil(long / TOWER.span);
      const w = way([x, z], next);
      for (let k = 1; k < n; k++) {
        const [px, pz] = [x + ((next[0] - x) * k) / n, z + ((next[1] - z) * k) / n];
        towers.push({ x: px, z: pz, y: ground(px, pz), ends: false, turn: Math.atan2(-w.y, w.x) });
      }
    });
    const eyes = TOWER.arms.flatMap((arm) => [-1, 1].map((s) => new THREE.Vector3(0, arm.y, s * arm.out)));
    const up = new THREE.Vector3(0, 1, 0);
    const put = (t: (typeof towers)[number], p: THREE.Vector3) => p.clone().applyAxisAngle(up, t.turn).add(new THREE.Vector3(t.x, t.y, t.z));
    const close = towers.filter((t) => Math.hypot(t.x, t.z) < this.near);
    const steel = model.copies("tower", close.length);
    close.forEach((t, i) => steel.setMatrixAt(i, this.m.makeRotationY(t.turn).setPosition(t.x, t.y, t.z)));
    steel.instanceMatrix.needsUpdate = true;
    steel.computeBoundingSphere();
    group.add(steel);
    const bars = lattice();
    const thin: Strand[] = towers.filter((t) => !close.includes(t)).flatMap((t) => bars.map((b) => ({ r: b.size * 0.6, points: [put(t, new THREE.Vector3(...b.a)), put(t, new THREE.Vector3(...b.b))] })));
    // Wires. On a tower the line passes straight through, each hangs from an upright string; where it ends or turns,
    // strings lie along the wires and a loop joins them.
    const wires: Strand[] = [];
    const strung: { at: THREE.Vector3; turn: THREE.Quaternion; close: boolean; before?: number; after?: number }[] = [];
    const down = new THREE.Vector3(0, -1, 0);
    const pulls = eyes.map(() => towers.map(() => [] as THREE.Vector3[]));
    for (let t = 0; t + 1 < towers.length; t++) {
      const [a, b] = [towers[t]!, towers[t + 1]!];
      eyes.forEach((eye, e) => {
        const [p, q] = [put(a, eye), put(b, eye)];
        const long = Math.hypot(q.x - p.x, q.z - p.z);
        const n = 40;
        const slope = 4 * sag(0.5, long) / long;
        const tangent = (from: THREE.Vector3, to: THREE.Vector3) => to.clone().sub(from).setY(0).normalize().setY((to.y - from.y) / long - slope).normalize();
        if (a.ends) pulls[e]![t]!.push(tangent(p, q));
        if (b.ends) pulls[e]![t + 1]!.push(tangent(q, p));
        const [from, to] = [a.ends ? p.clone().addScaledVector(tangent(p, q), L) : p, b.ends ? q.clone().addScaledVector(tangent(q, p), L) : q];
        const points: THREE.Vector3[] = [];
        const hang: Strand["hang"] = [];
        for (let i = 0; i <= n; i++) {
          const s = i / n;
          const below = (a.ends ? 0 : L * (1 - s)) + (b.ends ? 0 : L * s) + sag(s, long);
          points.push(from.clone().lerp(to, s).add(new THREE.Vector3(0, -below, 0)));
          const other = s < 0.5 ? t + SPANS - 1 : t + 1;
          const still = s < 0.5 ? a.ends : b.ends;
          hang.push({ below, span: t % SPANS, next: still ? t % SPANS : other % SPANS, share: 0.5 * Math.max(0, 1 - Math.min(s, 1 - s) * 8) });
        }
        wires.push({ points, r: TOWER.wire.r, hang });
      });
    }
    towers.forEach((t, k) => {
      const isClose = close.includes(t);
      eyes.forEach((eye, e) => {
        const p = put(t, eye);
        if (!t.ends) {
          strung.push({ at: p, turn: new THREE.Quaternion(), close: isClose, before: (k + SPANS - 1) % SPANS, after: k % SPANS });
          return;
        }
        // The first tower also holds the slack wires from the yard.
        if (k === 0 && starts[e]) pulls[e]![0]!.push(starts[e]!.clone().sub(p).normalize());
        const ends = pulls[e]![k]!.map((way) => {
          strung.push({ at: p, turn: new THREE.Quaternion().setFromUnitVectors(down, way), close: isClose });
          return p.clone().addScaledVector(way, L);
        });
        if (k === 0 && starts[e]) wires.push(slack(starts[e]!, ends[1]!, 0.9));
        if (ends.length === 2) wires.push({ r: TOWER.wire.r, points: Array.from({ length: 17 }, (_, i) => ends[0]!.clone().lerp(ends[1]!, i / 16).setY(ends[0]!.y + ((ends[1]!.y - ends[0]!.y) * i) / 16 - 1.9 * Math.sqrt(Math.max(0, 1 - (i / 8 - 1) ** 2)))) });
      });
      // A steel wire along the towers' tops takes the lightning.
      const next = towers[k + 1];
      if (!next) return;
      const [p, q] = [new THREE.Vector3(t.x, t.y + TOWER.tall, t.z), new THREE.Vector3(next.x, next.y + TOWER.tall, next.z)];
      const long = Math.hypot(q.x - p.x, q.z - p.z);
      wires.push({ r: 0.0055, points: Array.from({ length: 31 }, (_, i) => p.clone().lerp(q, i / 30).add(new THREE.Vector3(0, -0.8 * sag(i / 30, long), 0))) });
    });
    const real = strung.filter((s) => s.close);
    const mesh = model.copies("string", real.length);
    mesh.frustumCulled = false;
    const one = new THREE.Vector3(1, 1, 1);
    real.forEach((s, i) => mesh.setMatrixAt(i, this.m.compose(s.at, s.turn, one)));
    mesh.instanceMatrix.needsUpdate = true;
    this.strings = { mesh, hung: real.flatMap((s, i) => (s.before === undefined ? [] : [{ i, at: s.at, before: s.before, after: s.after! }])) };
    thin.push(...strung.filter((s) => !s.close).map((s) => ({ r: 0.085, points: [s.at, s.at.clone().add(down.clone().applyQuaternion(s.turn).multiplyScalar(L))] })));
    group.add(mesh, strands(wires, ALUMINIUM, this.swing), strands(thin, STEEL, undefined, 0.25));
    this.step();
  }
  /** Puts wires and strings where the wind has them. */
  step() {
    this.at.forEach((c, i) => (this.swing.value[i] = this.wind.value(c)));
    const { strings, q, m } = this;
    if (!strings) return;
    const axis = new THREE.Vector3(0, 0, 1);
    const one = new THREE.Vector3(1, 1, 1);
    for (const s of strings.hung) strings.mesh.setMatrixAt(s.i, m.compose(s.at, q.setFromAxisAngle(axis, (this.swing.value[s.before]! + this.swing.value[s.after]!) / 2), one));
    strings.mesh.instanceMatrix.needsUpdate = true;
  }
}

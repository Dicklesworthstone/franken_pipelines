/**
 * Steam from a cooling tower. The solver (web/machines/src/plant.rs) follows the plume as it rises, spreads and dries,
 * and says at every age where it is, how wide, and how much water hangs in it as droplets. This draws that water: puffs
 * leave each fan, go where the solver's plume goes, and are as thick as droplets of eight microns would make them.
 */
import * as THREE from "three";
import type { Machine } from "./machines";
import { rng } from "./material";

/** Share of light that a gram of droplets in a cubic metre takes out of each metre: 1.5 over their radius in microns. */
const DIMS = 1.5 / 8;
const PER = 90;

/** Soft, tileable billows: how thick a puff is across its face, and which way its surface leans there. */
function billows(): THREE.DataTexture {
  const n = 128;
  const random = rng(77);
  const lattices = [4, 8, 16, 32].map((c) => ({ c, v: Array.from({ length: c * c }, () => random()) }));
  const at = (x: number, y: number) => {
    let sum = 0;
    lattices.forEach(({ c, v }, k) => {
      const [u, w] = [(x / n) * c, (y / n) * c];
      const [i, j] = [Math.floor(u), Math.floor(w)];
      const s = (t: number) => t * t * (3 - 2 * t);
      const [a, b] = [s(u - i), s(w - j)];
      const g = (p: number, q: number) => v[((q + c) % c) * c + ((p + c) % c)]!;
      const value = (g(i, j) * (1 - a) + g(i + 1, j) * a) * (1 - b) + (g(i, j + 1) * (1 - a) + g(i + 1, j + 1) * a) * b;
      // Billows, not ripples: creases are sharp and tops are round.
      sum += (1 - Math.abs(2 * value - 1)) * 0.5 ** k;
    });
    return sum / 1.875;
  };
  const data = new Uint8Array(n * n * 4);
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const h = at(x, y);
      const [dx, dy] = [at((x + 1) % n, y) - at((x + n - 1) % n, y), at(x, (y + 1) % n) - at(x, (y + n - 1) % n)];
      data.set([h * 255, 128 - dx * 380, 128 - dy * 380, 255].map((v) => Math.max(0, Math.min(255, v))), (y * n + x) * 4);
    }
  const t = new THREE.DataTexture(data, n, n);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.magFilter = THREE.LinearFilter;
  t.generateMipmaps = true;
  t.needsUpdate = true;
  return t;
}

export class Plume {
  readonly mesh: THREE.Mesh;
  private readonly at: { along: number; up: number; radius: number; cloud: number }[];
  private readonly place: THREE.InstancedBufferAttribute;
  private readonly look: THREE.InstancedBufferAttribute;
  private readonly seeds: Float32Array;
  private readonly order: number[];
  private readonly deep: Float32Array;
  private readonly now: Float32Array;
  private readonly eye = new THREE.Vector3();
  private time = 100;
  constructor(
    private readonly machine: Machine,
    /** Age of each of the solver's points, seconds. */
    private readonly ages: readonly number[],
    /** Middle of each mouth. The solver's heights are from the ground these stand on. */
    private readonly mouths: readonly THREE.Vector3[],
    towards: THREE.Vector3,
  ) {
    this.at = ages.map((_, k) => ({ along: machine.index(`p${k}.along`), up: machine.index(`p${k}.up`), radius: machine.index(`p${k}.radius`), cloud: machine.index(`p${k}.cloud`) }));
    const count = mouths.length * PER;
    const random = rng(4242);
    this.seeds = Float32Array.from({ length: count * 6 }, () => random());
    this.order = Array.from({ length: count }, (_, i) => i);
    this.deep = new Float32Array(count);
    this.now = new Float32Array(count * 8);
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3));
    g.setIndex([0, 1, 2, 0, 2, 3]);
    this.place = new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4).setUsage(THREE.DynamicDrawUsage);
    this.look = new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4).setUsage(THREE.DynamicDrawUsage);
    g.setAttribute("place", this.place);
    g.setAttribute("look", this.look);
    g.instanceCount = count;
    const m = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      fog: true,
      uniforms: { ...THREE.UniformsUtils.clone(THREE.UniformsLib.fog), uBillows: { value: billows() }, uSun: { value: towards } },
      vertexShader: `
attribute vec4 place; attribute vec4 look;
uniform vec3 uSun;
varying vec2 vAt; varying vec4 vLook; varying vec3 vSun; varying vec2 vTurn;
#include <fog_pars_vertex>
void main() {
  vAt = position.xy; vLook = look;
  vTurn = vec2(cos(look.y * 6.2832), sin(look.y * 6.2832));
  vec4 mvPosition = modelViewMatrix * vec4(place.xyz, 1.0);
  mvPosition.xy += position.xy * place.w;
  vSun = normalize((viewMatrix * vec4(uSun, 0.0)).xyz);
  gl_Position = projectionMatrix * mvPosition;
  #include <fog_vertex>
}`,
      fragmentShader: `
uniform sampler2D uBillows;
varying vec2 vAt; varying vec4 vLook; varying vec3 vSun; varying vec2 vTurn;
#include <fog_pars_fragment>
void main() {
  float r2 = dot(vAt, vAt);
  if (r2 > 1.0) discard;
  mat2 turn = mat2(vTurn.x, vTurn.y, -vTurn.y, vTurn.x);
  vec2 uv = turn * vAt * 0.3 + vec2(vLook.y * 7.3, vLook.y * 3.1);
  vec3 b = texture2D(uBillows, uv).xyz;
  // A ball of cloud: thick in the middle, its edge eaten into by the billows.
  float ball = sqrt(1.0 - r2);
  float body = max(0.0, ball - (1.0 - b.x) * 1.5 * (1.0 - 0.35 * ball));
  float alpha = 1.0 - exp(-vLook.x * body * 3.2);
  vec2 lean = transpose(turn) * (b.yz * 2.0 - 1.0);
  vec3 n = normalize(vec3(vAt * 0.8 + lean * 1.7, ball + 0.15));
  // Droplets send most light onwards, so a cloud glows where the sun stands behind it and is white where it faces it.
  float faces = 0.5 + 0.5 * dot(n, vSun);
  float ahead = pow(max(0.0, -vSun.z), 6.0) * (1.0 - ball) * 0.7;
  vec3 light = vec3(1.0, 0.95, 0.87) * (2.1 * faces * faces * mix(0.35, 1.0, vLook.z) + ahead) + vec3(0.36, 0.45, 0.58) * (0.55 + 0.45 * n.y);
  gl_FragColor = vec4(light * 0.86, alpha);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
  #include <fog_fragment>
}`,
    });
    this.mesh = new THREE.Mesh(g, m);
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = 4;
    this.mesh.onBeforeRender = (_, __, camera) => this.sort(camera);
    this.step(0);
  }
  /** Where the solver's plume is at an age between two of its points. */
  private read(age: number, what: "along" | "up" | "radius" | "cloud"): number {
    const { ages, at, machine } = this;
    let k = 1;
    while (k < ages.length - 1 && ages[k]! < age) k++;
    const t = Math.min(1, Math.max(0, (age - ages[k - 1]!) / (ages[k]! - ages[k - 1]!)));
    return machine.value(at[k - 1]![what]) * (1 - t) + machine.value(at[k]![what]) * t;
  }
  step(seconds: number) {
    this.time += seconds;
    const { mouths, seeds, now, time } = this;
    // Puffs live as long as there is water in the plume to see.
    let life = 1;
    while (life < 60 && this.read(life, "cloud") > 0.004) life += 0.25;
    const wide = this.read(0, "radius");
    const speed = (this.read(0.5, "up") - this.read(0, "up")) / 0.5;
    // How many puffs a line of sight through the plume passes, so that together they are as thick as the plume is.
    const through = Math.max(1, ((PER / life / speed) * 2 * 0.62 * wide * 0.62 * Math.PI) / 4);
    for (let i = 0; i < mouths.length * PER; i++) {
      const s = (k: number) => seeds[i * 6 + k]!;
      const turn = time / life + (i % PER) / PER + s(5) / PER;
      const age = (turn % 1) * life;
      const wave = Math.floor(turn);
      // A new place across the mouth each time round.
      const spread = Math.sqrt((s(0) + wave * 0.618) % 1) * 0.62;
      const angle = (s(1) + wave * 0.381) * 2 * Math.PI;
      const radius = this.read(age, "radius");
      const mouth = mouths[Math.floor(i / PER)]!;
      // Eddies about as large as the plume is wide carry the puffs about once they are clear of the mouth.
      const loose = radius * 0.3 * Math.min(1, age / 2.5);
      const eddy = (k: number) => Math.sin(time * (0.5 + 0.5 * s(k)) + s(k) * 40) * loose;
      const o = i * 8;
      now[o] = mouth.x + this.read(age, "along") + Math.cos(angle) * spread * radius + eddy(2);
      now[o + 1] = mouth.y + this.read(age, "up") + eddy(3) * 0.6;
      now[o + 2] = mouth.z + Math.sin(angle) * spread * radius + eddy(4);
      now[o + 3] = radius * (0.5 + 0.24 * s(2)) * (0.72 + 0.28 * Math.min(1, age / 1.5));
      now[o + 4] = (DIMS * this.read(age, "cloud") * radius * Math.min(1, (life - age) / (0.3 * life))) / through;
      now[o + 5] = s(3) + wave * 0.137 + age * 0.004;
      // The side away from the sun lies in the plume's own shade.
      now[o + 6] = 0.5 + 0.5 * Math.sin(angle) * spread + 0.25 * (age / life);
    }
  }
  /** Draws the furthest puffs first. */
  private sort(camera: THREE.Camera) {
    const { order, deep, now, place, look } = this;
    this.eye.setFromMatrixPosition(camera.matrixWorld);
    this.mesh.worldToLocal(this.eye);
    const { x, y, z } = this.eye;
    for (let i = 0; i < deep.length; i++) deep[i] = (now[i * 8]! - x) ** 2 + (now[i * 8 + 1]! - y) ** 2 + (now[i * 8 + 2]! - z) ** 2;
    order.sort((a, b) => deep[b]! - deep[a]!);
    order.forEach((i, k) => {
      for (let c = 0; c < 4; c++) {
        place.array[k * 4 + c] = now[i * 8 + c]!;
        look.array[k * 4 + c] = now[i * 8 + 4 + c]!;
      }
    });
    place.needsUpdate = look.needsUpdate = true;
  }
}

/**
 * The faces of buildings and street furniture: one material whose shader lays clapboard, brick, shingles, sheet metal and
 * concrete in their true courses, and the sheets of flat faces that wear it.
 */
import * as THREE from "three";
import { noiseTexture } from "./material";

/* ---------- The one material ---------- */

/** What a face is covered with. The shader lays its courses in metres. */
const K = { paint: 0, lap: 1, brick: 2, shingle: 3, seam: 4, gravel: 5, block: 6, boards: 7, overhead: 8, walk: 9, window: 10, shop: 11 } as const;
export type Cover = keyof typeof K;
export type P3 = readonly [number, number, number];
export type Tint = readonly [number, number, number];
export const tint = (hex: string): Tint => {
  const c = new THREE.Color(hex);
  // Square roots keep the dark ones apart in eight bits; the shader squares them again.
  return [c.r, c.g, c.b].map((v) => Math.round(Math.sqrt(v) * 255)) as unknown as Tint;
};

const PATTERN = `
flat varying float vCover;
varying vec3 vTint;
varying vec2 vFace;
varying vec3 vSpot;
uniform sampler2D uNoise;
float dice(vec2 p) { return fract(sin(dot(floor(p), vec2(12.9898, 78.233))) * 43758.5453); }
/** A line w wide at each whole step of x, softened over a pixel f wide. */
float line_(float x, float w, float f) {
  float d = abs(fract(x + 0.5) - 0.5);
  float e = max(f, 1e-5);
  return clamp((w * 0.5 + e * 0.5 - d) / e, 0.0, 1.0) * min(1.0, w / e + step(e, w));
}`;
const COLOUR = `
vec2 tSlope = vec2(0.0);
float tRough = 0.75, tMetal = 0.0;
{
  vec2 m = vFace, f = fwidth(vFace);
  vec3 c = vTint * vTint;
  vec4 n = texture2D(uNoise, (vSpot.xz + vSpot.y * 0.7) * 0.021);
  vec4 g = texture2D(uNoise, m * 0.31);
  int k = int(vCover + 0.5);
  if (k == ${K.lap}) {
    // Boards four inches to the weather, each lapped over the one below: a lit face and a line of shadow under its butt.
    float r = m.y / 0.102, a = fract(r), fade = 1.0 - smoothstep(0.18, 0.5, f.y / 0.102);
    float under = smoothstep(0.86, 0.93, a) * fade;
    c *= mix(0.965, 1.0 - 0.52 * under, fade) * (0.95 + 0.1 * dice(vec2(m.x / 3.7 + dice(vec2(r, 3.0)) * 9.0, r)));
    c *= 1.0 - 0.055 * line_(m.x / 3.7 + dice(vec2(r, 3.0)) * 9.0, 0.0016, f.x / 3.7);
    tSlope.y = -0.1 * fade;
    c *= 0.92 + 0.12 * n.r - 0.16 * smoothstep(1.4, 0.0, m.y) * n.g;
    tRough = 0.62;
  } else if (k == ${K.brick}) {
    // Common bond: five courses of stretchers, then one of headers.
    float r = m.y / 0.0677, row = floor(r);
    float head = step(4.5, mod(row, 6.0));
    float long_ = mix(0.2032, 0.1016, head);
    float u = m.x / long_ + 0.5 * mod(row, 2.0);
    float near = 1.0 - smoothstep(0.2, 0.55, max(f.y / 0.0677, f.x / long_));
    float joint = max(line_(r, 0.0095 / 0.0677, f.y / 0.0677), line_(u, 0.0095 / long_, f.x / long_));
    vec3 one = c * (0.72 + 0.5 * dice(vec2(u, row)));
    vec3 mortar = vec3(0.36, 0.33, 0.29);
    c = mix(mix(c * 0.97, mortar, 0.17), mix(one, mortar, joint), near);
    c *= 0.86 + 0.22 * n.r;
    tRough = 0.9;
  } else if (k == ${K.shingle}) {
    // Laminated asphalt shingles, five and five eighths inches to the weather.
    float r = m.y / 0.143, row = floor(r), a = fract(r);
    float near = 1.0 - smoothstep(0.2, 0.55, max(f.y / 0.143, f.x / 0.17));
    float u = m.x / 0.17 + dice(vec2(row, 1.0)) * 7.0;
    float tab = dice(vec2(u, row));
    c *= mix(1.0, (0.78 + 0.44 * tab) * (1.0 - 0.45 * smoothstep(0.16, 0.03, a)) * (1.0 - 0.3 * line_(u, 0.05, f.x / 0.17) * step(tab, 0.6)), near);
    c *= 0.82 + 0.26 * n.r + 0.12 * (g.b - 0.5);
    // Rain keeps the upper courses clean and leaves streaks of algae lower down.
    c *= 1.0 - 0.16 * smoothstep(0.5, 0.85, texture2D(uNoise, vec2(m.x * 0.6, m.y * 0.035)).a) * n.g;
    tSlope.y = -0.05 * near;
    tRough = 0.94;
  } else if (k == ${K.seam}) {
    float r = m.x / 0.305, near = 1.0 - smoothstep(0.1, 0.3, f.x / 0.305), a = fract(r) - 0.5;
    tSlope.x = near * 0.9 * (smoothstep(0.10, 0.08, abs(a)) - smoothstep(0.05, 0.03, abs(a))) * sign(a) * -1.0;
    c *= 0.93 + 0.13 * n.r;
    c *= 1.0 - 0.1 * near * smoothstep(0.13, 0.1, abs(a)) ;
    tRough = 0.46; tMetal = 0.25;
  } else if (k == ${K.gravel}) {
    c *= 0.72 + 0.35 * n.r + 0.35 * (g.b - 0.5);
    c *= 1.0 - 0.3 * smoothstep(0.55, 0.8, n.g);
    tRough = 0.97;
  } else if (k == ${K.block}) {
    float r = m.y / 0.203, u = m.x / 0.406 + 0.5 * mod(floor(r), 2.0);
    float near = 1.0 - smoothstep(0.18, 0.5, f.y / 0.203);
    c *= 1.0 - 0.28 * near * max(line_(r, 0.05, f.y / 0.203), line_(u, 0.025, f.x / 0.406));
    c *= 0.84 + 0.12 * dice(vec2(u, r)) * near + 0.14 * n.r;
    tRough = 0.95;
  } else if (k == ${K.boards}) {
    float r = m.x / 0.14;
    c *= 1.0 - 0.6 * line_(r, 0.05, f.x / 0.14);
    c *= 0.8 + 0.3 * dice(vec2(r, 2.0)) + 0.12 * (g.b - 0.5);
    tRough = 0.85;
  } else if (k == ${K.overhead}) {
    // A sectional door: vFace runs 0 to 1 across and up it.
    float r = m.y * 4.0;
    vec2 p = abs(vec2(fract(m.x * 4.0), fract(r)) - 0.5);
    c *= 1.0 - 0.45 * line_(r, 0.03, f.y * 4.0) * step(0.02, m.y);
    float edge = max(p.x - 0.40, p.y - 0.30);
    c *= 1.0 - 0.2 * smoothstep(0.03, 0.0, abs(edge)) * (1.0 - smoothstep(0.03, 0.12, f.x * 4.0));
    tRough = 0.5;
  } else if (k == ${K.walk}) {
    float near = 1.0 - smoothstep(0.1, 0.5, f.x / 1.5);
    c *= 1.0 - 0.4 * near * line_(m.x / 1.52, 0.012, f.x / 1.52);
    c *= 0.8 + 0.1 * dice(vec2(m.x / 1.52, 4.0)) + 0.2 * n.r + 0.12 * (g.b - 0.5);
    tRough = 0.95;
  } else if (k == ${K.window} || k == ${K.shop}) {
    // Drawn on one face: casing, two sashes with a rail between, and the glass with its blind.
    vec2 p = m, q = abs(p - 0.5) * 2.0;
    bool shop = k == ${K.shop};
    float casing = shop ? 0.96 : 0.80, stile = shop ? 0.93 : 0.70;
    float glass = step(q.x, stile) * step(q.y, shop ? 0.94 : 0.80);
    if (!shop) glass *= step(0.045, abs(p.y - 0.5));
    else glass *= step(0.02, abs(fract(p.x * 3.0) - 0.5));
    float sash = step(q.x, casing) * step(q.y, shop ? 0.96 : 0.86);
    vec3 room = vec3(0.012, 0.015, 0.017);
    float own = dice(vSpot.xz * 0.9 + 0.5);
    if (!shop) room = mix(room, vec3(0.30, 0.28, 0.24), step(1.0 - 0.75 * own, p.y) * step(0.25, own));
    c = mix(mix(c, c * 0.8, sash), room, glass);
    tRough = mix(0.6, 0.07, glass);
  } else {
    c *= 0.93 + 0.1 * n.r;
    tRough = 0.55;
  }
  diffuseColor.rgb = c;
}`;
const NORMAL = `
{
  vec3 e0 = dFdx(-vViewPosition), e1 = dFdy(-vViewPosition);
  vec2 s0 = dFdx(vFace), s1 = dFdy(vFace);
  vec3 a = cross(e1, normal), b = cross(normal, e0);
  vec3 T = a * s0.x + b * s1.x, B = a * s0.y + b * s1.y;
  float d = max(dot(T, T), dot(B, B));
  if (d > 0.0 && dot(tSlope, tSlope) > 0.0) normal = normalize(normal - (T * tSlope.x + B * tSlope.y) * inversesqrt(d));
}`;
const claddings = new Map<number, THREE.MeshStandardMaterial>();
/** `indoors` is the light a lit room has of its own, which stands there in place of the sky's. */
export function claddingMaterial(indoors = 0): THREE.MeshStandardMaterial {
  const known = claddings.get(indoors);
  if (known) return known;
  const m = new THREE.MeshStandardMaterial({ side: THREE.DoubleSide });
  m.onBeforeCompile = (shader) => {
    shader.uniforms.uNoise = { value: noiseTexture() };
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nattribute vec4 tint;\nattribute vec2 face;\nflat varying float vCover;\nvarying vec3 vTint;\nvarying vec2 vFace;\nvarying vec3 vSpot;")
      .replace("#include <begin_vertex>", `#include <begin_vertex>
vCover = tint.a * 255.0;
vTint = tint.rgb;
vFace = face;
vSpot = position;
#ifdef USE_INSTANCING
vSpot = instanceMatrix[3].xyz;
#endif`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\n${PATTERN}`)
      .replace("#include <color_fragment>", `#include <color_fragment>\n${COLOUR}`)
      .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = tRough;")
      .replace("#include <metalnessmap_fragment>", "#include <metalnessmap_fragment>\nmetalnessFactor = tMetal;")
      .replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>\n${NORMAL}`)
      .replace("#include <aomap_fragment>", indoors ? `reflectedLight.indirectDiffuse = material.diffuseColor * ${indoors.toFixed(3)};\nreflectedLight.indirectSpecular *= 0.1;` : "");
  };
  m.customProgramCacheKey = () => `cladding ${indoors}`;
  claddings.set(indoors, m);
  return m;
}

/* ---------- Faces ---------- */

const cross = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const less = (a: P3, b: P3): P3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: P3): P3 => {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/** Flat faces gathered into one mesh. */
export class Sheet {
  private room = 4096;
  private n = 0;
  private at = new Float32Array(this.room * 3);
  private out = new Int8Array(this.room * 4);
  private face = new Float32Array(this.room * 2);
  private look = new Uint8Array(this.room * 4);
  private index: number[] = [];
  private grow(more: number) {
    if (this.n + more <= this.room) return;
    while (this.n + more > this.room) this.room *= 2;
    const wider = <A extends Float32Array | Int8Array | Uint8Array>(a: A, k: number): A => {
      const b = new (a.constructor as new (n: number) => A)(this.room * k);
      b.set(a as never);
      return b;
    };
    this.at = wider(this.at, 3);
    this.out = wider(this.out, 4);
    this.face = wider(this.face, 2);
    this.look = wider(this.look, 4);
  }
  /**
   * A flat polygon, its corners given anticlockwise from outside. Its courses run level and are measured from `from`, so
   * that they meet round a corner; or `own` gives each corner's place on the face.
   */
  poly(cover: Cover, colour: Tint, corners: readonly P3[], from: P3, own?: readonly (readonly [number, number])[], along?: P3) {
    let normal: P3 = [0, 0, 0];
    for (let i = 1; i + 1 < corners.length; i++) {
      const c = cross(less(corners[i]!, corners[0]!), less(corners[i + 1]!, corners[0]!));
      normal = [normal[0] + c[0], normal[1] + c[1], normal[2] + c[2]];
    }
    if (Math.hypot(...normal) < 1e-7) return;
    normal = unit(normal);
    const u = along ?? (Math.abs(normal[1]) > 0.999 ? ([1, 0, 0] as const) : unit(cross([0, 1, 0], normal)));
    const v = cross(normal, u);
    this.grow(corners.length);
    const first = this.n;
    corners.forEach((p, i) => {
      const k = this.n++;
      const d = less(p, from);
      this.at.set(p, k * 3);
      this.out.set([normal[0] * 127, normal[1] * 127, normal[2] * 127, 0], k * 4);
      this.face.set(own?.[i] ?? [dot(d, u), dot(d, v)], k * 2);
      this.look.set([colour[0], colour[1], colour[2], K[cover]], k * 4);
      if (i > 1) this.index.push(first, k - 1, k);
    });
  }
  get empty() {
    return !this.n;
  }
  geometry(): THREE.BufferGeometry {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(this.at.slice(0, this.n * 3), 3));
    g.setAttribute("normal", new THREE.BufferAttribute(this.out.slice(0, this.n * 4), 4, true));
    g.setAttribute("face", new THREE.BufferAttribute(this.face.slice(0, this.n * 2), 2));
    g.setAttribute("tint", new THREE.BufferAttribute(this.look.slice(0, this.n * 4), 4, true));
    g.setIndex(this.index);
    g.computeBoundingSphere();
    return g;
  }
  mesh(indoors = 0): THREE.Mesh {
    const m = new THREE.Mesh(this.geometry(), claddingMaterial(indoors));
    m.castShadow = m.receiveShadow = true;
    return m;
  }
}
/** Something with its own level axes: x to the right, y up, z out toward whoever looks at it. */
export class Frame {
  constructor(
    readonly sheet: Sheet,
    private readonly o: P3,
    readonly turn: number,
  ) {}
  at(x: number, y: number, z: number): P3 {
    const [c, s] = [Math.cos(this.turn), Math.sin(this.turn)];
    return [this.o[0] + x * c - z * s, this.o[1] + y, this.o[2] + x * s + z * c];
  }
  sub(x: number, y: number, z: number, turn = 0): Frame {
    return new Frame(this.sheet, this.at(x, y, z), this.turn + turn);
  }
  poly(cover: Cover, colour: Tint, corners: readonly P3[], own?: readonly (readonly [number, number])[]) {
    this.sheet.poly(cover, colour, corners.map((p) => this.at(...p)), this.o, own, undefined);
    return this;
  }
  /** A level or sloping face whose courses run along this frame's x. */
  laid(cover: Cover, colour: Tint, corners: readonly P3[]) {
    const c = Math.cos(this.turn);
    const s = Math.sin(this.turn);
    this.sheet.poly(cover, colour, corners.map((p) => this.at(...p)), this.o, undefined, Math.abs(corners[0]![1] - corners[1]![1]) + Math.abs(corners[1]![1] - corners[2]![1]) < 1e-6 ? [c, 0, s] : undefined);
    return this;
  }
  /** A box between two corners; `open` names faces left out, from "xXyYzZ" (small letters are the low sides). */
  box(cover: Cover, colour: Tint, x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, open = "y") {
    const put = (name: string, ...c: P3[]) => open.includes(name) || this.poly(cover, colour, c);
    put("Z", [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]);
    put("z", [x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]);
    put("X", [x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]);
    put("x", [x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]);
    put("Y", [x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]);
    put("y", [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]);
    return this;
  }
}

/** Copies of one shape, each set in a wall and stretched to its opening. */
export class Copies {
  private readonly list: number[] = [];
  add(f: Frame, x: number, y: number, z: number, w: number, h: number) {
    const p = f.at(x, y, z);
    this.list.push(p[0], p[1], p[2], f.turn, w, h);
  }
  mesh(g: THREE.BufferGeometry, m: THREE.Material): THREE.InstancedMesh {
    const n = this.list.length / 6;
    const mesh = new THREE.InstancedMesh(g, m, n);
    const [to, q, up] = [new THREE.Matrix4(), new THREE.Quaternion(), new THREE.Vector3(0, 1, 0)];
    for (let i = 0; i < n; i++) {
      const [x, y, z, turn, w, h] = this.list.slice(i * 6, i * 6 + 6) as [number, number, number, number, number, number];
      mesh.setMatrixAt(i, to.compose(new THREE.Vector3(x, y, z), q.setFromAxisAngle(up, -turn), new THREE.Vector3(w, h, 1)));
    }
    mesh.instanceMatrix.needsUpdate = true;
    mesh.castShadow = false;
    mesh.receiveShadow = true;
    mesh.computeBoundingSphere();
    return mesh;
  }
}

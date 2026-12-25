/**
 * Worked earth: trenches, pits, heaps and loose clods. The surface wears the same soil and stones as the ground around it
 * (soil.ts), wrapped round all three ways; where a bucket has just cut, the face is damp and smeared, its silty clay lies
 * in level bands, and broken shale shows through further down.
 */
import * as THREE from "three";
import { noiseTexture, rng } from "./material";
import { GRAINS, grains, TILE } from "./soil";

const TAU = Math.PI * 2;

/* ---------- Unevenness ---------- */

/** A number from 0 to 1 that is always the same for the same two whole numbers. */
export const steady = (i: number, k: number) => {
  let h = Math.imul(i, 374761393) ^ Math.imul(k, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};
/** Smooth unevenness from 0 to 1 over a plane, one bump to a unit. */
export function crumb(x: number, y: number): number {
  const [i, k] = [Math.floor(x), Math.floor(y)];
  const [u, v] = [x - i, y - k].map((t) => t * t * (3 - 2 * t)) as [number, number];
  return (steady(i, k) * (1 - u) + steady(i + 1, k) * u) * (1 - v) + (steady(i, k + 1) * (1 - u) + steady(i + 1, k + 1) * u) * v;
}
/** Bumps of soil from half a metre down to a hand's width, from -1 to 1. */
export const lumpy = (x: number, y: number) => crumb(x / 0.52, y / 0.52) + 0.6 * crumb(x / 0.23 + 7, y / 0.23) + 0.4 * crumb(x / 0.11, y / 0.11 + 3) - 1;

/* ---------- Its look ---------- */

const looks = new Map<boolean, THREE.MeshStandardMaterial>();
/** What the valley's soil colours are multiplied by, for a place whose earth is another colour. */
export const soilTint = { value: new THREE.Color(1, 1, 1) };
/**
 * The material of a `Sheet`, or with `lump` of loose clods. `wear` holds how freshly cut the place is, how deep it lies in
 * four-metre units, and how shaded.
 */
export function earth(lump = false): THREE.MeshStandardMaterial {
  const had = looks.get(lump);
  if (had) return had;
  const m: THREE.MeshStandardMaterial & { defines?: Record<string, string> } = new THREE.MeshStandardMaterial({ roughness: 0.97 });
  if (lump) m.defines = { ...m.defines, LUMP: "" };
  const own = { uStone: { value: null as THREE.Texture | null }, uClod: { value: null as THREE.Texture | null }, uLeaf: { value: null as THREE.Texture | null }, uDirt: { value: null as THREE.Texture | null }, uNoise: { value: noiseTexture() }, uTint: soilTint };
  // The tiles belong to whichever renderer draws; the country has had them made before any earth is shown.
  m.onBeforeRender = (renderer) => {
    const { stone, clod, leaf, dirt } = grains(renderer as THREE.WebGLRenderer);
    [own.uStone.value, own.uClod.value, own.uLeaf.value, own.uDirt.value] = [stone, clod, leaf, dirt];
  };
  m.customProgramCacheKey = () => `earth-${lump}`;
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, own);
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nattribute vec4 wear;\nvarying vec3 vWear;\nvarying vec3 vMade;\nvarying vec3 vMadeNormal;").replace(
      "#include <begin_vertex>",
      `#include <begin_vertex>
vWear = wear.xyz;
vMadeNormal = normal;
#ifdef LUMP
// Each clod is a piece from somewhere else in the ground, and keeps its pattern as it falls.
vMade = position * 0.07 + fract(float(gl_InstanceID) * vec3(0.137, 0.291, 0.533)) * 9.0;
#else
vMade = position;
#endif`,
    );
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
uniform sampler2D uNoise;
uniform vec3 uTint;
varying vec3 vWear;
varying vec3 vMade;
varying vec3 vMadeNormal;
${GRAINS}
struct Piece { vec3 slope; float light; float mark; };
Piece round_(sampler2D tile, vec3 p, vec3 w, float side, float patch_) {
  Grain a = grainOf(tile, p.zy, side, patch_), b = grainOf(tile, p.xz, side, patch_), c = grainOf(tile, p.xy, side, patch_);
  return Piece(vec3(0.0, a.slope.y, a.slope.x) * w.x + vec3(b.slope.x, 0.0, b.slope.y) * w.y + vec3(c.slope, 0.0) * w.z, a.light * w.x + b.light * w.y + c.light * w.z, a.mark * w.x + b.mark * w.y + c.mark * w.z);
}
vec4 made(vec3 p, vec3 w) { return texture2D(uNoise, p.zy) * w.x + texture2D(uNoise, p.xz) * w.y + texture2D(uNoise, p.xy) * w.z; }`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
vec3 mW = pow(abs(normalize(vMadeNormal)), vec3(4.0));
mW /= mW.x + mW.y + mW.z + 1e-4;
vec4 mZ = made(vMade * 0.043 + 0.21, mW), mA = made(vMade * 0.16, mW), mB = made(vMade * 0.85 + 0.37, mW), mC = made(vMade * 5.1 + 0.11, mW);
float mCut = vWear.x, mDeep = vWear.y * 4.0;
Piece dirt = round_(uDirt, vMade, mW, ${TILE.dirt.toFixed(2)}, mA.b);
Piece stone = round_(uStone, vMade * 0.8, mW, ${TILE.stone.toFixed(2)}, mA.g);
// Thrown out and drying: the valley's silty clay as the country beside it has it.
vec3 loose = mix(vec3(0.125, 0.072, 0.040), vec3(0.36, 0.225, 0.135), dirt.light) * (0.8 + 0.4 * mA.r);
// Just cut: damp, smeared by the bucket, in level bands that turn grey-brown and stony towards the shale.
vec3 face = mix(vec3(0.120, 0.066, 0.035), vec3(0.265, 0.155, 0.086), clamp(0.55 * dirt.light + 0.6 * mB.r - 0.1, 0.0, 1.0));
float band = texture2D(uNoise, vec2((vMade.x + vMade.z) * 0.017, vMade.y * 0.33 + 0.2)).g * 0.7 + mA.g * 0.3;
face = mix(face, vec3(0.200, 0.148, 0.103) * (0.7 + 0.6 * dirt.light), smoothstep(0.42, 0.72, band + (mDeep - 1.1) * 0.16));
face *= mix(1.0, 0.8, smoothstep(0.2, 1.7, mDeep));
vec3 mSoil = mix(loose, face, mCut);
// Pieces of shale and river stone.
// Mostly single stones; whole pockets of them only here and there, and more of them further down.
float pocket = mZ.r * 0.4 + mA.r * 0.35 + mB.g * 0.25 + 0.045 * min(mDeep, 2.0);
float mStone = smoothstep(0.0, 0.05, pocket - 0.64) * smoothstep(0.42, 0.6, stone.mark);
mStone = max(mStone, smoothstep(0.84, 0.89, stone.mark) * smoothstep(0.48, 0.62, pocket + 0.25 * (mC.r - 0.5)));
mSoil = mix(mSoil, mix(vec3(0.075, 0.058, 0.043), vec3(0.315, 0.245, 0.178), stone.light), mStone * 0.85);
vec3 mSlope3 = mix(dirt.slope * mix(1.0, 0.45, mCut), stone.slope * 0.8, mStone);
diffuseColor.rgb = mSoil * uTint;
float mShade = 1.0 - vWear.z;`,
      )
      .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor -= 0.16 * mCut * smoothstep(0.3, 1.5, mDeep);")
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = normalize(normal - (viewMatrix * vec4(mSlope3, 0.0)).xyz);")
      .replace(
        "#include <aomap_fragment>",
        `#include <aomap_fragment>
reflectedLight.indirectDiffuse *= mShade * mShade * (1.0 + 0.35 * vWear.z);
reflectedLight.directDiffuse *= mix(1.0, mShade, 0.35);
reflectedLight.indirectSpecular *= mShade;`,
      );
  };
  looks.set(lump, m);
  return m;
}

/* ---------- Its shape ---------- */

/** A place on worked earth: how far it is cut or thrown, how shaded, and how freshly cut. */
export interface Spot { y: number; z: number; shade: number; cut: number }

/** A grid of points along x and across z that can be reshaped a few rows at a time. */
export class Sheet {
  readonly mesh: THREE.Mesh;
  private readonly place: Float32Array;
  private readonly normal: Float32Array;
  private readonly wear: Uint8Array;
  constructor(
    readonly along: number,
    readonly across: number,
  ) {
    const g = new THREE.BufferGeometry();
    this.place = new Float32Array(along * across * 3);
    this.normal = new Float32Array(along * across * 3);
    this.wear = new Uint8Array(along * across * 4);
    const index = new Uint32Array((along - 1) * (across - 1) * 6);
    let at = 0;
    for (let i = 0; i + 1 < along; i++)
      for (let k = 0; k + 1 < across; k++) {
        const a = i * across + k;
        index.set([a, a + 1, a + across, a + 1, a + across + 1, a + across], at);
        at += 6;
      }
    g.setAttribute("position", new THREE.BufferAttribute(this.place, 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("normal", new THREE.BufferAttribute(this.normal, 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("wear", new THREE.BufferAttribute(this.wear, 4, true).setUsage(THREE.DynamicDrawUsage));
    g.setIndex(new THREE.BufferAttribute(index, 1));
    this.mesh = new THREE.Mesh(g, earth());
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.mesh.frustumCulled = false;
  }
  put(i: number, k: number, x: number, y: number, z: number, shade = 0, cut = 0, deep = 0) {
    const o = i * this.across + k;
    this.place[o * 3] = x;
    this.place[o * 3 + 1] = y;
    this.place[o * 3 + 2] = z;
    this.wear[o * 4] = Math.round(cut * 255);
    this.wear[o * 4 + 1] = Math.round(Math.min(1, Math.max(0, deep / 4)) * 255);
    this.wear[o * 4 + 2] = Math.round(shade * 255);
  }
  /** Sends rows `from` to `to` to be drawn, with the way they now face. */
  done(from = 0, to = this.along - 1) {
    const { along, across, place, normal } = this;
    const [first, last] = [Math.max(0, from - 1), Math.min(along - 1, to + 1)];
    for (let i = first; i <= last; i++)
      for (let k = across - 1; k >= 0; k--) {
        const [l, r, b, f] = [(i * across + Math.max(0, k - 1)) * 3, (i * across + Math.min(across - 1, k + 1)) * 3, (Math.max(0, i - 1) * across + k) * 3, (Math.min(along - 1, i + 1) * across + k) * 3];
        const [ax, ay, az] = [place[r]! - place[l]!, place[r + 1]! - place[l + 1]!, place[r + 2]! - place[l + 2]!];
        const [bx, by, bz] = [place[f]! - place[b]!, place[f + 1]! - place[b + 1]!, place[f + 2]! - place[b + 2]!];
        const [x, y, z] = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
        const long = Math.hypot(x, y, z), o = (i * across + k) * 3;
        // Where rows run together in one point it has no way of its own to face, and faces as the next one out does.
        [normal[o], normal[o + 1], normal[o + 2]] = long > 1e-12 ? [x / long, y / long, z / long] : k + 1 < across ? [normal[o + 3]!, normal[o + 4]!, normal[o + 5]!] : [0, 1, 0];
      }
    for (const name of ["position", "normal", "wear"] as const) {
      const a = this.mesh.geometry.attributes[name] as THREE.BufferAttribute;
      a.addUpdateRange(first * across * a.itemSize, (last - first + 1) * across * a.itemSize);
      a.needsUpdate = true;
    }
  }
}

/** Points across a trench from its middle to the ground beside it: floor, wall, and shoulder. */
const [FLOOR, WALL, SHOULDER] = [9, 15, 8];
export const ACROSS = (FLOOR + WALL + SHOULDER) * 2 + 1;
/**
 * A trench `deep` below its ground at `x`, at point `k` of ACROSS. Its floor is grooved by the bucket's teeth with crumbs
 * at the foot of each wall, the walls lean out by `lean` metres a metre, and lumps have broken from the lip.
 */
export function trench(x: number, k: number, o: { deep: number; half: number; lean: number; teeth?: number; seed?: number }): Spot {
  const mid = (ACROSS - 1) / 2;
  const [s, n] = [Math.sign(k - mid), Math.abs(k - mid)];
  const { deep, half, lean, teeth = 6, seed = 0 } = o;
  const side = seed + (s < 0 ? 40 : 90);
  const open = Math.min(1, deep * 2.5);
  // A lump gone from the lip here and there, a forearm deep.
  const gone = open * Math.max(0, crumb(x / 0.62, side) - 0.52) * 0.42;
  const top = half + lean * deep;
  if (n <= FLOOR) {
    const out = n / FLOOR;
    const z = out * (half - 0.02);
    const groove = 0.016 * Math.cos((z / (half * 2)) * teeth * TAU) * (0.5 + crumb(x / 1.7, 5 + seed));
    const crumbs = out ** 5 * (0.05 + 0.13 * crumb(x / 0.4, side + 11));
    return { y: -deep + open * (groove + 0.012 * lumpy(x, z + side) + crumbs), z: s * z, shade: Math.min(0.72, (deep / (half * 2 + 0.3)) * 0.62), cut: deep > 0.05 ? 0.85 - 0.5 * out ** 5 : 0 };
  }
  if (n <= FLOOR + WALL) {
    const up = ((n - FLOOR) / WALL) ** 0.85;
    const y = -deep * (1 - up);
    // The bucket's side cutters score the wall in shallow arcs, one to a pass.
    const score = 0.011 * Math.sin((x * 0.9 + (1 - up) * deep * 0.55 + 0.25 * crumb(x / 2.1, side)) * (TAU / 0.34));
    const broken = Math.max(0, (up - 0.6) / 0.4) ** 2;
    const z = half + lean * deep * up + open * (score * (1 - broken) + 0.026 * lumpy(x, y * 1.2 + side) + broken * (gone + 0.05 * crumb(x / 0.17, side + 3)));
    return { y: y - open * broken * (0.03 + 0.05 * crumb(x / 0.21, side + 8)), z: s * z, shade: deep > 0.05 ? Math.min(0.72, (-y / (half * 2 + 0.3)) * 0.62) : 0, cut: open * (1 - broken * 0.85) };
  }
  const out = (n - FLOOR - WALL) / SHOULDER;
  // Crumbs along the shoulder die away to the level ground, under which the sheet ends.
  const z = top + gone * open * (1 - out) + 0.05 * open + out ** 1.3 * 0.85;
  return { y: open * (1 - out) * (0.03 + 0.055 * (lumpy(x, z + side) + 0.6)) - 0.06 * out, z: s * z, shade: 0, cut: 0 };
}

/** Broken shale and clods: one lump, pressed, turned and coloured differently for each copy. */
export function clods(count: number, seed: number): THREE.InstancedMesh {
  const next = rng(seed);
  const g = new THREE.IcosahedronGeometry(1, 1);
  const p = g.attributes.position!;
  const bump = (x: number, y: number, z: number) => 1 + 0.22 * Math.sin(3.1 * x + 1.7 * y) + 0.18 * Math.sin(4.3 * z - 2.2 * x + 1);
  for (let i = 0; i < p.count; i++) {
    const v = new THREE.Vector3().fromBufferAttribute(p, i);
    p.setXYZ(i, ...v.multiplyScalar(bump(v.x, v.y, v.z)).multiply(new THREE.Vector3(1, 0.62, 0.8)).toArray());
  }
  g.computeVertexNormals();
  g.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(p.count * 4), 4, true));
  g.deleteAttribute("uv");
  const mesh = new THREE.InstancedMesh(g, earth(true), count);
  mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  mesh.castShadow = mesh.receiveShadow = true;
  mesh.frustumCulled = false;
  const tint = new THREE.Color();
  for (let i = 0; i < count; i++) mesh.setColorAt(i, tint.setScalar(0.72 + 0.5 * next()));
  return mesh;
}
export interface Clod { at: THREE.Vector3; size: number; turn: THREE.Quaternion }
/** `count` clods that lie where `place` says, or nowhere if it says nothing. Most are the size of a thumb, a few of a fist. */
export function scatter(count: number, seed: number, place: (next: () => number, size: number) => THREE.Vector3 | undefined): THREE.InstancedMesh {
  const next = rng(seed);
  const mesh = clods(count, seed + 1);
  const [m, turn, scale] = [new THREE.Matrix4(), new THREE.Quaternion(), new THREE.Vector3()];
  let n = 0;
  for (let i = 0; i < count; i++) {
    const size = 0.012 + 0.07 * next() ** 3.5;
    const at = place(next, size);
    turn.setFromEuler(new THREE.Euler(next() * 6, next() * 6, next() * 6));
    if (at) mesh.setMatrixAt(n++, m.compose(at, turn, scale.setScalar(size)));
  }
  mesh.count = n;
  return mesh;
}

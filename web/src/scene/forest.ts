/**
 * Trees on the page: each grown tree becomes wood and leaves that are drawn many times over, near ones with every branch
 * and spray and far ones with fewer, larger sprays of the same total leaf area. The wind solver (web/machines, wind.rs)
 * says how far the crowns and limbs around each point have swayed, and the shader bends the trees by that.
 */
import * as THREE from "three";
import { bark, BARK } from "./bark";
import { cellOf, closeOf, pieces, sheet, SHEET, spanOf, type Sheet } from "./foliage";
import { noiseTexture } from "./material";
import type { Machine } from "./machines";
import { NAMES, SPECIES, type Name } from "./species";
import { grow, SPRAY, type Tree } from "./tree";

/* ---------- Wind ---------- */

const SIDE = 14;
const CELL = 45;
/** The solver's trees as the shader reads them: a sheet for each of its three sizes of tree and one for limbs. */
export class Breeze {
  readonly uniforms: { uSway: { value: THREE.DataArrayTexture } };
  private readonly data = new Uint16Array(SIDE * SIDE * 4 * 4);
  private readonly at: number[][] = [];
  constructor(private readonly wind?: Machine) {
    const t = new THREE.DataArrayTexture(this.data, SIDE, SIDE, 4);
    t.type = THREE.HalfFloatType;
    t.wrapS = t.wrapT = THREE.MirroredRepeatWrapping;
    t.minFilter = t.magFilter = THREE.LinearFilter;
    t.needsUpdate = true;
    this.uniforms = { uSway: { value: t } };
    if (wind) for (let k = 0; k < 4; k++) this.at.push(Array.from({ length: SIDE * SIDE * 2 }, (_, i) => wind.index(`g${i >> 1}.t${k}.${i & 1 ? "z" : "x"}`)));
  }
  update() {
    if (!this.wind) return;
    this.at.forEach((names, k) => names.forEach((n, i) => (this.data[(k * SIDE * SIDE + (i >> 1)) * 4 + (i & 1)] = THREE.DataUtils.toHalfFloat(this.wind!.value(n)))));
    this.uniforms.uSway.value.needsUpdate = true;
  }
}
/**
 * Bends a tree standing at `foot`. The stem leans as a cantilever does, most at the top, and keeps its length; a limb
 * moves with the limb of the solver's cell that lies beyond it, more the further out it reaches.
 */
const SWAY = `
uniform highp sampler2DArray uSway;
uniform vec3 uKind;
vec3 swayed(vec3 p, vec3 foot, float size, float turn) {
  vec2 at = foot.xz / ${(SIDE * CELL).toFixed(1)};
  vec2 top = texture(uSway, vec3(at, uKind.y)).xy;
  float up = clamp(p.y / uKind.x, 0.0, 1.2);
  float out_ = length(p.xz);
  vec2 way = out_ > 0.05 ? p.xz / out_ : vec2(0.0);
  vec2 limb = texture(uSway, vec3(at + way * 0.11 + floor(p.y * 0.4) * 0.071, 3.0)).xy;
  vec2 lean = top * pow(up, 1.7) + limb * smoothstep(0.3, 4.5, out_);
  // Into the tree's own turned frame.
  lean = vec2(lean.x * cos(turn) - lean.y * sin(turn), lean.x * sin(turn) + lean.y * cos(turn)) / size;
  return vec3(p.x + lean.x, p.y - 0.5 * dot(lean, lean) / max(1.0, p.y), p.z + lean.y);
}`;
const PLACE = `
#ifdef CLOSE
  vec3 mFoot = treeAt.xyz;
  float mSize = treeAt.w;
  float mTurn = treeTurn;
#elif defined(USE_INSTANCING)
  vec3 mFoot = instanceMatrix[3].xyz;
  float mSize = length(instanceMatrix[1].xyz);
  float mTurn = atan(-instanceMatrix[0].z, instanceMatrix[0].x);
#else
  vec3 mFoot = modelMatrix[3].xyz;
  float mSize = 1.0;
  float mTurn = 0.0;
#endif`;

/* ---------- Wood ---------- */

/** Runs a smooth curve through a strand's points (Catmull and Rom's), `parts` pieces to each step. */
function smooth(s: Float32Array, parts: number): Float32Array {
  const n = s.length / 4;
  const out = new Float32Array(((n - 1) * parts + 1) * 4);
  for (let i = 0; i < n - 1; i++)
    for (let j = 0; j < parts; j++) {
      const t = j / parts;
      const [a, b, c, d] = [Math.max(0, i - 1) * 4, i * 4, (i + 1) * 4, Math.min(n - 1, i + 2) * 4];
      const o = (i * parts + j) * 4;
      for (let k = 0; k < 3; k++) {
        const [p, q, r, w] = [s[a + k]!, s[b + k]!, s[c + k]!, s[d + k]!];
        out[o + k] = 0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - w) * t * t + (3 * q - p - 3 * r + w) * t ** 3);
      }
      out[o + 3] = s[b + 3]! + (s[c + 3]! - s[b + 3]!) * t;
    }
  out.set(s.subarray((n - 1) * 4), (n - 1) * parts * 4);
  return out;
}

/** `near` to, every twig is there, limbs bend smoothly and each swells into a collar where it leaves its parent. */
function woodOf(tree: Tree, near = false): { geometry: THREE.BufferGeometry; thick: number } {
  const place: number[] = [];
  const facing: number[] = [];
  const uv: number[] = [];
  const girth: number[] = [];
  const index: number[] = [];
  let thick = 0;
  const conifer = SPECIES[tree.name].masses[0] === 0;
  for (const [which, strand] of tree.strands.entries()) {
    const start = strand[7]!;
    if (!near && start < (conifer ? 0.0052 : 0.0045)) continue;
    const s = near ? smooth(strand, start > 0.03 ? 4 : start > 0.006 ? 2 : 1) : strand;
    const n = s.length / 4;
    const joint = tree.joints[which]!;
    if (near && joint)
      for (let i = 0, along = 0; i < n; i++) {
        if (i) along += Math.hypot(s[i * 4]! - s[i * 4 - 4]!, s[i * 4 + 1]! - s[i * 4 - 3]!, s[i * 4 + 2]! - s[i * 4 - 2]!);
        s[i * 4 + 3] = Math.min(joint * 0.92, s[i * 4 + 3]! * (1 + 0.6 * Math.exp(-Math.max(0, along - joint) / (0.7 * joint + s[i * 4 + 3]!))));
      }
    // Points along the strand, leaving out those that thin, straight wood does not need.
    const keep: number[] = [];
    for (let i = 0; i < n; i++) if (near || i === 0 || i === n - 1 || s[i * 4 + 3]! > 0.035 || i % 2 === 0) keep.push(i);
    const sides = start > 0.14 ? (near ? 28 : 16) : start > 0.07 ? 10 : start > 0.03 ? 7 : start > 0.012 ? 5 : 3;
    const round = Math.max(1, Math.round((2 * Math.PI * start) / BARK.wide));
    let [ux, uy, uz] = [0, 0, 0];
    let along = (place.length % 97) / 97;
    const from = along;
    const first = place.length / 3;
    keep.forEach((i, k) => {
      const [a, b] = [keep[Math.max(0, k - 1)]! * 4, keep[Math.min(keep.length - 1, k + 1)]! * 4];
      const d = new THREE.Vector3(s[b]! - s[a]!, s[b + 1]! - s[a + 1]!, s[b + 2]! - s[a + 2]!).normalize();
      if (k === 0) [ux, uy, uz] = Math.abs(d.y) < 0.9 ? [0, 1, 0] : [1, 0, 0];
      // The ring's own axes, carried along so that the bark does not twist.
      const dot = ux * d.x + uy * d.y + uz * d.z;
      const u = new THREE.Vector3(ux - d.x * dot, uy - d.y * dot, uz - d.z * dot).normalize();
      [ux, uy, uz] = [u.x, u.y, u.z];
      const w = new THREE.Vector3().crossVectors(d, u);
      const [x, y, z, r] = [s[i * 4]!, s[i * 4 + 1]!, s[i * 4 + 2]!, s[i * 4 + 3]!];
      if (k) along += Math.hypot(x - s[a]!, y - s[a + 1]!, z - s[a + 2]!);
      const foot = start > 0.1 && y < 1.6 ? Math.exp(-y / 0.4) : 0;
      for (let q = 0; q <= sides; q++) {
        const t = (q / sides) * Math.PI * 2;
        const [c, e] = [Math.cos(t), Math.sin(t)];
        const n = [u.x * c + w.x * e, u.y * c + w.y * e, u.z * c + w.z * e] as const;
        // Roots stand out from the foot in five or so buttresses.
        const rr = r * (1 + foot * 0.28 * Math.cos(t * 5 + 1.3 * Math.sin(t)) * (0.6 + 0.4 * Math.cos(t * 2 + 0.7)));
        place.push(x + n[0] * rr, y + n[1] * rr - foot * 0.04, z + n[2] * rr);
        facing.push(...n);
        uv.push((q / sides) * round, along / BARK.tall);
        // The bark of a limb takes on its parent's where the two join.
        girth.push(near && joint ? Math.max(r, joint * Math.exp(-Math.max(0, along - from - joint) / (1.6 * joint))) : r);
      }
      if (k) {
        const [p, o] = [first + (k - 1) * (sides + 1), first + k * (sides + 1)];
        for (let q = 0; q < sides; q++) index.push(p + q, o + q, p + q + 1, p + q + 1, o + q, o + q + 1);
      }
    });
    if (start > 0.045) thick = index.length;
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(place, 3));
  g.setAttribute("normal", new THREE.Int8BufferAttribute(facing.map((v) => Math.round(v * 127)), 3, true));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setAttribute("girth", new THREE.Float32BufferAttribute(girth, 1));
  g.setIndex(index);
  return { geometry: g, thick };
}

function woodMaterial(name: Name, look: Look): THREE.MeshStandardMaterial {
  const s = SPECIES[name];
  const m = new THREE.MeshStandardMaterial({ roughness: 0.93 });
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, look.uniforms, {
      uBark: { value: look.bark },
      uKind: { value: new THREE.Vector3(s.wood.height, s.sway, s.bark.kind) },
      uYoung: { value: new THREE.Color(s.bark.young) },
      uOld: { value: new THREE.Color(s.bark.old) },
    });
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>\nattribute float girth;\nvarying vec3 vBark;\nvarying vec3 vStand;\n${SWAY}`)
      .replace("#include <begin_vertex>", `#include <begin_vertex>\n${PLACE}\nvStand = position;\ntransformed = swayed(transformed, mFoot, mSize, mTurn);\nvBark = vec3(uv, girth);`);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\nuniform highp sampler2DArray uBark;\nuniform vec3 uKind;\nuniform vec3 uYoung;\nuniform vec3 uOld;\nvarying vec3 vBark;\nvarying vec3 vStand;`)
      .replace("#include <color_fragment>", `#include <color_fragment>
vec4 mBark = texture(uBark, vec3(vBark.xy, uKind.z));
// Bark roughens with age: twigs and young limbs are smooth.
float mAge = smoothstep(0.03, 0.17, vBark.z);
float mFace = mix(1.0, mBark.r, mAge);
vec3 mSkin = mix(uYoung, uOld, mAge);
diffuseColor.rgb = mSkin * mix(0.5, 1.2, mFace) * (0.86 + 0.22 * mBark.g + 0.12 * mBark.b);
// Tulip tree's furrows are paler than its ridges.
if (uKind.z > 3.5 && uKind.z < 4.5) diffuseColor.rgb = mix(uOld * 1.45, uOld * 0.82, mFace) * (0.9 + 0.2 * mBark.b);
// Moss and lichen on the damp foot and the north side.
float mMoss = smoothstep(0.62, 0.9, mBark.b * 0.4 + 0.5 * exp(-vStand.y / 1.1) + 0.22 * mAge * (1.0 - mFace));
diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.115, 0.15, 0.06), mMoss * 0.65);`)
      .replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>
{
  float high = (mBark.r * mAge * 0.017 + mBark.b * 0.0012) * smoothstep(0.0, 0.05, vBark.z);
  vec3 gX = dFdx(-vViewPosition), gY = dFdy(-vViewPosition);
  vec3 g1 = cross(gY, normal), g2 = cross(normal, gX);
  float gD = dot(gX, g1);
  vec3 gG = sign(gD) * (dFdx(high) * g1 + dFdy(high) * g2);
  normal = normalize(abs(gD) * normal - gG);
}`)
      .replace("#include <aomap_fragment>", `#include <aomap_fragment>
{
  float open = mix(0.35, 1.0, mFace) * uShadeAt(vStand);
  reflectedLight.indirectDiffuse *= open;
  reflectedLight.indirectSpecular *= open;
}`)
      .replace("#include <opaque_fragment>", SHOT("sqrt(0.5 * mix(0.5, 1.2, mFace)), 0.5, 1.0", "uShadeAt(vStand) * 0.5"))
      // Wood inside the crown stands in the leaves' shade.
      .replace("void main() {", `float uShadeAt(vec3 p) { return mix(1.0, 0.42, smoothstep(uKind.x * 0.35, uKind.x * 0.6, p.y)); }\nvoid main() {`);
  };
  m.customProgramCacheKey = () => `tree-wood-${switches(m).defines.SHOT ?? 0}`;
  return m;
}

/* ---------- Leaves ---------- */

/** One gently folded card for each spray: six corners, four triangles. */
function leavesOf(tree: Tree): THREE.BufferGeometry {
  const s = SPECIES[tree.name];
  const count = tree.sprays.length / SPRAY;
  const span = spanOf(s.leaf);
  const half = Math.min(0.5, (s.leaf.spray.wide * 0.62) / span);
  const place = new Float32Array(count * 18);
  const reach = new Float32Array(count * 18);
  const facing = new Int8Array(count * 24);
  const uv = new Uint16Array(count * 12);
  const more = new Uint8Array(count * 24);
  const index = new Uint32Array(count * 12);
  const q = new THREE.Quaternion();
  const v = new THREE.Vector3();
  for (let i = 0; i < count; i++) {
    const o = i * SPRAY;
    const f = tree.sprays;
    q.set(f[o + 3]!, f[o + 4]!, f[o + 5]!, f[o + 6]!);
    const size = f[o + 7]!;
    const cell = cellOf(tree.name, i % 2);
    const flip = f[o + 12]! > 0.5 ? -1 : 1;
    for (let k = 0; k < 6; k++) {
      const [a, b] = [(k % 3) - 1, Math.floor(k / 3)];
      v.set(a * half * span, b * span, (a ? -0.2 : 0.1) * half * span - b * 0.12 * span).multiplyScalar(size).applyQuaternion(q);
      const c = i * 6 + k;
      place.set([f[o]!, f[o + 1]!, f[o + 2]!], c * 3);
      reach.set([v.x, v.y, v.z], c * 3);
      facing.set([f[o + 9]! * 127, f[o + 10]! * 127, f[o + 11]! * 127, 0], c * 4);
      uv.set([(cell.u + (0.5 + a * flip * half * 0.985) / SHEET.across) * 65535, (cell.v + Math.min(0.995, 0.015 + b * 0.98) / SHEET.down) * 65535], c * 2);
      more.set([Math.min(1, f[o + 8]!) * 255, f[o + 12]! * 255, Math.min(1, f[o + 1]! / tree.stand.height) * 255, 0], c * 4);
    }
    const c = i * 6;
    index.set([c, c + 1, c + 3, c + 1, c + 4, c + 3, c + 1, c + 2, c + 4, c + 2, c + 5, c + 4], i * 12);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(place, 3));
  g.setAttribute("reach", new THREE.BufferAttribute(reach, 3));
  g.setAttribute("normal", new THREE.BufferAttribute(facing, 4, true));
  g.setAttribute("uv", new THREE.BufferAttribute(uv, 2, true));
  g.setAttribute("more", new THREE.BufferAttribute(more, 4, true));
  g.setIndex(new THREE.BufferAttribute(index, 1));
  return g;
}

interface Look {
  uniforms: Record<string, THREE.IUniform>;
  sheet: Sheet;
  /** Single leaves, shoots and tufts, for trees near to. */
  pieces: Sheet;
  bark: THREE.DataArrayTexture;
}
const LEAF_VERTEX = (coarse: number) => `#include <begin_vertex>
${PLACE}
transformed = swayed(position + reach * ${coarse.toFixed(3)}, mFoot, mSize, mTurn);
vMore = more;
vLeaf = uv;
vTurn = uTurn >= 0.0 ? uTurn : fract(sin(dot(mFoot.xz, vec2(12.9898, 78.233))) * 43758.5453);`;
/** Near to, every piece of a spray is placed by the spray's own numbers, which the tree's grown list holds. */
const CLOSE_COMMON = `
attribute vec4 treeAt;
attribute float treeTurn;
attribute vec3 sprayAt;
attribute vec4 sprayWay;
attribute vec2 sprayWhat;
attribute vec3 sprayFace;
attribute float sprayChance;
attribute float piece;
varying vec4 vMore;
varying vec2 vLeaf;
varying float vTurn;
varying float vPiece;`;
const CLOSE_VERTEX = (tall: number) => `${PLACE}
vec3 mReach = position * sprayWhat.x;
if (sprayChance > 0.5) mReach.x = -mReach.x;
mReach += 2.0 * cross(sprayWay.xyz, cross(sprayWay.xyz, mReach) + sprayWay.w * mReach);
vec3 transformed = swayed(sprayAt + mReach, mFoot, mSize, mTurn);
vMore = vec4(min(1.0, sprayWhat.y), sprayChance, min(1.0, sprayAt.y / ${tall.toFixed(2)}), 0.0);
vLeaf = uv;
vPiece = piece;
vTurn = fract(sin(dot(mFoot.xz, vec2(12.9898, 78.233))) * 43758.5453);`;
/**
 * Under SHOT, the shader writes what the pictures of far trees keep. Sheet 1: tone, how ready this part of the crown is to
 * turn, and wood or leaf. Sheet 2: the way it faces in the camera's frame, and how much sky it sees.
 */
const SHOT = (what: string, open: string) => `#include <opaque_fragment>
#ifdef SHOT
#if SHOT == 1
gl_FragColor = vec4(${what}, 1.0);
#else
gl_FragColor = vec4(normal * 0.5 + 0.5, ${open});
#endif
#endif`;
/** The shader switches of a material, which three keeps on the object but leaves out of its published types. */
export const switches = (m: THREE.Material) => m as THREE.Material & { defines: Record<string, string | number> };
/** The colour of a leaf: `ready` is how far ahead of its tree it is, `turn` the tree's own number. */
const TURNING = `
uniform float uSeason;
vec3 leafColour(float ready, float turn, float conifer, float early, vec3 summer, vec3 a, vec3 b, vec3 c) {
  float turned = conifer > 0.5 ? 0.0 : clamp((uSeason + early) * 2.2 - 0.9 + (turn - 0.5) * 1.5 + ready, 0.0, 1.0);
  float pick = clamp(0.25 + ready * 0.75 + turn * 0.9 - 0.1, 0.0, 1.0) * 2.0;
  vec3 gold = mix(mix(a, b, min(1.0, pick)), c, max(0.0, pick - 1.0));
  vec3 leaf = summer * (1.0 + 0.4 * ready) * mix(vec3(1.0), vec3(1.12, 1.04, 0.8), turn);
  return mix(mix(leaf, gold, smoothstep(0.0, 1.0, turned)), turn < 0.5 ? c : b, conifer * 0.18);
}`;
const COVER = `
vec4 mTone = texture2D(uTone, vLeaf);
{
  // Keep a spray's cover the same however small it is drawn.
  vec2 px = vLeaf * vec2(textureSize(uTone, 0));
  float mip = max(0.0, 0.5 * log2(max(dot(dFdx(px), dFdx(px)), dot(dFdy(px), dFdy(px)))));
  mTone.a = clamp((mTone.a * (1.0 + mip * 0.24) - 0.42) / max(fwidth(mTone.a), 0.0001) + 0.5, 0.0, 1.0);
  if (mTone.a < 0.35) discard;
}`;

function leafMaterial(name: Name, look: Look, coarse: number, close = false): { drawn: THREE.MeshStandardMaterial; shadow: THREE.MeshDepthMaterial } {
  const s = SPECIES[name];
  const linear = (c: string) => new THREE.Color(c);
  const conifer = s.masses[0] === 0;
  const uniforms = {
    ...look.uniforms,
    uTone: { value: (close ? look.pieces : look.sheet).tone },
    uFacing: { value: (close ? look.pieces : look.sheet).facing },
    uKind: { value: new THREE.Vector3(s.wood.height, s.sway, conifer ? 1 : 0) },
    uSummer: { value: linear(s.summer) },
    uTurned: { value: s.autumn.map(linear) },
    uWood: { value: linear(s.bark.young) },
    uEarly: { value: s.early },
  };
  const drawn = new THREE.MeshStandardMaterial({ side: THREE.DoubleSide, roughness: conifer ? 0.62 : 0.55, alphaToCoverage: true });
  if (close) switches(drawn).defines.CLOSE = 1;
  drawn.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    if (close)
      shader.vertexShader = shader.vertexShader
        .replace("#include <common>", `#include <common>\n${CLOSE_COMMON}\n${SWAY}`)
        .replace("#include <beginnormal_vertex>", "vec3 objectNormal = sprayFace;")
        .replace("#include <begin_vertex>", CLOSE_VERTEX(s.wood.height));
    else shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>\nattribute vec3 reach;\nattribute vec4 more;\nvarying vec4 vMore;\nvarying vec2 vLeaf;\nvarying float vTurn;\nuniform float uTurn;\n${SWAY}`)
      .replace("#include <begin_vertex>", LEAF_VERTEX(coarse));
    const lights = THREE.ShaderChunk.lights_fragment_begin.replaceAll(
      "RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );",
      `RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
		// A leaf lets a quarter of the light through, yellower than what it turns back.
		reflectedLight.directDiffuse += directLight.color * mThrough * saturate(0.25 - 0.75 * dot(mSpray, directLight.direction)) * RECIPROCAL_PI * mSun;`,
    );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>
uniform sampler2D uTone;
uniform sampler2D uFacing;
uniform vec3 uKind;
uniform vec3 uSummer;
uniform vec3 uTurned[3];
uniform vec3 uWood;
uniform float uEarly;
${TURNING}
varying vec4 vMore;
varying vec2 vLeaf;
varying float vTurn;
#ifdef CLOSE
varying float vPiece;
#endif`)
      .replace("#include <color_fragment>", `#include <color_fragment>
${COVER}
#ifdef CLOSE
mTone.g = vPiece;
mTone.r *= 0.84 + 0.31 * vPiece;
#endif
diffuseColor.a = mTone.a;
// Autumn starts at the top and the sunny side, and no two trees or leaves turn together.
float mReady = (vMore.x - 0.4) * 0.9 + (mTone.g - 0.5) * 0.7 + (vMore.y - 0.5) * 0.5;
vec3 mLeaf = leafColour(mReady, vTurn, uKind.z, uEarly, uSummer, uTurned[0], uTurned[1], uTurned[2]);
mLeaf = mix(mLeaf, uWood, step(0.5, mTone.b));
diffuseColor.rgb = mLeaf * (0.35 + 1.0 * mTone.r);
vec3 mThrough = mLeaf * (0.5 + 0.7 * mTone.r) * vec3(1.06, 1.04, 0.72) * (uKind.z > 0.5 ? 0.25 : 0.66) * (1.0 - mTone.b);`)
      .replace("#include <normal_fragment_maps>", `
vec3 mSpray;
{
  // The way each leaf faces, from the sheet, turned into the card's own frame; then eased towards the way the whole mass
  // of leaves faces, which is how a crown takes the light at a distance.
  vec3 q0 = dFdx(-vViewPosition), q1 = dFdy(-vViewPosition);
  vec2 s0 = dFdx(vLeaf), s1 = dFdy(vLeaf);
  vec3 flat_ = normalize(cross(q0, q1));
  vec3 t0 = cross(q1, flat_) * s0.x + cross(flat_, q0) * s1.x;
  vec3 b0 = cross(q1, flat_) * s0.y + cross(flat_, q0) * s1.y;
  float k = inversesqrt(max(max(dot(t0, t0), dot(b0, b0)), 1e-12));
  vec3 leaf = texture2D(uFacing, vLeaf).xyz * 2.0 - 1.0;
  mSpray = normalize(t0 * k * leaf.x + b0 * k * leaf.y + flat_ * max(0.2, leaf.z));
  vec3 mass = normalize(vNormal);
  if (dot(mSpray, mass) < 0.0) mSpray = reflect(mSpray, mass);
  normal = normalize(mix(mSpray, mass, uKind.z > 0.5 ? 0.62 : 0.5));
}`)
      .replace("#include <lights_fragment_begin>", `float mSun = mix(0.7, 1.0, vMore.x);\n${lights}`)
      .replace("#include <aomap_fragment>", `#include <aomap_fragment>
{
  // Light from the sky, dimmed by the leaves it came through and greened by them.
  float sky = pow(vMore.x, 0.6) * 1.5 + 0.08;
  reflectedLight.indirectDiffuse *= sky;
  reflectedLight.indirectDiffuse += mThrough * sky * 0.09;
  reflectedLight.indirectSpecular *= sky * 0.35;
  reflectedLight.directDiffuse *= mSun;
  reflectedLight.directSpecular *= mSun * 0.55;
}`)
      .replace("#include <opaque_fragment>", SHOT("sqrt(mTone.r * 0.5), clamp(0.5 + 0.5 * mReady, 0.0, 1.0), step(0.5, mTone.b)", "vMore.x"));
  };
  drawn.customProgramCacheKey = () => `tree-leaf-${close ? `close-${s.wood.height}` : coarse}-${switches(drawn).defines.SHOT ?? 0}`;
  const shadow = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, side: THREE.DoubleSide });
  shadow.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", `#include <common>\nattribute vec3 reach;\nattribute vec4 more;\nvarying vec4 vMore;\nvarying vec2 vLeaf;\nvarying float vTurn;\nuniform float uTurn;\n${SWAY}`)
      .replace("#include <begin_vertex>", LEAF_VERTEX(coarse));
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nuniform sampler2D uTone;\nvarying vec2 vLeaf;")
      .replace("#include <map_fragment>", "if (texture2D(uTone, vLeaf).a < 0.4) discard;");
  };
  shadow.customProgramCacheKey = () => `tree-leaf-shadow-${coarse}`;
  return { drawn, shadow };
}

/* ---------- The forest ---------- */

/**
 * Levels of detail for a lens of 35 degrees: up to this far, this share of the sprays is drawn, each larger to keep the
 * leaf area. Beyond the last, a tree is a picture of itself.
 */
export const LEVELS = [
  { far: 72, share: 1 },
  { far: 135, share: 1 / 1.8 },
] as const;
/** The nearest few trees within this many metres are drawn leaf by leaf. */
const CLOSE = { far: 25, most: 5 };
/** Trees change to pictures one by one over this much more of the last distance. */
const BAND = 0.18;
const step01 = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

export interface Planted {
  name: Name;
  at: [number, number, number];
  /** Height over the species' usual. */
  size: number;
  turn: number;
  /** The tree's own number, 0 to 1. */
  chance: number;
  open?: boolean;
}
interface Kind {
  tree: Tree;
  meshes: { wood: THREE.InstancedMesh; leaves: THREE.InstancedMesh }[];
  /** What the tree is drawn with near to, made the first time one comes that near. */
  close?: Close;
}
interface Standing {
  kind: Kind;
  matrix: THREE.Matrix4;
  at: THREE.Vector3;
  tall: number;
  chance: number;
}
interface Close {
  wood: THREE.InstancedMesh;
  /** The sprays as cards, which cast the shadow. */
  shade: THREE.InstancedMesh;
  /** For each tree, a mesh for each of the two shapes of spray. */
  leaves: { meshes: THREE.Mesh[]; at: THREE.InstancedBufferAttribute; turn: THREE.InstancedBufferAttribute }[];
}

export class Forest {
  readonly group = new THREE.Group();
  readonly breeze: Breeze;
  private readonly look: Look;
  private readonly season = { value: 0.55 };
  private readonly kinds = new Map<string, Kind>();
  private planted: Standing[] = [];
  private readonly seen = new THREE.Vector3(1e9, 0, 0);
  private readonly facing = new THREE.Vector3();
  private distant: Distant | undefined;

  /** `season` runs from 0, midsummer, to 1, the end of October. */
  constructor(renderer: THREE.WebGLRenderer, o: { wind?: Machine; season?: number; cell?: number } = {}) {
    this.breeze = new Breeze(o.wind);
    if (o.season !== undefined) this.season.value = o.season;
    this.look = { uniforms: { ...this.breeze.uniforms, uSeason: this.season, uTurn: { value: -1 } }, sheet: sheet(renderer, o.cell), pieces: pieces(renderer), bark: bark() };
    noiseTexture();
  }

  /** Plants trees. Each species has `variants` grown shapes, and every tree is turned and sized its own way. */
  plant(trees: Planted[], variants = 2) {
    const groups = new Map<string, Planted[]>();
    trees.forEach((t, i) => {
      const id = `${t.name}/${t.open ? "open" : "wood"}/${t.open ? 0 : i % variants}`;
      const all = groups.get(id);
      if (all) all.push(t);
      else groups.set(id, [t]);
    });
    for (const [id, all] of groups) {
      const [name, where, which] = id.split("/") as [Name, "open" | "wood", string];
      const kind = this.kind(id, grow(name, Number(which) + 1, where), all.length);
      for (const t of all) {
        const matrix = new THREE.Matrix4().compose(new THREE.Vector3(...t.at), new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), t.turn), new THREE.Vector3(t.size, t.size, t.size));
        this.planted.push({ kind, matrix, at: new THREE.Vector3(...t.at), tall: t.size * kind.tree.stand.height, chance: t.chance });
      }
    }
    this.seen.set(1e9, 0, 0);
  }

  private kind(id: string, tree: Tree, count: number): Kind {
    const wood = woodOf(tree);
    const leaves = leavesOf(tree);
    const total = tree.sprays.length / SPRAY;
    const bark = woodMaterial(tree.name, this.look);
    const sphere = new THREE.Sphere(new THREE.Vector3(0, tree.stand.height / 2, 0), tree.stand.height * 0.7);
    const meshes = LEVELS.map(({ share }) => {
      // The levels share their numbers and differ in how much of the list they draw.
      const part = (g: THREE.BufferGeometry, n: number) => {
        const p = new THREE.BufferGeometry();
        for (const [k, a] of Object.entries(g.attributes)) p.setAttribute(k, a);
        p.setIndex(g.index);
        p.setDrawRange(0, n);
        p.boundingSphere = sphere;
        return p;
      };
      const { drawn, shadow } = leafMaterial(tree.name, this.look, 1 / Math.sqrt(share));
      const l = new THREE.InstancedMesh(part(leaves, Math.ceil(total * share) * 12), drawn, count);
      l.customDepthMaterial = shadow;
      const w = new THREE.InstancedMesh(part(wood.geometry, share === 1 ? Infinity : wood.thick), bark, count);
      for (const m of [w, l]) {
        m.castShadow = m.receiveShadow = true;
        m.frustumCulled = false;
        m.count = 0;
        this.group.add(m);
      }
      return { wood: w, leaves: l };
    });
    const made = { tree, meshes };
    this.kinds.set(id, made);
    return made;
  }

  /** Makes a kind's near form: whole wood, and every spray drawn piece by piece from the tree's own list. */
  private near(kind: Kind): Close {
    const { tree } = kind;
    const mesh = (g: THREE.BufferGeometry, m: THREE.Material) => {
      const one = new THREE.InstancedMesh(g, m, CLOSE.most);
      one.castShadow = true;
      one.frustumCulled = false;
      one.count = 0;
      this.group.add(one);
      return one;
    };
    const wood = mesh(woodOf(tree, true).geometry, woodMaterial(tree.name, this.look));
    wood.receiveShadow = true;
    const cards = kind.meshes[0]!.leaves;
    const shade = mesh(cards.geometry, new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false }));
    shade.customDepthMaterial = cards.customDepthMaterial!;
    const { drawn } = leafMaterial(tree.name, this.look, 1, true);
    const count = tree.sprays.length / SPRAY;
    // Every other spray has the other shape, so each shape steps through the list two at a time.
    const list = new Float32Array((count + 1) * SPRAY);
    list.set(tree.sprays);
    const both = new THREE.InstancedInterleavedBuffer(list.subarray(0, Math.ceil(count / 2) * 2 * SPRAY), SPRAY * 2);
    const bases = [0, 1].map((which) => closeOf(tree.name, which));
    const leaves = Array.from({ length: CLOSE.most }, () => {
      const at = new THREE.InstancedBufferAttribute(new Float32Array(4), 4, false, 1e6);
      const turn = new THREE.InstancedBufferAttribute(new Float32Array(1), 1, false, 1e6);
      const meshes = bases.map((base, which) => {
        const g = new THREE.InstancedBufferGeometry();
        g.setAttribute("treeAt", at);
        g.setAttribute("treeTurn", turn);
        for (const [k, a] of Object.entries(base.attributes)) g.setAttribute(k, a);
        for (const [k, size, from] of [["sprayAt", 3, 0], ["sprayWay", 4, 3], ["sprayWhat", 2, 7], ["sprayFace", 3, 9], ["sprayChance", 1, 12]] as const)
          g.setAttribute(k, new THREE.InterleavedBufferAttribute(both, size, from + which * SPRAY));
        g.setIndex(base.index);
        g.instanceCount = Math.floor((count + 1 - which) / 2);
        const one = new THREE.Mesh(g, drawn);
        one.receiveShadow = true;
        one.frustumCulled = one.matrixAutoUpdate = one.visible = false;
        this.group.add(one);
        return one;
      });
      return { meshes, at, turn };
    });
    return { wood, shade, leaves };
  }

  private detail = 1;
  /** Draws trees in full only up to `share` of the usual distances, for small pictures and slow graphics cards. */
  spare(share: number) {
    if (share === this.detail) return;
    this.detail = share;
    this.seen.set(1e9, 0, 0);
  }
  /**
   * Picks what to draw for a camera in the forest's own frame: whole trees near it whose crown or shadow falls in the
   * picture, and photographs of the rest. `towards` points at the sun.
   */
  sort(camera: THREE.PerspectiveCamera, towards: THREE.Vector3, always = false) {
    const eye = this.group.worldToLocal(camera.getWorldPosition(new THREE.Vector3()));
    this.distant?.face(eye, towards);
    const facing = camera.getWorldDirection(new THREE.Vector3());
    if (!always && eye.distanceTo(this.seen) < 1.5 && facing.dot(this.facing) > 0.9994) return;
    this.seen.copy(eye);
    this.facing.copy(facing);
    const zoom = (this.detail * Math.tan(THREE.MathUtils.degToRad(17.5))) / Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
    const last = LEVELS[LEVELS.length - 1]!.far * zoom;
    this.distant?.from(eye, last);
    const view = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse).multiply(this.group.matrixWorld));
    const ball = new THREE.Sphere();
    const counts = new Map<Kind, number[]>();
    const close: { t: Standing; d: number }[] = [];
    const put = (t: Standing, d: number) => {
      const level = LEVELS.findIndex(({ far }) => d < far * zoom);
      const at = level < 0 ? LEVELS.length - 1 : level;
      let c = counts.get(t.kind);
      if (!c) counts.set(t.kind, (c = LEVELS.map(() => 0)));
      const m = t.kind.meshes[at]!;
      m.wood.setMatrixAt(c[at]!, t.matrix);
      m.leaves.setMatrixAt(c[at]!, t.matrix);
      c[at]!++;
    };
    for (const t of this.planted) {
      const d = t.at.distanceTo(eye);
      if (d > last * (1 + BAND) + 1 || (t.chance * 91.7) % 1 <= step01(last, last * (1 + BAND) + 1, d)) continue;
      // The tree's middle, then the middle and end of its shadow.
      ball.radius = t.tall * 0.6 + 3;
      const long = t.tall / Math.max(0.2, towards.y);
      const seen = [0, 0.5, 1].some((s) => {
        ball.center.set(t.at.x - towards.x * long * s, t.at.y + (t.tall / 2) * (1 - s), t.at.z - towards.z * long * s);
        return view.intersectsSphere(ball);
      });
      if (!seen) continue;
      if (d < CLOSE.far * zoom) close.push({ t, d });
      else put(t, d);
    }
    close.sort((a, b) => a.d - b.d);
    for (const { t, d } of close.slice(CLOSE.most)) put(t, d);
    const nears = new Map<Kind, number>();
    for (const { t } of close.slice(0, CLOSE.most)) {
      const c = (t.kind.close ??= this.near(t.kind));
      const n = nears.get(t.kind) ?? 0;
      nears.set(t.kind, n + 1);
      c.wood.setMatrixAt(n, t.matrix);
      c.shade.setMatrixAt(n, t.matrix);
      const { meshes, at, turn } = c.leaves[n]!;
      const e = t.matrix.elements;
      at.setXYZW(0, e[12], e[13], e[14], Math.hypot(e[4], e[5], e[6]));
      turn.setX(0, Math.atan2(-e[2], e[0]));
      at.needsUpdate = turn.needsUpdate = true;
      for (const m of meshes) {
        m.matrix.copy(t.matrix);
        m.matrixWorldNeedsUpdate = true;
      }
    }
    for (const kind of this.kinds.values())
      if (kind.close) {
        const { wood, shade, leaves } = kind.close;
        const n = nears.get(kind) ?? 0;
        for (const x of [wood, shade]) {
          x.count = n;
          x.visible = n > 0;
          x.instanceMatrix.needsUpdate = true;
        }
        leaves.forEach(({ meshes }, i) => meshes.forEach((m) => (m.visible = i < n)));
      }
    for (const kind of this.kinds.values())
      kind.meshes.forEach((m, i) => {
        const n = counts.get(kind)?.[i] ?? 0;
        for (const x of [m.wood, m.leaves]) {
          x.count = n;
          x.visible = n > 0;
          if (!n) continue;
          x.instanceMatrix.clearUpdateRanges();
          x.instanceMatrix.addUpdateRange(0, n * 16);
          x.instanceMatrix.needsUpdate = true;
        }
      });
  }
  /** Draws these trees as pictures wherever they are too far to be drawn whole. */
  picture(trees: Planted[], shots: Shots) {
    this.distant = new Distant(shots, trees, this.look.uniforms.uSeason!);
    this.group.add(this.distant.mesh);
    this.seen.set(1e9, 0, 0);
  }
  get textures() {
    return this.look;
  }

  /**
   * Photographs a tree of every species, grown in a wood and grown in the open, from three heights, for drawing trees too
   * far off to need branches. The pictures keep what the leaf shader works from, not colours, so that a tree keeps its own
   * when it changes to a picture.
   */
  photograph(renderer: THREE.WebGLRenderer, cell = 384): Shots {
    const [across, down] = [NAMES.length, LIFTS.length * 2];
    const make = () => new THREE.WebGLRenderTarget(cell * across, cell * down, { samples: 4, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, anisotropy: 4 });
    const [what, facing] = [make(), make()];
    const trees = NAMES.flatMap((name, i) =>
      (["wood", "open"] as const).map((where, j) => {
        const tree = grow(name, where === "wood" ? 2 : 1, where);
        const bark = woodMaterial(name, this.look);
        const { drawn } = leafMaterial(name, this.look, 1);
        drawn.alphaToCoverage = false;
        const meshes = [new THREE.Mesh(woodOf(tree).geometry, bark), new THREE.Mesh(leavesOf(tree), drawn)];
        for (const m of meshes) m.frustumCulled = false;
        return { i, j, materials: [bark, drawn], meshes, tall: tree.stand.height };
      }),
    );
    const scene = new THREE.Scene();
    const before = { target: renderer.getRenderTarget(), clear: renderer.getClearColor(new THREE.Color()), alpha: renderer.getClearAlpha(), auto: renderer.autoClear };
    renderer.autoClear = false;
    for (const [target, shot] of [[what, 1], [facing, 2]] as const) {
      renderer.setRenderTarget(target);
      // Clear to middling values, so that the edges of the pictures do not darken.
      renderer.setClearColor(shot === 1 ? new THREE.Color(0.5, 0.5, 0) : new THREE.Color(0.5, 0.6, 0.85), 0);
      renderer.clear();
      target.scissorTest = true;
      trees.forEach(({ i, j, materials, meshes, tall }, k) => {
        for (const m of materials) {
          switches(m).defines.SHOT = shot;
          m.needsUpdate = true;
        }
        scene.add(...meshes);
        LIFTS.forEach((lift, l) => {
          const half = tall * FRAME;
          const eye = new THREE.OrthographicCamera(-half, half, half, -half, 1, 400);
          const a = j * 1.9 + 0.4;
          eye.position.set(Math.cos(lift) * Math.sin(a) * 150, tall / 2 + Math.sin(lift) * 150, Math.cos(lift) * Math.cos(a) * 150);
          eye.lookAt(0, tall / 2, 0);
          target.viewport.set(i * cell, (l * 2 + j) * cell, cell, cell);
          target.scissor.copy(target.viewport);
          target.texture.generateMipmaps = k === trees.length - 1 && l === LIFTS.length - 1;
          renderer.setRenderTarget(target);
          renderer.render(scene, eye);
        });
        scene.remove(...meshes);
      });
    }
    renderer.setRenderTarget(before.target);
    renderer.setClearColor(before.clear, before.alpha);
    renderer.autoClear = before.auto;
    for (const t of trees) {
      for (const m of t.materials) m.dispose();
      for (const m of t.meshes) m.geometry.dispose();
    }
    return { what: what.texture, facing: facing.texture, talls: trees.map((t) => t.tall) };
  }
}

/* ---------- Trees in the distance ---------- */

/** How far above level the camera stood for each row of pictures, and half a picture's side over the tree's height. */
const LIFTS = [0.1, 0.6, 1.15] as const;
const FRAME = 0.54;
export interface Shots {
  what: THREE.Texture;
  facing: THREE.Texture;
  /** Heights of the trees photographed: each species grown in a wood, then in the open. */
  talls: number[];
}
/** Sets a picture of a tree upright, facing `to`. */
const PICTURE = `
attribute vec4 foot;
attribute vec4 kind;
uniform vec3 uEye;
uniform vec3 uFrom;
uniform float uNear;
uniform vec3 uToSun;
varying vec2 vPic;
varying vec2 vPic2;
varying float vRow;
varying float vShow;
flat varying vec4 vKind;
flat varying float vTurn;
flat varying float vFlip;
vec3 mTo, mRight, mUp;
vec3 pictured(vec2 at, vec3 to) {
  mTo = to;
  mRight = normalize(cross(vec3(0.0, 1.0, 0.0), mTo));
  mUp = cross(mTo, mRight);
  // The rows of pictures were taken from ${LIFTS.join(", ")} radians up.
  float lift = asin(clamp(mTo.y, -1.0, 1.0));
  float row = lift < ${LIFTS[1].toFixed(2)} ? clamp((lift - ${LIFTS[0].toFixed(2)}) / ${(LIFTS[1] - LIFTS[0]).toFixed(2)}, 0.0, 1.0) : 1.0 + clamp((lift - ${LIFTS[1].toFixed(2)}) / ${(LIFTS[2] - LIFTS[1]).toFixed(2)}, 0.0, 1.0);
  float low = min(1.0, floor(row));
  vRow = row - low;
  vFlip = fract(kind.y * 3.17) > 0.5 ? -1.0 : 1.0;
  vec2 in_ = vec2(at.x * vFlip, at.y) * 0.496 + 0.5;
  vPic = vec2((kind.x + in_.x) / ${NAMES.length}.0, (low * 2.0 + kind.z + in_.y) / ${LIFTS.length * 2}.0);
  vPic2 = vPic + vec2(0.0, 2.0 / ${LIFTS.length * 2}.0);
  vKind = kind;
  vTurn = fract(sin(dot(foot.xz, vec2(12.9898, 78.233))) * 43758.5453);
  vShow = fract(kind.y * 91.7) - smoothstep(uNear, uNear * ${(1 + BAND).toFixed(3)} + 1.0, distance(foot.xyz, uFrom));
  return foot.xyz + vec3(0.0, foot.w * 0.5, 0.0) + (mRight * at.x + mUp * at.y) * foot.w * ${FRAME.toFixed(3)};
}`;
/** Many far trees, each a picture of a grown one that turns to the camera and is coloured and lit where it stands. */
export class Distant {
  readonly mesh: THREE.Mesh;
  private readonly at = { uEye: { value: new THREE.Vector3() }, uFrom: { value: new THREE.Vector3() }, uNear: { value: 0 }, uToSun: { value: new THREE.Vector3(0, 1, 0) } };
  constructor(shots: Shots, trees: Planted[], season: THREE.IUniform) {
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3));
    g.setIndex([0, 1, 2, 0, 2, 3]);
    const foot = new Float32Array(trees.length * 4);
    const kind = new Float32Array(trees.length * 4);
    const number = new Map(NAMES.map((n, i) => [n, i]));
    trees.forEach((t, i) => {
      const n = number.get(t.name)!;
      const open = t.open ? 1 : 0;
      foot.set([...t.at, t.size * shots.talls[n * 2 + open]!], i * 4);
      kind.set([n, t.chance, open, SPECIES[t.name].masses[0] === 0 ? 1 : 0], i * 4);
    });
    g.setAttribute("foot", new THREE.InstancedBufferAttribute(foot, 4));
    g.setAttribute("kind", new THREE.InstancedBufferAttribute(kind, 4));
    g.instanceCount = trees.length;
    const all = NAMES.map((n) => SPECIES[n]);
    const colour = (c: string) => new THREE.Color(c);
    const uniforms = {
      ...this.at,
      uSeason: season,
      uWhat: { value: shots.what },
      uFacing: { value: shots.facing },
      uSummers: { value: all.map((s) => colour(s.summer)) },
      uTurneds: { value: all.flatMap((s) => s.autumn.map(colour)) },
      uWoods: { value: all.map((s) => colour(s.bark.old)) },
      uEarlies: { value: all.map((s) => s.early) },
    };
    const m = new THREE.MeshStandardMaterial({ roughness: 0.62, alphaToCoverage: true });
    m.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms);
      shader.vertexShader = shader.vertexShader
        .replace("#include <common>", `#include <common>\n${PICTURE}\nvarying vec3 vRight_;\nvarying vec3 vUp_;\nvarying vec3 vTo_;`)
        .replace("#include <begin_vertex>", `vec3 transformed = pictured(position.xy, normalize(uEye - foot.xyz - vec3(0.0, foot.w * 0.5, 0.0)));
if (vShow > 0.0) transformed = foot.xyz;
vRight_ = normalMatrix * mRight * vFlip;
vUp_ = normalMatrix * mUp;
vTo_ = normalMatrix * mTo;`);
      const lights = THREE.ShaderChunk.lights_fragment_begin.replaceAll(
        "RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );",
        `RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
		reflectedLight.directDiffuse += directLight.color * mThrough * saturate(0.25 - 0.75 * dot(normal, directLight.direction)) * RECIPROCAL_PI;`,
      );
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", `#include <common>
uniform sampler2D uWhat;
uniform sampler2D uFacing;
uniform vec3 uSummers[${all.length}];
uniform vec3 uTurneds[${all.length * 3}];
uniform vec3 uWoods[${all.length}];
uniform float uEarlies[${all.length}];
varying vec2 vPic;
varying vec2 vPic2;
varying float vRow;
varying float vShow;
flat varying vec4 vKind;
flat varying float vTurn;
varying vec3 vRight_;
varying vec3 vUp_;
varying vec3 vTo_;
${TURNING}`)
        .replace("#include <color_fragment>", `
vec4 mSeen = mix(texture2D(uWhat, vPic), texture2D(uWhat, vPic2), vRow);
vec4 mFace = mix(texture2D(uFacing, vPic), texture2D(uFacing, vPic2), vRow);
float mCover = clamp((mSeen.a - 0.42) / max(fwidth(mSeen.a), 0.0001) + 0.5, 0.0, 1.0);
if (mCover < 0.3) discard;
int mK = int(vKind.x + 0.5);
float mTone = mSeen.r * mSeen.r * 2.0;
vec3 mLeaf = leafColour(mSeen.g * 2.0 - 1.0, vTurn, vKind.w, uEarlies[mK], uSummers[mK], uTurneds[mK * 3], uTurneds[mK * 3 + 1], uTurneds[mK * 3 + 2]);
vec3 mThrough = mLeaf * (0.5 + 0.7 * mTone) * vec3(1.06, 1.04, 0.72) * (vKind.w > 0.5 ? 0.25 : 0.66) * (1.0 - mSeen.b);
diffuseColor = vec4(mix(mLeaf * (0.35 + mTone), uWoods[mK] * mTone, mSeen.b), mCover);`)
        .replace("#include <normal_fragment_maps>", `
{
  vec3 n = mFace.xyz * 2.0 - 1.0;
  normal = normalize(vRight_ * n.x + vUp_ * n.y + vTo_ * n.z);
}`)
        .replace("#include <lights_fragment_begin>", lights)
        .replace("#include <aomap_fragment>", `#include <aomap_fragment>
{
  // Sky light as in the whole tree; the sun reaches in through the leaves about as far as the sky does.
  float sky = pow(mFace.a, 0.6) * 1.5 + 0.08;
  float sun = mix(0.22, 1.0, smoothstep(0.12, 0.62, mFace.a));
  reflectedLight.indirectDiffuse *= sky;
  reflectedLight.indirectDiffuse += mThrough * sky * 0.09;
  reflectedLight.indirectSpecular *= sky * 0.35;
  reflectedLight.directDiffuse *= sun;
  reflectedLight.directSpecular *= sun * 0.4;
}`);
    };
    this.mesh = new THREE.Mesh(g, m);
    const shadow = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, side: THREE.DoubleSide });
    shadow.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms);
      shader.vertexShader = shader.vertexShader
        .replace("#include <common>", `#include <common>\n${PICTURE}`)
        // Seen from the sun; the card stands at the middle of the crown, so the near half shades and the far half is shaded.
        .replace("#include <begin_vertex>", `vec3 transformed = pictured(position.xy, uToSun);\nif (vShow > 0.0) transformed = foot.xyz;`);
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\nuniform sampler2D uWhat;\nvarying vec2 vPic;\nvarying vec2 vPic2;\nvarying float vRow;")
        .replace("#include <map_fragment>", "if (mix(texture2D(uWhat, vPic).a, texture2D(uWhat, vPic2).a, vRow) < 0.45) discard;");
    };
    this.mesh.customDepthMaterial = shadow;
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.mesh.frustumCulled = false;
  }
  /** Turns the pictures to a camera, and their shadows to the sun. */
  face(eye: THREE.Vector3, towards: THREE.Vector3) {
    this.at.uEye.value.copy(eye);
    this.at.uToSun.value.copy(towards);
  }
  /** Trees nearer than `metres` to `eye` are drawn whole by the forest, not here. */
  from(eye: THREE.Vector3, metres: number) {
    this.at.uFrom.value.copy(eye);
    this.at.uNear.value = metres;
  }
}
export { NAMES };

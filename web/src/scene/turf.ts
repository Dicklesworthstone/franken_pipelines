/**
 * What grows close to the camera: grass blade by blade and corn stubble stalk by stalk, on the surveyed ground, where the
 * land cover says each belongs. The plants are set out on a grid fixed to the country, so walking the camera over it
 * brings new ones in at the edge and moves none, and they lean with the same wind as the trees.
 */
import * as THREE from "three";
import { FIELD, FIELDS, type Heights } from "../land/land";
import { noiseTexture, rng } from "./material";

/**
 * What covers a place, for the ground's own shader and for these plants alike. The survey's cells are ten metres square;
 * their edges are broken up at the scale of hedges and tree lines.
 */
export const WHAT = `
uniform sampler2D uMap;
uniform sampler2D uNoise;
uniform float uSide;
uniform highp usampler2D uFields;
// What holds the ground at a place. A field's kind is one of: ${FIELD.corn} corn stubble, ${FIELD.soy} soybean stubble, ${FIELD.sown} new wheat, ${FIELD.hay} hay,
// ${FIELD.bare} bare; its number is its own, from 0 to 1, and across is metres over its rows, which run the way it is long.
struct Ground { float wood; float crop; float built; float kind; float number; float across; vec2 over; };
Ground groundAt(vec2 p, vec4 n23, vec4 n170) {
  vec4 what = texture2D(uMap, p / uSide + 0.5 + (n23.rg - 0.5) * 24.0 / uSide);
  Ground g = Ground(smoothstep(0.35, 0.65, what.r), 0.0, what.b, 0.0, 0.0, 0.0, vec2(0.0, 1.0));
#ifdef WIDER
  // Past the survey of the fields, farmers still mow, plough and sow by the field, some two hundred metres to a side.
  vec2 field = floor((p + (n170.rg - 0.5) * 26.0) / vec2(210.0, 150.0));
  vec2 lot = fract(sin(vec2(dot(mod(field, 512.0), vec2(41.3, 289.1)), dot(mod(field, 512.0), vec2(97.7, 157.3)))) * 43758.5);
  g.crop = smoothstep(0.35, 0.65, what.g);
  g.kind = lot.x < 0.4 ? ${FIELD.corn}.0 : lot.x < 0.72 ? ${FIELD.soy}.0 : lot.x < 0.82 ? ${FIELD.sown}.0 : ${FIELD.hay}.0;
  g.number = lot.y;
  if (lot.y > 0.5) g.over = vec2(1.0, 0.0);
#else
  // Of the four cells round a place, the field that weighs most has it, so that edges run straight between cells.
  vec2 q = (p / uSide + 0.5) * ${FIELDS}.0 - 0.5 + (n23.ba - 0.5) * 0.35;
  ivec2 i = ivec2(floor(q));
  vec2 f = q - vec2(i);
  uvec2 c[4];
  float w[4];
  for (int k = 0; k < 4; k++) {
    ivec2 o = ivec2(k & 1, k >> 1);
    c[k] = texelFetch(uFields, clamp(i + o, ivec2(0), ivec2(${FIELDS - 1})), 0).rg;
    w[k] = (o.x == 1 ? f.x : 1.0 - f.x) * (o.y == 1 ? f.y : 1.0 - f.y);
  }
  uvec2 best = uvec2(0u);
  float most = 0.0;
  for (int k = 0; k < 4; k++) {
    float all_ = 0.0;
    for (int l = 0; l < 4; l++) if (c[l] == c[k]) all_ += w[l];
    if (all_ > most) { most = all_; best = c[k]; }
  }
  g.crop = best.x > 0u ? 1.0 : 0.0;
  g.wood *= 1.0 - g.crop;
  g.kind = float(best.x & 7u);
  g.number = float(best.y) / 255.0;
  float way = float(best.x >> 3u) * ${(Math.PI / 32).toFixed(8)};
  g.over = vec2(-sin(way), cos(way));
#endif
  g.across = dot(p, g.over);
  return g;
}`;
/** Metres from one row of corn to the next, and of wheat. */
export const ROW = { corn: 0.76, wheat: 0.19 } as const;

const HEAD = `
${WHAT}
uniform highp sampler2D uHeights;
uniform vec4 uGrid;
uniform sampler2D uFine;
uniform vec3 uBox;
uniform vec3 uEye;
uniform highp sampler2DArray uSway;
varying vec3 vTint;
varying float vLit;
uvec4 pcg(uvec4 v) {
  v = v * 1664525u + 1013904223u;
  v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
  v ^= v >> 16u;
  v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
  return v;
}
vec4 chance(vec2 id, uint k) { return vec4(pcg(uvec4(ivec4(ivec2(id), int(k), 7)))) / 4294967295.0; }
// The same two triangles to a square as the ground is drawn with.
float groundHeight(vec2 p) {
  vec2 g = clamp((p - uGrid.xy + uGrid.z * 0.5) / uGrid.z * (uGrid.w - 1.0), vec2(0.0), vec2(uGrid.w - 1.001));
  ivec2 i = ivec2(floor(g));
  vec2 f = g - floor(g);
  float a = texelFetch(uHeights, i, 0).r, b = texelFetch(uHeights, i + ivec2(1, 0), 0).r;
  float c = texelFetch(uHeights, i + ivec2(0, 1), 0).r, d = texelFetch(uHeights, i + ivec2(1, 1), 0).r;
  return f.x + f.y < 1.0 ? a + f.x * (b - a) + f.y * (c - a) : d + (1.0 - f.x) * (c - d) + (1.0 - f.y) * (b - d);
}`;

/** A tuft of grass: each blade a tapering strip that curves over, with its foot, its way and its number. */
function tuft(blades: number, spread: number, wide: number, parts: number, seed: number): THREE.InstancedBufferGeometry {
  const r = rng(seed);
  const [root, blade, side, index]: number[][] = [[], [], [], []];
  for (let b = 0; b < blades; b++) {
    const [a, d] = [r() * 6.283, Math.sqrt(r()) * spread];
    const [x, z] = [Math.cos(a) * d, Math.sin(a) * d];
    const way = a + (r() - 0.5) * 2.4;
    const [tall, lean, number] = [0.55 + 0.45 * r(), 0.12 + 0.5 * r() * r(), r()];
    const first = root!.length / 3;
    for (let p = 0; p <= parts; p++) {
      const t = p / parts;
      const w = p === parts ? 0 : wide * (1 - 0.55 * t * t);
      for (const s of p === parts ? [0] : [-1, 1]) {
        root!.push(x, t * tall, z);
        blade!.push(Math.cos(way), Math.sin(way), lean * t * t * tall, number);
        side!.push(-Math.sin(way) * s * w, Math.cos(way) * s * w);
      }
      if (p < parts - 1) index!.push(first + p * 2, first + p * 2 + 1, first + p * 2 + 2, first + p * 2 + 2, first + p * 2 + 1, first + p * 2 + 3);
      else if (p < parts) index!.push(first + p * 2, first + p * 2 + 1, first + p * 2 + 2);
    }
  }
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(root!, 3));
  g.setAttribute("blade", new THREE.Float32BufferAttribute(blade!, 4));
  g.setAttribute("side", new THREE.Float32BufferAttribute(side!, 2));
  g.setIndex(index!);
  return g;
}
/** A cut corn stalk, three-sided, with a few leaves and husks lying round its foot. */
function stalk(): THREE.InstancedBufferGeometry {
  const r = rng(5);
  const [place, what, index]: number[][] = [[], [], []];
  for (let k = 0; k < 3; k++) {
    const [a, b] = [(k * 2 * Math.PI) / 3, ((k + 1) * 2 * Math.PI) / 3];
    const f = place!.length / 3;
    for (const [t, y, s] of [[a, -0.03, 0.013], [b, -0.03, 0.013], [a, 1, 0.0105], [b, 1, 0.0105]] as const) {
      place!.push(Math.cos(t) * s, y, Math.sin(t) * s);
      what!.push(0, r());
    }
    index!.push(f, f + 2, f + 1, f + 1, f + 2, f + 3);
  }
  for (let k = 0; k < 4; k++) {
    const [a, x, z, l] = [r() * 6.283, (r() - 0.5) * 0.7, (r() - 0.5) * 0.2, 0.09 + 0.2 * r()];
    const [c, s, w] = [Math.cos(a), Math.sin(a), 0.012 + 0.018 * r()];
    const f = place!.length / 3;
    for (const [u, v, y] of [[-1, -1, 0.004], [-1, 1, 0.012], [0, -1, 0.03], [0, 1, 0.022], [1, -1, 0.006], [1, 1, 0.01]] as const) {
      place!.push(x + c * u * l - s * v * w, y, z + s * u * l + c * v * w);
      what!.push(1, k / 4);
    }
    index!.push(f, f + 1, f + 2, f + 2, f + 1, f + 3, f + 2, f + 3, f + 4, f + 4, f + 3, f + 5);
  }
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(place!, 3));
  g.setAttribute("what", new THREE.Float32BufferAttribute(what!, 2));
  g.setIndex(index!);
  return g;
}
const cells = (g: THREE.InstancedBufferGeometry, across: number, along = across) => {
  const at = new Float32Array(across * along * 2);
  for (let i = 0; i < across * along; i++) at.set([(i % across) - across / 2, Math.floor(i / across) - along / 2], i * 2);
  g.setAttribute("cell", new THREE.InstancedBufferAttribute(at, 2));
  g.instanceCount = across * along;
  return g;
};

export class Turf {
  readonly group = new THREE.Group();
  private readonly eye = { value: new THREE.Vector3() };
  private readonly heights: THREE.DataTexture;

  constructor(o: { map: THREE.Texture; fields: THREE.Texture; side: number; fine: THREE.Texture; box: THREE.Vector3; ground: Heights; sway: THREE.IUniform }) {
    const { ground } = o;
    this.heights = new THREE.DataTexture(ground.h as Float32Array<ArrayBuffer>, ground.count, ground.count, THREE.RedFormat, THREE.FloatType);
    this.heights.needsUpdate = true;
    const uniforms = {
      uMap: { value: o.map },
      uFields: { value: o.fields },
      uNoise: { value: noiseTexture() },
      uSide: { value: o.side },
      uFine: { value: o.fine },
      uBox: { value: o.box },
      uHeights: { value: this.heights },
      uGrid: { value: new THREE.Vector4(ground.at[0], ground.at[1], ground.side, ground.count) },
      uEye: this.eye,
      uSway: o.sway,
    };
    const add = (g: THREE.InstancedBufferGeometry, name: string, head: string, body: string) => {
      const m = new THREE.MeshStandardMaterial({ roughness: 0.85, side: THREE.DoubleSide });
      m.onBeforeCompile = (shader) => {
        Object.assign(shader.uniforms, uniforms);
        shader.vertexShader = shader.vertexShader
          .replace("#include <common>", `#include <common>\n${HEAD}\nattribute vec2 cell;\n${head}`)
          .replace("#include <beginnormal_vertex>", `vec3 transformed;\nvec3 objectNormal;\n{\n${body}\n}`)
          .replace("#include <begin_vertex>", "");
        shader.fragmentShader = shader.fragmentShader
          .replace("#include <common>", "#include <common>\nvarying vec3 vTint;\nvarying float vLit;")
          .replace("#include <color_fragment>", "diffuseColor.rgb = vTint;")
          // Both faces of a blade take the light as the sward does.
          .replace("#include <normal_fragment_begin>", "vec3 normal = normalize(vNormal);\nvec3 nonPerturbedNormal = normal;")
          .replace("#include <aomap_fragment>", "reflectedLight.indirectDiffuse *= vLit;\nreflectedLight.directDiffuse *= vLit;\nreflectedLight.directSpecular *= vLit * 0.4;\nreflectedLight.indirectSpecular *= vLit * 0.4;");
      };
      m.customProgramCacheKey = () => `turf-${name}`;
      const mesh = new THREE.Mesh(g, m);
      mesh.frustumCulled = false;
      mesh.receiveShadow = true;
      this.group.add(mesh);
    };
    const grass = (cell: number, reach: number, from: number, wide: number) => `
const float C = ${cell.toFixed(3)};
vec2 id = floor(uEye.xz / C) + cell;
vec4 h = chance(id, 1u), h2 = chance(id, 2u);
vec2 p = (id + h.xy) * C;
float far_ = distance(p, uEye.xz);
vec4 n23 = textureLod(uNoise, p / 23.0, 0.0), n170 = textureLod(uNoise, p / 170.0, 0.0), n3 = textureLod(uNoise, p / 3.1, 0.0);
Ground k = groundAt(p, n23, n170);
vec4 f = textureLod(uFine, (p - uBox.xy) / uBox.z + 0.5, 0.0);
float mown = smoothstep(0.35, 0.65, f.b);
float sown = k.crop * float(k.kind == ${FIELD.sown}.0) * (1.0 - mown);
float stubble = k.crop * float(k.kind == ${FIELD.corn}.0 || k.kind == ${FIELD.soy}.0 || k.kind == ${FIELD.bare}.0) * (1.0 - mown);
float lawn = smoothstep(0.1, 0.5, k.built) * (1.0 - k.crop) * (1.0 - mown);
// Grazed pasture is short and tufty; a right-of-way is mown once a year; wheat in October is a hand high.
float tall = mix(0.11 + 0.16 * n3.b * n3.b + 0.12 * step(0.93, h2.x), 0.075, lawn);
tall = mix(tall, 0.26 + 0.34 * n3.r, mown);
tall = mix(tall, 0.1, sown);
tall = mix(tall, 0.13 + 0.05 * n3.b, k.crop * float(k.kind == ${FIELD.hay}.0) * (1.0 - mown));
float share = (1.0 - stubble) * (1.0 - 0.93 * k.wood * (1.0 - mown)) * (1.0 - smoothstep(0.3, 0.55, max(f.r, f.g) + (n3.b - 0.5) * 0.3));
share *= mix(1.0, smoothstep(0.1, 0.35, abs(fract(k.across / ${ROW.wheat}) - 0.5)), sown);
share *= (1.0 - smoothstep(${(reach * 0.55).toFixed(1)}, ${reach.toFixed(1)}, far_)) * smoothstep(${(from * 0.8).toFixed(1)}, ${(from + 0.01).toFixed(2)}, far_);
if (h.z > share) tall = 0.0;
tall *= 0.65 + 0.6 * h.w;
float turn = h2.y * 6.2832;
mat2 spin = mat2(cos(turn), sin(turn), -sin(turn), cos(turn));
vec2 way = spin * blade.xy;
vec2 sway = textureLod(uSway, vec3(p / 630.0 + p.yx * 0.004, 3.0), 0.0).xy;
float up = position.y;
vec2 lean = way * blade.z + sway * up * up * 1.4;
lean *= min(1.0, 0.9 / max(length(lean), 0.001));
vec2 at = p + spin * position.xz + spin * side * ${wide.toFixed(4)} * step(0.001, tall) + lean * tall;
transformed = vec3(at.x, groundHeight(p) + (up - 0.35 * dot(lean, lean)) * tall - 0.01, at.y);
objectNormal = normalize(vec3(way.x * 0.55, 1.0, way.y * 0.55));
float dead = fract(blade.w * 7.0 + h2.z);
vec3 green = mix(vec3(0.075, 0.105, 0.02), vec3(0.16, 0.18, 0.05), n23.b * 0.6 + n170.r * 0.4);
vec3 straw = mix(vec3(0.27, 0.205, 0.095), vec3(0.42, 0.335, 0.175), blade.w);
vTint = mix(green, straw, step(dead, mix(0.26 + 0.3 * n170.g, 0.62, mown) * (1.0 - 0.8 * lawn) * (1.0 - sown)));
vTint = mix(vTint, vec3(0.055, 0.12, 0.02), sown);
vLit = mix(0.28, 1.1, up);`;
    const blade = "attribute vec4 blade;\nattribute vec2 side;";
    add(cells(tuft(9, 0.12, 1, 3, 3), 150), "near", blade, grass(0.2, 15, 0, 0.0028));
    add(cells(tuft(11, 0.4, 1, 2, 4), 170), "far", blade, grass(0.62, 52, 9, 0.0085));
    // One stalk to each cell of a grid, moved over to the nearest row of the field it falls in.
    add(cells(stalk(), 150, 150), "stubble", "attribute vec2 what;", `
const float C = 0.38;
vec2 id = floor(uEye.xz / C) + cell;
vec4 h = chance(id, 3u), h2 = chance(id, 4u);
vec2 p = (id + h.xy) * C;
vec4 n23 = textureLod(uNoise, p / 23.0, 0.0), n170 = textureLod(uNoise, p / 170.0, 0.0);
Ground k = groundAt(p, n23, n170);
vec4 f = textureLod(uFine, (p - uBox.xy) / uBox.z + 0.5, 0.0);
float here = k.crop * float(k.kind == ${FIELD.corn}.0) * (1.0 - k.wood);
p += k.over * ((floor(k.across / ${ROW.corn}) + 0.5 + (h2.x - 0.5) * 0.07) * ${ROW.corn} - k.across);
here *= 1.0 - smoothstep(0.25, 0.5, max(max(f.r, f.g), f.b));
here *= 1.0 - smoothstep(17.0, 28.0, distance(p, uEye.xz));
float size = step(h.z, here * 0.86);
float tall = what.x > 0.5 ? 1.0 : 0.13 + 0.17 * h.w;
vec2 lean = (h2.xy - 0.5) * 0.5 * (1.0 - what.x);
float turn = h2.z * 6.2832 * what.x;
vec2 at = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * position.xz;
at = p + (at + lean * position.y * tall) * size;
transformed = vec3(at.x, groundHeight(at) + position.y * tall * size, at.y);
objectNormal = what.x > 0.5 ? vec3(0.0, 1.0, 0.0) : normalize(vec3(position.x, 0.004, position.z));
vTint = mix(vec3(0.30, 0.215, 0.115), vec3(0.50, 0.405, 0.255), fract(h2.w + what.y)) * (what.x > 0.5 ? 1.0 : mix(0.55, 1.0, position.y));
vLit = what.x > 0.5 ? 0.9 : mix(0.5, 1.0, position.y);`);
  }
  update(eye: THREE.Vector3) {
    this.eye.value.copy(eye);
  }
}

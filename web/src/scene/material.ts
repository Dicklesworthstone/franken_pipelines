/**
 * What things are made of. One shader patch gives every material the marks of use: mud and settled dust where the baked
 * wear says they gather, grain in castings, uneven gloss, and less sky light in corners. The patch and its noise began
 * in franken_mining's fleet kit.
 *
 * No textures are downloaded: the noise is made on arrival, in metres, so a small part and a large one have the same grain.
 */
import * as THREE from "three";

interface Look {
  colour: string;
  metal?: number;
  rough: number;
  /** Varnish over the paint. */
  coat?: number;
  /** Height of the surface's grain in millimetres, and its size in metres. */
  grain?: [height: number, size: number];
  /** How uneven the colour and gloss are. */
  uneven?: number;
  /** Light it gives out, as a multiple of its own colour. */
  glow?: number;
  /** Glass to see through: how much of what is behind it the pane covers. */
  clear?: number;
  /** How far dust and mud take to it. */
  dust?: number;
  mud?: number;
}

const LOOKS = {
  /** The engine's paint. */
  enamel: { colour: "#1f5f66", rough: 0.42, coat: 0.55, grain: [0.35, 0.012] },
  /** The compressor frame's paint. */
  frame: { colour: "#a9aea9", rough: 0.46, coat: 0.4, grain: [0.35, 0.012] },
  /** Faces laid open by a section, painted the way a display engine's are. */
  cut: { colour: "#b8301c", rough: 0.5, coat: 0.35, grain: [0.05, 0.01], uneven: 0.35, dust: 0.3 },
  skid: { colour: "#3a4043", rough: 0.55, coat: 0.2, grain: [0.1, 0.02] },
  /** Machined steel. */
  steel: { colour: "#c3c6c8", metal: 1, rough: 0.27, uneven: 0.7, dust: 0.4 },
  forged: { colour: "#7e8083", metal: 0.95, rough: 0.46, grain: [0.12, 0.006], dust: 0.4 },
  iron: { colour: "#54524f", metal: 0.75, rough: 0.62, grain: [0.4, 0.01] },
  /** Exhaust castings, browned by heat. */
  hot: { colour: "#5d483a", metal: 0.55, rough: 0.72, grain: [0.4, 0.01] },
  chrome: { colour: "#e6e8ea", metal: 1, rough: 0.09, uneven: 0.3, dust: 0.15 },
  aluminium: { colour: "#d0d2d2", metal: 0.95, rough: 0.38, grain: [0.1, 0.006], dust: 0.4 },
  bronze: { colour: "#b08347", metal: 1, rough: 0.32, dust: 0.3 },
  copper: { colour: "#b8693f", metal: 1, rough: 0.34, dust: 0.3 },
  /** Plated fasteners. */
  zinc: { colour: "#9b9d98", metal: 0.85, rough: 0.42, dust: 0.6 },
  galvanized: { colour: "#a5aaaa", metal: 0.65, rough: 0.5, grain: [0.05, 0.03] },
  /** Stainless lagging over hot pipe. */
  lagging: { colour: "#c9ccce", metal: 0.95, rough: 0.33, uneven: 1, dust: 0.7 },
  white: { colour: "#e7e6df", rough: 0.42, coat: 0.45, grain: [0.08, 0.02] },
  yellow: { colour: "#e9b310", rough: 0.42, coat: 0.45, grain: [0.08, 0.02] },
  red: { colour: "#a3231b", rough: 0.42, coat: 0.5 },
  oil: { colour: "#5a3208", rough: 0.06, coat: 1, uneven: 0, dust: 0 },
  black: { colour: "#1b1c1d", rough: 0.6, coat: 0.1 },
  grate: { colour: "#6b6f70", metal: 0.65, rough: 0.55, dust: 1.2 },
  rubber: { colour: "#1c1c1b", rough: 0.88, uneven: 0.5 },
  concrete: { colour: "#a8a49b", rough: 0.94, grain: [0.5, 0.02], uneven: 1 },
  /** Mill coating on buried line pipe. */
  epoxy: { colour: "#3f6b4d", rough: 0.4, coat: 0.3, grain: [0.05, 0.02] },
  /** Bare steel that has stood outdoors. */
  weathered: { colour: "#6b5a4b", metal: 0.35, rough: 0.78, grain: [0.2, 0.01], uneven: 1 },
  /** Yellow plant paint, a cab's clear glass, and sawn oak. */
  machine: { colour: "#d99a14", rough: 0.42, coat: 0.45, grain: [0.1, 0.02], mud: 1.2 },
  pane: { colour: "#8fa3a6", rough: 0.04, clear: 0.28, uneven: 0, dust: 0.15 },
  wood: { colour: "#8a6f4e", rough: 0.88, grain: [0.6, 0.03], mud: 1 },
  /** Coating under its top coat, a filled sandbag, and safety orange. */
  primed: { colour: "#7d5a42", rough: 0.6 },
  canvas: { colour: "#c9bfa2", rough: 0.95, grain: [1.2, 0.012], mud: 1.3 },
  safety: { colour: "#ff5a14", rough: 0.6, dust: 0.4 },
  /** Turned earth: the brown silt loam of the valley, full of broken shale. */
  soil: { colour: "#866950", rough: 0.97, grain: [30, 0.13], uneven: 1, dust: 0, mud: 0 },
  /** White tank paint, and gasoline, which is clear with a straw tint. */
  tank: { colour: "#e2e2dc", rough: 0.5, coat: 0.2, grain: [0.06, 0.03] },
  gasoline: { colour: "#4a3a17", rough: 0.04, coat: 1, uneven: 0, dust: 0 },
  /** A tractor's paintwork, and a tank trailer's polished skin. */
  cab: { colour: "#16365f", rough: 0.3, coat: 1, grain: [0.02, 0.01] },
  polished: { colour: "#dfe1e2", metal: 1, rough: 0.2, uneven: 0.6, dust: 0.5 },
  /** A car's paint, which each car tints its own colour, and the red and amber plastic of its lamps. */
  bodywork: { colour: "#ffffff", rough: 0.36, coat: 1, uneven: 0.2, dust: 0.5 },
  tailLens: { colour: "#7d0c10", rough: 0.12, coat: 1, uneven: 0, dust: 0.3 },
  amber: { colour: "#b8590c", rough: 0.12, coat: 1, uneven: 0, dust: 0.3 },
  /** Station piping and vessels above ground. */
  piping: { colour: "#d3d1c6", rough: 0.45, coat: 0.35, grain: [0.08, 0.02] },
  siding: { colour: "#b9b096", rough: 0.55, coat: 0.15, grain: [0.05, 0.05] },
  roofing: { colour: "#8f9a97", metal: 0.35, rough: 0.5, uneven: 0.8 },
  trim: { colour: "#2c4a42", rough: 0.5, coat: 0.25 },
  /** A sealed, trowelled concrete floor. */
  floor: { colour: "#8b8983", rough: 0.42, coat: 0.12, grain: [0.03, 0.05], uneven: 1 },
  lamp: { colour: "#fff4de", rough: 0.4, glow: 9, uneven: 0, dust: 0 },
  fibreglass: { colour: "#a7a58c", rough: 0.6, coat: 0.1, grain: [0.15, 0.03], uneven: 0.9 },
  porcelain: { colour: "#7d878c", rough: 0.22, coat: 0.8, grain: [0.02, 0.02] },
  enamelGrey: { colour: "#8a9194", rough: 0.42, coat: 0.45, grain: [0.35, 0.012] },
  water: { colour: "#1d2a26", rough: 0.05, coat: 1, uneven: 0 },
  /** Indoors: woven upholstery, a desk's laminate, painted walls, and coffee. */
  fabric: { colour: "#2f353b", rough: 0.97, grain: [0.35, 0.0016], uneven: 0.4, dust: 0.2 },
  laminate: { colour: "#b9b4a8", rough: 0.5, coat: 0.1, grain: [0.02, 0.004], uneven: 0.2, dust: 0.1 },
  plaster: { colour: "#b5b6b1", rough: 0.92, grain: [0.12, 0.004], uneven: 0.15, dust: 0.05 },
  felt: { colour: "#5f727c", rough: 0.98, grain: [0.5, 0.0025], uneven: 0.3, dust: 0.05 },
  carpet: { colour: "#565c60", rough: 0.99, grain: [1.6, 0.0035], uneven: 0.8, dust: 0.1 },
  carpetTwo: { colour: "#5d6468", rough: 0.99, grain: [1.6, 0.0035], uneven: 0.8, dust: 0.1 },
  acoustic: { colour: "#d8d8d2", rough: 0.97, grain: [1.1, 0.005], uneven: 0.2, dust: 0 },
  cocoa: { colour: "#2a1509", rough: 0.08, coat: 1, uneven: 0, dust: 0 },
  glass: { colour: "#16222a", metal: 0.1, rough: 0.05, coat: 1, uneven: 0, dust: 0.2 },
} as const satisfies Record<string, Look>;
export type Material = keyof typeof LOOKS;
/** What a surface does with light: the share it sends on, what it gives of its own, and how clear it is. */
export function nature(name: Material): { albedo: number; glow: number; clear: number } {
  const look: Look = LOOKS[name];
  const c = new THREE.Color(look.colour);
  return { albedo: (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) * (1 - (look.metal ?? 0) * 0.4), glow: look.glow ?? 0, clear: look.clear ?? 0 };
}

/* ---------- Noise ---------- */

const fade = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
/** Fractal noise on a square that tiles, from 0 to 1. */
export function tiled(size: number, period: number, octaves: number, seed: number, gain = 0.55): Float32Array {
  const next = rng(seed);
  const out = new Float32Array(size * size);
  let amp = 1;
  for (let o = 0; o < octaves; o++, amp *= gain) {
    const per = period << o;
    const grid = Float32Array.from({ length: per * per }, next);
    for (let y = 0; y < size; y++) {
      const fy = (y / size) * per;
      const [y0, y1, ty] = [Math.floor(fy) * per, ((Math.floor(fy) + 1) % per) * per, fade(fy % 1)];
      for (let x = 0; x < size; x++) {
        const fx = (x / size) * per;
        const [x0, x1, tx] = [Math.floor(fx), (Math.floor(fx) + 1) % per, fade(fx % 1)];
        const [a, b, c, d] = [grid[y0 + x0]!, grid[y0 + x1]!, grid[y1 + x0]!, grid[y1 + x1]!];
        out[y * size + x]! += amp * (a + (b - a) * tx + (c - a + (a - b - c + d) * tx) * ty);
      }
    }
  }
  let [low, high] = [Infinity, -Infinity];
  for (const v of out) [low, high] = [Math.min(low, v), Math.max(high, v)];
  return out.map((v) => (v - low) / (high - low));
}

let noise: THREE.DataTexture | undefined;
/** Red: broad blotches. Green: other blotches. Blue: fine grain. Alpha: streaks. */
export function noiseTexture(): THREE.DataTexture {
  if (noise) return noise;
  const size = 256;
  const data = new Uint8Array(size * size * 4);
  [tiled(size, 4, 5, 11), tiled(size, 6, 4, 23), tiled(size, 32, 3, 37), tiled(size, 16, 3, 41)].forEach((field, c) => field.forEach((v, i) => (data[i * 4 + c] = Math.round(v * 255))));
  noise = new THREE.DataTexture(data, size, size);
  noise.wrapS = noise.wrapT = THREE.RepeatWrapping;
  noise.magFilter = THREE.LinearFilter;
  noise.minFilter = THREE.LinearMipmapLinearFilter;
  noise.generateMipmaps = true;
  noise.anisotropy = 8;
  noise.needsUpdate = true;
  return noise;
}

/* ---------- The shader patch ---------- */

export interface Used {
  mud?: THREE.ColorRepresentation;
  dust?: THREE.ColorRepresentation;
  mudAmount?: number;
  dustAmount?: number;
  uneven?: number;
  grain?: readonly [height: number, size: number];
}
const VERTEX_HEAD = `#include <common>
attribute vec4 wear;
varying vec3 vWear;
varying vec3 vMade;
varying vec3 vMadeNormal;
#ifdef LIT
varying float vLit;
#endif
#ifdef SQUASH
attribute float squash;
#endif`;
const VERTEX_BODY = `#include <begin_vertex>
#ifdef SQUASH
// A spring's coils move by their share of its travel; the wire keeps its thickness.
transformed.y -= wear.w * squash;
#endif
vWear = wear.xyz;
#ifdef LIT
vLit = wear.w;
#endif
vMade = position;
vMadeNormal = normal;
#ifdef USE_INSTANCING
vMade = (instanceMatrix * vec4(position, 1.0)).xyz;
vMadeNormal = mat3(instanceMatrix) * normal;
#endif`;
const FRAGMENT_HEAD = `#include <common>
uniform sampler2D uNoise;
uniform vec3 uMud;
uniform vec3 uDust;
uniform vec4 uUsed;
uniform vec2 uGrain;
varying vec3 vWear;
varying vec3 vMade;
varying vec3 vMadeNormal;
#ifdef LIT
varying float vLit;
#endif
vec3 sides3(vec3 n) { vec3 w = pow(abs(n), vec3(4.0)); return w / (w.x + w.y + w.z + 1e-4); }
vec4 made(vec3 p, vec3 w) { return texture2D(uNoise, p.zy) * w.x + texture2D(uNoise, p.xz) * w.y + texture2D(uNoise, p.xy) * w.z; }`;
const FRAGMENT_COLOUR = `#include <color_fragment>
vec3 mN = normalize(vMadeNormal);
vec3 mW = sides3(mN);
vec4 mA = made(vMade * 0.16, mW);
vec4 mB = made(vMade * 0.85 + 0.37, mW);
vec4 mC = made(vMade * 5.1 + 0.11, mW);
float mShade = 1.0 - vWear.z;
float mUp = 1.0 - abs(mN.y);
float mDrip = texture2D(uNoise, vec2((vMade.x + vMade.z) * 1.44, vMade.y * 0.07)).a;
float mMudAt = vWear.x * uUsed.x;
float mMud = smoothstep(0.42, 0.78, mMudAt * 0.95 + (mA.r * 0.55 + mB.g * 0.45 - 0.5) + (mDrip - 0.5) * 0.22 * mUp * step(0.02, mMudAt));
float mDustAt = vWear.y * uUsed.y;
float mDust = smoothstep(0.12, 0.85, mDustAt * (0.55 + 0.9 * mA.g) + (mB.r - 0.5) * 0.3) * min(1.0, mDustAt * 1.6);
diffuseColor.rgb *= mix(1.0, 0.90 + 0.10 * mB.b + 0.10 * mA.r, uUsed.z);
// Oil and dirt stay in corners.
diffuseColor.rgb *= mix(vec3(1.0), vec3(0.50, 0.44, 0.38), smoothstep(0.35, 0.95, vWear.z) * (0.35 + 0.5 * mC.r) * uUsed.w);
diffuseColor.rgb = mix(diffuseColor.rgb, diffuseColor.rgb * uMud * 1.7, clamp(mMudAt * 0.55, 0.0, 0.55));
diffuseColor.rgb = mix(diffuseColor.rgb, mix(uMud * 0.55, uMud * 1.2, mB.b), mMud * 0.9);
diffuseColor.rgb = mix(diffuseColor.rgb, uDust * (0.85 + 0.25 * mB.g), mDust * 0.8);
float mDirt = max(mMud, mDust);`;
const FRAGMENT_ROUGH = `#include <roughnessmap_fragment>
roughnessFactor = clamp(roughnessFactor + ((mB.r - 0.5) * 0.16 + (mC.b - 0.5) * 0.10) * uUsed.z + mMudAt * 0.25, 0.03, 1.0);
roughnessFactor = mix(roughnessFactor, 0.96, mDirt);`;
const FRAGMENT_NORMAL = `#include <normal_fragment_maps>
if (uGrain.x > 0.0) {
  // The grain is a height in metres, faded out before it is finer than a pixel.
  vec3 gP = vMade / uGrain.y * 0.0625;
  float gH = made(gP, mW).b * uGrain.x;
  float gFine = 1.0 - smoothstep(0.25, 1.1, length(fwidth(vMade)) / uGrain.y);
  vec3 gX = dFdx(-vViewPosition);
  vec3 gY = dFdy(-vViewPosition);
  vec3 g1 = cross(gY, normal);
  vec3 g2 = cross(normal, gX);
  float gD = dot(gX, g1);
  vec3 gG = sign(gD) * (dFdx(gH) * g1 + dFdy(gH) * g2) * gFine;
  normal = normalize(abs(gD) * normal - gG);
}`;
const FRAGMENT_AO = `#include <aomap_fragment>
{
  // Baked shade darkens light from the sky and rooms fully and lamps a little.
  float sky = mShade * mShade * (1.0 + 0.35 * vWear.z);
#ifdef LIT
  // A room's surfaces carry their lamps' light. The lamps on the stage are there for whoever moves about in it.
  reflectedLight.indirectDiffuse = material.diffuseColor * vLit * vLit * LIT * vec3(1.0, 0.955, 0.885);
  // The lamps' own light is in there already; a little more of it lets whoever moves about throw a shadow.
  reflectedLight.directDiffuse *= 0.3;
#else
  reflectedLight.indirectDiffuse *= sky;
#endif
  reflectedLight.directDiffuse *= mix(1.0, mShade, 0.35);
  float facing = saturate(dot(geometryNormal, geometryViewDir));
  float gloss = saturate(pow(facing + mShade, exp2(-16.0 * material.roughness - 1.0)) - 1.0 + mShade);
  reflectedLight.indirectSpecular *= gloss;
  reflectedLight.directSpecular *= mix(1.0, mShade, 0.5);
}`;

/** Makes a standard material show use. Its mesh must carry the `wear` attribute the model shop bakes. */
export function used<M extends THREE.MeshStandardMaterial & { defines?: Record<string, unknown> }>(material: M, o: Used = {}): M {
  const uniforms = {
    uNoise: { value: noiseTexture() },
    uMud: { value: new THREE.Color(o.mud ?? "#6a5843") },
    uDust: { value: new THREE.Color(o.dust ?? "#a89c86") },
    uUsed: { value: new THREE.Vector4(o.mudAmount ?? 1, o.dustAmount ?? 1, o.uneven ?? 0.6, 1) },
    uGrain: { value: new THREE.Vector2((o.grain?.[0] ?? 0) / 1000, o.grain?.[1] ?? 1) },
  };
  material.customProgramCacheKey = () => `used-1${"SQUASH" in (material.defines ?? {}) ? "-squash" : ""}${material.defines?.LIT ?? ""}`;
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader.replace("#include <common>", VERTEX_HEAD).replace("#include <begin_vertex>", VERTEX_BODY);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", FRAGMENT_HEAD)
      .replace("#include <color_fragment>", FRAGMENT_COLOUR)
      .replace("#include <roughnessmap_fragment>", FRAGMENT_ROUGH)
      .replace("#include <metalnessmap_fragment>", "#include <metalnessmap_fragment>\nmetalnessFactor *= 1.0 - mDirt;")
      .replace("#include <normal_fragment_maps>", FRAGMENT_NORMAL)
      .replace("#include <lights_physical_fragment>", "#include <lights_physical_fragment>\n#ifdef USE_CLEARCOAT\nmaterial.clearcoat *= 1.0 - mDirt;\n#endif")
      .replace("#include <aomap_fragment>", FRAGMENT_AO);
  };
  return material;
}

const made = new Map<string, THREE.MeshStandardMaterial>();
/** How bright a room's lamps are, for a camera set to show the room and not the lamps. */
const LAMPS = 7;
/** The one material of this name on the page. In a room that carries its own light, `lit` is the most of it. */
export function material(name: Material, lit?: number): THREE.MeshStandardMaterial {
  const key = lit === undefined ? name : `${name} ${lit}`;
  let m = made.get(key);
  if (!m) {
    const look: Look = LOOKS[name];
    const common = { color: look.colour, metalness: look.metal ?? 0, roughness: look.rough };
    m = look.coat ? new THREE.MeshPhysicalMaterial({ ...common, clearcoat: look.coat, clearcoatRoughness: 0.28 }) : new THREE.MeshStandardMaterial(common);
    if (look.glow) (m.emissive.set(look.colour), (m.emissiveIntensity = look.glow));
    // Shine on a pane is as strong as on solid glass, so only the colour behind it is thinned.
    if (look.clear) ((m.transparent = true), (m.opacity = look.clear), (m.depthWrite = false));
    m.name = name;
    used(m, { uneven: look.uneven, dustAmount: look.dust, mudAmount: look.mud, grain: look.grain });
    const own = m as { defines?: Record<string, unknown> };
    if (lit !== undefined) own.defines = { ...own.defines, LIT: (lit * LAMPS).toFixed(4) };
    made.set(key, m);
  }
  return m;
}

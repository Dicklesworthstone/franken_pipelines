/**
 * What the ground is made of, close to: crushed limestone, clods with crop residue lying on them, bare soil, and fallen
 * leaves. Each is a square tile worked out once on the graphics card, piece by piece: every stone, clod and leaf has its own outline,
 * tilt and colour, and whichever lies on top hides the rest.
 *
 * Red and green hold the slope of the surface along x and z, blue how light the piece is with the shade between pieces
 * taken off. Alpha is the height of a stone or a crumb of soil, whether a bit of clod is really straw, or which colour a
 * leaf turned.
 */
import * as THREE from "three";

/** Metres along the side of each tile. */
export const TILE = { stone: 1.3, clod: 2.4, leaf: 1.7, dirt: 1.9 } as const;
export type Grain = keyof typeof TILE;

const COMMON = `
precision highp float;
precision highp int;
varying vec2 vUv;
uvec3 pcg(uvec3 v) {
  v = v * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> 16u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return v;
}
// Three numbers for a cell, the same again a whole tile away.
vec3 three_(ivec2 c, int n, int k) {
  ivec2 w = ((c % n) + n) % n;
  return vec3(pcg(uvec3(w.x, w.y, k * 977 + n))) / 4294967295.0;
}
mat2 spin(float a) { return mat2(cos(a), sin(a), -sin(a), cos(a)); }`;

/** Rounded lumps, one to a cell of `n` along the tile, each `high` times half as tall as it is wide. */
const LUMPS = `
void lay(vec2 uv, int n, int seed, float base, float high, inout vec3 top) {
  vec2 g = uv * float(n);
  ivec2 cell = ivec2(floor(g));
  float unit_ = TILE / float(n);
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    ivec2 c = cell + ivec2(i, j);
    vec3 r = three_(c, n, seed), q = three_(c, n, seed + 1);
    vec2 d = spin(q.x * 6.2832) * (g - vec2(c) - 0.1 - 0.8 * r.xy);
    d.y *= 1.0 + 0.5 * q.y;
    float a = atan(d.y, d.x);
    float wide = (0.24 + 0.42 * r.z) * (1.0 + 0.16 * sin(a * 3.0 + q.z * 40.0) + 0.09 * sin(a * 7.0 + q.y * 50.0));
    float e = length(d) / wide;
    if (e >= 1.0) continue;
    float y = base + unit_ * wide * high * sqrt(1.0 - e * e);
    if (y > top.x) top = vec3(y, q.z * 0.8, 0.0);
  }
}
`;
const SURFACE: Record<Grain, string> = {
  // Quarried stone is broken, not worn: flat faces, sharp corners, a few long slivers, small pieces down between the big.
  stone: `
void lay(vec2 uv, int n, int seed, float base, inout vec3 top) {
  vec2 g = uv * float(n);
  ivec2 cell = ivec2(floor(g));
  float unit_ = TILE / float(n);
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    ivec2 c = cell + ivec2(i, j);
    vec3 r = three_(c, n, seed), q = three_(c, n, seed + 1), t = three_(c, n, seed + 2);
    vec2 d = spin(q.x * 6.2832) * (g - vec2(c) - 0.15 - 0.7 * r.xy);
    d.y *= 1.0 + 0.75 * q.y * q.y;
    float edge = -1.0;
    for (int k = 0; k < 6; k++) {
      float a = (float(k) + 0.75 * fract(r.z * 19.0 + float(k) * 0.618)) * 1.0472;
      edge = max(edge, dot(d, vec2(cos(a), sin(a))) / (0.42 + 0.26 * fract(q.z * 23.0 + float(k) * 0.414)));
    }
    if (edge > 1.0) continue;
    float y = base + unit_ * (0.42 * r.z + min(0.3, (1.0 - edge) * 0.9) + dot(d, (t.xy - 0.5) * 0.9));
    if (y > top.x) top = vec3(y, t.z, edge);
  }
}
vec3 surface(vec2 uv) {
  vec3 top = vec3(-0.012, 0.3, 1.0);
  lay(uv, 210, 11, -0.010, top);
  lay(uv, 120, 21, -0.008, top);
  lay(uv, 66, 31, -0.006, top);
  lay(uv, 41, 41, -0.003, top);
  return top;
}
vec2 told(vec3 s) {
  float deep = smoothstep(-0.012, 0.016, s.x);
  return vec2((0.22 + 0.6 * s.y + 0.18 * smoothstep(0.7, 0.98, s.y)) * mix(0.3, 1.0, deep), deep);
}`,
  // Tilled earth: rounded lumps of every size, with chopped stalks and leaves of last season's crop on top.
  clod: `${LUMPS}
void straw(vec2 uv, int n, int seed, inout vec3 top) {
  vec2 g = uv * float(n);
  ivec2 cell = ivec2(floor(g));
  float unit_ = TILE / float(n);
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    ivec2 c = cell + ivec2(i, j);
    vec3 r = three_(c, n, seed), q = three_(c, n, seed + 1);
    vec2 d = spin(q.x * 6.2832) * (g - vec2(c) - r.xy);
    float long_ = 0.3 + 0.65 * q.y, wide = (0.0035 + 0.011 * q.z * q.z) / unit_;
    d.y += 0.12 * (d.x / long_) * (d.x / long_) * (r.z - 0.5);
    if (abs(d.x) > long_ || abs(d.y) > wide) continue;
    float y = 0.016 + 0.012 * r.z + 0.35 * unit_ * wide * sqrt(1.0 - (d.y / wide) * (d.y / wide)) + 0.012 * d.x * (r.y - 0.5);
    if (y > top.x) top = vec3(y, 0.35 + 0.65 * r.x, 1.0);
  }
}
vec3 surface(vec2 uv) {
  vec3 top = vec3(-0.01, 0.4, 0.0);
  lay(uv, 170, 51, -0.012, 0.9, top);
  lay(uv, 84, 53, -0.013, 0.95, top);
  lay(uv, 40, 55, -0.016, 0.9, top);
  lay(uv, 19, 57, -0.022, 0.62, top);
  straw(uv, 17, 61, top);
  straw(uv, 23, 63, top);
  straw(uv, 31, 65, top);
  return top;
}
vec2 told(vec3 s) {
  return vec2((0.35 + 0.65 * s.y) * mix(0.35, 1.0, smoothstep(-0.014, 0.02, s.x)), s.z);
}`,
  // Bare silty clay: crumbs from a grain of rice to a fist on a fine, crusted bed, most of them small and half sunk in it.
  dirt: `${LUMPS}
float bed(vec2 uv) {
  float y = 0.0;
  for (int o = 0; o < 4; o++) {
    int n = 9 << o;
    vec2 g = uv * float(n), f = fract(g);
    ivec2 c = ivec2(floor(g));
    f = f * f * (3.0 - 2.0 * f);
    float a = three_(c, n, 91 + o).x, b = three_(c + ivec2(1, 0), n, 91 + o).x, d = three_(c + ivec2(0, 1), n, 91 + o).x, e = three_(c + ivec2(1, 1), n, 91 + o).x;
    y += (mix(mix(a, b, f.x), mix(d, e, f.x), f.y) - 0.5) * 0.017 / float(o + 1);
  }
  return y;
}
vec3 surface(vec2 uv) {
  float y = bed(uv);
  vec3 top = vec3(y, 0.42, 0.0);
  lay(uv, 230, 95, y - 0.0022, 0.8, top);
  lay(uv, 128, 97, y - 0.0032, 0.8, top);
  lay(uv, 61, 99, y - 0.0065, 0.75, top);
  lay(uv, 27, 101, y - 0.0165, 0.72, top);
  lay(uv, 11, 103, y - 0.044, 0.62, top);
  return top;
}
vec2 told(vec3 s) {
  float up = smoothstep(-0.014, 0.022, s.x);
  return vec2((0.45 + 0.42 * s.y) * mix(0.45, 1.0, up), up);
}`,
  // Leaves of oak, maple and birch, a hand long, lying five deep and curled as they dry.
  leaf: `
void lay(vec2 uv, int n, int seed, float base, inout vec3 top) {
  vec2 g = uv * float(n);
  ivec2 cell = ivec2(floor(g));
  float unit_ = TILE / float(n);
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    ivec2 c = cell + ivec2(i, j);
    vec3 r = three_(c, n, seed), q = three_(c, n, seed + 1), t = three_(c, n, seed + 2);
    vec2 d = spin(q.x * 6.2832) * (g - vec2(c) - r.xy) / (0.34 + 0.2 * q.y);
    float a = atan(d.y, d.x);
    // Lobed like an oak's, pointed like a maple's, or plain like a birch's.
    float edge = t.x < 0.45 ? (0.62 + 0.2 * cos(a) * cos(a)) * (1.0 + 0.2 * sin(abs(a) * 8.0 + 1.0)) : t.x < 0.75 ? 0.5 + 0.42 * pow(abs(cos(a * 2.5)), 1.6) : 0.52 + 0.36 * pow(abs(cos(a)), 3.0);
    float e = length(d) / edge;
    if (e > 1.0) continue;
    float y = base + unit_ * (0.16 * e * e * (0.4 + r.z) + dot(d, (t.yz - 0.5) * 0.22) - 0.035 * exp(-abs(d.y) * 26.0));
    if (y > top.x) top = vec3(y, q.z, 1.0 - 0.3 * exp(-abs(d.y) * 40.0));
  }
}
vec3 surface(vec2 uv) {
  vec3 top = vec3(-0.02, 0.0, 0.5);
  lay(uv, 13, 71, -0.012, top);
  lay(uv, 15, 74, -0.006, top);
  lay(uv, 14, 77, 0.0, top);
  lay(uv, 16, 80, 0.006, top);
  lay(uv, 12, 83, 0.012, top);
  return top;
}
vec2 told(vec3 s) {
  return vec2(s.z * mix(0.4, 1.0, smoothstep(-0.02, 0.026, s.x)), s.y);
}`,
};

const kept = new WeakMap<THREE.WebGLRenderer, Record<Grain, THREE.Texture>>();
/** The tiles, drawn the first time they are asked for. */
export function grains(renderer: THREE.WebGLRenderer, size = 1024): Record<Grain, THREE.Texture> {
  const had = kept.get(renderer);
  if (had) return had;
  const scene = new THREE.Scene();
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const sheet = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
  scene.add(sheet);
  const before = renderer.getRenderTarget();
  const draw = (name: Grain) => {
    const target = new THREE.WebGLRenderTarget(size, size, { depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy: 8 });
    const m = new THREE.ShaderMaterial({
      vertexShader: "varying vec2 vUv;\nvoid main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }",
      fragmentShader: `${COMMON}
const float TILE = ${TILE[name].toFixed(3)};
${SURFACE[name]}
void main() {
  const float E = 1.0 / ${size.toFixed(1)};
  vec3 s = surface(vUv);
  float dx = surface(vUv + vec2(E, 0.0)).x - surface(vUv - vec2(E, 0.0)).x;
  float dz = surface(vUv + vec2(0.0, E)).x - surface(vUv - vec2(0.0, E)).x;
  gl_FragColor = vec4(clamp(vec2(dx, dz) / (2.0 * E * TILE) * 0.25 + 0.5, 0.0, 1.0), told(s));
}`,
      depthTest: false,
      depthWrite: false,
    });
    sheet.material = m;
    renderer.setRenderTarget(target);
    renderer.render(scene, camera);
    m.dispose();
    return target.texture;
  };
  const made = { stone: draw("stone"), clod: draw("clod"), leaf: draw("leaf"), dirt: draw("dirt") };
  renderer.setRenderTarget(before);
  sheet.geometry.dispose();
  kept.set(renderer, made);
  return made;
}

/**
 * For a ground shader. Noise sorts the ground into bands; each band reads the tile from its own corner, every other one
 * turned, and neighbours melt into each other. So no two stretches of ground show the same stones in the same order. Far
 * off, where a whole tile is a few pixels wide and its repeat would show, only its average is left.
 */
export const GRAINS = `
uniform sampler2D uStone;
uniform sampler2D uClod;
uniform sampler2D uLeaf;
uniform sampler2D uDirt;
struct Grain { vec2 slope; float light; float mark; };
Grain grainOf(sampler2D tile, vec2 metres, float side, float patch_) {
  const mat2 T = mat2(0.7986, 0.6018, -0.6018, 0.7986);
  float k = patch_ * 11.0, i = floor(k), odd = mod(i, 2.0);
  float even = i + odd, other = i + 1.0 - odd;
  vec2 uv = metres / side, dx = dFdx(uv), dy = dFdy(uv);
  vec4 a = textureGrad(tile, uv + fract(sin(vec2(3.1, 7.7) * even) * 43.7), dx, dy);
  vec4 b = textureGrad(tile, T * uv + fract(sin(vec2(3.1, 7.7) * other) * 43.7), T * dx, T * dy);
  vec4 all_ = textureLod(tile, vec2(0.5), 12.0);
  float gone = smoothstep(0.012, 0.075, max(length(dx), length(dy)));
  a = mix(a, all_, gone);
  b = mix(b, all_, gone);
  float turned = k - i;
  float w = smoothstep(0.34, 0.66, mix(turned, 1.0 - turned, odd) + 0.2 * (b.b - a.b));
  vec2 sa = (a.rg - 0.5) * 4.0, sb = (b.rg - 0.5) * 4.0 * T;
  return Grain(mix(sa, sb, w), mix(a.b, b.b, w), mix(a.a, b.a, w));
}`;
export const grainUniforms = (renderer: THREE.WebGLRenderer) => {
  const { stone, clod, leaf, dirt } = grains(renderer);
  return { uStone: { value: stone }, uClod: { value: clod }, uLeaf: { value: leaf }, uDirt: { value: dirt } };
};

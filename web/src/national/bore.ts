/**
 * The length of pipe a visitor can see into: bare steel behind, a clear wall in front, and what the line carries between them.
 *
 * Light is followed as far as a round pipe allows without tracing any. A ray that leaves a point of the bore crosses the
 * circle once more, and that place is worked out: it is either the opening or the wall opposite. One that gets out meets the
 * side of the dig or, above its edge, the sky. A liquid takes light along the whole chord a ray cuts through it.
 */
import * as THREE from "three";
import type { Layer } from "./data";

/** The part of the wall that is clear: its middle and half its width, as angles from level (towards the visitor) to straight up. */
export const OPENING = { middle: 0.26 * Math.PI, half: 0.36 * Math.PI };
/** The three.js cylinder angles of the steel that is left, once the cylinder is turned to lie along x. */
export const LEFT: [start: number, length: number] = [OPENING.middle + OPENING.half, 2 * (Math.PI - OPENING.half)];

/**
 * Light taken by a metre of what the line carries, in red, green and blue, 1/m; and the light it scatters back. Crude is black
 * a few centimetres in and brown where it is thin. Fuels are straw-coloured. Gas liquids and gas are clear.
 */
export const DYE: Record<Layer, { takes: [number, number, number]; gives: string } | undefined> = {
  gas: undefined,
  crude: { takes: [22, 45, 90], gives: "#2a170b" },
  products: { takes: [0.12, 0.6, 2.6], gives: "#2b2006" },
  hgl: { takes: [0.12, 0.06, 0.05], gives: "#05080a" },
};

/** The dig as the light sees it: half its length and width, its way on the ground, and how far its edge is above the pipe's middle. */
export interface Dig {
  half: [number, number];
  turn: number;
  rise: number;
}

const f = (n: number) => n.toFixed(5);
/** `vBore` is the place on the pipe with the middle of the pipe as its middle, x along it; `vEye` is the camera there. */
const VERTEX = `varying vec3 vBore;
varying vec3 vEye;`;
const PLACE = `vBore = position;
vEye = (inverse(modelMatrix) * vec4(cameraPosition, 1.0)).xyz;`;
const LIGHT = `uniform vec4 uDig;
uniform float uRise;
uniform vec3 uEarth;
// A way in the world, as x along the pipe, y up and z across it towards the visitor.
vec3 along_(vec3 w) { return vec3(w.x * uDig.z + w.z * uDig.w, w.y, w.z * uDig.z - w.x * uDig.w); }
// How much of a ray this wide clears the edge of the dig.
float clears(vec3 l, float wide) {
  float way = min(uDig.x / max(abs(l.x), 1e-4), uDig.y / max(abs(l.z), 1e-4)) * length(l.xz);
  return smoothstep(-wide, wide, l.y - uRise / length(vec2(uRise, way)));
}`;
/** What a ray that reaches the dig brings back: the sky, or the lit earth of its side. */
const OUT = `vec3 l_ = along_(reflectVec);
vec3 earth_ = uEarth * (0.35 * textureCubeUV(envMap, envMapRotation * vec3(0.0, 1.0, 0.0), 1.0).rgb + 0.3);
vec3 seen_ = mix(earth_, envMapColor.rgb, clears(l_, 0.05 + 0.6 * roughness));`;
/**
 * How much light reaches the wall of the bore at a place along it: all of what comes in by the clear length, less what is lost
 * off its ends. The share of its surroundings that a place on a tube's wall sees through the tube's end is known exactly.
 */
const ALONG = `uniform float uHalf;
float end_(float s) {
  float a = abs(s), f = (a * a + 2.0) / (2.0 * sqrt(a * a + 4.0)) - 0.5 * a;
  return s < 0.0 ? f : 1.0 - f;
}
float reach_(float x) {
  float r = length(vBore.yz);
  return max(0.0, end_((uHalf - x) / r) + end_((uHalf + x) / r) - 1.0);
}`;
/** The same for a point of the bore, where most rays meet the wall opposite. */
const INNER = `
vec2 p_ = normalize(vBore.yz), d_ = l_.yz;
float t_ = -2.0 * dot(p_, d_) / max(dot(d_, d_), 1e-4), r_ = length(vBore.yz), x_ = vBore.x + t_ * r_ * l_.x;
vec2 q_ = p_ + t_ * d_;
float off_ = abs(mod(atan(q_.x, q_.y) - ${f(OPENING.middle)} + PI, 2.0 * PI) - PI) - ${f(OPENING.half)};
// The wall opposite is lit through the same opening, and best where it faces it.
vec3 wall_ = uSteel * uDim * reach_(x_) * (0.55 + 0.45 * cos(atan(q_.x, q_.y) - ${f(OPENING.middle + Math.PI)}));
float wide_ = 0.05 + 1.1 * roughness;
seen_ = mix(seen_, wall_, max(smoothstep(-wide_, wide_, off_), smoothstep(-wide_, wide_, (abs(x_) - uHalf) / r_)));`;

/** Gives a material the light of the dig, and with `inner`, the length of the clear part, that of the bore as well. */
function lit(m: THREE.MeshStandardMaterial, dig: Dig, earth: THREE.Color, inner = 0): THREE.MeshStandardMaterial {
  m.onBeforeCompile = (s) => {
    const [a, b] = [Math.cos(dig.turn), Math.sin(dig.turn)];
    Object.assign(s.uniforms, { uDig: { value: new THREE.Vector4(...dig.half, a, b) }, uRise: { value: dig.rise }, uEarth: { value: earth }, uSteel: { value: m.color }, uDim: { value: 0.32 }, uHalf: { value: inner / 2 } });
    s.vertexShader = s.vertexShader.replace("#include <common>", `#include <common>\n${VERTEX}`).replace("#include <begin_vertex>", `#include <begin_vertex>\n${PLACE}`);
    const chunk = THREE.ShaderChunk.envmap_physical_pars_fragment, plain = "return envMapColor.rgb * envMapIntensity;";
    if (chunk.split(plain).length !== 2) throw Error("three.js reads its reflections another way now");
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
${VERTEX}
${LIGHT}
${ALONG}
uniform vec3 uSteel;
uniform float uDim;
float fleck(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float patch_(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(fleck(i), fleck(i + vec2(1, 0)), f.x), mix(fleck(i + vec2(0, 1)), fleck(i + vec2(1, 1)), f.x), f.y);
}`,
      )
      .replace("#include <envmap_physical_pars_fragment>", chunk.replace(plain, `${OUT}${inner ? INNER : ""}\nreturn seen_ * envMapIntensity;`));
    if (!inner) return;
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
// Mill scale: blotches, and faint marks drawn out along the pipe by what has gone through it.
vec2 skin = vec2(vBore.x, atan(vBore.y, vBore.z) * length(vBore.yz));
float scale_ = 0.5 * patch_(skin * vec2(2.3, 9.0)) + 0.3 * patch_(skin * vec2(9.0, 31.0) + 7.0) + 0.2 * patch_(skin * vec2(3.0, 160.0) + 3.0);
diffuseColor.rgb *= mix(vec3(0.62, 0.55, 0.49), vec3(1.12), scale_);`,
      )
      .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = clamp(roughnessFactor + 0.3 * (0.5 - scale_), 0.2, 1.0);")
      .replace(
        "#include <aomap_fragment>",
        `#include <aomap_fragment>
{
  // The share of what this point faces that is the opening, and the light that gets here off the walls.
  vec2 p_ = normalize(vBore.yz);
  vec2 a_ = vec2(sin(${f(OPENING.middle - OPENING.half)}), cos(${f(OPENING.middle - OPENING.half)})) - p_, b_ = vec2(sin(${f(OPENING.middle + OPENING.half)}), cos(${f(OPENING.middle + OPENING.half)})) - p_;
  float open_ = reach_(vBore.x) * 0.5 * abs((a_.x * p_.y - a_.y * p_.x) / max(length(a_), 1e-3) - (b_.x * p_.y - b_.y * p_.x) / max(length(b_), 1e-3));
  reflectedLight.indirectDiffuse *= open_ / (1.0 - 0.45 * (1.0 - open_));
}`,
      );
  };
  m.customProgramCacheKey = () => `bore-${inner > 0}`;
  return m;
}

/** How far a ray goes through the round body of the liquid, from the place it enters. */
const CHORD = `uniform vec3 uTakes;
float chord() {
  vec3 d = normalize(vBore - vEye);
  return max(0.0, -2.0 * dot(vBore.yz, d.yz) / max(dot(d.yz, d.yz), 1e-4));
}`;

/** A round shell along x, or with `arc` the part of one from an angle, for a length of them. */
export const shell = (radius: number, length: number, arc: [number, number] = [0, 2 * Math.PI]) => new THREE.CylinderGeometry(radius, radius, length, 64, 1, true, ...arc).rotateZ(Math.PI / 2);

/**
 * The see-through length and what fills it, lying along x with its middle at nought, and the bore on both sides of it as far
 * as the pipe is `long`. `od` and `bore` are across, m.
 */
export function clear(layer: Layer, od: number, bore: number, length: number, long: number, dig: Dig, earth: THREE.Color): { group: THREE.Group; coat: THREE.MeshStandardMaterial } {
  const group = new THREE.Group();
  const coat = lit(new THREE.MeshStandardMaterial({ color: "#2d6a57", roughness: 0.42, metalness: 0.05 }), dig, earth);
  // Its shadow is that of its outer face, so that the steel a few millimetres behind it isn't speckled with it.
  const jacket = lit(coat.clone(), dig, earth);
  jacket.shadowSide = THREE.FrontSide;
  const steel = lit(new THREE.MeshStandardMaterial({ color: "#a19d97", roughness: 0.4, metalness: 0.75, side: THREE.BackSide }), dig, earth, length);
  const cut = lit(new THREE.MeshStandardMaterial({ color: "#b9bdbf", roughness: 0.35, metalness: 0.9, side: THREE.DoubleSide }), dig, earth);
  const add = (g: THREE.BufferGeometry, m: THREE.Material, order = 0) => {
    const mesh = new THREE.Mesh(g, m);
    mesh.receiveShadow = true;
    mesh.renderOrder = order;
    group.add(mesh);
    return mesh;
  };
  add(shell(od / 2, length, LEFT), jacket).castShadow = true;
  add(shell(bore / 2, length, LEFT), steel);
  for (const s of [-1, 1]) add(shell(bore / 2, (long - length) / 2).translate((s * (long + length)) / 4, 0, 0), steel);
  // The cut edges of the steel, along both sides of the opening and round both ends of it.
  for (const angle of [LEFT[0], LEFT[0] + LEFT[1]]) {
    const edge = add(new THREE.PlaneGeometry(length, (od - bore) / 2), cut), r = (od + bore) / 4;
    edge.position.set(0, Math.sin(angle) * r, Math.cos(angle) * r);
    edge.rotation.x = Math.atan2(Math.cos(angle), Math.sin(angle));
  }
  for (const end of [-1, 1]) add(new THREE.RingGeometry(bore / 2, od / 2, 64).rotateY(Math.PI / 2).translate((end * length) / 2, 0, 0), cut);

  const dye = DYE[layer];
  if (dye) {
    const body = shell((bore / 2) * 0.996, length), uniforms = { uTakes: { value: new THREE.Vector3(...dye.takes) } };
    // First it takes its share of what is behind it. The picture is already in the screen's own steps, hence the power.
    add(
      body,
      new THREE.ShaderMaterial({
        uniforms,
        vertexShader: `${VERTEX}\nvoid main() {\n${PLACE}\ngl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);\n}`,
        fragmentShader: `${VERTEX}\n${CHORD}\nvoid main() { gl_FragColor = vec4(pow(exp(-uTakes * chord()), vec3(0.4545)), 1.0); }`,
        blending: THREE.CustomBlending,
        blendSrc: THREE.ZeroFactor,
        blendDst: THREE.SrcColorFactor,
        depthWrite: false,
        toneMapped: false,
      }),
      1,
    );
    // Then it gives back a little of its own, more of it the more it has taken.
    const glow = new THREE.MeshStandardMaterial({ color: dye.gives, roughness: 1, transparent: true, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor, depthWrite: false });
    glow.onBeforeCompile = (s) => {
      Object.assign(s.uniforms, uniforms);
      s.vertexShader = s.vertexShader.replace("#include <common>", `#include <common>\n${VERTEX}`).replace("#include <begin_vertex>", `#include <begin_vertex>\n${PLACE}`);
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", `#include <common>\n${VERTEX}\n${CHORD}`)
        .replace("#include <opaque_fragment>", "outgoingLight = totalDiffuse * (1.0 - exp(-uTakes * chord()));\n#include <opaque_fragment>");
    };
    add(body, glow, 2);
  }
  // The clear wall itself only shines. What it reflects is laid over what is behind it, and it dims that a little.
  const pane = lit(new THREE.MeshStandardMaterial({ color: "#000000", roughness: 0.06, transparent: true, opacity: 0.06, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor, depthWrite: false }), dig, earth);
  add(shell(od / 2, length, [LEFT[0] + LEFT[1], 2 * OPENING.half]), pane, 4);
  return { group, coat };
}

/** Speed at a share `r` of the radius from the middle, over the average: the one-seventh power law for rough flow. */
export const profile = (r: number) => (1 - Math.min(0.999, r)) ** (1 / 7) / 0.8167;

/** Marks carried by the gas or oil. Each keeps its own distance from the wall, and nearer the wall it goes slower. */
export class Stream {
  readonly mesh: THREE.InstancedMesh;
  private readonly at: { x: number; y: number; z: number; pace: number }[] = [];
  private readonly size: [number, number];
  constructor(private readonly length: number, bore: number, private readonly speed: number, colour: string, layer: Layer) {
    const radius = (bore / 2) * 0.96, long = Math.min(0.5, 0.05 + Math.abs(speed) * 0.022), takes = DYE[layer]?.takes ?? [0, 0, 0];
    // In crude only those near the clear wall show, so there are more of them.
    const count = layer === "crude" ? 2600 : 420;
    const m = new THREE.MeshBasicMaterial({ color: new THREE.Color(colour).multiplyScalar(1.6), transparent: true, opacity: 0.5, depthWrite: false });
    m.onBeforeCompile = (s) => {
      Object.assign(s.uniforms, { uRound: { value: bore / 2 }, uTakes: { value: new THREE.Vector3(...(takes as [number, number, number])) } });
      s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nuniform float uRound;\nuniform vec3 uTakes;\nvarying vec3 vLeft;").replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
{
  // How far into the liquid it is, along the line from the eye.
  vec3 c = instanceMatrix[3].xyz, d = normalize(c - (inverse(modelMatrix) * vec4(cameraPosition, 1.0)).xyz);
  float dd = max(dot(d.yz, d.yz), 1e-4), cd = dot(c.yz, d.yz);
  vLeft = exp(-uTakes * (cd + sqrt(max(0.0, cd * cd - dd * (dot(c.yz, c.yz) - uRound * uRound)))) / dd);
}`,
      );
      s.fragmentShader = s.fragmentShader.replace("#include <common>", "#include <common>\nvarying vec3 vLeft;").replace("#include <color_fragment>", "#include <color_fragment>\nfloat most_ = max(vLeft.r, max(vLeft.g, vLeft.b));\ndiffuseColor *= vec4(vLeft / max(most_, 1e-3), most_);");
    };
    this.mesh = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 8, 6), m, count);
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = 3;
    for (let i = 0; i < count; i++) {
      const r = Math.sqrt(((i * 0.7548776662) % 1) * 0.94), t = i * 2.399963;
      this.at.push({ x: ((i * 0.5698402909) % 1) * length, y: Math.cos(t) * r * radius, z: Math.sin(t) * r * radius, pace: profile(r) });
    }
    this.size = [long / 2, radius * 0.012 + 0.0016];
    this.step(0);
  }
  step(dt: number) {
    const m = new THREE.Matrix4(), { length } = this;
    this.at.forEach((p, i) => {
      p.x = (((p.x + this.speed * p.pace * dt) % length) + length) % length;
      m.makeScale(this.size[0], this.size[1], this.size[1]).setPosition(p.x - length / 2, p.y, p.z);
      this.mesh.setMatrixAt(i, m);
    });
    this.mesh.instanceMatrix.needsUpdate = true;
  }
}

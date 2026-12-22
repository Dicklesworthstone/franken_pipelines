/**
 * Draws the country: the ground, the river, roads and railroads, and the woods, all where they really are round Jersey
 * Shore, Pennsylvania (src/land). One place at a time gets its two-metre ground and whole trees; the rest is drawn from
 * the wider survey with trees that turn to the camera.
 */
import * as THREE from "three";
import { COVER, FIELD, FIELDS, PAVING, SITES, SQUARE, WIDE, type Heights, type Land, type Line, type Site } from "../land/land";
import { Forest, switches, type Planted, type Shots } from "./forest";
import { handOver, handOverPicture } from "./handover";
import type { Machine } from "./machines";
import { noiseTexture } from "./material";
import type { Name } from "./species";
import { GRAINS, grainUniforms, TILE } from "./soil";
import { ROW, Turf, WHAT } from "./turf";

/** Trees this near the place can be drawn whole when the camera comes to them. */
const WHOLE = 420;
/** Trees are drawn singly out to here; past it a wood is a surface at the height of its crowns. */
const FAR = 2400;
/** How many places can have their fine ground at once: one to stand at, and those it is seen with from the air. */
const HOLES = 5;
/** Metres between the trees whose crowns make the roof of a wood. */
const APART = 6.7;

/** How common each species is on dry ground and on damp, from the Forest Service's Pennsylvania inventory. */
const DRY: [Name, number][] = [["redOak", 0.3], ["redMaple", 0.24], ["blackCherry", 0.13], ["sweetBirch", 0.1], ["sugarMaple", 0.12], ["whitePine", 0.05], ["tulipTree", 0.06]];
const DAMP: [Name, number][] = [["hemlock", 0.3], ["redMaple", 0.2], ["sugarMaple", 0.17], ["tulipTree", 0.15], ["sweetBirch", 0.13], ["whitePine", 0.05]];
const pick = (table: [Name, number][], r: number): Name => {
  for (const [name, share] of table) if ((r -= share) < 0) return name;
  return table[0]![0];
};
const wooded = (k: number) => k === COVER.broadleaf || k === COVER.evergreen || k === COVER.mixed || k === COVER.swamp;

/** One number from 0 to 1 for a cell of a grid, always the same. */
const chance = (i: number, j: number, k: number) => {
  let h = Math.imul(i, 374761393) ^ Math.imul(j, 668265263) ^ Math.imul(k, 2147483647);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};

export interface Keep {
  /** True where no tree may stand: a pad, a yard, a road. */
  (x: number, z: number): boolean;
}

/** An opening in the ground, in metres from its place: its middle, half its length and width, and its bearing from +x towards +z. */
export interface Cut {
  at: readonly [number, number];
  half: readonly [number, number];
  turn?: number;
}

/** What a place does to the country round it, in {@link Country.prepare}. */
export interface Ready {
  /** Shapes the ground. */
  grade?(h: Heights): void;
  /** A measured picture of what is paved (see `paving`), under all that is drawn. */
  paving?: Uint8Array;
  /** Draws on the fine map. */
  ink?(pen: Pen): void;
  /** Holds made-up trees off. */
  keep?: Keep;
  /** Leaves the ground open for trenches. */
  cuts?: Cut[];
  /** Trees that were measured, and so stand where they stand whatever else is there. */
  trees?: readonly Planted[];
  /** Other places to lay out as well, for a view from the air. They get their ground and paving, and no grass blades. */
  also?: { site: Site; grade?(h: Heights): void; ink?(pen: Pen): void; paving?: Uint8Array; keep?: Keep }[];
}

/** A place made ready: its fine ground and grass, and the trees round it, near ones to draw whole and all for their pictures. */
export interface Prepared {
  site: Site;
  /** Every place whose fine ground is laid, this one first. */
  laid: Site[];
  group: THREE.Group;
  turf: Turf;
  near: Planted[];
  far: Planted[];
}

export class Country {
  readonly group = new THREE.Group();
  readonly forest: Forest;
  private readonly shots: Shots;
  /** Where each place is and half the side of its fine ground, which the wider ground leaves out. */
  private readonly holes = { value: Array.from({ length: HOLES }, () => new THREE.Vector3(0, 0, -1)) };
  /** The middle of the ring within which trees are drawn singly. */
  private readonly middle = { value: new THREE.Vector4() };
  /** Middle and half side of the square that has true shadows, and the way to the sun. */
  private readonly shaded = { value: new THREE.Vector3(0, 0, 0) };
  private readonly toSun = { value: new THREE.Vector3(0.4, 0.8, 0.45) };
  private readonly map: THREE.Texture;
  private readonly wide: THREE.Texture;
  private readonly fields: THREE.Texture;
  private readonly ways: THREE.Texture;
  /** Where a tree may stand: 255 for clear ground, 0 where something is in its way. */
  private readonly clear: Uint8Array;
  private place: Prepared | undefined;
  private readonly prepared = new Map<string, Promise<Prepared>>();
  private readonly time = { value: 0 };
  private readonly grains: ReturnType<typeof grainUniforms>;

  constructor(
    renderer: THREE.WebGLRenderer,
    readonly land: Land,
    o: { wind?: Machine; season?: number } = {},
  ) {
    this.forest = new Forest(renderer, { ...o, season: o.season ?? 0.56 });
    this.shots = this.forest.photograph(renderer);
    this.grains = grainUniforms(renderer);
    const ink = groundMap(land);
    this.map = ink.texture;
    this.clear = ink.clear;
    this.wide = wideMap(land);
    this.fields = fieldMap(land);
    this.ways = wayMap(land);
    this.group.add(this.ground(land.far, { holes: this.holes, raise: true, ways: true }), this.beyond(), this.rivers(), this.forest.group);
  }

  /** The shader every piece of ground shares: what covers it comes from the map, its grain from noise in metres. */
  private soil(o: { holes?: { value: THREE.Vector3[] }; raise?: boolean; wide?: boolean; ways?: boolean; fine?: THREE.Texture; slopes?: THREE.Texture; box?: THREE.Vector3; cuts?: Cut[] }): THREE.MeshStandardMaterial {
    const m = new THREE.MeshStandardMaterial({ roughness: 0.96 });
    const cuts = o.cuts ?? [];
    const on = { ...(o.holes && { HOLES: String(o.holes.value.length) }), ...(o.raise && { RAISE: "" }), ...(o.wide && { WIDER: "" }), ...(o.ways && { WAYS: "" }), ...(o.fine && { FINE: "" }), ...(cuts.length && { CUTS: String(cuts.length) }) };
    Object.assign(switches(m).defines, on);
    m.customProgramCacheKey = () => `soil-${JSON.stringify(on)}`;
    m.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, { uMap: { value: o.wide ? this.wide : this.map }, uSide: { value: o.wide ? WIDE : SQUARE.side }, uFields: { value: this.fields }, uWays: { value: this.ways }, uNoise: { value: noiseTexture() }, ...this.grains, uHoles: o.holes ?? { value: [] }, uPlace: this.middle, uShaded: this.shaded, uToSun: this.toSun, uFine: { value: o.fine ?? null }, uSlopes: { value: o.slopes ?? null }, uBox: { value: o.box ?? new THREE.Vector3() }, ...(cuts.length && { uCut: { value: cuts.map((c) => new THREE.Vector4(c.at[0] + (o.box?.x ?? 0), c.at[1] + (o.box?.y ?? 0), ...c.half)) }, uCutTurn: { value: cuts.map((c) => new THREE.Vector2(Math.cos(c.turn ?? 0), Math.sin(c.turn ?? 0))) } }) });
      shader.vertexShader = shader.vertexShader
        .replace("#include <common>", `#include <common>\nvarying vec3 vAt;\nuniform sampler2D uMap;\nuniform float uSide;\nuniform vec4 uPlace;`)
        .replace("#include <begin_vertex>", `#include <begin_vertex>
vAt = position;
#ifdef RAISE
{
  // Where trees are too far off to draw singly the wood is a surface at the height of its crowns.
  float wood = texture2D(uMap, position.xz / uSide + 0.5).r;
  transformed.y += wood * 17.0 * smoothstep(${(FAR * 0.86).toFixed(1)}, ${FAR.toFixed(1)}, distance(position.xz, uPlace.xy));
}
#endif`);
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", `#include <common>
varying vec3 vAt;
${WHAT}
${GRAINS}
uniform sampler2D uFine;
uniform sampler2D uSlopes;
uniform sampler2D uWays;
#ifdef HOLES
uniform vec3 uHoles[HOLES];
#endif
uniform vec4 uPlace;
uniform vec3 uBox;
uniform vec3 uShaded;
uniform vec3 uToSun;
#ifdef CUTS
uniform vec4 uCut[CUTS];
uniform vec2 uCutTurn[CUTS];
#endif
vec4 at_(float metres) { return texture2D(uNoise, vAt.xz / metres); }`)
        .replace("#include <color_fragment>", `#include <color_fragment>
#ifdef HOLES
for (int i = 0; i < HOLES; i++) if (max(abs(vAt.x - uHoles[i].x), abs(vAt.z - uHoles[i].y)) < uHoles[i].z) discard;
#endif
#ifdef CUTS
for (int i = 0; i < CUTS; i++) {
  vec2 off = vAt.xz - uCut[i].xy;
  vec2 own = vec2(dot(off, uCutTurn[i]), dot(off, vec2(-uCutTurn[i].y, uCutTurn[i].x)));
  if (abs(own.x) < uCut[i].z && abs(own.y) < uCut[i].w) discard;
}
#endif
vec4 n2 = at_(23.0), n3 = at_(170.0);
// The finest noise repeats every three metres: laid over a turned and wider copy of itself it shows no grid, and it
// fades out where it would be a few pixels wide.
vec4 n1 = clamp((at_(3.1) + texture2D(uNoise, mat2(0.7986, 0.6018, -0.6018, 0.7986) * vAt.xz / 7.7) - 1.0) * 0.72 + 0.5, 0.0, 1.0);
n1 = mix(n1, vec4(0.5), smoothstep(0.1, 0.5, length(fwidth(vAt.xz))));
Ground mGround = groundAt(vAt.xz, n2, n3);
float mWood = mGround.wood, mCrop = mGround.crop, mBuilt = mGround.built;
bool mCorn = mGround.kind == ${FIELD.corn}.0, mSoy = mGround.kind == ${FIELD.soy}.0, mSown = mGround.kind == ${FIELD.sown}.0, mBare = mGround.kind == ${FIELD.bare}.0;
float mFade = 1.0 - smoothstep(0.12, 0.5, length(fwidth(vAt.xz)) / ${ROW.corn});
float mWave = mGround.across / ${ROW.corn} * 6.2832;
float mRow = mix(0.5, 0.5 + 0.5 * sin(mWave), mFade);
Grain clod = grainOf(uClod, vAt.xz, ${TILE.clod.toFixed(2)}, n1.b);
Grain leaf = grainOf(uLeaf, vAt.xz, ${TILE.leaf.toFixed(2)}, n1.g);
// Grass hides most of the soil; what shows between is dark, with dead blades lying on it.
vec3 pasture = mix(vec3(0.115, 0.135, 0.038), vec3(0.20, 0.185, 0.07), n2.b * 0.55 + n3.r * 0.5) * (0.6 + 0.75 * clod.light);
vec3 loam = mix(vec3(0.10, 0.066, 0.040), vec3(0.235, 0.165, 0.105), clod.light);
vec3 chaff = mix(vec3(0.30, 0.22, 0.12), vec3(0.62, 0.50, 0.32), clod.light);
vec3 stubble = mix(loam, chaff, clamp(clod.mark * 0.82 + 0.34 + 0.3 * (n1.g - 0.5) + 0.22 * (mRow - 0.5), 0.0, 1.0));
vec3 wheat = mix(loam * 0.8, vec3(0.085, 0.15, 0.035), 0.35 + n1.g * 0.5);
// Soybeans leave little but short stems and dust; a field that was worked since is bare loam, combed the way it was driven.
vec3 beans = mix(loam * 1.15, vec3(0.38, 0.275, 0.155), clamp(clod.mark * 0.45 + 0.2 + 0.2 * (n1.g - 0.5) + 0.1 * (mRow - 0.5), 0.0, 1.0));
vec3 hay = mix(vec3(0.10, 0.145, 0.035), vec3(0.155, 0.175, 0.055), n2.b * 0.5 + n1.g * 0.3) * (0.65 + 0.65 * clod.light);
// Rye sown into some of the stubble is just up.
stubble = mix(stubble, wheat, smoothstep(0.72, 0.78, mGround.number) * 0.45);
vec3 crop = mCorn ? stubble : mSoy ? beans : mSown ? wheat : mBare ? loam * 1.05 : hay;
// No two fields are the same shade, and each keeps the stripes of the machine that worked it last: a combine's nine
// metres out and back, or a mower's three.
float mWidth = mCorn || mSoy ? 9.15 : 3.1;
float mPass = mGround.across / mWidth;
float mStripe = (fract(sin(mod(floor(mPass), 512.0) * 91.7 + mGround.number * 37.0) * 43758.5) - 0.5) + 0.5 * (mod(floor(mPass), 2.0) - 0.5);
mStripe *= 1.0 - smoothstep(0.2, 0.7, fwidth(mGround.across) / mWidth);
crop *= (0.84 + 0.32 * fract(mGround.number * 7.31)) * (1.0 + mStripe * (mBare ? 0.03 : 0.085)) * (0.88 + 0.24 * n3.g);
// Oak leaves dry to russet, maple to red and orange, birch to yellow, and last year's to brown.
vec3 litter = leaf.mark < 0.34 ? vec3(0.21, 0.115, 0.055) : leaf.mark < 0.56 ? vec3(0.30, 0.135, 0.05) : leaf.mark < 0.72 ? vec3(0.40, 0.255, 0.075) : vec3(0.13, 0.085, 0.052);
litter = mix(vec3(0.225, 0.13, 0.055), litter, mFade) * (0.35 + 0.95 * leaf.light) * (0.75 + 0.4 * n2.r);
vec3 lawn = mix(vec3(0.085, 0.12, 0.03), vec3(0.14, 0.165, 0.055), n2.g * 0.5 + n1.b * 0.4) * (0.7 + 0.5 * clod.light);
float mLawn = smoothstep(0.1, 0.5, mBuilt) * (1.0 - mCrop);
vec3 soil = mix(pasture, crop, mCrop);
soil = mix(soil, lawn, mLawn);
soil = mix(soil, litter, mWood);
float mTilled = mCrop * float(mCorn || mSoy || mSown || mBare);
vec2 mSlope = clod.slope * mix(0.35, 0.8, mTilled);
mSlope += mGround.over * cos(mWave) * 0.12 * mFade * mCrop * float(mCorn || mSoy);
mSlope = mix(mSlope, leaf.slope * 0.8, mWood);
float mGloss = 0.0;
#ifdef FINE
{
  // Drawn at half a metre round the place itself: pavement, gravel and turned earth, mown right-of-way, wheel tracks.
  vec4 f = texture2D(uFine, (vAt.xz - uBox.xy) / uBox.z + 0.5);
  float ragged = (n1.b - 0.5) * 0.5 + (clod.light - 0.5) * 0.3;
  float mown = smoothstep(0.35, 0.65, f.b + ragged * 0.6);
  vec3 row = mix(vec3(0.115, 0.14, 0.04), vec3(0.23, 0.20, 0.085), n1.r * 0.6 + n2.g * 0.4) * (0.6 + 0.7 * clod.light);
  soil = mix(soil, row, mown);
  mSlope = mix(mSlope, clod.slope * 0.35, mown);
  float bare = smoothstep(0.3, 0.7, f.g + ragged);
  // The valley's subsoil is a silty clay, redder than its topsoil.
  float earth = bare * step(f.a, 0.5);
  // Tracks and tires have pressed it, more in some places than in others, and stalks of the crop lie trodden into it.
  Grain dirt = grainOf(uDirt, vAt.xz, ${TILE.dirt.toFixed(2)}, n1.b);
  float pressed = smoothstep(0.38, 0.62, n2.g * 0.6 + n1.r * 0.4);
  vec3 clay = mix(vec3(0.125, 0.072, 0.040), vec3(0.36, 0.225, 0.135), mix(dirt.light, 0.55 + 0.25 * dirt.light, pressed * 0.5)) * (0.8 + 0.4 * n1.g);
  soil = mix(soil, mix(clay, chaff, clod.mark * 0.55 * smoothstep(0.62, 0.7, n1.r * 0.5 + n2.b * 0.5)), earth);
  mSlope = mix(mSlope, dirt.slope * mix(1.0, 0.45, pressed), earth);
  // Crushed limestone, with fines worked up to the top where wheels run.
  Grain stone = grainOf(uStone, vAt.xz, ${TILE.stone.toFixed(2)}, n1.b);
  float gravel = bare * step(0.5, f.a);
  float worn = smoothstep(0.52, 0.66, n2.b * 0.6 + n1.g * 0.4) * 0.55;
  vec3 rock = mix(vec3(0.095, 0.085, 0.070), vec3(0.62, 0.575, 0.505), stone.light);
  soil = mix(soil, mix(rock, vec3(0.31, 0.285, 0.25), worn), gravel);
  mSlope = mix(mSlope, stone.slope * (1.0 - 0.7 * worn), gravel);
  // Old asphalt: the binder has worn off the tops of its stones, and each lane is darker down its middle.
  Grain chip = grainOf(uStone, vAt.xz * 3.1, ${TILE.stone.toFixed(2)}, n1.g);
  float road = smoothstep(0.42, 0.58, f.r);
  soil = mix(soil, mix(vec3(0.045, 0.045, 0.046), vec3(0.17, 0.167, 0.16), chip.light * chip.light) * (0.82 + 0.4 * n2.r) * (1.0 - 0.6 * f.a), road);
  mSlope = mix(mSlope, chip.slope * 0.3, road);
  mGloss = road * 0.14;
}
#endif
#ifdef WAYS
{
  vec2 ways = texture2D(uWays, vAt.xz / uSide + 0.5).rg;
  soil = mix(soil, vec3(0.19, 0.178, 0.16) * (0.8 + 0.4 * n1.g), smoothstep(0.3, 0.7, ways.g));
  soil = mix(soil, vec3(0.105, 0.104, 0.102) * (0.85 + 0.35 * n2.r), smoothstep(0.25, 0.75, ways.r));
}
#endif
#ifdef RAISE
{
  // Seen from far off, a wood is its crowns: October's colours, tree by tree, each a dome with dark between it and the next.
  // Where the trees drawn singly thin out, the crowns behind them fill the gaps.
  float out_ = distance(vAt.xz, uPlace.xy);
  float far_ = max(0.9 * smoothstep(620.0, 1020.0, out_), smoothstep(${(FAR * 0.8).toFixed(1)}, ${FAR.toFixed(1)}, out_));
  if (mWood * far_ > 0.01) {
    vec2 q = vAt.xz / 8.3, c0 = floor(q), to = vec2(0.0), mine = vec2(0.0);
    float close = 9.0, next_ = 9.0;
    for (int j = -1; j <= 1; j++)
      for (int i = -1; i <= 1; i++) {
        vec2 c = c0 + vec2(float(i), float(j)), m = mod(c, 1024.0);
        vec2 h = fract(sin(vec2(dot(m, vec2(41.3, 289.1)), dot(m, vec2(97.7, 157.3)))) * 43758.5);
        vec2 d = q - c - 0.12 - 0.76 * h;
        float l = dot(d, d);
        if (l < close) { next_ = close; close = l; to = d; mine = h; } else next_ = min(next_, l);
      }
    float stand_ = at_(410.0).g + 0.6 * at_(97.0).b;
    float pick = fract(mine.x * 13.7 + mine.y * 7.31) + (stand_ - 0.8) * 0.55;
    vec3 leaves = pick < 0.3 ? vec3(0.026, 0.045, 0.016) : pick < 0.62 ? vec3(0.066, 0.086, 0.024) : pick < 0.82 ? vec3(0.150, 0.118, 0.028) : pick < 0.94 ? vec3(0.120, 0.060, 0.018) : vec3(0.075, 0.023, 0.013);
    leaves *= 0.7 + 0.6 * fract(mine.y * 23.1);
    float gap = smoothstep(0.02, 0.34, sqrt(next_) - sqrt(close));
    // Once a crown is smaller than a pixel both ways only the wood's own shade is left, lighter and darker stand by stand.
    float wide_ = min(length(dFdx(vAt.xz)), length(dFdy(vAt.xz))) / 8.3;
    float seen_ = 1.0 - smoothstep(0.55, 1.5, wide_);
    vec3 whole = mix(vec3(0.045, 0.056, 0.017), vec3(0.078, 0.062, 0.020), smoothstep(0.6, 1.0, stand_));
    vec3 crowns = mix(whole, leaves * mix(0.16, 1.05, gap), seen_);
    soil = mix(soil, crowns, mWood * far_);
    mSlope = mix(mSlope, -to * 2.1 * seen_, mWood * far_);
  }
}
#endif
diffuseColor.rgb = soil;
float mRoof = mWood;
#ifdef RAISE
mRoof *= 1.0 - smoothstep(${(FAR * 0.8).toFixed(1)}, ${FAR.toFixed(1)}, distance(vAt.xz, uPlace.xy));
#endif`)
        .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor -= mGloss;")
        .replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>
#ifdef FINE
{
  // The slope between posts taken square by square, not triangle by triangle, which would saw the edge of every shaded bank.
  vec2 at = (vAt.xz - uBox.xy) / uBox.z + 0.5, n = vec2(textureSize(uSlopes, 0));
  vec2 s = texture2D(uSlopes, (at * (n - 1.0) + 0.5) / n).rg;
  normal = normalize((viewMatrix * vec4(-s.x, 1.0, -s.y, 0.0)).xyz);
}
#endif
normal = normalize(normal - (viewMatrix * vec4(mSlope.x, 0.0, mSlope.y, 0.0)).xyz);`)
        .replace("#include <aomap_fragment>", `#include <aomap_fragment>
{
  // A twentieth of the sky's light reaches the floor of a closed wood, and a fleck of sun here and there. Beyond the square
  // with true shadows, follow the sunbeam up and see whether it meets the wood's roof.
  float roof = mRoof;
  for (int i = 1; i <= 5; i++) {
    float up = float(i) * 3.8;
    roof = max(roof, smoothstep(0.3, 0.7, texture2D(uMap, (vAt.xz + uToSun.xz / max(uToSun.y, 0.1) * up) / uSide + 0.5).r) * (1.0 - smoothstep(16.0, 21.0, up)));
  }
  #ifdef RAISE
  roof *= 1.0 - smoothstep(${(FAR * 0.8).toFixed(1)}, ${FAR.toFixed(1)}, distance(vAt.xz, uPlace.xy)) * mWood;
  #endif
  vec2 off = abs(vAt.xz - uShaded.xy);
  float beyond = smoothstep(uShaded.z * 0.8, uShaded.z * 0.95, max(off.x, off.y));
  reflectedLight.directDiffuse *= 1.0 - 0.86 * roof * beyond;
  reflectedLight.indirectDiffuse *= 1.0 - 0.5 * mRoof;
}`);
    };
    return m;
  }

  /** A square of ground, with a wall hung from its edge so that no gap shows where two surveys meet. */
  private ground(h: Heights, o: Parameters<Country["soil"]>[0], skirt = 0): THREE.Mesh {
    const n = h.count;
    const edge = skirt ? 4 * (n - 1) : 0;
    const place = new Float32Array((n * n + edge) * 3);
    const facing = new Int8Array((n * n + edge) * 4);
    const at = (i: number, j: number) => h.h[Math.min(n - 1, Math.max(0, j)) * n + Math.min(n - 1, Math.max(0, i))]!;
    for (let j = 0; j < n; j++)
      for (let i = 0; i < n; i++) {
        const k = j * n + i;
        place.set([h.at[0] - h.side / 2 + i * h.step, at(i, j), h.at[1] - h.side / 2 + j * h.step], k * 3);
        const [dx, dz] = [(at(i - 1, j) - at(i + 1, j)) / (2 * h.step), (at(i, j - 1) - at(i, j + 1)) / (2 * h.step)];
        const l = 127 / Math.hypot(dx, dz, 1);
        facing.set([dx * l, l, dz * l], k * 4);
      }
    const index = new Uint32Array((n - 1) * (n - 1) * 6 + edge * 6);
    let c = 0;
    for (let j = 0; j < n - 1; j++)
      for (let i = 0; i < n - 1; i++) {
        const k = j * n + i;
        // Each cell folds along whichever diagonal climbs less, so that a bank running across the grid keeps a clean edge.
        const fold = Math.abs(h.h[k]! - h.h[k + n + 1]!) < Math.abs(h.h[k + 1]! - h.h[k + n]!);
        index.set(fold ? [k, k + n, k + n + 1, k, k + n + 1, k + 1] : [k, k + n, k + 1, k + 1, k + n, k + n + 1], c);
        c += 6;
      }
    if (skirt) {
      const rim: number[] = [];
      for (let i = 0; i < n - 1; i++) rim.push(i);
      for (let j = 0; j < n - 1; j++) rim.push(j * n + n - 1);
      for (let i = n - 1; i > 0; i--) rim.push((n - 1) * n + i);
      for (let j = n - 1; j > 0; j--) rim.push(j * n);
      rim.forEach((k, i) => {
        const low = n * n + i;
        place.set([place[k * 3]!, place[k * 3 + 1]! - skirt, place[k * 3 + 2]!], low * 3);
        facing.set(facing.subarray(k * 4, k * 4 + 4), low * 4);
        const [k2, low2] = [rim[(i + 1) % edge]!, n * n + ((i + 1) % edge)];
        index.set([k, k2, low, k2, low2, low], c);
        c += 6;
      });
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(place, 3));
    g.setAttribute("normal", new THREE.BufferAttribute(facing, 4, true));
    g.setIndex(new THREE.BufferAttribute(index, 1));
    handOver(g);
    let slopes: THREE.DataTexture | undefined;
    if (o.fine) {
      const climb = new Uint16Array(n * n * 2);
      for (let j = 0; j < n; j++)
        for (let i = 0; i < n; i++) climb.set([(at(i + 1, j) - at(i - 1, j)) / (2 * h.step), (at(i, j + 1) - at(i, j - 1)) / (2 * h.step)].map(THREE.DataUtils.toHalfFloat), (j * n + i) * 2);
      slopes = handOverPicture(new THREE.DataTexture(climb, n, n, THREE.RGFormat, THREE.HalfFloatType));
      slopes.magFilter = slopes.minFilter = THREE.LinearFilter;
      slopes.needsUpdate = true;
    }
    const mesh = new THREE.Mesh(g, this.soil({ ...o, slopes }));
    mesh.receiveShadow = true;
    return mesh;
  }

  /** The hills out to the horizon, wooded as those hills are. */
  private beyond(): THREE.Mesh {
    const h = this.land.horizon;
    return this.ground(h, { holes: { value: [new THREE.Vector3(0, 0, SQUARE.side / 2 - 1)] }, raise: true, wide: true });
  }

  private rivers(): THREE.Mesh {
    const place: number[] = [];
    const index: number[] = [];
    for (const line of this.land.water) {
      const ring: THREE.Vector2[] = [];
      for (let i = 0; i < line.length; i += 2) ring.push(new THREE.Vector2(line[i]!, line[i + 1]!));
      if (ring.length > 1 && ring[0]!.distanceTo(ring[ring.length - 1]!) < 0.2) ring.pop();
      if (ring.length < 3) continue;
      const first = place.length / 3;
      // The survey levels each river's surface; near the bank take the lowest ground around.
      for (const p of ring) {
        let low = 1e9;
        const [here, reach] = this.land.far.holds(p.x, p.y, 40) ? [this.land.far, 16] : [this.land.horizon, 70];
        for (let a = 0; a < 8; a++) for (const r of [0, 1, 2]) low = Math.min(low, here.height(p.x + r * reach * Math.cos(a * 0.785), p.y + r * reach * Math.sin(a * 0.785)));
        place.push(p.x, low + (here === this.land.far ? 0.35 : 1.2), p.y);
      }
      for (const [a, b, c] of THREE.ShapeUtils.triangulateShape(ring, [])) index.push(first + a!, first + c!, first + b!);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(place, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(place.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
    g.setIndex(index);
    handOver(g);
    const m = new THREE.MeshPhysicalMaterial({ color: 0x1b221a, roughness: 0.06, side: THREE.DoubleSide });
    m.onBeforeCompile = (shader) => {
      shader.uniforms.uTime = this.time;
      shader.uniforms.uNoise = { value: noiseTexture() };
      shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\nvarying vec3 vAt;\nuniform float uTime;\nuniform sampler2D uNoise;")
        .replace("#include <roughnessmap_fragment>", `#include <roughnessmap_fragment>
// Wind waves a quarter of a metre to three metres long, each travelling at the speed gravity and surface tension give a
// wave of its length, spread either side of the wind. Gusts roughen one reach and leave the next like glass. Waves too
// small to see from here still blur what the water mirrors.
vec2 mSlope = vec2(0.0);
float mBlur = 0.0;
{
  float seen = length(fwidth(vAt.xz));
  vec2 drift = vAt.xz - vec2(0.8, 0.6) * uTime * 2.2;
  float gust = smoothstep(0.38, 0.66, texture2D(uNoise, drift / 340.0).r * 0.6 + texture2D(uNoise, drift.yx / 90.0).g * 0.4);
  float long_ = 2.9;
  for (int i = 0; i < 14; i++) {
    float n = float(i);
    float k = 6.2832 / long_;
    float w = sqrt(9.81 * k + 7.3e-5 * k * k * k);
    float a = 0.64 + (fract(n * 0.618 + 0.13) - 0.5) * 2.3;
    vec2 d = vec2(cos(a), sin(a));
    float steep = 0.034 * mix(0.12, 1.0, gust);
    float shown = 1.0 - smoothstep(0.12, 0.45, seen / long_);
    // Short waves ride in groups, so no crest runs on for long.
    float group = 0.5 + 0.5 * sin(dot(vec2(-d.y, d.x), vAt.xz) * k * 0.21 + n * 2.4) * sin(dot(d, vAt.xz) * k * 0.13 - w * uTime * 0.065 + n);
    mSlope += d * cos(dot(d, vAt.xz) * k - w * uTime + n * 1.7) * steep * group * shown;
    mBlur += steep * steep * 0.5 * (1.0 - shown * shown);
    long_ *= 0.79;
  }
}
roughnessFactor = min(1.0, sqrt(roughnessFactor * roughnessFactor + 2.0 * sqrt(mBlur) * 0.55));`)
        .replace("#include <normal_fragment_maps>", "normal = normalize((viewMatrix * vec4(-mSlope.x, 1.0, -mSlope.y, 0.0)).xyz);");
    };
    const mesh = new THREE.Mesh(g, m);
    mesh.receiveShadow = true;
    return mesh;
  }

  /**
   * The trees of the woods between two distances from a place, one to each cell of a jittered grid. Trees at the edge of a
   * wood have light on one side and are clothed to the ground; under and beside them stand their saplings.
   */
  private async stand(at: readonly [number, number], from: number, to: number, spare: number, keep: Keep): Promise<Planted[]> {
    const out: Planted[] = [];
    const { land } = this;
    const [i0, i1, j0, j1] = [(at[0] - to) / APART, (at[0] + to) / APART, (at[1] - to) / APART, (at[1] + to) / APART].map(Math.floor) as [number, number, number, number];
    const clear = (x: number, z: number, room: number) => land.cleared(x, z) >= room && !this.busy(x, z) && !keep(x, z);
    const put = (name: Name, x: number, z: number, size: number, i: number, j: number, k: number, open: boolean) =>
      out.push({ name, at: [x, land.height(x, z) - 0.2 * size, z], size, turn: chance(i, j, k) * 6.283, chance: chance(i, j, k + 1), open });
    let since = performance.now();
    for (let j = j0; j <= j1; j++) {
      if (performance.now() - since > 14) {
        await new Promise((r) => setTimeout(r));
        since = performance.now();
      }
      for (let i = i0; i <= i1; i++) {
        if (spare && chance(i, j, 9) < spare) continue;
        const [x, z] = [(i + 0.12 + 0.76 * chance(i, j, 1)) * APART, (j + 0.12 + 0.76 * chance(i, j, 2)) * APART];
        const d = Math.hypot(x - at[0], z - at[1]);
        if (d < from || d >= to) continue;
        // The same ragged edge the ground shader gives the survey's cells, near enough.
        const [ex, ez] = [x + (chance(i >> 2, j >> 2, 3) - 0.5) * 24, z + (chance(i >> 2, j >> 2, 4) - 0.5) * 24];
        const kind = land.coverAt(ex, ez);
        const wood = wooded(kind);
        const r = chance(i, j, 6);
        // Here and there a tree stands by itself in pasture or among houses.
        if (!wood && chance(i, j, 5) > (kind === COVER.pasture ? (chance(i >> 4, j >> 4, 10) < 0.16 ? 0.014 : 0.0006) : kind === COVER.lawn || kind === COVER.houses ? 0.022 : kind === COVER.shrub ? 0.12 : 0)) continue;
        const evergreen = kind === COVER.evergreen;
        const edge = wood && [[11, 0], [-11, 0], [0, 11], [0, -11]].some(([a, b]) => !wooded(land.coverAt(ex + a!, ez + b!)) || land.cleared(x + a!, z + b!) < 0);
        // Saplings of the kinds that can bear shade, and more of them where light comes in at the side.
        if (wood && d < WHOLE && chance(i, j, 11) < (edge ? 0.8 : 0.22)) {
          const [sx, sz] = [(i + chance(i, j, 12)) * APART, (j + chance(i, j, 13)) * APART];
          if (clear(sx, sz, 0)) put(pick(evergreen ? [["hemlock", 1]] : [["sugarMaple", 0.36], ["redMaple", 0.24], ["hemlock", 0.22], ["sweetBirch", 0.18]], chance(i, j, 14)), sx, sz, 0.16 + 0.3 * chance(i, j, 15), i, j, 16, true);
        }
        if (!clear(x, z, 1.5)) continue;
        // Hollows and stream banks are damp: lower than the land sixty metres round about.
        const damp = wood && land.far.height(x + 60, z) + land.far.height(x - 60, z) + land.far.height(x, z + 60) + land.far.height(x, z - 60) - 4 * land.far.height(x, z) > 5;
        const name = !wood && r < 0.25 && kind === COVER.pasture ? "redcedar" : evergreen ? pick([["hemlock", 0.6], ["whitePine", 0.4]], r) : pick(damp ? DAMP : DRY, r);
        put(name, x, z, 0.78 + 0.34 * chance(i, j, 7), i, j, 8, !wood || edge);
      }
    }
    return out;
  }
  /** Whether a road, building, river or railroad is drawn on the map here. */
  private busy(x: number, z: number): boolean {
    const n = INK;
    const [i, j] = [Math.floor((x / SQUARE.side + 0.5) * n), Math.floor((z / SQUARE.side + 0.5) * n)];
    return i >= 0 && j >= 0 && i < n && j < n && this.clear[j * n + i]! < 128;
  }

  /**
   * Makes a place ready: brings in its fine ground, draws its roads and yards, and chooses its trees. `ink` draws on the
   * fine map in metres from the place: red pavement, green earth, blue mown grass; over half opaque makes earth gravel.
   */
  prepare(site: Site, o: Ready = {}, name: string = site): Promise<Prepared> {
    let made = this.prepared.get(name);
    if (!made) this.prepared.set(name, (made = this.make(site, o)));
    return made;
  }
  private async make(site: Site, o: Ready): Promise<Prepared> {
    const fine = await this.land.approach(site);
    o.grade?.(fine);
    const at = SITES[site].at;
    const group = new THREE.Group();
    const pen = new Pen(at);
    if (o.paving) pen.paving(o.paving, this.land);
    pen.roads(this.land);
    o.ink?.(pen);
    const box = new THREE.Vector3(at[0], at[1], 1024);
    const map = pen.done();
    const turf = new Turf({ map: this.map, side: SQUARE.side, fine: map, box, ground: fine, sway: this.forest.breeze.uniforms.uSway, fields: this.fields });
    group.add(this.ground(fine, { fine: map, box, cuts: o.cuts }, 8), turf.group);
    const held: Keep[] = [(x, z) => pen.covered(x, z), ...(o.keep ? [o.keep] : [])];
    for (const one of o.also ?? []) {
      const [heights, where] = [await this.land.approach(one.site), SITES[one.site].at];
      one.grade?.(heights);
      const own = new Pen(where);
      if (one.paving) own.paving(one.paving, this.land);
      own.roads(this.land);
      one.ink?.(own);
      group.add(this.ground(heights, { fine: own.done(), box: new THREE.Vector3(where[0], where[1], 1024), raise: true }, 24));
      held.push((x, z) => own.covered(x, z), ...(one.keep ? [one.keep] : []));
    }
    const keep: Keep = (x, z) => held.some((k) => k(x, z));
    const real = o.trees ?? [];
    const near = [...real.filter((t) => Math.hypot(t.at[0] - at[0], t.at[2] - at[1]) < WHOLE), ...(await this.stand(at, 0, WHOLE, 0, keep))];
    const far = [near, real.filter((t) => Math.hypot(t.at[0] - at[0], t.at[2] - at[1]) >= WHOLE), await this.stand(at, WHOLE, 1000, 0, keep), await this.stand(at, 1000, FAR, 0.45, keep)].flat();
    return { site, laid: [site, ...(o.also ?? []).map((one) => one.site)], group, turf, near, far };
  }
  /** Stands at a place that has been prepared. */
  enter(place: Prepared) {
    if (place === this.place) return;
    if (this.place) this.group.remove(this.place.group);
    this.place = place;
    this.forest.plant(place.near);
    this.forest.picture(place.far, this.shots);
    this.group.add(place.group);
    this.middle.value.set(...SITES[place.site].at, 0, 0);
    this.holes.value.forEach((hole, i) => {
      const one = place.laid[i];
      if (one) hole.set(...SITES[one].at, 510);
      else hole.z = -1;
    });
  }
  async go(site: Site, o: Parameters<Country["prepare"]>[1] = {}) {
    const place = await this.prepare(site, o);
    this.enter(place);
    const at = SITES[site].at;
    return { height: (x: number, z: number) => this.land.height(at[0] + x, at[1] + z), trees: place.far.length };
  }
  /** Keeps to `share` of the usual detail in the woods. */
  spare(share: number) {
    this.forest.spare(share);
  }
  /** Once a frame, before drawing. `shadow` is the middle and half side of the square with true shadows, from the place. */
  update(camera: THREE.PerspectiveCamera, seconds: number, towards: THREE.Vector3, shadow: { reach: number; at: readonly [number, number, number] }) {
    this.time.value = seconds;
    this.toSun.value.copy(towards);
    if (!this.place) return;
    const at = SITES[this.place.site].at;
    this.shaded.value.set(at[0] + shadow.at[0], at[1] + shadow.at[2], shadow.reach);
    this.group.updateWorldMatrix(true, false);
    this.place.turf.update(this.group.worldToLocal(camera.getWorldPosition(new THREE.Vector3())));
    this.forest.breeze.update();
    this.forest.sort(camera, towards);
  }
}

/* ---------- Maps drawn on arrival ---------- */

const INK = 2048;
/** The whole square at four and a half metres: red woods, green crops, blue built-up, and alpha 0 where nothing may grow. */
function groundMap(land: Land): { texture: THREE.Texture; clear: Uint8Array } {
  const canvas = new OffscreenCanvas(INK, INK);
  const pen = canvas.getContext("2d", { willReadFrequently: true })!;
  const image = pen.createImageData(1024, 1024);
  for (let i = 0; i < 1024 * 1024; i++) {
    const k = land.cover[i]!;
    image.data.set([wooded(k) ? 255 : 0, k === COVER.crops ? 255 : 0, k === COVER.lawn ? 110 : k === COVER.houses ? 170 : k === COVER.streets || k === COVER.downtown ? 230 : 0, 255], i * 4);
  }
  const small = new OffscreenCanvas(1024, 1024);
  small.getContext("2d")!.putImageData(image, 0, 0);
  pen.filter = "blur(3px)";
  pen.drawImage(small, 0, 0, INK, INK);
  pen.filter = "none";
  const k = INK / SQUARE.side;
  const trace = (line: Line) => {
    pen.beginPath();
    for (let i = 0; i < line.length; i += 2) pen.lineTo((line[i]! + SQUARE.side / 2) * k, (line[i + 1]! + SQUARE.side / 2) * k);
  };
  // The company's rights-of-way are cleared of woods.
  const data = pen.getImageData(0, 0, INK, INK);
  for (let j = 0; j < INK; j++)
    for (let i = 0; i < INK; i++) {
      const o = (j * INK + i) * 4;
      if (data.data[o]! > 0) {
        const c = land.cleared((i + 0.5) / k - SQUARE.side / 2, (j + 0.5) / k - SQUARE.side / 2);
        if (c < 4) data.data[o]! *= Math.max(0, c / 4);
      }
    }
  const colours = new Uint8Array(data.data);
  // What stands in a tree's way goes in alpha, drawn on a sheet of its own so that it cannot tint the colours.
  pen.clearRect(0, 0, INK, INK);
  pen.fillStyle = pen.strokeStyle = "#000";
  for (const { width, line } of land.roads) (trace(line), (pen.lineWidth = Math.max(1.5, (width + 5) * k)), pen.stroke());
  for (const line of land.rails) (trace(line), (pen.lineWidth = 12 * k), pen.stroke());
  for (const line of [...land.water, ...land.buildings.map((b) => b.line)]) (trace(line), pen.closePath(), pen.fill(), (pen.lineWidth = 10 * k), pen.stroke());
  const stops = pen.getImageData(0, 0, INK, INK).data;
  const clear = new Uint8Array(INK * INK);
  for (let i = 0; i < INK * INK; i++) colours[i * 4 + 3] = clear[i] = 255 - stops[i * 4 + 3]!;
  const texture = handOverPicture(new THREE.DataTexture(colours, INK, INK));
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 8;
  texture.needsUpdate = true;
  return { texture, clear };
}

/** Every field, for the shader to read cell by cell. */
function fieldMap(land: Land): THREE.Texture {
  const n = FIELDS * FIELDS;
  const both = new Uint8Array(n * 2);
  for (let i = 0; i < n; i++) ((both[i * 2] = land.fields[i]!), (both[i * 2 + 1] = land.fields[n + i]!));
  const t = handOverPicture(new THREE.DataTexture(both, FIELDS, FIELDS, THREE.RGIntegerFormat, THREE.UnsignedByteType));
  t.internalFormat = "RG8UI";
  t.needsUpdate = true;
  return t;
}
/** Every road (red) and railroad (green) of the country, two and a quarter metres to a cell, for the ground beyond a place's own map. */
function wayMap(land: Land): THREE.Texture {
  const n = 4096;
  const k = n / SQUARE.side;
  const canvas = new OffscreenCanvas(n, n);
  const pen = canvas.getContext("2d", { willReadFrequently: true })!;
  pen.fillRect(0, 0, n, n);
  pen.lineCap = pen.lineJoin = "round";
  pen.globalCompositeOperation = "lighter";
  const trace = (line: Line, width: number, colour: string) => {
    pen.beginPath();
    for (let i = 0; i < line.length; i += 2) pen.lineTo((line[i]! + SQUARE.side / 2) * k, (line[i + 1]! + SQUARE.side / 2) * k);
    pen.lineWidth = width * k;
    pen.strokeStyle = colour;
    pen.stroke();
  };
  for (const { width, line } of land.roads) trace(line, Math.max(width, 2.4), "#f00");
  for (const line of land.rails) trace(line, 5.5, "#0f0");
  const { data } = pen.getImageData(0, 0, n, n);
  const two = new Uint8Array(n * n * 2);
  for (let i = 0; i < n * n; i++) ((two[i * 2] = data[i * 4]!), (two[i * 2 + 1] = data[i * 4 + 1]!));
  const t = handOverPicture(new THREE.DataTexture(two, n, n, THREE.RGFormat));
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 8;
  t.needsUpdate = true;
  return t;
}

/** Woods, crops and built-up land out to the horizon. */
function wideMap(land: Land): THREE.Texture {
  const n = 1024;
  const data = new Uint8Array(n * n * 4);
  for (let i = 0; i < n * n; i++) {
    const k = land.wide[i]!;
    data.set([wooded(k) ? 255 : 0, k === COVER.crops ? 255 : 0, k === COVER.lawn ? 90 : k === COVER.houses || k === COVER.streets || k === COVER.downtown ? 200 : 0, 255], i * 4);
  }
  const t = handOverPicture(new THREE.DataTexture(data, n, n));
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 8;
  t.needsUpdate = true;
  return t;
}

/** Draws the half-metre map of a place, in metres from its middle. */
export class Pen {
  readonly side = 2048;
  private readonly layers = [0, 1, 2, 3].map(() => new OffscreenCanvas(this.side, this.side).getContext("2d", { willReadFrequently: true })!);
  private made: Uint8Array | undefined;
  constructor(private readonly at: readonly [number, number]) {
    for (const p of this.layers) {
      p.scale(2, 2);
      p.translate(512, 512);
      p.fillStyle = p.strokeStyle = "#fff";
      p.lineCap = p.lineJoin = "round";
    }
  }
  private on(kind: "road" | "earth" | "gravel" | "mown") {
    return { road: [0], earth: [1], gravel: [1, 3], mown: [2] }[kind].map((i) => this.layers[i]!);
  }
  /** Where a road is drawn, the gravel layer holds how fresh its asphalt is instead: none of it, for old and pale. */
  private old(kind: string, draw: (p: OffscreenCanvasRenderingContext2D) => void) {
    if (kind !== "road") return;
    const p = this.layers[3]!;
    p.globalCompositeOperation = "destination-out";
    draw(p);
    p.globalCompositeOperation = "source-over";
  }
  /** Lays the survey's paving down: dark ground is asphalt, the darker the newer, except along the railroad, where it is ballast. */
  paving(picture: Uint8Array, land: Land) {
    const n = this.side;
    const rail = new OffscreenCanvas(n, n).getContext("2d", { willReadFrequently: true })!;
    rail.scale(2, 2);
    rail.translate(512, 512);
    rail.lineWidth = 22;
    for (const line of land.rails) {
      rail.beginPath();
      for (let i = 0; i < line.length; i += 2) rail.lineTo(line[i]! - this.at[0], line[i + 1]! - this.at[1]);
      rail.stroke();
    }
    const bed = rail.getImageData(0, 0, n, n).data;
    const [road, stone, tone] = [0, 1, 3].map(() => new ImageData(n, n)) as [ImageData, ImageData, ImageData];
    const ramp = (v: number, from: number, to: number) => Math.min(1, Math.max(0, (v - from) / (to - from)));
    for (let i = 0; i < n * n; i++) {
      const v = picture[i]! / 255;
      const dark = 255 * (1 - ramp(v, PAVING.edge - 0.05, PAVING.edge + 0.05));
      const k = i * 4 + 3;
      if (bed[k]! > 127) stone.data[k] = tone.data[k] = dark;
      else {
        road.data[k] = dark;
        tone.data[k] = dark && 255 * (1 - ramp(v, 0.26, 0.52));
      }
    }
    [road, stone, undefined, tone].forEach((image, i) => image && this.layers[i]!.putImageData(image, 0, 0));
  }
  /** Takes up the paving in a box, as under a bridge. */
  clear([x, z]: readonly [number, number], w: number, d: number, turn = 0) {
    const p = this.layers[0]!;
    p.save();
    p.globalCompositeOperation = "destination-out";
    p.translate(x, z);
    p.rotate(turn);
    p.fillRect(-w / 2, -d / 2, w, d);
    p.restore();
  }
  line(kind: "road" | "earth" | "gravel" | "mown", points: readonly (readonly [number, number])[], width: number, soft = 1) {
    const draw = (p: OffscreenCanvasRenderingContext2D) => {
      p.globalAlpha = soft;
      p.lineWidth = width;
      p.beginPath();
      for (const [x, z] of points) p.lineTo(x, z);
      p.stroke();
      p.globalAlpha = 1;
    };
    this.on(kind).forEach(draw);
    this.old(kind, draw);
  }
  box(kind: "road" | "earth" | "gravel" | "mown", [x, z]: readonly [number, number], w: number, d: number, turn = 0) {
    const draw = (p: OffscreenCanvasRenderingContext2D) => {
      p.save();
      p.translate(x, z);
      p.rotate(turn);
      p.fillRect(-w / 2, -d / 2, w, d);
      p.restore();
    };
    this.on(kind).forEach(draw);
    this.old(kind, draw);
  }
  /** The country's own roads and railroads near here. */
  roads(land: Land) {
    const near = (line: Line) => {
      const out: [number, number][] = [];
      let seen = false;
      for (let i = 0; i < line.length; i += 2) {
        const p: [number, number] = [line[i]! - this.at[0], line[i + 1]! - this.at[1]];
        if (Math.abs(p[0]) < 700 && Math.abs(p[1]) < 700) seen = true;
        out.push(p);
      }
      return seen ? out : [];
    };
    const here = land.roads.map(({ width, line }) => ({ width, line: near(line) }));
    for (const { width, line } of here) this.line("gravel", line, width + 1.6);
    for (const { width, line } of here) this.line("road", line, width);
    for (const line of land.rails) this.line("gravel", near(line), 5.5);
  }
  done(): THREE.Texture {
    const n = this.side;
    const read = this.layers.map((p) => p.getImageData(0, 0, n, n).data);
    const data = new Uint8Array(n * n * 4);
    this.made = new Uint8Array(n * n);
    for (let i = 0; i < n * n; i++) {
      for (let c = 0; c < 4; c++) data[i * 4 + c] = read[c]![i * 4 + 3]!;
      this.made[i] = Math.max(data[i * 4]!, data[i * 4 + 1]!);
    }
    const t = handOverPicture(new THREE.DataTexture(data, n, n));
    t.magFilter = THREE.LinearFilter;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.generateMipmaps = true;
    t.anisotropy = 8;
    t.needsUpdate = true;
    return t;
  }
  /** Whether pavement, gravel or turned earth was drawn at a place in the country. */
  covered(x: number, z: number): boolean {
    const [i, j] = [Math.floor((x - this.at[0] + 512) * 2), Math.floor((z - this.at[1] + 512) * 2)];
    if (!this.made || i < 0 || j < 0 || i >= this.side || j >= this.side) return false;
    return this.made[j * this.side + i]! > 40;
  }
}

/** Loads the picture of a town's paving (src/land/town.ts) for {@link Ready.paving}. */
export async function paving(url = "/media/land/paving.webp"): Promise<Uint8Array> {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`paving: ${r.status}`);
  const image = await createImageBitmap(await r.blob(), { colorSpaceConversion: "none" });
  const pen = new OffscreenCanvas(image.width, image.height).getContext("2d", { willReadFrequently: true })!;
  pen.drawImage(image, 0, 0);
  const { data } = pen.getImageData(0, 0, image.width, image.height);
  return Uint8Array.from({ length: data.length / 4 }, (_, i) => data[i * 4]!);
}

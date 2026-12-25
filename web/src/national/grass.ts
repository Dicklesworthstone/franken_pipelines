/**
 * Grass round the dig, tuft by tuft, where the photograph shows it and in the photograph's own colours.
 *
 * Living plants are green. Dried ones are not, but like all plants they give back little blue, and that tells them from the
 * bare ground of a desert, which is paler and greyer, and from roads. Red clay gives back little blue either, and is redder.
 */
import * as THREE from "three";
import { beyond, type Heap } from "./earthwork";
import type { Cut, Ground } from "./ground";

const step = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** From where to where each measure of a colour goes from none to all: how green it is, how little blue it has, how red. */
export const GRASS = { green: [0.03, 0.13], straw: [0.1, 0.19], red: [0.2, 0.35] } as const;
/** How much of the ground of this colour is under grass, 0 to 1. Colours are 0 to 255, with the haze taken out. */
export function cover(r: number, g: number, b: number): number {
  const over = Math.max(30, g), green = (g - (r + b) / 2) / over, straw = (Math.min(r, g) - b) / over, red = (r - g) / over;
  return Math.max(step(...GRASS.green, green), 0.85 * step(...GRASS.straw, straw) * (1 - step(...GRASS.red, red)));
}

const chance = (i: number, k: number) => {
  const s = Math.sin(i * 12.9898 + k * 78.233) * 43758.5453;
  return s - Math.floor(s);
};
/** Grass grows in patches a few paces wide. */
const patch = (x: number, z: number) => 0.5 + 0.5 * Math.sin(1.3 * x + 2.1 * Math.sin(0.7 * z)) * Math.sin(1.1 * z + 1.7 * Math.sin(0.9 * x));

export interface Tuft {
  at: [number, number, number];
  tall: number;
  wide: number;
  turn: number;
  /** Red, green and blue of the photograph there, 0 to 255. */
  colour: [number, number, number];
  light: number;
}
/** Metres from the dig to where the ground's own grain is enough. */
const REACH = 34;
/** Up to `most` tufts, thickest by the dig, with none in it, on the soil thrown out of it or in water. */
export function tufts(land: Pick<Ground, "colour" | "height" | "water">, cut: Cut, spoil: Pick<Heap, "over">, most: number): Tuft[] {
  const out: Tuft[] = [], [c, s] = [Math.cos(cut.turn), Math.sin(cut.turn)];
  for (let i = 0; i < most * 3 && out.length < most; i++) {
    const far = REACH * chance(i, 1) ** 1.2, t = chance(i, 2) * 2 * Math.PI, x = Math.cos(t) * far, z = Math.sin(t) * far;
    const along = x * c + z * s, over = z * c - x * s;
    if (beyond(cut, along, over) < 0.45 || spoil.over(along, over) > 0 || land.water(x, z)) continue;
    // A pixel is two paces wide. Read a little to one side or the other, its edges don't show.
    const colour = land.colour(x + 2 * (chance(i, 3) - 0.5), z + 2 * (chance(i, 4) - 0.5)), share = cover(...colour);
    if (chance(i, 5) > share * (0.55 + 0.45 * patch(x, z))) continue;
    out.push({
      at: [x, land.height(x, z) - 0.015, z],
      tall: (0.12 + 0.28 * chance(i, 6) ** 2) * (0.6 + 0.4 * share),
      // Further off there are fewer, each a little broader, so that the grass doesn't end at a line.
      wide: (0.75 + 0.5 * chance(i, 7)) * (1 + far / 40),
      turn: chance(i, 8) * 2 * Math.PI,
      colour,
      light: 0.85 + 0.45 * chance(i, 9),
    });
  }
  return out;
}

/** One tuft, a metre tall: blades that taper, lean out and curve over, dark at the foot where they shade each other. */
function tuft(blades: number): THREE.BufferGeometry {
  const at: number[] = [], shade: number[] = [], index: number[] = [];
  for (let b = 0; b < blades; b++) {
    const a = b * 2.399963, d = 0.075 * Math.sqrt((b + 0.5) / blades), way = a + (chance(b, 11) - 0.5) * 1.8;
    const tall = 0.5 + 0.5 * chance(b, 12), lean = 0.03 + 0.09 * chance(b, 13), wide = 0.0045 + 0.003 * chance(b, 14), first = at.length / 3;
    for (const [t, w] of [[0, 1], [0.55, 0.75], [1, 0]] as const)
      for (const side of w ? [-w, w] : [0]) {
        at.push(Math.cos(a) * d + Math.cos(way) * lean * t * t - Math.sin(way) * side * wide, t * tall * (1 - 0.12 * t), Math.sin(a) * d + Math.sin(way) * lean * t * t + Math.cos(way) * side * wide);
        const light = 0.35 + 0.75 * t;
        shade.push(light, light, light);
      }
    index.push(first, first + 1, first + 2, first + 2, first + 1, first + 3, first + 2, first + 3, first + 4);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(at, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(at.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
  g.setAttribute("color", new THREE.Float32BufferAttribute(shade, 3));
  g.setIndex(index);
  return g;
}

export function grass(land: Pick<Ground, "colour" | "height" | "water">, cut: Cut, spoil: Pick<Heap, "over">, light: boolean): THREE.InstancedMesh {
  const all = tufts(land, cut, spoil, light ? 6000 : 16000);
  const m = new THREE.MeshStandardMaterial({ roughness: 0.95, side: THREE.DoubleSide, vertexColors: true, envMapIntensity: 0.55 });
  // Both sides of a blade are lit as the ground it stands on is, and not one side as if from below.
  m.onBeforeCompile = (s) => {
    s.fragmentShader = s.fragmentShader.replace("#include <normal_fragment_begin>", "#include <normal_fragment_begin>\nnormal = normalize(vNormal);\nnonPerturbedNormal = normal;");
  };
  const mesh = new THREE.InstancedMesh(tuft(9), m, all.length), put = new THREE.Matrix4(), q = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0), colour = new THREE.Color();
  all.forEach((t, i) => {
    mesh.setMatrixAt(i, put.compose(new THREE.Vector3(...t.at), q.setFromAxisAngle(up, t.turn), new THREE.Vector3(t.wide, t.tall, t.wide)));
    mesh.setColorAt(i, colour.setRGB(t.colour[0] / 255, t.colour[1] / 255, t.colour[2] / 255, THREE.SRGBColorSpace).multiplyScalar(t.light));
  });
  mesh.receiveShadow = true;
  mesh.frustumCulled = false;
  return mesh;
}

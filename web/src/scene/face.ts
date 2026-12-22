/**
 * Faces for the people in the model company. Every measure a face is built to comes from NIOSH's survey of 3,997 workers
 * who wear respirators (Anthrotech, 2004, all subjects), and faces differ by that survey's own spread. The features stand
 * on the skull that people.ts makes: heights are taken from the eye line, metres throughout.
 */
import * as THREE from "three";

/** Means and standard deviations in millimetres. */
const SURVEY = {
  pupils: [63.6, 3.8],
  lips: [49.9, 4.4],
  length: [119.3, 8.1],
  root: [16.5, 2.2],
  nose: [35.4, 4.4],
  out: [20.6, 2.8],
  bridge: [50.6, 4.4],
} as const;

export interface Face {
  /** Half the distance between the pupils; half the mouth; half the nose at its wings and at its root; how far its tip stands out. */
  pupil: number;
  mouth: number;
  wing: number;
  root: number;
  out: number;
  /** Heights above the eye line: the nose's root, the point under it, the line between the lips, the chin. */
  sellion: number;
  under: number;
  stomion: number;
  chin: number;
  /** How heavy the brow and jaw are, how full the lips, and how much of a shaved beard shows: 0 to 1. */
  brow: number;
  full: number;
  beard: number;
  /** The colour of the eyes. */
  iris: THREE.Color;
}

const IRIS = ["#3b2416", "#4a2e1a", "#5b3d22", "#6b5a34", "#5f7480", "#6d8794"] as const;
const bell = (v: number, wide: number) => Math.exp(-((v / wide) ** 2));
const ramp = (from: number, to: number, v: number) => {
  const t = Math.min(1, Math.max(0, (v - from) / (to - from)));
  return t * t * (3 - 2 * t);
};
const near = (a: number, b: number, soft: number) => {
  const h = Math.min(1, Math.max(0, 0.5 + (0.5 * (a - b)) / soft));
  return b + (a - b) * h + soft * h * (1 - h);
};

/** A face for a body of size `s` (1 is the middle of all adults), its chin at `chin`; `r` gives random numbers from 0 to 1. */
export function faceOf(r: () => number, s: number, fem: number, chin: number): Face {
  // Sums of three even draws fall off much as people do, and never past two and a half spreads.
  const draw = ([mean, spread]: readonly [number, number]) => (mean + spread * 0.8 * (r() + r() + r() - 1.5) * 2) * 0.001 * s;
  // The skull's own length is fixed, so a long face shows only a third of its extra length.
  const sellion = chin + draw(SURVEY.length) * 0.35 + SURVEY.length[0] * 0.00065 * s;
  const under = sellion - draw(SURVEY.bridge);
  return {
    pupil: draw(SURVEY.pupils) / 2,
    mouth: draw(SURVEY.lips) / 2,
    wing: draw(SURVEY.nose) / 2,
    root: draw(SURVEY.root) / 2,
    out: draw(SURVEY.out),
    sellion,
    under,
    stomion: under + (chin - under) * (0.31 + 0.03 * r()),
    chin,
    brow: (1 - 0.65 * fem) * (0.7 + 0.6 * r()),
    full: 0.35 * fem + 0.65 * r(),
    beard: fem > 0.6 ? 0 : r() < 0.7 ? 0.35 + 0.65 * r() : 0,
    iris: new THREE.Color(IRIS[Math.floor(r() * IRIS.length)]!),
  };
}

/** The opening between the lids: how far a point is inside it, below nought outside. `x` runs outward from the pupil. */
function open(x: number, y: number, s: number): number {
  const across = 1 - (x / (0.0152 * s)) ** 2;
  const mid = 0.04 * x;
  return Math.min(mid + 0.0043 * s * across - y, y - mid + 0.0045 * s * across);
}
const EYE = 0.012;

/**
 * How far forward the skin lies at `x` from the middle and `y` above the eye line, where the bare skull, which is an egg
 * and has no jaw, lies at `z0`.
 */
export function relief(f: Face, x: number, y: number, z0: number, s: number): number {
  const a = Math.abs(x);
  const mm = 0.001 * s;
  // The lower face comes down almost upright to the chin, and falls away to each side along the arch of the teeth.
  const deep = Math.min(1, Math.max(0, (f.under + 4 * mm - y) / (f.under + 4 * mm - f.chin)));
  const upright = (83 - 5 * deep - 3 * bell(deep - 0.55, 0.12) - 850 * Math.max(0, deep - 0.86) ** 2) * mm;
  const jaw = upright - (0.0125 + 0.006 * deep) * (a / mm) ** 2 * mm;
  const drop = ramp(f.under + 14 * mm, f.under - 6 * mm, y) * ramp(1 * mm, 24 * mm, z0);
  const base = z0 + (near(z0, jaw, 7 * mm) - z0) * drop;
  // The nose: a ridge from its root to its tip, rounded under, with a wing each side.
  const tip = f.under + 8.5 * mm;
  let nose = 0;
  if (y < f.sellion + 6 * mm && y > f.under - 5 * mm) {
    const down = Math.min(1, Math.max(0, (f.sellion - y) / (f.sellion - tip)));
    const under = Math.min(1, Math.max(0, (tip - y) / (tip - f.under + 2 * mm)));
    const height = f.out * (0.1 + 0.9 * down ** 1.2) * Math.sqrt(1 - under * under) * ramp(f.sellion + 6 * mm, f.sellion - 4 * mm, y);
    const half = f.root * 0.82 + (f.wing * 0.62 - f.root * 0.82) * down ** 1.5;
    const ridge = height * Math.exp(-((a / half) ** 2.3));
    const wing = f.out * 0.56 * bell(a - (f.wing - 4.6 * mm), 5 * mm) * bell(y - (f.under + 6 * mm), 6.4 * mm);
    nose = near(ridge, wing, 2.4 * mm) - 0.6 * mm;
    nose -= 5 * mm * bell(a - 6 * mm, 3 * mm) * bell(y - (f.under + 1.8 * mm), 2.6 * mm);
    nose = Math.max(0, nose);
  }
  // The brow, and the sockets under it.
  let z = base + 3.4 * mm * f.brow * bell(y - (f.sellion + 12 * mm), 7 * mm) * (0.55 + 0.45 * ramp(4 * mm, 16 * mm, a)) * ramp(54 * mm, 40 * mm, a);
  z -= 8.2 * mm * bell(a - f.pupil * 0.98, 16.5 * mm) * bell(y - 1 * mm, 11 * mm);
  z -= 1.1 * mm * bell(a - f.pupil * 0.8, 11 * mm) * bell(y + 15 * mm, 4.5 * mm);
  // Cheeks, and the fold from the nose's wing round the mouth.
  z += 2.2 * mm * bell(a - 42 * mm, 17 * mm) * bell(y + 28 * mm, 15 * mm);
  const [x0, y0, x1, y1] = [f.wing + 1.5 * mm, f.under + 8 * mm, f.mouth + 7 * mm, f.stomion - 3 * mm];
  const t = Math.min(1, Math.max(0, ((a - x0) * (x1 - x0) + (y - y0) * (y1 - y0)) / ((x1 - x0) ** 2 + (y1 - y0) ** 2)));
  z -= 1.5 * mm * bell(Math.hypot(a - x0 - t * (x1 - x0), y - y0 - t * (y1 - y0)), 3.2 * mm) * (1 - 0.5 * t);
  // The mouth stands on the curve of the teeth.
  const lip = ramp(f.mouth * 1.05, f.mouth * 0.55, a);
  z += (2.2 + 1.8 * f.full) * mm * lip * bell(y - (f.stomion + 4 * mm), 4.4 * mm);
  z += (2.4 + 2 * f.full) * mm * lip * bell(y - (f.stomion - 5 * mm), 5 * mm);
  z -= 2.6 * mm * ramp(f.mouth * 1.12, f.mouth * 0.9, a) * bell(y - f.stomion - 0.8 * mm * bell(a, 6 * mm), 1.5 * mm);
  z -= 1.2 * mm * bell(a - f.mouth * 1.02, 3.4 * mm) * bell(y - f.stomion, 3.4 * mm);
  z += (0.7 * bell(a - 4.2 * mm, 1.9 * mm) - 0.8 * bell(a, 2.6 * mm)) * mm * ramp(f.under - 1 * mm, f.under - 5 * mm, y) * ramp(f.stomion + 5 * mm, f.stomion + 9 * mm, y);
  // The crease under the lower lip, and the chin.
  z -= 2 * mm * bell(a, 15 * mm) * bell(y - (f.stomion - 15 * mm), 5 * mm);
  z += 3.4 * mm * bell(a, 13 * mm) * bell(y - (f.chin + 15 * mm), 9 * mm);
  return z + nose;
}

/** The skin's surface over an eye: the lids lie on the ball, and between them the skin draws back behind it. */
export function lidded(f: Face, x: number, y: number, z: number, ball: number, s: number): number {
  const mm = 0.001 * s;
  const [dx, off] = [Math.abs(x) - f.pupil, Math.hypot(Math.abs(x) - f.pupil, y)];
  if (off > EYE * s * 1.25) return z;
  const inside = open(dx, y, s);
  const cap = ball + Math.sqrt(Math.max(0, (EYE * s) ** 2 - off * off));
  const lid = cap + 1.15 * mm - 0.7 * mm * bell(y - 8.6 * mm - 0.04 * dx, 1.1 * mm);
  const over = near(z, lid, 3 * mm);
  return inside > -1.2 * mm ? Math.min(over, cap + 1.15 * mm - 1.5 * (inside + 1.2 * mm)) : over;
}

/** The skin's colour, as a share of its own tone. */
export function flush(f: Face, x: number, y: number, s: number, front: boolean, out: THREE.Color): THREE.Color {
  out.setRGB(1, 1, 1);
  if (!front) return out;
  const a = Math.abs(x);
  const mm = 0.001 * s;
  const over = (r: number, g: number, b: number, k: number) => void out.setRGB(out.r * (1 + (r - 1) * k), out.g * (1 + (g - 1) * k), out.b * (1 + (b - 1) * k));
  over(1, 0.86, 0.84, 0.8 * bell(a, 15 * mm) * bell(y - (f.under + 11 * mm), 13 * mm));
  over(1, 0.9, 0.88, 0.8 * bell(a - 40 * mm, 17 * mm) * bell(y + 30 * mm, 16 * mm));
  over(0.86, 0.8, 0.82, 0.8 * bell(a - f.pupil, 17 * mm) * bell(y, 10 * mm));
  // Shaved beard: over the lip, round the mouth and down the jaw.
  const jaw = ramp(f.under + 2 * mm, f.under - 8 * mm, y - 0.32 * Math.max(0, a - 22 * mm)) * (1 - 0.6 * bell(Math.hypot(a, y - (f.stomion - 14 * mm)), 5 * mm));
  over(0.76, 0.78, 0.84, 0.6 * f.beard * jaw);
  // Lips, with the bow of the upper one.
  const along = Math.max(0, 1 - (a / f.mouth) ** 2);
  const top = f.stomion + (6.2 + 2.2 * f.full + 1.6 * bell(a - 5 * mm, 3 * mm)) * mm * along ** 0.8;
  const low = f.stomion - (7.6 + 2.6 * f.full) * mm * along ** 0.65;
  const red = a < f.mouth ? ramp(top + 0.7 * mm, top - 0.7 * mm, y) * ramp(low - 0.7 * mm, low + 0.7 * mm, y) : 0;
  over(0.84, 0.6, 0.6, red);
  over(0.42, 0.3, 0.3, a < f.mouth ? bell(y - f.stomion, 0.9 * mm) : 0);
  // Nostrils, and the lashes along the upper lid.
  over(0.2, 0.13, 0.12, bell(a - 6 * mm, 2.9 * mm) * bell(y - (f.under + 1.8 * mm), 2.2 * mm));
  const inside = open(a - f.pupil, y, s);
  if (Math.abs(a - f.pupil) < 15.5 * mm) over(0.16, 0.12, 0.11, y > 0.04 * (a - f.pupil) ? bell(inside + 0.4 * mm, 0.9 * mm) : 0.35 * bell(inside + 0.3 * mm, 0.8 * mm));
  return out;
}

/** Rows and columns of the head's surface, as angles from its middle: close together over the features, wide apart behind. */
export function lines(eye: number, fine: boolean): { lats: number[]; lons: number[] } {
  const D = Math.PI / 180;
  const steps = (stops: [number, number][], end: number) => {
    const out: number[] = [];
    stops.forEach(([from, step], i) => {
      const to = stops[i + 1]?.[0] ?? end;
      const n = Math.max(1, Math.round((to - from) / (step * (fine ? 1 : 1.9))));
      for (let k = 0; k < n; k++) out.push(from + ((to - from) * k) / n);
    });
    return out;
  };
  const e = eye / D;
  const lats = [...steps([[-90, 7], [-64, 1.5], [e - 8, 0.62], [e + 6.5, 1.8], [e + 24, 7]], 90), 90].map((v) => v * D);
  const half = steps([[0, 1.05], [12, 0.8], [29, 2], [44, 5], [70, 9]], 180);
  const lons = [...half, 180, ...half.slice(1).reverse().map((v) => 360 - v)].map((v) => v * D);
  return { lats, lons };
}

/** An eyeball looking straight ahead: rings about its axis, each with its colour and how far round it lies. */
export function ball(f: Face, s: number): { rings: THREE.Vector3[][]; colours: THREE.Color[] } {
  const R = EYE * s;
  const [white, dark, edge] = [new THREE.Color("#c4bcb2"), new THREE.Color("#050404"), f.iris.clone().multiplyScalar(0.35)];
  const at: [number, THREE.Color][] = [
    [0, dark], [0.165, dark], [0.175, f.iris.clone().multiplyScalar(0.7)], [0.34, f.iris], [0.46, edge], [0.5, edge], [0.53, white],
    [0.75, white], [1.05, white], [1.5, new THREE.Color("#c9a79c")],
  ];
  const n = 28;
  return {
    // The cornea bulges a little out of the ball.
    rings: at.map(([a]) => Array.from({ length: n }, (_, j) => {
      const [t, r] = [(j / n) * 2 * Math.PI, R + 0.0009 * s * (1 - ramp(0.3, 0.62, a))];
      return new THREE.Vector3(Math.sin(a) * Math.cos(t) * r, Math.sin(a) * Math.sin(t) * r, Math.cos(a) * r);
    })),
    colours: at.map(([, c]) => c),
  };
}

/** Eyebrow hairs: where each starts and ends on the face, in from the middle and up from the eye line. */
export function brows(f: Face, r: () => number, s: number): [number, number, number, number][] {
  const mm = 0.001 * s;
  const out: [number, number, number, number][] = [];
  for (let i = 0; i < 150; i++) {
    const t = r();
    const x = (10 + 40 * t) * mm;
    const arch = f.sellion + (11 + 5.5 * Math.sin(Math.PI * Math.min(1, t * 0.86 + 0.06)) - 4 * t * t) * mm;
    const wide = (3.6 - 2.6 * t) * mm * (0.7 + 0.3 * f.brow);
    const y = arch + (r() - 0.5) * 2 * wide;
    const long = (6 + 3 * r()) * mm;
    const lean = 1.15 * (1 - t) ** 2.2 - 0.18 - 0.35 * t + (r() - 0.5) * 0.35;
    out.push([x, y, x + Math.cos(lean) * long, y + Math.sin(lean) * long]);
  }
  return out;
}

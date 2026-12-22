/**
 * The trees of the ridges north of Jersey Shore, Pennsylvania, each with its own measured habit.
 *
 * Height and trunk: USDA Forest Service Silvics of North America (a typical mature tree in a closed stand, and one grown
 * in the open). Crown widths: Bechtold 2003 for stands, Krajicek 1961 for open ground. Leaves, bark and October colour:
 * NC State Extension's plant pages. Leaf area: Coweeta and Appalachian stands, 4 to 6 m2 of leaf over each m2 of ground.
 * Nobody publishes branch angles or crown bases for all nine, so those are estimates from the described habit.
 */
export type Point = [number, number];

export type Name = "redOak" | "sugarMaple" | "redMaple" | "blackCherry" | "sweetBirch" | "tulipTree" | "hemlock" | "whitePine" | "redcedar";

export interface Stand {
  height: number;
  /** Trunk's diameter at breast height. */
  trunk: number;
  crown: number;
  /** Height of the lowest live limb. */
  base: number;
}
export interface Species {
  name: string;
  latin: string;
  wood: Stand;
  open: Stand;
  /** Where up the crown it is widest, and how full it is below and above that (1 is a cone, 2 an ellipse). */
  shape: [widest: number, below: number, above: number];
  /** How the limbs leave the stem. */
  limbs: {
    set: "alternate" | "opposite" | "whorl" | "spiral";
    /** Degrees from upright at the bottom, middle and top of the crown. */
    angle: [number, number, number];
    /** For the hardwoods, how many; for the conifers, metres of stem between them (or between whorls). */
    count: number;
    /** How far up the crown one stem can still be followed. */
    lead: number;
    /** Limbs that bow down at the tip (below 0) or sweep up (over 0). */
    sweep: number;
  };
  /** Foliage gathers in this many masses with sky between them, each this share of the crown's width. */
  masses: [count: number, size: number];
  /** Leaf area over ground area. */
  cover: number;
  leaf: Leaf;
  bark: { young: string; old: string; kind: number };
  summer: string;
  /** What the leaves turn, from the first to the last. Evergreens keep their green. */
  autumn: [string, string, string];
  /** How much earlier (over 0) or later than the rest of the hills it turns, as a share of the season. */
  early: number;
  /** Which of the solver's three sizes of tree it sways with. */
  sway: 0 | 1 | 2;
}
export interface Leaf {
  /** Length of the blade in metres, and its outline with the stalk's end at the origin and the tip at y = 1. */
  long: number;
  outline: Point[];
  stalk: number;
  /** Leaves on a spray, the spray's length, and how they sit on the twig. */
  spray: { leaves: number; long: number; wide: number; set: "alternate" | "opposite" | "tufted" | "flat" | "scale" };
  veins: "feather" | "palm" | "none";
}

const mirror = (right: Point[]): Point[] => [...right, ...right.slice(1, -1).reverse().map(([x, y]): Point => [-x, y])];
/** A blade with a smooth edge whose half-width is a function of the way along it, with fine teeth if asked. */
const blade = (half: (t: number) => number, teeth = 0): Point[] => {
  const n = teeth ? teeth * 2 : 18;
  return mirror(Array.from({ length: n + 1 }, (_, i): Point => [half(i / n) * (teeth && i % 2 && i < n ? 0.9 : 1), i / n]));
};

/** Seven to eleven lobes, each ending in bristles, cut about halfway to the midrib. */
const redOak = mirror([
  [0, 0], [0.03, 0.07], [0.09, 0.1], [0.2, 0.13], [0.17, 0.17], [0.23, 0.2], [0.12, 0.24], [0.1, 0.29], [0.2, 0.32],
  [0.34, 0.35], [0.29, 0.39], [0.36, 0.44], [0.24, 0.45], [0.13, 0.49], [0.12, 0.54], [0.22, 0.58], [0.36, 0.63],
  [0.29, 0.66], [0.33, 0.72], [0.2, 0.7], [0.11, 0.73], [0.1, 0.77], [0.17, 0.81], [0.24, 0.87], [0.15, 0.87],
  [0.13, 0.92], [0.06, 0.9], [0.03, 0.95], [0, 1],
]);
/** Five lobes with a few long points and rounded bays between them. */
const sugarMaple = mirror([
  [0, 0.06], [0.1, 0.0], [0.22, 0.03], [0.4, 0.02], [0.34, 0.1], [0.42, 0.16], [0.3, 0.2], [0.25, 0.26], [0.36, 0.33],
  [0.47, 0.37], [0.6, 0.5], [0.46, 0.5], [0.44, 0.6], [0.32, 0.55], [0.19, 0.51], [0.15, 0.56], [0.19, 0.67], [0.28, 0.75],
  [0.16, 0.76], [0.11, 0.86], [0.05, 0.9], [0, 1],
]);
/** Three main lobes, sharp notches and a saw-toothed edge. */
const redMaple = mirror([
  [0, 0.03], [0.12, 0], [0.24, 0.05], [0.33, 0.1], [0.28, 0.15], [0.35, 0.2], [0.3, 0.27], [0.4, 0.34], [0.47, 0.47],
  [0.55, 0.59], [0.44, 0.57], [0.4, 0.62], [0.32, 0.57], [0.25, 0.59], [0.15, 0.55], [0.21, 0.63], [0.2, 0.69],
  [0.25, 0.74], [0.17, 0.77], [0.18, 0.83], [0.1, 0.84], [0.07, 0.91], [0, 1],
]);
/** Four lobes and a tip that looks cut off. */
const tulip = mirror([[0, 0.04], [0.2, 0.0], [0.38, 0.1], [0.53, 0.34], [0.36, 0.44], [0.28, 0.56], [0.36, 0.76], [0.4, 1.0], [0.16, 0.93], [0, 0.86]]);
const cherry = blade((t) => 0.19 * Math.sin(Math.PI * t ** 0.86) ** 0.85 * (1 - 0.35 * t ** 6), 16);
const birch = blade((t) => 0.29 * Math.sin(Math.PI * t ** 0.72) ** 0.8 * (1 - 0.3 * t ** 4), 14);
const needle = (wide: number): Point[] => [[-wide, 0], [wide, 0], [wide * 0.8, 0.85], [0, 1], [-wide * 0.8, 0.85]];

export const SPECIES: Record<Name, Species> = {
  redOak: {
    name: "Northern red oak",
    latin: "Quercus rubra",
    wood: { height: 25, trunk: 0.5, crown: 10.3, base: 12 },
    open: { height: 18, trunk: 0.5, crown: 11.9, base: 3 },
    shape: [0.42, 2, 2.3],
    limbs: { set: "alternate", angle: [82, 60, 36], count: 10, lead: 0.55, sweep: 0.25 },
    masses: [26, 0.3],
    cover: 4.5,
    leaf: { long: 0.2, outline: redOak, stalk: 0.04, spray: { leaves: 15, long: 0.62, wide: 0.62, set: "alternate" }, veins: "feather" },
    bark: { young: "#7d7a72", old: "#5e5a54", kind: 0 },
    summer: "#435a30",
    autumn: ["#746833", "#86532e", "#6e3b29"],
    early: -0.2,
    sway: 1,
  },
  sugarMaple: {
    name: "Sugar maple",
    latin: "Acer saccharum",
    wood: { height: 25, trunk: 0.45, crown: 8.7, base: 11 },
    open: { height: 18, trunk: 0.45, crown: 10.8, base: 2.5 },
    shape: [0.45, 2.2, 2],
    limbs: { set: "opposite", angle: [70, 48, 30], count: 14, lead: 0.5, sweep: 0.35 },
    masses: [38, 0.24],
    cover: 6,
    leaf: { long: 0.115, outline: sugarMaple, stalk: 0.07, spray: { leaves: 26, long: 0.6, wide: 0.6, set: "opposite" }, veins: "palm" },
    bark: { young: "#8c857a", old: "#6b6258", kind: 1 },
    summer: "#3c5a30",
    autumn: ["#b3964a", "#b67d3f", "#a05f3a"],
    early: 0.08,
    sway: 1,
  },
  redMaple: {
    name: "Red maple",
    latin: "Acer rubrum",
    wood: { height: 22, trunk: 0.4, crown: 8.1, base: 10 },
    open: { height: 15, trunk: 0.4, crown: 9.7, base: 2.5 },
    shape: [0.4, 2, 1.9],
    limbs: { set: "opposite", angle: [58, 42, 26], count: 12, lead: 0.45, sweep: 0.4 },
    masses: [30, 0.25],
    cover: 5,
    leaf: { long: 0.1, outline: redMaple, stalk: 0.075, spray: { leaves: 28, long: 0.58, wide: 0.58, set: "opposite" }, veins: "palm" },
    bark: { young: "#9a978f", old: "#5a564f", kind: 1 },
    summer: "#4c6636",
    autumn: ["#a5703f", "#96533a", "#7d4133"],
    early: 0.2,
    sway: 1,
  },
  blackCherry: {
    name: "Black cherry",
    latin: "Prunus serotina",
    wood: { height: 25, trunk: 0.45, crown: 8, base: 14 },
    open: { height: 17, trunk: 0.45, crown: 10.8, base: 3 },
    shape: [0.5, 1.7, 1.8],
    limbs: { set: "alternate", angle: [72, 52, 32], count: 9, lead: 0.62, sweep: 0.1 },
    masses: [22, 0.26],
    cover: 3.5,
    leaf: { long: 0.115, outline: cherry, stalk: 0.02, spray: { leaves: 44, long: 0.62, wide: 0.5, set: "alternate" }, veins: "feather" },
    bark: { young: "#5a3328", old: "#3b332f", kind: 2 },
    summer: "#3a5a28",
    autumn: ["#8f893e", "#a8843b", "#985f35"],
    early: 0.1,
    sway: 1,
  },
  sweetBirch: {
    name: "Sweet birch",
    latin: "Betula lenta",
    wood: { height: 19, trunk: 0.35, crown: 8.2, base: 9 },
    open: { height: 14, trunk: 0.35, crown: 8.6, base: 2 },
    shape: [0.36, 2, 1.6],
    limbs: { set: "alternate", angle: [76, 58, 34], count: 13, lead: 0.75, sweep: -0.15 },
    masses: [30, 0.24],
    cover: 4.5,
    leaf: { long: 0.1, outline: birch, stalk: 0.015, spray: { leaves: 46, long: 0.6, wide: 0.5, set: "alternate" }, veins: "feather" },
    bark: { young: "#4b3a33", old: "#4f4640", kind: 3 },
    summer: "#526e35",
    autumn: ["#b0a146", "#bb9d3d", "#ac8738"],
    early: 0.2,
    sway: 0,
  },
  tulipTree: {
    name: "Tulip tree",
    latin: "Liriodendron tulipifera",
    wood: { height: 32, trunk: 0.55, crown: 9.9, base: 18 },
    open: { height: 24, trunk: 0.55, crown: 13, base: 4 },
    shape: [0.34, 1.9, 1.5],
    limbs: { set: "alternate", angle: [80, 60, 40], count: 15, lead: 0.92, sweep: 0.3 },
    masses: [28, 0.26],
    cover: 5,
    leaf: { long: 0.135, outline: tulip, stalk: 0.09, spray: { leaves: 17, long: 0.6, wide: 0.6, set: "alternate" }, veins: "feather" },
    bark: { young: "#8a9180", old: "#77705f", kind: 4 },
    summer: "#5a7636",
    autumn: ["#ada348", "#b89c3f", "#a3823b"],
    early: 0.14,
    sway: 2,
  },
  hemlock: {
    name: "Eastern hemlock",
    latin: "Tsuga canadensis",
    wood: { height: 22, trunk: 0.45, crown: 7.9, base: 7 },
    open: { height: 16, trunk: 0.45, crown: 10.8, base: 0.5 },
    shape: [0.05, 1.4, 1.12],
    limbs: { set: "spiral", angle: [104, 90, 64], count: 0.2, lead: 1, sweep: -0.5 },
    masses: [0, 0],
    cover: 7,
    leaf: { long: 0.013, outline: needle(0.075), stalk: 0.001, spray: { leaves: 4000, long: 0.55, wide: 0.42, set: "flat" }, veins: "none" },
    bark: { young: "#6e5f52", old: "#5c473c", kind: 5 },
    summer: "#2a4a2c",
    autumn: ["#2a4a2c", "#24432b", "#345234"],
    early: 0,
    sway: 1,
  },
  whitePine: {
    name: "Eastern white pine",
    latin: "Pinus strobus",
    wood: { height: 32, trunk: 0.6, crown: 9.1, base: 16 },
    open: { height: 22, trunk: 0.6, crown: 11, base: 2 },
    shape: [0.38, 1.3, 2.2],
    limbs: { set: "whorl", angle: [95, 82, 52], count: 0.78, lead: 1, sweep: 0.35 },
    masses: [0, 0],
    cover: 4.5,
    leaf: { long: 0.1, outline: needle(0.0055), stalk: 0.001, spray: { leaves: 900, long: 0.5, wide: 0.36, set: "tufted" }, veins: "none" },
    bark: { young: "#6f7462", old: "#52443c", kind: 6 },
    summer: "#4a6b50",
    autumn: ["#4a6b50", "#3f6350", "#6b7a4b"],
    early: 0,
    sway: 2,
  },
  redcedar: {
    name: "Eastern redcedar",
    latin: "Juniperus virginiana",
    wood: { height: 12, trunk: 0.3, crown: 5.4, base: 2 },
    open: { height: 10, trunk: 0.25, crown: 4.4, base: 0.3 },
    shape: [0.2, 1.7, 1.35],
    limbs: { set: "spiral", angle: [60, 40, 24], count: 0.11, lead: 1, sweep: 0.3 },
    masses: [0, 0],
    cover: 4,
    leaf: { long: 0.004, outline: needle(0.2), stalk: 0, spray: { leaves: 8000, long: 0.4, wide: 0.28, set: "scale" }, veins: "none" },
    bark: { young: "#7a5f50", old: "#7a5f50", kind: 7 },
    summer: "#4a5f45",
    autumn: ["#4a5f45", "#55623f", "#5d6340"],
    early: 0,
    sway: 0,
  },
};
export const NAMES = Object.keys(SPECIES) as Name[];

/** Half the crown's width at a height, as a share of its greatest, from 0 at the lowest limb to 1 at the top. */
export function envelope({ shape: [widest, below, above] }: Species, t: number): number {
  if (t <= 0 || t >= 1) return 0;
  return t < widest ? Math.max(0, 1 - ((widest - t) / widest) ** below * 0.75) ** (1 / Math.max(1, below * 0.6)) : Math.max(0, 1 - ((t - widest) / (1 - widest)) ** above) ** (1 / above);
}
/** Area of one leaf's face, m2. */
export function leafArea({ long, outline }: Leaf): number {
  let twice = 0;
  outline.forEach(([x, y], i) => {
    const [u, v] = outline[(i + 1) % outline.length]!;
    twice += x * v - u * y;
  });
  return (Math.abs(twice) / 2) * long * long;
}

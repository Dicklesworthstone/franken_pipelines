/** What the construction spread's models and the page that moves them must agree on. Metres; x forward, y up, z right. */
import type { Vec2 } from "./shop";

/** What the excavator's solver says of its pins, in the order digger.rs lists them. */
export interface Linkage {
  boomFoot: Vec2; cylinderFoot: Vec2; boomPin: Vec2; armFoot: Vec2; armPin: Vec2; bucketFoot: Vec2; sidePin: Vec2;
  boom: number; arm: number; tip: number; links: [number, number, number]; ear: number; strokes: Vec2[]; width: number;
  /** The trench: how many heights the solver keeps, how far apart, and where the first is. */
  trench: { cells: number; pitch: number; from: number };
  /** The spoil heap's grid: cells along and across, their size, and its corner. */
  heap: { long: number; wide: number; grain: number; from: Vec2 };
}
export function linkage(n: number[]): Linkage {
  const p = (i: number): Vec2 => [n[i * 2]!, n[i * 2 + 1]!];
  return {
    boomFoot: p(0), cylinderFoot: p(1), boomPin: p(2), armFoot: p(3), armPin: p(4), bucketFoot: p(5), sidePin: p(6),
    boom: n[14]!, arm: n[15]!, tip: n[16]!, links: [n[17]!, n[18]!, n[19]!], ear: n[20]!, strokes: [[n[21]!, n[22]!], [n[23]!, n[24]!], [n[25]!, n[26]!]], width: n[27]!,
    trench: { cells: n[28]!, pitch: n[29]!, from: n[30]! }, heap: { long: n[31]!, wide: n[32]!, grain: n[33]!, from: [n[34]!, n[35]!] },
  };
}
/** Boom cylinders stand this far either side of the boom. */
export const BESIDE = 0.41;

/** Where a cylinder's two hoses screw on, about its foot's pin: how far along, how far out from the barrel's skin, and how far to each side. */
export const PORT = { x: 0.11, up: 0.05, apart: 0.028 } as const;
/** Radius of a cylinder's barrel for its bore. */
export const barrel = (bored: number) => bored / 2 + 0.016;
/**
 * The ends of the excavator's hydraulic pipes, where hoses join them. In the house: the valve block's outlets and the
 * boom cylinders' on the deck. On the boom: the pipes' feet, the inner pair's far ends and the outer pair's at the elbow.
 * On the arm: the plate behind the bucket cylinder's lugs, and how far out its two forward fittings stand.
 */
export const LINES = {
  boom: [-0.17, -0.09, 0.09, 0.17], valve: [-0.36, 1.51], deck: [0.15, 1.33], ram: [0.366, 0.412],
  foot: [0.33, 0.47], ends: [2.7, 1.585], elbow: [5.62, 0.585], wide: 0.235, plate: [-0.08, 0.835], port: 0.05,
} as const;

/** The bucket's floor from its lip round to its back, about its pin with +x to the points of the teeth. */
export function scoop(tip: number): Vec2[] {
  const curve: Vec2[] = [[tip - 0.33, 0.24], [tip - 0.48, 0.46], [tip - 0.63, 0.67], [0.91, 0.84], [0.76, 0.945], [0.58, 0.96], [0.38, 0.885], [0.21, 0.75], [0.06, 0.65], [-0.02, 0.615]];
  const out: Vec2[] = [];
  for (let i = 0; i + 1 < curve.length; i++) {
    const [p0, p1, p2, p3] = [curve[Math.max(0, i - 1)]!, curve[i]!, curve[i + 1]!, curve[Math.min(curve.length - 1, i + 2)]!];
    for (let s = 0; s < 6; s++) {
      const u = s / 6;
      const on = (a: number, b: number, c: number, d: number) => 0.5 * (2 * b + (c - a) * u + (2 * a - 5 * b + 4 * c - d) * u * u + (3 * b - a - 3 * c + d) * u * u * u);
      out.push([on(p0[0], p1[0], p2[0], p3[0]), on(p0[1], p1[1], p2[1], p3[1])]);
    }
  }
  return [...out, curve[curve.length - 1]!];
}

/**
 * The pipelayer. `along` is how far ahead of the tractor's middle the boom stands; `foot`, `high` and `boom` are the
 * solver's (lowering.rs). Drums and sheaves are given as [y, z] in the tractor's frame.
 */
export const RIG = {
  along: 0.55, foot: 1.92, high: 1.25, boom: 7.3, spread: 1.05,
  hookDrum: { at: [2.52, 0.78], r: 0.133_35 }, boomDrum: { at: [2.2, 1.32], r: 0.127 }, wide: 0.3556, rope: 0.019,
  /** Fixed sheaves of the boom line, and the pendant between the boom's head and its floating sheaves. */
  gantry: [3.25, 1.25], pendant: 1.1,
  sheave: 0.2, between: 0.075,
  /** From the pipe's middle up the line of pull: the hook's seat, then the hook block's sheaves. */
  seat: 1.55, block: 0.87,
  /** Where along the tractor the counterweight's two slides lie, how high its ram is, and its plates, drawn in. */
  slide: [-1.3, 0.45], ram: 0.715,
  plates: { at: [-0.42, 1.35], wide: 1.6, high: 1.25, first: 1.82, thick: 0.0504, apart: 0.0512, count: 14 },
} as const;

/** An operator's sticks, from the middle of the seat's cushion: their pivots (z to either hand) and how far up each is held. */
export const SEAT = { stick: [0.34, 0.19, 0.3], grip: 0.115 } as const;
/** Each machine's seat, in the frame that carries it, and the floor under it. */
export const DRIVER = { pipelayer: { at: [-1.3, 2.18, 0], floor: 1.732 }, excavator: { at: [0.03, 1.82, -1.03], floor: 1.35 } } as const;

/** What the lowering-in solver says of its layout. */
export interface Crew {
  od: number; elements: number; size: number; stations: number[];
  skids: { apart: number; high: number; line: number };
  trench: { deep: number; half: number };
  /** The tractors' line from the trench's. */
  line: number;
  /** The ground's roll: height, wavelength over a turn, and phase of each part. */
  roll: [number, number, number][];
}
export function crew(n: number[]): Crew {
  return {
    od: n[0]!, elements: n[1]!, size: n[2]!, stations: n.slice(3, 7), skids: { apart: n[7]!, high: n[8]!, line: n[9]! }, trench: { deep: n[10]!, half: n[11]! }, line: n[12]!,
    roll: [[n[16]!, n[17]!, n[18]!], [n[19]!, n[20]!, n[21]!]],
  };
}
export const rolling = (c: Crew, x: number) => c.roll.reduce((y, [high, long, phase]) => y + high * Math.sin(x / long + phase), 0);

/** The bell hole: its middle, half its floor, its depth, and how far its walls lie back for each metre up (OSHA type B soil, 1:1). */
export const HOLE = { at: [15.5, -9.5], half: [4.6, 1.75], deep: 2.35, back: 1, pipe: { od: 0.6096, y: -1.42 } } as const;

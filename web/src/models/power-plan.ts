/** The power plant's plan: the measurements shared by the shop that builds it and the page that sets it out, in metres. */

/** Height of the gas turbine's shaft over the floor. */
export const AXLE = 5.2;

export interface Stage {
  /** Where the row stands along the shaft, and how far to the next. */
  x: number;
  pitch: number;
  hub: number;
  tip: number;
  chord: number;
  blades: number;
  vanes: number;
}
/**
 * The compressor's fourteen stages. Air is squeezed in even ratios to eighteen times its pressure at 88% efficiency, and
 * its speed along the shaft eases from 190 to 150 m/s, which settles the area each stage has to pass 520 kg/s.
 */
export const COMPRESSOR = (() => {
  const [flow, ratio, n] = [520, 18, 14];
  const stages: Stage[] = [];
  let x = -6.35;
  for (let i = 0; i < n; i++) {
    const p = ratio ** (i / n);
    const t = 288 * p ** (0.2857 / 0.88);
    const density = (101_325 * p) / (287 * t);
    const area = flow / (density * (190 - (40 * i) / (n - 1)));
    // The tips draw in a little as the hub grows to meet them.
    const tip = 1.03 - 0.17 * (i / (n - 1)) ** 0.8;
    const hub = Math.sqrt(tip * tip - area / Math.PI);
    const chord = 0.05 + 0.24 * (tip - hub);
    const mid = (tip + hub) / 2;
    const blades = Math.round((2 * Math.PI * mid * 1.15) / chord);
    const pitch = chord * 1.75 + 0.03;
    stages.push({ x, pitch, hub, tip, chord, blades, vanes: blades + 8 });
    x += pitch;
  }
  return { stages };
})();
/** The turbine's three wheels: gas spreads as it cools, so each is taller than the last. */
export const WHEELS = [
  { x: 0.1, hub: 1.16, tip: 1.3, chord: 0.13, blades: 92, vanes: 48 },
  { x: 0.72, hub: 1.1, tip: 1.42, chord: 0.17, blades: 92, vanes: 48 },
  { x: 1.5, hub: 0.98, tip: 1.63, chord: 0.22, blades: 92, vanes: 60 },
] as const;

/** The turbine hall: half its length and width, eaves, ridge, bays, and the hole for the exhaust in its hot end. */
export const HOUSE = { half: [20, 13], eave: 19, ridge: 21, bays: 5, hole: [0, 2.1, 6.2, 6.2], at: -7.4 } as const;
/** The boiler behind it: where its inlet duct starts from the turbine's frame, and the casing's size. */
export const HRSG = { from: 13.2, inlet: 9.5, long: 27, wide: 11.6, tall: 20, foot: 1.4 } as const;
export const STACK = { x: HRSG.from + HRSG.inlet + HRSG.long + 6.2, r: 3.05, tall: 58 } as const;
/** The cooling tower's cells, one cell's size, and its fan. */
export const CELL = { count: 5, side: 14.6, inlet: 4.8, deck: 11, throat: 4.98, stack: 4.4 } as const;
export const FAN = { r: 4.88, rpm: 117, at: CELL.deck + 1.55 } as const;
export const GSU = { long: 8.2, wide: 3.2, tall: 3.9, high: [-2.4, 0, 2.4], stub: 1.4 } as const;
/** The three pipes from the generator straight back to the transformer: where they leave it, their height, where they end. */
export const LEADS = { x: -17.2, y: 2.6, apart: 1.15, to: -36 } as const;
/** The generator's two ends, and the middle of the box that feeds air to the compressor. */
export const GENERATOR = { from: -22.6, to: -13.2 } as const;
export const INLET = -8.53;
/** The 230 kV tower. Wires hang from three arms a side, each on a string of insulators. */
export const TOWER = {
  base: 8.4, waist: 19.2, cage: 2.0, tall: 38,
  arms: [{ y: 22.6, out: 4.7 }, { y: 28.4, out: 6.1 }, { y: 34.2, out: 4.7 }],
  string: { discs: 14, pitch: 0.146, first: 0.42, long: 2.5 },
  /** Metres between towers, and the wire: ACSR "Drake", its weight in newtons a metre and the pull it is strung to. */
  span: 270, wire: { r: 0.01407, weight: 15.97, pull: 28_000 },
} as const;
type P = [number, number, number];
const half = (y: number) => {
  const { base, waist, cage, arms, tall } = TOWER;
  const top = arms[2].y;
  if (y < waist) return base / 2 + ((cage / 2 - base / 2) * y) / waist;
  return y > top ? cage / 2 + ((0.12 - cage / 2) * (y - top)) / (tall - top) : cage / 2;
};
/** Where leg `k` of the tower stands at height `y`. */
export const corner = (k: number, y: number): P => [(k === 0 || k === 3 ? 1 : -1) * half(y), y, (k < 2 ? 1 : -1) * half(y)];
/** Every steel angle of the tower: the size of its legs, its ends, and the way it opens. The line runs along x. */
export function lattice(): { size: number; a: P; b: P; to: P }[] {
  const { waist, arms, tall } = TOWER;
  const top = arms[2].y;
  const out: { size: number; a: P; b: P; to: P }[] = [];
  const steel = (size: number, a: P, b: P, to: P) => out.push({ size, a, b, to });
  const inTo = (p: P): P => [-p[0] || 0.001, 0, -p[2]];
  const middle = (a: P, b: P): P => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
  const levels = [0.3, 5.6, 10.0, 13.6, 16.6, waist, 20.9, arms[0].y, 24.4, 26.4, arms[1].y, 30.2, 32.2, top, 36, tall];
  for (let k = 0; k < 4; k++) {
    steel(0.2, corner(k, 0), corner(k, waist), inTo(corner(k, 0)));
    steel(0.15, corner(k, waist), corner(k, top), inTo(corner(k, waist)));
    steel(0.1, corner(k, top), corner(k, tall - 0.05), inTo(corner(k, waist)));
  }
  for (let i = 0; i + 1 < levels.length; i++) {
    const [lo, hi] = [levels[i]!, levels[i + 1]!];
    for (let k = 0; k < 4; k++) {
      const n = (k + 1) % 4;
      const size = lo < waist ? 0.1 : 0.075;
      const inside = inTo(middle(corner(k, lo), corner(n, lo)));
      steel(size, corner(k, lo), corner(n, hi), inside);
      steel(size, corner(n, lo), corner(k, hi), inside);
      if (hi < tall) steel(size * 0.85, corner(k, hi), corner(n, hi), inside);
      // The long braces are held at their middles by short ones back to the legs.
      if (lo < 12) for (const c of [k, n]) steel(0.06, middle(corner(c, lo), corner(c, hi)), middle(corner(k, lo), corner(n, hi)), inside);
    }
  }
  for (const arm of arms)
    for (const s of [-1, 1]) {
      const [h, up] = [half(arm.y), half(arm.y + 1.8)];
      const along = (x: number, t: number): P => [x * (1 - t), arm.y, s * (h + (arm.out - h) * t)];
      for (const e of [-1, 1]) {
        steel(0.1, along(e * h, 0), along(e * h, 1), [0, 1, 0]);
        steel(0.09, [e * up, arm.y + 1.8, s * up], [0, arm.y + 0.12, s * arm.out], [0, -1, 0]);
        for (const t of [0.3, 0.6]) steel(0.06, along(e * h, t), [e * up * (1 - t), arm.y + 1.8 - 1.68 * t, s * (up + (arm.out - up) * t)], [0, 0, -s]);
      }
      for (const t of [0.3, 0.6]) steel(0.06, along(-h, t), along(h, t), [0, 0, -s]);
    }
  return out;
}
/** How far a wire hangs below the line between its ends, `t` of the way along a span of `long` metres: a catenary. */
export function sag(t: number, long: number): number {
  const a = TOWER.wire.pull / TOWER.wire.weight;
  return a * (Math.cosh(long / (2 * a)) - Math.cosh((long * (t - 0.5)) / a));
}

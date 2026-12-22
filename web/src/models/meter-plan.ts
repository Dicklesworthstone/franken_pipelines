/**
 * The custody meter's plan: the measurements shared by the shop that cuts its parts and the page that moves them, in
 * metres. Gas runs towards +x and the rotor stands at x = 0. Tooth counts, the rotor's lead and the valve's ball are the
 * solver's (web/machines/src/meter.rs).
 */
type Vec3 = [number, number, number];

/** Face of the inlet flange and of the outlet flange: 900 mm apart, as an Elster SM-RI-X DN300 is. */
export const BODY = { from: -0.36, to: 0.54, bore: 0.1525, wall: 0.188, hub: 0.114 } as const;
/** Modules of the train: the worm's, the two spur pairs', the change gears' and the mitre gears'. */
export const MODULES = { worm: 0.0015, spur: 0.00125, change: 0.0008, mitre: 0.0008 } as const;
/** Pitch radius of the worm on the rotor's shaft, and where along the shaft its middle stands. */
export const WORM = { r: 0.011, x: 0.13, long: 0.05 } as const;
/** Heights of the gears over the pipe's centre line. The worm wheel is level with the shaft. */
export const LEVEL = { wheel: 0, first: 0.036, second: 0.054, change: 0.265, counter: 0.296 } as const;
/** Which way each shaft stands from the one that drives it, as an angle in the plane of (x, -z). */
export const BEARING = { second: Math.atan2(0.0294, 0.045), third: Math.atan2(-0.0116, 0.0486), index: Math.atan2(-0.0286, 0.035) } as const;
export const MITRE = 20;
/** The counter's wheels: how far apart they stand, their radius, and how many. */
export const COUNTER = { pitch: 0.0078, r: 0.0112, count: 8, last: -0.014 } as const;

/** Where the shafts stand, worked out from the tooth counts `[[driver, driven] x 4]`. */
export function shafts(train: number[][]) {
  const step = (from: Vec3, pair: number[], module: number, bearing: number, y: number): Vec3 => {
    const a = ((pair[0]! + pair[1]!) * module) / 2;
    return [from[0] + a * Math.cos(bearing), y, from[2] - a * Math.sin(bearing)];
  };
  const worm: Vec3 = [WORM.x, 0, -(WORM.r + (train[0]![1]! * MODULES.worm) / 2)];
  const second = step(worm, train[1]!, MODULES.spur, BEARING.second, 0);
  const third = step(second, train[2]!, MODULES.spur, BEARING.third, 0);
  const index = step(third, train[3]!, MODULES.change, BEARING.index, 0);
  return { worm, second, third, index };
}

/** The ball valve ahead of the meter run: where its ball stands, and its worm gear. */
export const VALVE = { x: -4.3, half: 0.419, shell: 0.3, gear: { teeth: 60, module: 0.0035, worm: 0.021, y: 0.585 }, wheel: { x: 0.36, wide: 0.5 } } as const;
/** Along the run: the plate that straightens the flow, the thermowell, the check meter and the far valve. */
export const RUN = { plate: -1.91, well: 1.55, check: 3.1, far: 4.9, height: 1.15 } as const;

/** What the solver says of the meter: `[[driver, driven] x 4]`, the rotor's lead, its hub and bore, and the valve's ball. */
export interface MeterPlan {
  train: number[][];
  lead: number;
  ball: { bore: number; r: number };
}
export function plan(n: number[]): MeterPlan {
  return { train: [0, 2, 4, 6].map((i) => [n[i]!, n[i + 1]!]), lead: n[8]!, ball: { bore: n[11]!, r: n[12]! } };
}

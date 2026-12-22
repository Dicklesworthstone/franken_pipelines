/** The engine's plan: the measurements shared by the shop that cuts its parts and the page that moves them, in metres. */

/** Between cylinders, and how many. Cylinder 1 stands at x = 0. */
export const PITCH = 0.45;
export const COUNT = 8;
export const THROW = 0.15;
export const ROD = 0.6;
/** The top of the block, over the crankshaft's centre. */
export const DECK = 0.972;
/** Valves stand this far either side of a cylinder's centre, both ways. */
export const VALVE = 0.068;
export const CAM: [y: number, z: number] = [0.72, -0.48];
/** Lengths of the rocker either side of its shaft: to the bridge, to the pushrod. */
export const ROCKER = [0.24, 0.15] as const;
export const PIVOT: [y: number, z: number] = [1.4825, -0.24];
export const LOBES = { exhaust: -0.07, inlet: 0.07 } as const;
export const LIFTER = { base: 0.055, roller: 0.03, wide: 0.034 } as const;
/** A shut valve's face, the length of its stem, and the spring between the head and its retainer. */
export const SPRING = { face: 0.9715, stem: 0.447, seat: 1.2765, long: 0.113 } as const;
/** Along the crankshaft: the block's end, the timing gears, their cover, the flywheel, the coupling's face. */
export const REAR = { wall: 3.42, gears: 3.56, cover: 3.67, flywheel: 3.86, end: 4.02 } as const;

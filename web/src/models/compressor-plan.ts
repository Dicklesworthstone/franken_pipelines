/** The compressor's plan: the measurements shared by the shop that cuts its parts and the page that moves them, in metres. */

/** Throws along the shaft, and which way each one's cylinder points along z. */
export const THROWS = [5.15, 5.45, 6.32, 6.62] as const;
export const SIDES = [1, -1, 1, -1] as const;
export const CRANK = 0.08255;
export const ROD = 0.4318;
/** Distances out along a throw from the shaft: the frame's wall, the guide's outer face, the bore, the head's face. */
export const OUT = { wall: 0.36, guide: 1.15, near: 1.3425, middle: 1.5, far: 1.6575, head: 1.82 } as const;
/** Valves stand in pockets round each end of the bore, this many degrees from upright. */
export const TILT = 38;
export const ENDS = [OUT.near - 0.018, OUT.far + 0.018] as const;
/** Distance from the bore's axis to the face of the plate's seat in each kind of valve. */
export const SEAT = { suction: 0.2305, discharge: 0.2145 } as const;
export const PLATE_LIFT = 0.0025;
/** How far the pocket's piston backs out for each swept volume of clearance it adds. */
export const POCKET = (0.3143 ** 2 * 0.1651) / 0.26 ** 2;

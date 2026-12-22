/** Where the view over the whole company is seen from. Metres from the terminal's middle, y up from its ground. */
import type { Site } from "../../land/land";
import type { Shot } from "../stage";

/** The place that everything else is measured from. */
export const BASE = "terminal" satisfies Site;
/** Over the river's south bank, a thousand feet up, looking up the valley: the terminal, the power plant, the station, the town. */
export const OVER: Shot = { eye: [830, 280, 870], look: [-1280, -40, -613], fov: 38.5, wide: 2.2 };
/** How far the view may be dragged round, either way, and up: radians. */
export const SWING = [0.35, 0.3] as const;
function swung(yaw: number, up: number): Shot {
  const [x, y, z] = [0, 1, 2].map((i) => OVER.eye[i]! - OVER.look[i]!) as [number, number, number];
  const far = Math.hypot(x, y, z);
  const [a, e] = [Math.atan2(x, z) + yaw, Math.atan2(y, Math.hypot(x, z)) + up];
  return { ...OVER, eye: [OVER.look[0] + Math.sin(a) * Math.cos(e) * far, OVER.look[1] + Math.sin(e) * far, OVER.look[2] + Math.cos(a) * Math.cos(e) * far] };
}
/** Every place the baked view has to look right from. */
export const EYES: Shot[] = [OVER, ...[-1, -0.5, 0.5, 1].map((k) => swung(k * SWING[0], 0)), ...[-1, 0, 1].map((k) => swung(k * SWING[0], SWING[1]))];
/** Middle and half side of the square with true shadows. */
export const SHOWN = { at: [-600, 0, -900], reach: 2300 } as const;

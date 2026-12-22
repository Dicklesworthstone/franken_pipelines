/**
 * The ground each of the company's places stands on: how it is graded, what is paved, and where no tree may stand. Kept
 * apart from the places so that the view over the whole valley can lay their yards out without their machines.
 */
import { SITES, type Heights, type Site } from "../../land/land";
import { CELL, LEADS } from "../../models/power-plan";
import type { Keep, Pen } from "../country";
import { lie } from "../set";

export interface Yard {
  /** Shapes the ground and answers the height, on the survey, of the floor the place is built up from. */
  grade(h: Heights): number;
  /** Draws on the fine map, in metres from the place. */
  ink(pen: Pen): void;
  keep: Keep;
}
type Box = { readonly x: readonly [number, number]; readonly z: readonly [number, number] };

export const GATE: { fence: Box } = { fence: { x: [-13, 16], z: [-11, 9] } };
export const STATION: { fence: Box; yard: number } = { fence: { x: [-27, 36], z: [-34, 38] }, yard: -0.15 };
export const TERMINAL = {
  fence: { x: [-84, 56], z: [-140, 34] },
  /** The dike's crest. It holds more than the largest tank: 112 x 108 m by 1.83 m, less the ground the other tanks take (NFPA 30). */
  dike: { x: [-70, 42], z: [-126, -18], high: 1.83, crest: 0.45 },
} as const;
export const POWER = {
  /** Everything is set out from the turbine's first wheel, which stands this far east of the site's middle. */
  east: -LEADS.x,
  yard: -0.12,
  /** Ground the plant stands on: middle and half sides. */
  pad: { at: [52, -32], half: [100, 80] },
  tower: { x: 32, z: -92 },
  /** The switchyard: the frame the wires come down on, the three tubes of the bus, then breaker, switch and frame of each bay. */
  grid: { first: -58, bus: [-64, -67, -70], breaker: -79, open: -87, last: -97, bays: [-8, 8], phase: 3 },
} as const;

/** Whether a place in the country is within a box about a site. */
const within = (site: Site, [cx, cz]: readonly [number, number], hx: number, hz: number): Keep => {
  const [x0, z0] = SITES[site].at;
  return (x, z) => Math.abs(x - x0 - cx) < hx && Math.abs(z - z0 - cz) < hz;
};
const middle = ({ x, z }: Box): [number, number] => [(x[0] + x[1]) / 2, (z[0] + z[1]) / 2];

/** Ground is graded once, however many views stand on it: a second pass would find its own level a little changed. */
const graded = new WeakMap<Heights, number>();
const once = (yard: Yard): Yard => ({
  ...yard,
  grade(h) {
    let level = graded.get(h);
    if (level === undefined) graded.set(h, (level = yard.grade(h)));
    return level;
  },
});
type Named = "gate" | "station" | "terminal" | "power";
export const YARDS = Object.fromEntries(Object.entries(yards()).map(([site, yard]) => [site, once(yard)])) as Record<Named, Yard>;
function yards(): Record<Named, Yard> {
  return {
    gate: {
      grade(h) {
        const level = lie(h, "gate", [14, 11]);
        h.grade({ at: SITES.gate.at, half: [22, 17], blend: 22, level });
        return level;
      },
      ink(pen) {
        const { x, z } = GATE.fence;
        pen.box("gravel", middle(GATE.fence), x[1] - x[0] + 3, z[1] - z[0] + 3);
        // The drive comes in from the farm road to the northwest and crosses the pipeline once.
        pen.line("gravel", [[x[1] - 3.5, z[1]], [x[1] - 3.5, 19], [9, 25], [2, 27], [-70, 27], [-96, 20], [-118, 0], [-150, -70], [-208, -194]], 4.6);
        pen.line("mown", [[-200, 0], [x[0] - 4, 0]], 16);
        pen.line("mown", [[x[1] + 4, 0], [200, 0]], 16);
      },
      keep: within("gate", [0, 0], 36, 26),
    },
    station: {
      grade(h) {
        const level = lie(h, "station", [34, 36]);
        h.grade({ at: [SITES.station.at[0] + 4, SITES.station.at[1] + 2], half: [36, 41], blend: 34, level: level + STATION.yard });
        return level;
      },
      ink(pen) {
        const { x, z } = STATION.fence;
        pen.box("gravel", middle(STATION.fence), x[1] - x[0] + 4, z[1] - z[0] + 4);
        pen.line("road", [[12, z[1] - 8], [12, z[1] + 30], [16, 88], [30, 116], [61, 157]], 6);
        pen.box("road", [12, 25], 9, 22);
      },
      keep: within("station", [4, 2], 46, 52),
    },
    terminal: {
      grade(h) {
        const at = SITES.terminal.at;
        const level = lie(h, "terminal", [70, 60]);
        h.grade({ at: [at[0] - 14, at[1] - 52], half: [76, 92], blend: 46, level });
        // The dike, two metres run for each metre up.
        const { x, z, high, crest } = TERMINAL.dike;
        for (let j = 0; j < h.count; j++)
          for (let i = 0; i < h.count; i++) {
            const [px, pz] = [h.at[0] - h.side / 2 + i * h.step - at[0], h.at[1] - h.side / 2 + j * h.step - at[1]];
            const inside = Math.min(px - x[0], x[1] - px, pz - z[0], z[1] - pz);
            const off = inside >= 0 ? inside : Math.hypot(Math.max(0, x[0] - px, px - x[1]), Math.max(0, z[0] - pz, pz - z[1]));
            const up = high - Math.max(0, off - crest) / 2;
            if (up > 0) h.h[j * h.count + i] = Math.max(h.h[j * h.count + i]!, level + up);
          }
        return level;
      },
      ink(pen) {
        // The yard inside the dike is graveled; so is the ground round the pumps and the valve.
        const { x, z } = TERMINAL.dike;
        pen.box("gravel", middle(TERMINAL.dike), x[1] - x[0] - 8, z[1] - z[0] - 8);
        pen.box("gravel", [-1, -9.5], 78, 9);
        // The lane: in from the road, a quarter turn, under the canopy, and out.
        const r = 15;
        const line: [number, number][] = [];
        for (let i = 0; i <= 12; i++) line.push([-19 - r * Math.cos((i / 12) * (Math.PI / 2)), 15 - r * Math.sin((i / 12) * (Math.PI / 2))]);
        pen.line("road", [[-19 - r, 120], ...line, ...line.map(([a, b]): [number, number] => [-a, b]).reverse(), [19 + r, 120]], 8.4);
        pen.box("road", [0, 4.2], 42, 16);
        pen.box("road", [30, 14], 14, 12);
        // The way in runs round the farm to the township road north of it.
        pen.line("road", [[-44, 121], [100, 121], [109, 118.5], [115, 112], [117, 103], [117, -132], [114, -148], [104, -164], [34, -213]], 7.3);
      },
      keep: (x, z) => {
        const [[x0, x1], [z0], [a, b]] = [TERMINAL.fence.x, TERMINAL.fence.z, SITES.terminal.at];
        return x - a > x0 - 9 && x - a < x1 + 9 && z - b > z0 - 9 && z - b < 60;
      },
    },
    power: {
      grade(h) {
        const level = lie(h, "power", [90, 80]);
        const [x, z] = SITES.power.at;
        h.grade({ at: [x + POWER.pad.at[0], z + POWER.pad.at[1]], half: POWER.pad.half, blend: 60, level: level + POWER.yard });
        return level;
      },
      ink(pen) {
        const { pad, grid, tower, east } = POWER;
        const [[cx, cz], [hx, hz]] = [pad.at, pad.half];
        const [y0, y1] = [grid.first + 3, grid.last - 3];
        pen.box("mown", [cx, cz], hx * 2, hz * 2);
        pen.box("gravel", [0.5, (y0 + y1) / 2], 41, y0 - y1 + 4);
        pen.box("gravel", [east + 20, -8], 104, 52);
        pen.box("gravel", [tower.x + ((CELL.count - 1) / 2) * CELL.side, tower.z], CELL.count * CELL.side + 12, CELL.side + 12);
        pen.line("road", [[-30, 34], [128, 34], [128, -76], [14.5, -76.5]], 7);
        pen.line("road", [[-30, 34], [-30, -50], [22, -50]], 7);
        pen.line("road", [[40, 34], [40, 196], [43, 214], [54, 232], [74, 250], [108, 263]], 7);
      },
      keep: within("power", POWER.pad.at, POWER.pad.half[0] + 26, POWER.pad.half[1] + 26),
    },
  };
}

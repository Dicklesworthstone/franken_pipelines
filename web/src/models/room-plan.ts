/** Where everything in the control room stands, shared by the model shop and the page. Metres; the wall of displays faces +z. */
export const ROOM = { wide: 13.2, deep: 10.2, high: 3.3, front: -5.1 } as const;
export const CONSOLE = { wide: 1.83, deep: 1.06, top: 0.737 } as const;
export const MONITOR = { wide: 0.598, high: 0.336, middle: 0.36 } as const;
export const DISPLAY = { wide: 1.21, high: 0.68, bezel: 0.0018, across: 5, down: 2, middle: 2.06 } as const;

export interface Stood {
  at: [number, number, number];
  /** About y: 0 faces +z. */
  turn: number;
  /** A monitor's lean back from upright. */
  lean?: number;
}
/** Out from a stood thing's own axes. */
export const from = (s: Stood, x: number, y: number, z: number): [number, number, number] => [s.at[0] + x * Math.cos(s.turn) + z * Math.sin(s.turn), s.at[1] + y, s.at[2] - x * Math.sin(s.turn) + z * Math.cos(s.turn)];

/** Four bays in a shallow arc that faces the wall. */
export const BEND = 0.115;
const RADIUS = CONSOLE.wide / 2 / Math.tan(BEND / 2);
export const BAYS: Stood[] = [-1.5, -0.5, 0.5, 1.5].map((k) => {
  const a = k * BEND;
  // The arc's middle is behind the operators, so that its ends come toward them.
  return { at: [RADIUS * Math.sin(a), 0, -1.35 + RADIUS * (1 - Math.cos(a))], turn: -a };
});
/** A supervisor's desk behind, on the left. */
export const DESK: Stood = { at: [-4.35, 0, 2.55], turn: 0.32 };
/** Each monitor's foot, two to a bay, low enough to see the wall over. */
export const MONITORS: Stood[] = BAYS.flatMap((bay) => [-1, 1].map((s): Stood => ({ at: from(bay, s * 0.355, CONSOLE.top + 0.29 - MONITOR.middle, -0.18), turn: bay.turn - s * 0.14, lean: -0.09 })));
/** The supervisor's own two, on stands. */
export const OWN: Stood[] = [-1, 1].map((s) => ({ at: from(DESK, s * 0.31, CONSOLE.top, -0.16), turn: DESK.turn - s * 0.14 }));
/** Where the two operators sit, facing the wall. */
export const SEATS: Stood[] = [BAYS[1]!, BAYS[3]!].map((bay) => ({ at: from(bay, 0, 0, 0.8), turn: bay.turn + Math.PI }));
const on = (s: Stood, x: number, y: number, z: number, turn = 0): Stood => ({ at: from(s, x, y, z), turn: s.turn + turn });
const [B0, B1, B2, B3] = BAYS as [Stood, Stood, Stood, Stood];
const top = CONSOLE.top;
/** What lies on the consoles and stands behind them. */
export const THINGS = {
  keyboard: [on(B0, -0.06, top, 0.33), on(B1, 0, top, 0.33), on(B2, -0.06, top, 0.33), on(B3, 0, top, 0.33), on(DESK, 0, top, 0.2)],
  mouse: [...BAYS.map((b) => on(b, 0.33, top, 0.34, Math.PI)), on(DESK, 0.33, top, 0.2, Math.PI)],
  telephone: [on(B1, -0.68, top, 0.2, 0.3), on(B3, 0.68, top, 0.2, -0.3), on(DESK, -0.6, top, 0.05, 0.4)],
  mug: [on(B1, 0.62, top, 0.3, 0.8), on(DESK, 0.56, top, -0.08, 2)],
  chair: [...SEATS, on(B0, 0.12, 0, 1.0, Math.PI - 0.5), on(B2, -0.1, 0, 0.86, Math.PI + 0.12), on(DESK, -0.05, 0, 0.78, Math.PI + 0.35)],
} as const;
export const RACKS: Stood[] = [0, 1, 2, 3, 4].map((i) => ({ at: [ROOM.wide / 2 + 2.1, 0, -3.6 + i * 0.61], turn: -Math.PI / 2 }));

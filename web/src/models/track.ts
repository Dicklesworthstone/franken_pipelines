/** The path a crawler's chain takes round its sprocket and idlers, shared by the shop and the page. Metres. */
export type Wheel = { x: number; y: number; r: number };
export interface Track {
  /** Between one pin of the chain and the next, and the number of shoes. */
  pitch: number;
  shoes: number;
  sprocket: Wheel & { teeth: number };
  idlers: Wheel[];
  rollers: Wheel[];
  carriers: Wheel[];
  /** Height of the chain's pins over the ground, and how far out from the middle of the machine each track runs. */
  pin: number;
  gauge: number;
  wide: number;
}

/**
 * The chain's pins round wheels given in order, clockwise seen with x to the right: the loop's length, and the place and
 * lean at any distance. A chain's links are straight, so along an arc a distance counts each link's chord.
 */
export function band(wheels: Wheel[], pitch: number) {
  const runs: { length: number; at: (s: number) => [x: number, y: number, lean: number] }[] = [];
  const n = wheels.length;
  // Outer tangents between neighbours, then the arcs that join them.
  const lines = wheels.map((a, i) => {
    const b = wheels[(i + 1) % n]!;
    const [dx, dy] = [b.x - a.x, b.y - a.y];
    const d = Math.hypot(dx, dy);
    const heading = Math.atan2(dy, dx) - Math.asin((b.r - a.r) / d) * -1;
    const [nx, ny] = [-Math.sin(heading), Math.cos(heading)];
    return { from: [a.x + a.r * nx, a.y + a.r * ny], to: [b.x + b.r * nx, b.y + b.r * ny], heading };
  });
  lines.forEach((l, i) => {
    const length = Math.hypot(l.to[0]! - l.from[0]!, l.to[1]! - l.from[1]!);
    runs.push({ length, at: (s) => [l.from[0]! + (l.to[0]! - l.from[0]!) * (s / length), l.from[1]! + (l.to[1]! - l.from[1]!) * (s / length), l.heading] });
    const w = wheels[(i + 1) % n]!;
    const next = lines[(i + 1) % n]!;
    let turn = l.heading - next.heading;
    while (turn < 0) turn += Math.PI * 2;
    while (turn >= Math.PI * 2) turn -= Math.PI * 2;
    const r = pitch / (2 * Math.asin(pitch / (2 * w.r)));
    runs.push({ length: turn * r, at: (s) => {
      const h = l.heading - s / r;
      return [w.x - w.r * Math.sin(h), w.y + w.r * Math.cos(h), h];
    } });
  });
  const length = runs.reduce((t, r) => t + r.length, 0);
  return {
    length,
    at(s: number): [x: number, y: number, lean: number] {
      let left = ((s % length) + length) % length;
      for (const r of runs) {
        if (left <= r.length) return r.at(left);
        left -= r.length;
      }
      return runs[0]!.at(0);
    },
  };
}
export const path = (t: Track) => band([t.sprocket, ...t.idlers], t.pitch);
/** Pitch radius of a sprocket whose teeth meet every second pin: it takes the chain round half as often as it has teeth. */
export const around = (teeth: number, pitch: number) => pitch / (2 * Math.sin((2 * Math.PI) / teeth));

const PITCH = 0.216;
const PIN = 0.098;
const seven = (from: number, to: number, count: number, r: number): Wheel[] => Array.from({ length: count }, (_, i) => ({ x: from + ((to - from) * i) / (count - 1), y: PIN + 0.05 + r, r }));

/** Komatsu PC360LC-11: 48 shoes 850 mm wide, 21 teeth, 4.03 m on the ground, 2.59 m between the tracks' middles. */
export const EXCAVATOR: Track = (() => {
  const r = around(21, PITCH);
  return { pitch: PITCH, shoes: 48, sprocket: { x: -2.03, y: PIN + r, r, teeth: 21 }, idlers: [{ x: 2.02, y: PIN + r, r }], rollers: seven(-1.5, 1.45, 8, 0.1), carriers: [-0.75, 0.75].map((x) => ({ x, y: PIN + 2 * r - 0.135, r: 0.075 })), pin: PIN, gauge: 2.59, wide: 0.85 };
})();
/** Cat PL87: 48 shoes 864 mm wide, 3.715 m on the ground, 2.54 m between tracks, the sprocket raised clear of the mud. */
export const PIPELAYER: Track = (() => {
  const r = around(27, PITCH);
  const idlers = [{ x: 1.8575, y: PIN + 0.39, r: 0.39 }, { x: -1.8575, y: PIN + 0.39, r: 0.39 }];
  // The sprocket stands at the height that takes up exactly 48 links.
  let [low, high] = [0.9, 2.6];
  for (let i = 0; i < 60; i++) {
    const y = (low + high) / 2;
    if (band([{ x: -0.62, y, r }, ...idlers], PITCH).length < 48 * PITCH) low = y;
    else high = y;
  }
  return { pitch: PITCH, shoes: 48, sprocket: { x: -0.62, y: low, r, teeth: 27 }, idlers, rollers: seven(-1.3, 1.3, 8, 0.095), carriers: [], pin: PIN, gauge: 2.54, wide: 0.864 };
})();

/**
 * Two lanes of traffic along a road. Each driver holds the speed they like where the road is straight, slows for a bend to
 * what is comfortable in it, and keeps a gap from the car ahead: the intelligent driver model of Treiber, Hennecke and
 * Helbing (Physical Review E 62, 2000), with its published figures for a town.
 */
import type { CarName } from "./cars";

const STEP = 2;
/** Metres per second each second: pulling away, slowing in comfort, and what a bend may push sideways. */
const PULL = 1.3;
const SLOW = 1.8;
const ASIDE = 1.9;
/** Seconds and metres kept from the car ahead, and a car's length. */
const HEADWAY = 1.5;
const LEAST = 2.5;
const LENGTH = 4.8;
const roll = (n: number) => {
  const s = Math.sin(n * 91.7 + 3.1) * 43758.5453;
  return s - Math.floor(s);
};
const round = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));

/** Whatever drives: cars, or trucks with their trailers. */
export interface Fleet<Kind extends string = CarName> {
  /** The middle of an axle; its height is the wheels' radius. */
  axle(kind: Kind, end: "front" | "rear"): { y: number };
  put(i: number, height: (x: number, z: number) => number, x: number, z: number, turn: number, spin: number): void;
}
export interface Pace {
  /** Metres per second on a clear, straight road: the slowest driver's, and how much more the fastest likes. */
  likes: number;
  spread: number;
  /** Metres from one's nose to one's tail. */
  long: number;
  /** All go the way the line does, on its right. */
  oneWay: boolean;
  /** How hard it pulls away, as a share of what a car does. */
  pull: number;
}
interface Driver {
  car: number;
  lane: 1 | -1;
  /** Metres along their own lane, and metres per second. */
  s: number;
  v: number;
  likes: number;
  spin: number;
  radius: number;
}
export class Traffic<Kind extends string = CarName> {
  private readonly road: { x: number; z: number; turn: number; most: number }[];
  private readonly drivers: Driver[];
  private readonly long: number;
  private readonly pace: Pace;
  /** `first` is the number of the first of these cars among `cars`; `aside` is metres from the road's middle to a lane's. */
  constructor(
    private readonly cars: Fleet<Kind>,
    kinds: readonly Kind[],
    first: number,
    line: readonly (readonly [number, number])[],
    private readonly height: (x: number, z: number) => number,
    private readonly aside: number,
    pace: Partial<Pace> = {},
  ) {
    this.pace = { likes: 12.2, spread: 2.6, long: LENGTH, pull: 1, oneWay: false, ...pace };
    let even: [number, number][] = [];
    for (let i = 0; i + 1 < line.length; i++) {
      const [a, b] = [line[i]!, line[i + 1]!];
      const n = Math.max(1, Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / STEP));
      for (let k = 0; k < n; k++) even.push([a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n]);
    }
    // The survey's corners, rounded to curves that can be driven.
    for (let pass = 0; pass < 24; pass++) even = even.map((p, i) => (i && i + 1 < even.length ? [(even[i - 1]![0] + 2 * p[0] + even[i + 1]![0]) / 4, (even[i - 1]![1] + 2 * p[1] + even[i + 1]![1]) / 4] : p));
    const last = even.length - 1;
    this.long = last * STEP;
    const turns = even.map((_, i) => {
      const [a, b] = [even[Math.max(0, i - 1)]!, even[Math.min(last, i + 1)]!];
      return Math.atan2(b[1] - a[1], b[0] - a[0]);
    });
    this.road = even.map(([x, z], i) => {
      const bend = Math.abs(round(turns[Math.min(last, i + 1)]! - turns[i]!)) / STEP;
      return { x, z, turn: turns[i]!, most: Math.min(40, Math.sqrt(ASIDE / Math.max(bend, 1e-4))) };
    });
    const { oneWay } = this.pace;
    const each = oneWay ? kinds.length : Math.ceil(kinds.length / 2);
    this.drivers = kinds.map((kind, k) => ({
      car: first + k,
      lane: oneWay || k % 2 ? 1 : -1,
      s: (((oneWay ? k : Math.floor(k / 2)) + 0.2 + 0.6 * roll(k)) / each) * this.long,
      v: this.pace.likes * 0.9,
      likes: this.pace.likes + this.pace.spread * roll(k + 40),
      spin: 0,
      radius: cars.axle(kind, "front").y,
    }));
    this.step(0);
  }
  private at(s: number) {
    const f = Math.min(this.road.length - 1.001, Math.max(0, s / STEP));
    const i = Math.floor(f);
    const [a, b, t] = [this.road[i]!, this.road[i + 1]!, f - i];
    return { x: a.x + (b.x - a.x) * t, z: a.z + (b.z - a.z) * t, turn: a.turn + round(b.turn - a.turn) * t, most: a.most };
  }
  step(dt: number) {
    const pushes = this.drivers.map((d) => {
      // The car ahead. One that leaves at the end of the road comes in again at its start.
      let [gap, closing] = [1e9, 0];
      for (const o of this.drivers) {
        if (o === d || o.lane !== d.lane) continue;
        const free = ((((o.s - d.s) % this.long) + this.long) % this.long) - this.pace.long;
        if (free < gap) [gap, closing] = [free, d.v - o.v];
      }
      // Each bend ahead allows as much speed here as can be shed in comfort before it.
      let likes = d.likes;
      for (let off = 0; off < 60; off += 6) likes = Math.min(likes, Math.sqrt(this.at(d.lane > 0 ? d.s + off : this.long - d.s - off).most ** 2 + 2 * PULL * off));
      const want = LEAST + Math.max(0, d.v * HEADWAY + (d.v * closing) / (2 * Math.sqrt(PULL * SLOW)));
      return this.pace.pull * PULL * (1 - (d.v / likes) ** 4 - (want / Math.max(0.5, gap)) ** 2);
    });
    this.drivers.forEach((d, i) => {
      d.v = Math.max(0, d.v + Math.max(-7, pushes[i]!) * dt);
      d.s = (d.s + d.v * dt) % this.long;
      d.spin = (d.spin + (d.v * dt) / d.radius) % (2 * Math.PI);
      const p = this.at(d.lane > 0 ? d.s : this.long - d.s);
      const turn = d.lane > 0 ? p.turn : p.turn + Math.PI;
      // They keep to the right.
      this.cars.put(d.car, this.height, p.x - Math.sin(turn) * this.aside, p.z + Math.cos(turn) * this.aside, turn, d.spin);
    });
  }
}

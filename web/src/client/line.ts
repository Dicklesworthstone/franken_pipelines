/**
 * The hero's gas line: 300 miles, four compressor stations, one delivery. Isothermal flow with
 * friction, solved implicitly for pressure on a 5-mile grid. Written for this page; the project's
 * own hydraulic model is a later milestone.
 */
const PSI = 6894.757; // Pa
const ATM = 14.7; // psi
const MILE = 1609.344; // m
const KG_PER_MMCF = 20_928;
const D = 0.857; // m, inside diameter
const AREA = (Math.PI * D * D) / 4;
const FRICTION = 0.009;
const C2 = 123_900; // m²/s², pressure over density for this gas and temperature
const DX = 5 * MILE;
const G = AREA * Math.sqrt(D / (FRICTION * C2 * DX));
const STORE = (AREA * DX) / C2;

export const CELLS = 60;
export const STATIONS = [12, 24, 36, 48]; // the cell each station discharges into
const SET = 1015 * PSI;
const LIFT = 1.45; // the most a station can raise pressure
const FLOOR = 275 * PSI; // deliveries stop here, and are cut back a little above it

export class Line {
  readonly p = new Float64Array(CELLS);
  readonly tripped = new Set<number>();
  /** Gas asked for and gas delivered, MMcf a day. */
  demand = 900;
  delivered = 900;
  private share = 1;
  private readonly a = new Float64Array(CELLS);
  private readonly b = new Float64Array(CELLS);
  private readonly c = new Float64Array(CELLS);
  private readonly d = new Float64Array(CELLS);

  constructor() {
    this.p.fill(SET * 0.9);
    this.settle();
  }

  private ratio(cell: number) {
    const at = STATIONS.indexOf(cell);
    if (at < 0 || this.tripped.has(at)) return 1;
    return Math.min(LIFT, Math.max(1, SET / this.p[cell - 1]!));
  }

  /** Conductance between an upstream pressure and a cell, at the last pressures. */
  private conduct(up: number, down: number) {
    return (G * (up + down)) / Math.sqrt(Math.abs(up * up - down * down) + (4 * PSI) ** 2 * 100);
  }

  step(seconds: number) {
    const { p, a, b, c, d } = this;
    const store = STORE / seconds;
    const last = p[CELLS - 1]!;
    // Deliveries taper off smoothly as the end of the line nears its minimum pressure.
    const target = Math.min(1, Math.max(0, (last - FLOOR) / (60 * PSI)));
    this.share += (target - this.share) * (1 - Math.exp(-seconds / 7200));
    const out = (this.demand * KG_PER_MMCF * this.share) / 86_400;
    this.delivered = this.demand * this.share;
    for (let i = 0; i < CELLS; i++) {
      a[i] = 0;
      c[i] = 0;
      b[i] = store;
      d[i] = store * p[i]!;
    }
    const inlet = this.conduct(SET, p[0]!) * 1.4142; // half a cell of pipe from the source
    b[0]! += inlet;
    d[0]! += inlet * SET;
    for (let i = 1; i < CELLS; i++) {
      const r = this.ratio(i);
      const g = this.conduct(r * p[i - 1]!, p[i]!);
      b[i - 1]! += g * r;
      c[i - 1]! -= g;
      a[i]! -= g * r;
      b[i]! += g;
    }
    d[CELLS - 1]! -= out;
    for (let i = 1; i < CELLS; i++) {
      const w = a[i]! / b[i - 1]!;
      b[i]! -= w * c[i - 1]!;
      d[i]! -= w * d[i - 1]!;
    }
    p[CELLS - 1] = d[CELLS - 1]! / b[CELLS - 1]!;
    for (let i = CELLS - 2; i >= 0; i--) p[i] = (d[i]! - c[i]! * p[i + 1]!) / b[i]!;
    for (let i = 0; i < CELLS; i++) p[i] = Math.max(100 * PSI, p[i]!);
  }

  advance(hours: number) {
    if (hours <= 0) return; // two frames can share a timestamp, and a step of no time divides by zero
    const steps = Math.max(1, Math.ceil(hours / 0.1));
    for (let i = 0; i < steps; i++) this.step((hours * 3600) / steps);
  }
  settle() {
    for (let i = 0; i < 900; i++) this.step(1200);
  }

  psig(cell: number) {
    return this.p[cell]! / PSI - ATM;
  }
  /** Gas held in the pipe, MMcf. */
  get pack() {
    let kg = 0;
    for (const p of this.p) kg += STORE * p;
    return kg / KG_PER_MMCF;
  }
}

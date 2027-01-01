/** The network solver, web/flow, compiled to wasm: the gas network's flows and pressures, now and as they change. */
import type { FlowFile } from "./data";
import type { Slam } from "./surge";

/** Viscosity of pipeline gas in the line, Pa·s. The file carries the gas's other properties. */
const MU = 1.1e-5;
interface Exports {
  memory: WebAssembly.Memory;
  fl_room(n: number): number;
  fl_open(places: number, runs: number): number;
  fl_reset(): number;
  fl_step(seconds: number): number;
  fl_shut(run: number, shut: number): number;
  fl_stop(place: number, off: number): number;
  fl_need(scale: number): number;
  fl_out(which: number): number;
  fl_liquid(q: number, bore: number, rough: number, length: number, rho: number, mu: number, from: number, to: number): number;
  fl_wave(places: number, pieces: number): number;
  fl_waved(which: number): number;
  fl_text(): number;
  fl_text_len(): number;
}
export interface Totals {
  /** Gas held in the pipes, standard m³. */
  pack: number;
  /** Gas delivered over gas wanted. */
  delivered: number;
  /** Shaft power of every compressor, W. */
  power: number;
  /** Stations the model needs that the station file doesn't list, however little some of them lift the gas. */
  supposed: number;
}

/** The longest step, in seconds, that the page lets the network take. A step spreads what happens in it over the whole of it, so that after a line is
 *  shut, half an hour taken at once leaves several hundred places more than 5 psi from where short steps take them. */
const SHORT = 600;

export class FlowNet {
  private constructor(private x: Exports, readonly file: FlowFile) {}

  static async open(bytes: BufferSource, file: FlowFile) {
    const { instance } = (await WebAssembly.instantiate(bytes, {})) as unknown as WebAssembly.WebAssemblyInstantiatedSource;
    const net = new FlowNet(instance.exports as unknown as Exports, file);
    net.load(file.arrays.put!);
    return net;
  }
  /** Opens the network with this much gas put in at each place, everything open and running. `push` is that of each joint across the border on
   *  such a day, in place of the year's. */
  load(put: ArrayLike<number>, push?: ArrayLike<number>) {
    const file = this.file, { places, runs, arrays, head } = file;
    const over = arrays.across?.length ?? 0, end = 4 + runs * 8 + places * 5, n = end + over * 3;
    const at = this.x.fl_room(n);
    const room = new Float64Array(this.x.memory.buffer, at, n);
    room.set([head.zrt, head.rho, MU, head.rough]);
    // A network fitted to no reports has no drives.
    const drive = Float32Array.from(arrays.drive ?? new Float32Array(runs));
    if (push) drive.set(push, head.north.joints);
    [file.a, file.b, arrays.k!, arrays.volume!, arrays.bore!, arrays.pipes!, arrays.flow!, drive].forEach((v, i) => room.set(v, 4 + i * runs));
    // The most that each place may hold, lb/in²: what the solver supposes where a file gives none.
    const top = arrays.top ?? new Float32Array(places).fill(1000);
    // Where Canada's wells and stations stop short of a place's limit. 0 is no lower than that limit.
    [arrays.height!, put, arrays.pumping!, top, arrays.brim ?? new Float32Array(places)].forEach((v, i) => room.set(v, 4 + runs * 8 + i * places));
    // Each run over a border where its company's lines may carry only so much between them: the border, the run, and the most in m³/s.
    for (let i = 0; i < over; i++) room.set([arrays.border![i]!, arrays.across![i]!, arrays.room![arrays.border![i]!]!], end + i * 3);
    this.told(this.x.fl_open(places, runs));
  }
  /** Passes a result on, or throws the solver's own reason for refusing. */
  private told(v: number) {
    if (v >= 0) return v;
    throw Error(new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.fl_text(), this.x.fl_text_len())));
  }
  private out(which: number, n: number) {
    return new Float64Array(this.x.memory.buffer, this.x.fl_out(which), n);
  }
  step(seconds: number) {
    return this.told(this.x.fl_step(seconds));
  }
  /** Runs on for this long, in even steps of ten minutes at most, and says how many rounds they took. */
  run(seconds: number) {
    const steps = Math.ceil(seconds / SHORT);
    let rounds = 0;
    for (let i = 0; i < steps; i++) rounds += this.step(seconds / steps);
    return rounds;
  }
  reset() {
    this.told(this.x.fl_reset());
  }
  shut(run: number, shut: boolean) {
    this.told(this.x.fl_shut(run, Number(shut)));
  }
  /** Stops or starts the compressors delivering into a place, and says how many there are. */
  stop(place: number, off: boolean) {
    return this.told(this.x.fl_stop(place, Number(off)));
  }
  need(scale: number) {
    this.told(this.x.fl_need(scale));
  }
  /** What friction takes from a liquid in each line, Pa a metre. Each has four numbers: speed, bore, density, viscosity. */
  friction(lines: Float64Array) {
    return Float64Array.from({ length: lines.length / 4 }, (_, i) => {
      const [v, bore, rho, mu] = lines.subarray(i * 4, i * 4 + 4) as unknown as [number, number, number, number];
      return this.x.fl_liquid(v * (Math.PI / 4) * bore ** 2, bore, this.file.head.rough, 1, rho, mu, 0, 0);
    });
  }
  /** Follows the wave of a valve shutting on a line. `room` is what `surge.ts` packs, and `marks` its numbers a picture. */
  wave(room: Float64Array, places: number, pieces: number, marks: number): Slam {
    const at = this.x.fl_room(room.length);
    new Float64Array(this.x.memory.buffer, at, room.length).set(room);
    const frames = this.told(this.x.fl_wave(places, pieces));
    const [jump, sound, half] = new Float64Array(this.x.memory.buffer, this.x.fl_waved(0), 3);
    return { jump: jump!, sound: sound!, half: half!, frames, film: Float32Array.from(new Float64Array(this.x.memory.buffer, this.x.fl_waved(1), frames * marks)) };
  }
  /** Flow in each run, standard m³/s from a to b. The arrays are copies. */
  flows = () => this.out(0, this.file.runs).slice();
  pressures = () => this.out(1, this.file.places).slice();
  served = () => this.out(2, this.file.places).slice();
  /** Shaft power of all the stations along each run, W. */
  powers = () => this.out(3, this.file.runs).slice();
  /** What the lines over each border in the file's `room` carry between them, m³/s, one way or, below nothing, the other. */
  over = () => this.out(6, this.file.arrays.room?.length ?? 0).slice();
  /** Shaft power of the station at each place, W. */
  working = () => this.out(5, this.file.places).slice();
  totals(): Totals {
    const [pack, delivered, power, supposed] = this.out(4, 4);
    return { pack: pack!, delivered: delivered!, power: power!, supposed: supposed! };
  }
}

/** What the map draws for each gas link: flow along the way it is drawn, m³/s, and the pressure at its middle, Pa. */
export interface Painted {
  flow: Float32Array;
  pressure: Float32Array;
}
export function painted(file: FlowFile, flows: ArrayLike<number>, pressures?: ArrayLike<number>): Painted {
  const flow = new Float32Array(file.links), pressure = new Float32Array(pressures ? file.links : 0);
  for (let i = 0; i < file.links; i++) {
    const r = file.run[i]! - 1;
    if (r < 0) continue;
    flow[i] = flows[r]! * (file.sign[i] ? -1 : 1);
    if (!pressures) continue;
    // Squared pressure falls evenly with resistance along a run, but a station's lift comes at the run's far end. Going
    // from the upstream end by friction alone keeps that lift out of the middle of the pipe.
    const up = flows[r]! >= 0 ? file.a[r]! : file.b[r]!, down = up === file.a[r] ? file.b[r]! : file.a[r]!;
    const share = flows[r]! >= 0 ? file.before[i]! / file.k[r]! : 1 - file.before[i]! / file.k[r]!;
    const p = pressures[up]!, fall = file.k[r]! * flows[r]! * flows[r]!;
    pressure[i] = Math.sqrt(Math.max(p * p - fall * share, Math.min(p, pressures[down]!) ** 2 * 0.25));
  }
  return { flow, pressure };
}

/** How far downstream each link's start lies, km, so that marks moving with the gas pass from link to link unbroken. */
export function downstream(file: Pick<FlowFile, "places" | "runs" | "links" | "a" | "b" | "run" | "sign" | "before" | "k">, flows: ArrayLike<number>, lengths: ArrayLike<number>): Float32Array {
  const out: number[][] = Array.from({ length: file.places }, () => []);
  const waiting = new Uint32Array(file.places), far = new Float32Array(file.places), best = new Float32Array(file.places);
  const length = new Float32Array(file.runs), first = new Float32Array(file.links);
  // Links come in the order the network was cut, not along their run. Their order there is that of the resistance before them.
  const along: number[][] = Array.from({ length: file.runs }, () => []);
  for (let i = 0; i < file.links; i++) if (file.run[i]) along[file.run[i]! - 1]!.push(i);
  for (let r = 0; r < file.runs; r++) {
    along[r]!.sort((p, q) => file.before[p]! - file.before[q]!);
    for (const i of along[r]!) {
      first[i] = length[r]!;
      length[r]! += lengths[i]!;
    }
    const [up, down] = flows[r]! >= 0 ? [file.a[r]!, file.b[r]!] : [file.b[r]!, file.a[r]!];
    out[up]!.push(r);
    waiting[down]!++;
  }
  const ready = Array.from({ length: file.places }, (_, p) => p).filter((p) => !waiting[p]);
  const done = new Uint8Array(file.places);
  for (let next = 0, spare = 0; ; ) {
    if (next === ready.length) {
      // Only gas going round in a circle is left. Start again anywhere on it.
      while (spare < file.places && done[spare]) spare++;
      if (spare === file.places) break;
      ready.push(spare);
    }
    const p = ready[next++]!;
    if (done[p]) continue;
    done[p] = 1;
    for (const r of out[p]!) {
      const q = flows[r]! >= 0 ? file.b[r]! : file.a[r]!;
      if (Math.abs(flows[r]!) > best[q]!) {
        best[q] = Math.abs(flows[r]!);
        far[q] = far[p]! + length[r]!;
      }
      if (!--waiting[q]! && !done[q]) ready.push(q);
    }
  }
  const start = new Float32Array(file.links);
  for (let i = 0; i < file.links; i++) {
    const r = file.run[i]! - 1;
    if (r < 0) continue;
    const forward = flows[r]! >= 0, up = far[forward ? file.a[r]! : file.b[r]!]!;
    const enters = forward ? first[i]! : length[r]! - first[i]! - lengths[i]!;
    // Of the link as drawn: its own start is the upstream end only if it is drawn the way the gas goes.
    start[i] = up + enters + (forward !== !!file.sign[i] ? 0 : lengths[i]!);
  }
  return start;
}

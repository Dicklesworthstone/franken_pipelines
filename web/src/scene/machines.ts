/**
 * The page's door to web/machines: machines solved by FrankenSim, compiled to WebAssembly. A machine is stepped in
 * seconds of its own time and reports its parts' places, speeds and pressures as numbers with names.
 */
interface Exports {
  memory: WebAssembly.Memory;
  mc_open(kind: number): number;
  mc_names(id: number): number;
  mc_set(id: number, control: number, value: number): number;
  mc_step(id: number, dt: number): number;
  mc_out(id: number): number;
  mc_room(n: number): number;
  mc_shape(kind: number): number;
  mc_numbers(): number;
  mc_text(): number;
  mc_text_len(): number;
}
const KINDS = { unit: 0, meter: 1, wind: 2, digger: 3, lowering: 4, terminal: 5, plant: 6 } as const;
/** `tooth`, `pair` and `cam` are outlines and fits; the rest are each machine's own measurements. */
const SHAPES = { tooth: 0, pair: 1, cam: 2, unit: 3, meter: 4, wind: 5, digger: 6, lowering: 7, terminal: 8, plant: 9 } as const;

export class Machine {
  private readonly at = new Map<string, number>();
  private readonly controls: string[];
  private readonly count: number;
  private out: Float64Array;
  constructor(
    private readonly shop: Machines,
    private readonly id: number,
  ) {
    const [controls, channels] = shop.names(id);
    this.controls = controls;
    channels.forEach((name, i) => this.at.set(name, i));
    this.count = channels.length;
    this.out = shop.numbers(id, this.count);
  }
  /** Where a channel's value stands, for reading it quickly every frame. */
  index(name: string): number {
    const i = this.at.get(name);
    if (i === undefined) throw new Error(`The machine reports no ${name}`);
    return i;
  }
  value(at: number | string): number {
    // Another machine may have made the memory grow, which leaves this view of it empty.
    if (!this.out.length) this.out = this.shop.numbers(this.id, this.count);
    return this.out[typeof at === "string" ? this.index(at) : at]!;
  }
  set(control: string, value: number) {
    const i = this.controls.indexOf(control);
    if (i < 0) throw new Error(`The machine has no control called ${control}`);
    this.shop.set(this.id, i, value);
  }
  /** Advances the machine by `dt` of its own seconds. */
  step(dt: number) {
    this.shop.step(this.id, dt);
    this.out = this.shop.numbers(this.id, this.count);
  }
}

export class Machines {
  private readonly decode = new TextDecoder();
  private constructor(private readonly x: Exports) {}
  static async from(bytes: BufferSource): Promise<Machines> {
    const { instance } = (await WebAssembly.instantiate(bytes, {})) as unknown as WebAssembly.WebAssemblyInstantiatedSource;
    return new Machines(instance.exports as unknown as Exports);
  }
  private text() {
    return this.decode.decode(new Uint8Array(this.x.memory.buffer, this.x.mc_text() >>> 0, this.x.mc_text_len()));
  }
  private check(status: number): number {
    if (status < 0) throw new Error(this.text());
    return status;
  }
  open(kind: keyof typeof KINDS): Machine {
    return new Machine(this, this.check(this.x.mc_open(KINDS[kind])));
  }
  /** The numbers of a fixed shape: a gear's tooth, a cam's outline. */
  shape(kind: keyof typeof SHAPES, ...a: number[]): number[] {
    const at = this.x.mc_room(a.length) >>> 0;
    new Float64Array(this.x.memory.buffer, at, a.length).set(a);
    const n = this.check(this.x.mc_shape(SHAPES[kind]));
    return [...new Float64Array(this.x.memory.buffer, this.x.mc_numbers() >>> 0, n)];
  }
  names(id: number): [controls: string[], channels: string[]] {
    this.check(this.x.mc_names(id));
    const [controls, channels] = this.text().split("\n");
    return [controls!.split("\t"), channels!.split("\t")];
  }
  set(id: number, control: number, value: number) {
    this.check(this.x.mc_set(id, control, value));
  }
  step(id: number, dt: number) {
    this.check(this.x.mc_step(id, dt));
  }
  numbers(id: number, count: number) {
    return new Float64Array(this.x.memory.buffer, this.x.mc_out(id) >>> 0, count);
  }
}

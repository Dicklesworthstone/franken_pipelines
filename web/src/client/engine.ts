/** The page's door to web/engine: FrankenPipelines' own crates, compiled to WebAssembly. */

export class Refused extends Error {
  constructor(
    readonly code: number | null,
    message: string,
  ) {
    super(message);
  }
}

interface Exports {
  memory: WebAssembly.Memory;
  fp_in(len: number): number;
  fp_run(): number;
  fp_out_ptr(): number;
  fp_out_len(): number;
}

export class Engine {
  private readonly encode = new TextEncoder();
  private readonly decode = new TextDecoder();
  constructor(private readonly x: Exports) {}

  static async fromBytes(bytes: BufferSource): Promise<Engine> {
    const { instance } = (await WebAssembly.instantiate(bytes, {})) as unknown as WebAssembly.WebAssemblyInstantiatedSource;
    return new Engine(instance.exports as unknown as Exports);
  }

  call<T>(...request: (string | number)[]): T {
    const bytes = this.encode.encode(request.join("\n"));
    const at = this.x.fp_in(bytes.length) >>> 0;
    new Uint8Array(this.x.memory.buffer, at, bytes.length).set(bytes);
    const status = this.x.fp_run();
    const out = new Uint8Array(this.x.memory.buffer, this.x.fp_out_ptr() >>> 0, this.x.fp_out_len());
    const answer = JSON.parse(this.decode.decode(out));
    if (status === 1) throw new Refused(answer.code, answer.why);
    if (status !== 0) throw Error(answer.why);
    return answer;
  }

  ceiling(units: number, millionths: number, ccy: "USD" | "CAD" = "USD") {
    return this.call<Ceiling>("ceiling", units, millionths, ccy);
  }
  refund(o: RefundInput) {
    return this.call<{ rows: RefundRow[] }>("refund", o.collected, o.low, o.high, o.daily, o.bps, o.reserve, o.from, o.days, ...o.cuts).rows;
  }
  gasDay(date: string) {
    return this.call<GasDay>("gas_day", date);
  }
  allocate(o: { method: string; measured: number; corrected?: number; late?: boolean; scheduled: number[] }) {
    return this.call<Allocation>("allocate", o.method, o.measured, o.corrected ?? "", o.late ? 1 : 0, ...o.scheduled);
  }
  lauf(dth: number | null, use: "screen" | "cause" | "balance") {
    return this.call<{ screen: string }>("lauf", dth ?? "", use).screen;
  }
  /** `pool` and `cap` are shares of capacity in tenths of a percent. */
  apportion(capacity: number, pool: number, cap: number, shippers: Shipper[]) {
    const rows = shippers.map((s) => `${s.id},${s.regular ? "regular" : "new"},${s.history},${s.nominated}`);
    return this.call<Apportionment>("apportion", capacity, pool, cap, ...rows);
  }
  /** `sulfur` is hundredths of a percent by mass; `cents` is the price of one percent of sulfur per barrel. */
  quality(cents: number, cited: boolean, tenders: Tender[]) {
    const rows = tenders.map((t) => `${t.id},${t.barrels},${t.density},${t.sulfur}`);
    return this.call<Quality>("quality", cents, cited ? 1 : 0, ...rows);
  }
  train(miles: number, perMile: number, flow: number, minutes: number, batches: { id: string; barrels: number }[]) {
    return this.call<{ rows: BatchRow[] }>("train", miles, perMile, flow, minutes, ...batches.map((b) => `${b.id},${b.barrels}`)).rows;
  }
  evidence(purpose: string, inputs: { source: string; condition: string }[]) {
    return this.call<EvidenceAnswer>("evidence", purpose, ...inputs.map((i) => `${i.source},${i.condition}`));
  }
  digest(text: string) {
    return this.call<{ digest: string }>("digest", text).digest;
  }
}

export interface Ceiling {
  lower: number;
  upper: number;
  tie: boolean;
  single: number | null;
  remainder: number;
  denominator: number;
  rounding: string;
  fingerprint: string;
}
export interface RefundInput {
  collected: number;
  low: number;
  high: number;
  daily: number;
  bps: number;
  reserve: number;
  from: string;
  days: number;
  cuts: string[];
}
export interface RefundRow {
  cut: string;
  principal_low: number;
  principal_high: number;
  interest_low: number;
  interest_high: number;
  total_low: number;
  total_high: number;
  short_low: string | null;
  short_high: string | null;
}
export interface At {
  unix: number;
  offset: number;
}
export interface Cycle {
  name: string;
  nominations: At;
  confirmations: At;
  scheduled: At;
  flow_start: At;
  elapsed: number;
  bumping: string;
}
export interface GasDay {
  hours: number;
  start: At;
  end: At;
  tz_digest: string;
  cycles: Cycle[];
}
export interface Settlement {
  measured: number;
  rows: number[];
  deltas: number[];
  residues: number[];
  digest: string;
  predecessor: string | null;
}
export interface Refusal {
  code: number;
  why: string;
}
export interface Allocation {
  first: Settlement;
  second: Settlement | Refusal | null;
}
export interface Shipper {
  id: string;
  regular: boolean;
  history: number;
  nominated: number;
}
export interface Apportionment {
  regular_pool: string;
  new_pool: string;
  nominated: string;
  awarded: string;
  pct: string;
  swap_passed: boolean;
  digest: string;
  rows: { id: string; status: string; nominated: string; awarded: string }[];
}
export interface Tender {
  id: string;
  barrels: number;
  density: number;
  sulfur: number;
}
export interface Settled {
  entries: { id: string; cents: number }[];
  residual: number;
  digest: string;
}
export interface Quality {
  density: string;
  api: string;
  sulfur: string;
  mean_api: string;
  mean_api_refusal: number | null;
  volume_sulfur: string;
  gap: string;
  settled: Settled | Refusal;
}
export interface BatchRow {
  id: string;
  head: string;
  tail: string;
  eta: number;
  evidence: string;
}
export interface EvidenceAnswer {
  inputs: { ceiling: string; knowledge: string }[];
  ceiling: string;
  knowledge: string;
  shown: "value" | "state" | "absent";
  blocking: string | null;
  code: number | null;
}

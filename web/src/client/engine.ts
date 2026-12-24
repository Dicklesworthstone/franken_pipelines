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
  /** Runs a gas network through its day. The document is `fpline-hydro`'s own: places, pipes, stations and events. */
  hydroDay(document: string) {
    return this.call<HydroDay>("hydro", "day", document);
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
  /** FERC's five-year review: the price index at each end, then each pipeline's costs and barrel-miles. */
  oilIndex(ppi: readonly [string, string], rows: readonly (readonly [id: number, cost0: string, cost1: string, miles0: string, miles1: string])[]) {
    return this.call<OilIndex>("oil_index", ...ppi, ...rows.map((r) => r.join(",")));
  }
  /** Every Form 2 gas account on file by `cut`, in seconds since 1970. */
  gasCensus(cut: number, archive: string, rows: readonly (readonly (string | number)[])[]) {
    return this.call<Census>("gas_census", cut, archive, ...rows.map((r) => r.join(",")));
  }
  /** Reads one XBRL filing, or refuses with "byte|kind". */
  filing(xml: string) {
    return this.call<FilingRead>("filing", xml);
  }
  seal(f: Forecast) {
    return this.call<Seal>("forecast_commit", f.mean, f.sd, f.words);
  }
  /** Checks a forecast against its seal, then scores it. The loss is in the units of the forecast. */
  unseal(s: Seal, f: Forecast, outcome: number) {
    return this.call<{ loss: number | null }>("forecast_open", s.id, s.digest, f.mean, f.sd, f.words, outcome).loss;
  }
}

export interface OilIndex {
  /** Percentage points a year against inflation. The other rates are fractions. */
  differential: number;
  median: number;
  mean: number;
  weighted: number;
  composite: number;
  ppi: number;
  lower: number;
  upper: number;
  eligible: number;
  retained: number;
  digest: string;
  rows: [id: number, growth: number, kept: 0 | 1][];
}
export interface Census {
  read: number;
  filed_arithmetic: [matched: number, of: number];
  complete_receipts: [matched: number, of: number];
  missing_line_32: number;
  rows: [company: number, year: number, received: number | null, delivered: number | null, lost: number | null, adds: 1 | 0 | null, positive: 1 | 0, system: number][];
}
export interface Fact {
  concept: string;
  raw: string;
  period: string;
  unit: string;
  path: string;
  /** The element's first and last bytes, and where its value starts. */
  from: number;
  to: number;
  at: number;
}
export interface FilingRead {
  sha256: string;
  bytes: number;
  contexts: number;
  units: number;
  facts: Fact[];
  checks: { year: string; parts: number[]; total: number; sum_cents: number; gap_cents: number }[];
}
export interface Forecast {
  mean: number;
  sd: number;
  words: string;
}
export interface Seal {
  id: string;
  digest: string;
}
/** What the command line prints. The body's shape depends on the kind. */
export interface Printed {
  kind: string;
  exit: number;
  body: unknown;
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
export interface HydroDay {
  swing_kg: number;
  /** At the end of every step: the hour, and the gas in the pipes. */
  linepack_kg: [hour: number, kg: number][];
  /** Absolute pressure at each place, in the document's order, at those same hours. */
  pressures_pa: [place: string, pascals: number[]][];
  lows: { place: string; pressure_pa: number; hour: number; floor_pa: number | null; below_from_hour: number | null }[];
  worst_mass_error: number;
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

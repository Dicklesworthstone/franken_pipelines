/** Reads the national map's files, built by scripts/national/build.py. The format is the franken_railroads national map's. */
import { albers, MMCFD } from "./look";

type Numbers = Int32Array | Uint32Array | Uint16Array | Int16Array | Uint8Array | Float32Array;
export interface Packed {
  head: Record<string, any>;
  arrays: Record<string, Numbers>;
}
const TYPES: Record<string, any> = { I: Uint32Array, i: Int32Array, H: Uint16Array, h: Int16Array, B: Uint8Array, f: Float32Array };

/** Undoes the packing of an unzipped file: byte planes, then differences. */
export function unpack(raw: Uint8Array): Packed {
  if (new TextDecoder().decode(raw.subarray(0, 7)) !== "FRRNET2") throw Error("This isn't a network file.");
  const n = new DataView(raw.buffer, raw.byteOffset).getUint32(8, true);
  const head = JSON.parse(new TextDecoder().decode(raw.subarray(12, 12 + n)));
  const arrays: Packed["arrays"] = {};
  for (const [name, [at, count, fmt, delta]] of Object.entries(head.arrays as Record<string, [number, number, string, number]>)) {
    const Type = TYPES[fmt]!;
    const width = Type.BYTES_PER_ELEMENT as number;
    const planes = raw.subarray(12 + n + at, 12 + n + at + count * width);
    const bytes = new Uint8Array(count * width);
    for (let k = 0; k < width; k++) for (let i = 0; i < count; i++) bytes[i * width + k] = planes[k * count + i]!;
    const values = new Type(bytes.buffer);
    for (let i = delta; delta && i < count; i++) values[i] += values[i - delta];
    arrays[name] = values;
  }
  return { head, arrays };
}
/** A gzipped file, unzipped here: the files are served as they are, whatever the server makes of their names. */
export async function unzipped(url: string): Promise<Response> {
  const r = await fetch(url);
  if (!r.ok || !r.body) throw Error(`${url.split("?")[0]} didn't download (${r.status}).`);
  return new Response(r.body.pipeThrough(new DecompressionStream("gzip")));
}
export const fetched = async (url: string): Promise<Packed> => unpack(new Uint8Array(await (await unzipped(url)).arrayBuffer()));

export type Layer = "gas" | "crude" | "products" | "hgl";
export const LAYERS: Layer[] = ["gas", "crude", "products", "hgl"];

export interface Lines {
  links: number;
  /** Links 0 to gas − 1 are the gas network, which the solver knows. */
  gas: number;
  /** The first of them that is in Canada, and the one after the last. Both are `gas` where the file has none. */
  north: [number, number];
  unit: number;
  states: string[];
  lower48: [number, number, number, number];
  a: Uint32Array;
  b: Uint32Array;
  company: Uint16Array;
  layer: Uint8Array;
  /** 0 not given, 1 interstate, 2 intrastate, 3 gathering. */
  kind: Uint8Array;
  state: Uint8Array;
  /** Thousandths of a mile. */
  miles: Uint32Array;
  /** Nominal size, that of the widest where a line's pipes aren't alike, and pipes side by side. Both estimated. */
  inches: Uint8Array;
  strands: Uint8Array;
  /** Which of `mixes` has the sizes of a gas line's pipes, the widest first, where they aren't alike, counted from 1. 0 where they are. */
  mix: Uint16Array;
  mixes: number[][];
  /** 1 when the size comes from the company's own report of its miles by size, and for the other numbers see `basis` in look.ts. */
  known: Uint8Array;
  /** Which of `Facts.limits` says the most pressure a gas line may hold, counted from 1. 0 where nothing published does. */
  limit: Uint16Array;
  /** Each link's shape in metres on the map, x then y, from starts[i] to starts[i + 1] points. */
  starts: Uint32Array;
  points: Float32Array;
}
const unsigned = (v: Numbers) => new Uint32Array(v.buffer, v.byteOffset, v.length);

export function lines({ head, arrays }: Packed): Lines {
  const links = head.links as number, unit = head.unit as number;
  const a = unsigned(arrays.a!), b = unsigned(arrays.b!), istart = unsigned(arrays.istart!), inner = arrays.inner!, nodes = arrays.nodes!;
  const starts = new Uint32Array(links + 1);
  for (let i = 0; i < links; i++) starts[i + 1] = starts[i]! + 2 + istart[i + 1]! - istart[i]!;
  const points = new Float32Array(starts[links]! * 2);
  for (let i = 0; i < links; i++) {
    let k = starts[i]! * 2;
    const put = (from: Numbers, j: number) => {
      points[k++] = from[j * 2]! * unit;
      points[k++] = from[j * 2 + 1]! * unit;
    };
    put(nodes, a[i]!);
    for (let j = istart[i]!; j < istart[i + 1]!; j++) put(inner, j);
    put(nodes, b[i]!);
  }
  const { company, layer, kind, state, miles, inches, strands, mix, known, limit } = arrays;
  return { links, gas: head.gas, north: head.north ?? [head.gas, head.gas], unit, states: head.states, lower48: head.lower48, a, b, company, layer, kind, state, miles, inches, strands, mix, mixes: head.mixes, known, limit, starts, points } as Lines;
}

/** The size in inches of each of a line's pipes side by side, the widest first. */
export const pipesOf = (net: Lines, link: number): number[] => net.mixes[(net.mix[link] ?? 0) - 1] ?? Array<number>(net.strands[link]!).fill(net.inches[link]!);

/** The most pressure a gas line may hold, lb/in², and how that is known: a kind of tag and its words. */
export function ceiling(net: Lines, facts: Facts, link: number): { psi: number; kind: string; says: string } {
  const paper = facts.limits[net.limit[link]! - 1];
  return paper ? { psi: paper.psi, kind: "reported", says: `${paper.by || "Told to PHMSA"}, ${paper.year}` } : { psi: 1000, kind: "assumed", says: "Supposed" };
}

/** Lines in Canada and Mexico, from OpenStreetMap: kept as the open GeoJSON file they are published in. */
export interface Abroad {
  links: number;
  starts: Uint32Array;
  points: Float32Array;
  /** `twin` marks a gas line in Canada that the map has already, with gas in it. */
  about: { way: number; country: "CA" | "MX"; twin?: 1; layer: Layer; operator?: string; name?: string; diameter?: string; meets?: { company: string; metres: number; at: [number, number] }[] }[];
}
/** What went past one point on a Canadian pipeline, as the Canada Energy Regulator reports it. */
export interface Reported {
  /** The regulator's name for the point, where one place on the map stands for two. */
  at?: string;
  way: string;
  trade: "export" | "import" | "intracanada" | "intracanada / export";
  product: string;
  layer: Layer;
  /** Thousand cubic metres a day, average over the year. */
  volume: number;
}
export interface Canada {
  source: string;
  year: number;
  points: { name: string; system: string; company: string; layer: Layer; lon: number; lat: number; flows: Reported[] }[];
}
export function abroad(file: { features: { properties: Abroad["about"][number]; geometry: { coordinates: [number, number][] } }[] }): Abroad {
  const starts = new Uint32Array(file.features.length + 1);
  file.features.forEach((f, i) => {
    starts[i + 1] = starts[i]! + f.geometry.coordinates.length;
  });
  const points = new Float32Array(starts[file.features.length]! * 2);
  file.features.forEach((f, i) => f.geometry.coordinates.forEach((c, k) => points.set(albers(...c), (starts[i]! + k) * 2)));
  return { links: file.features.length, starts, points, about: file.features.map((f) => f.properties) };
}

export interface Station {
  name: string;
  company: string;
  x: number;
  y: number;
  hp?: number;
  units?: number;
  /** The gas line it stands on, how far off that is drawn, and its place in the solver's network. */
  link?: number;
  metres?: number;
  place?: number;
  /** Whose list has it, if not HIFLD's alone. "both" has its place from there and its power from EPA. */
  from?: "both" | "EPA" | "FERC" | "NPRI";
}
export interface Company {
  name: string;
  miles: Partial<Record<Layer, number>>;
  /** Average flow in one pipe over a year: the barrel-miles the company reported over its miles of pipe. Where pipes lie side
   * by side, each carries this. */
  barrels_a_day?: Partial<Record<Layer, number>>;
  /** The year that is for, where it isn't the latest: the line has been sold since, or the latest report can't be right. */
  barrels_year?: Partial<Record<Layer, number>>;
}
export interface Border {
  from: string;
  to: string;
  /** Billion cubic feet over the year, from the first state to the second. */
  reported: number;
  /** What that report leaves out, where EIA's own accounts of both states show that it does. */
  unreported: number;
  /** What the map's own flows carry, fitted to every report. */
  solved: number;
  /** What the model says when this report, and a fifth of all the others, are kept from it. */
  hidden: number;
  /** Million cubic feet a day. */
  capacity: number;
}
/** What one company's own lines carried over a state border in the year, by its filings with EIA and on this map. */
export interface Filing {
  who: string;
  /** "" is the sea. */
  from: string;
  to: string;
  /** Billion cubic feet over the year, from the first state to the second. */
  filed: number;
  /** What the map's own flows carry there, fitted to every report. */
  solved: number;
  /** What the model says when everything reported at this border, and at a fifth of all the others, is kept from it. */
  hidden?: number;
  /** The company's gas lines that pass over the border. */
  links: number[];
}
/** What EIA lists one company's lines over a state border for, million cubic feet a day, either way. */
export interface Room {
  who: string;
  from: string;
  to: string;
  room: number;
  /** Where the map has lines of the company's there: those lines, and which of `room` in the flow file is the most they may carry between them. */
  links?: number[];
  border?: number;
}
export interface Facts {
  built: string;
  year: number;
  totals: Record<Layer, { features: number; miles: number; sized: number; listed: number }> & { gas: { limited: number; widened: number } };
  /** The published papers that say the most pressure a line may hold. `by` is empty for a company's own report of an incident
   *  to PHMSA, and otherwise whose order or notice it is. */
  limits: { psi: number; by: string; number: string; year: number }[];
  companies: Company[];
  stations: Station[];
  states: Record<string, string>;
  borders: Border[];
  filed: Filing[];
  rooms: Room[];
  /** Each state's gas over the year in billion cubic feet: production, use, storage and trade (EIA). */
  accounts: Record<string, Record<string, number>>;
  /** For each state whose gas EIA gives by district: the part each district made, and the year that is for. */
  districts: Record<string, { year: number; made: Record<string, number> }>;
  /** Gas burned to run the country's gas pipelines, billion cubic feet over the year, as EIA reports it. */
  pipeline_fuel: number;
  /** Canada's gas network, whose links, places and runs come after the others. Its flows are in millions of cubic metres a day. */
  north: {
    miles: number;
    sized: number;
    limited: number;
    stations: number;
    /** The great systems: the kilometres of route here and of pipe side by side, those of the way that no open map has, and the regulator's length. */
    systems: { name: string; company: string; km: number; pipes: number; unmapped: number; reported?: number }[];
    /** Every other line, by who runs it ("" where the maps don't say), and the provinces it is in. */
    others: { company: string; in: string[]; km: number; pipes: number; unmapped: number }[];
    /** What the regulator measured at each of its points, beside what the map has there. Nothing for one that no line here passes. */
    points: { name: string; measured: number; solved?: number; area?: true }[];
    /** The miss over all of those, weighted by flow, and over the points on a line and the whole areas apart. A point that no line here passes counts as
     * carrying nothing, except in the last, which leaves those out. */
    error: number;
    line_error: number;
    area_error: number;
    reached_error: number;
    /** How many places the regulator lists. Meters that stand side by side are one of the points. */
    listed: number;
    /** What each province sends out beyond what comes in, on the map and by Statistics Canada: over the year, and in each month. */
    sent: Record<string, [here: number, reported: number]>;
    months: Record<string, [here: number, reported: number][]>;
    /** How far what the producers burn themselves was scaled to close the country's account. */
    off: number;
    /** EIA's flow into the US at each place where the networks meet, over the year and in each month. */
    crossings: { town: string; into_us: number; months: number[] }[];
  };
  /** The crude oil that the lines carry, thousands of barrels a day, as scripts/national/crude.py shares it out. */
  crude: {
    year: number;
    links: number;
    /** Miles of line: all of it, what has oil moving in it, what the cheapest ways leave empty, and what carried none, by name. */
    miles: number;
    moving: number;
    unused: number;
    still: { name: string; why: string; miles: number }[];
    /** Oil that found no way, and all that is refined. */
    other: number;
    refined: number;
    /** Lines whose limit is published, and miles whose pipe a company files. */
    counted: number;
    filed: number;
    /** Lines that only the filings have. */
    undrawn: { from: string; to: string; miles: number; inches: number; company: string }[];
    /** Each of EIA's five districts' accounts, over the year and then in each month. */
    districts: Record<string, Record<"pumped" | "adjusted" | "blended" | "landed" | "lines" | "rail" | "ships" | "refined" | "sent" | "stored" | "missing", number[]>>;
    /** What was held out: the first answer, the one on the map, and the figure itself. */
    beside: {
      moves: Record<string, [first: number, here: number, reported: number]>;
      moves_error: [first: number, here: number];
      points: Record<string, [first: number, here: number, measured: number]>;
      points_error: [first: number, here: number];
      companies: number;
      companies_error: [first: number, here: number];
      near: number;
    };
  };
  /** The large lines that EIA never drew: what each is called, the company that has it here, and whose route it follows, as the end of a sentence. */
  added: { name: string; layer: Layer; company: string; route: string; miles: number }[];
  checks: {
    without_a_line: number;
    /** Features left off because the pipe carries another product now, and is drawn under that. */
    converted: number;
    in_one_piece: number;
    /** The miss on hidden borders, over the gas reported. The page's score. */
    error: number;
    /** The same against the reports as they stand, without the gas that they leave out. */
    raw_error: number;
    /** The same with the borders whose reports leave gas out not counted at all. */
    sound_error: number;
    /** The miss with every report kept from the model, and with none. */
    physics_error: number;
    fitted_error: number;
    /** The smallest error any flow could have, since EIA's state accounts and border flows don't agree with each other. */
    least_error: number;
    simple_rule_error: number;
    /** Of the gas that companies filed over the state borders, the part that some line on the map could have carried there, and how far
     * the flows are from what each filed: with its border hidden, with every border hidden, and fitted to them all. */
    filed: { carried: number; error: number; physics_error: number; fitted_error: number };
    /** The same scores for years that had no part in how the model or the fit is set. */
    years: Record<string, { error: number; raw_error: number; physics_error: number; filed: { error: number; physics_error: number } }>;
    stations_on_lines: number;
    supposed: Record<string, number>;
    joined: Record<string, number>;
    joined_by_chance: Record<string, number>;
    /** For each distance in metres an end may be joined at: joins found from the last one out to it, and how many by chance. */
    bands: Record<Layer, [number, number, number][]>;
  };
}

/** What a gas line's company filed at a state border: one that this very line passes over, or else the nearest one, to the place picked,
 * where its lines leave the state that this one is in. */
export const filingAt = (filed: Filing[], net: Lines, link: number, x: number, y: number) => crossingAt(filed, (f) => Math.abs(f.filed), net, link, x, y);
/** And what its company's lines may carry over a border, found the same way. */
export const roomAt = (rooms: Room[], net: Lines, link: number, x: number, y: number) => crossingAt(rooms.filter((r) => r.border !== undefined), (r) => r.room, net, link, x, y);
function crossingAt<T extends { from: string; to: string; links?: number[] }>(all: T[], size: (f: T) => number, net: Lines, link: number, x: number, y: number): T | undefined {
  const state = net.states[net.state[link]!]!, own = all.filter((f) => f.from && f.links!.some((l) => net.company[l] === net.company[link]));
  const most = (all: T[]) => all.reduce<T | undefined>((best, f) => (best && size(best) >= size(f) ? best : f), undefined);
  const here = most(own.filter((f) => f.links!.includes(link)));
  if (here || !state) return here;
  const off = (l: number) => Math.min(...[net.starts[l]!, net.starts[l + 1]! - 1].map((k) => Math.hypot(net.points[2 * k]! - x, net.points[2 * k + 1]! - y)));
  let near: T | undefined, least = Infinity;
  for (const f of own) {
    if (f.from !== state && f.to !== state) continue;
    const d = Math.min(...f.links!.map(off));
    if (d < least) [near, least] = [f, d];
  }
  return near;
}

/** The most that a company's lines may carry between them over a border, m³/s. `own` is where the company's own report says so, having filed
 * more than EIA lists them for. `full` is whether they have no room left when they carry `over`, as the solver gives it, which holds them back
 * from a hundredth under the most. */
export function mostOver(file: FlowFile, r: Room, over: ArrayLike<number>): { most: number; own: boolean; full: boolean } {
  const most = file.arrays.room![r.border!]!;
  return { most, own: most > 1.001 * r.room * MMCFD, full: Math.abs(over[r.border!] ?? 0) > 0.99 * most };
}

/** The gas network as the solver takes it. Places are where gas enters, leaves, branches or is compressed; runs join them. */
export interface FlowFile {
  places: number;
  runs: number;
  links: number;
  a: Uint32Array;
  b: Uint32Array;
  flow: Float32Array;
  /** For each gas link: its run plus one (0 for none), whether it is drawn against it, and the resistance before it. */
  run: Uint32Array;
  sign: Uint8Array;
  before: Float32Array;
  k: Float32Array;
  /** Shaft horsepower of the stations listed at each place, plus one; 0 where there is none. */
  pumping: Uint32Array;
  /** The gas: density at standard conditions, kg/m³, and ZRT in the line, J/kg. */
  gas: { rho: number; zrt: number };
  arrays: Packed["arrays"];
  head: Packed["head"];
}
export function flowFile({ head, arrays }: Packed): FlowFile {
  return {
    places: head.places, runs: head.runs, links: head.links, gas: { rho: head.rho, zrt: head.zrt }, head, arrays,
    a: unsigned(arrays.a!), b: unsigned(arrays.b!), run: unsigned(arrays.run!), pumping: unsigned(arrays.pumping!),
    flow: arrays.flow as Float32Array, sign: arrays.sign as Uint8Array, before: arrays.before as Float32Array, k: arrays.k as Float32Array,
  };
}

/**
 * The plants the pipelines connect: what kinds there are, how each is marked, when it shows, and what its panel says. Kept
 * apart from the page so that it can be tested. scripts/national/sites.py writes the file, from the public lists it names.
 */
import type { Station } from "./data";

export type Kind = "compressors" | "stores" | "processing" | "lng" | "power" | "tanks" | "pumps" | "refineries" | "crackers" | "rail" | "reserve";
/** The shapes `signs.ts` can draw, by the number its shader knows them by. */
export const SHAPES = ["square", "round", "diamond", "triangle", "hexagon", "cross", "bar"] as const;
export type Shape = (typeof SHAPES)[number];

interface Mark {
  /** What the button says, and what one of them is called. */
  many: string;
  one: string;
  shape: Shape;
  colour: string;
  /** The size that is drawn as large as any, in the kind's own unit. One that big shows however far out the map is. */
  full: number;
  /** The least size that shows with the country across a desk's screen, and with a few states. All the rest show over one. */
  far: number;
  near: number;
}
/** In the order of the buttons: gas first, then oil. */
export const KINDS: Record<Kind, Mark> = {
  compressors: { many: "Compressors", one: "Compressor station", shape: "square", colour: "#e6fffa", full: 90_000, far: 55_000, near: 8_000 },
  stores: { many: "Gas stores", one: "Underground gas store", shape: "square", colour: "#ccd6db", full: 60_000, far: 0, near: 0 },
  processing: { many: "Gas plants", one: "Gas processing plant", shape: "triangle", colour: "#9df06f", full: 1_500, far: 400, near: 60 },
  lng: { many: "LNG", one: "LNG plant", shape: "diamond", colour: "#6fc8ff", full: 3_000_000, far: 900_000, near: 0 },
  power: { many: "Power plants", one: "Gas-fired power plant", shape: "cross", colour: "#fff3a8", full: 400, far: Infinity, near: 90 },
  tanks: { many: "Tank farms", one: "Tank farm", shape: "round", colour: "#ffb52e", full: 12_000_000, far: 4_000_000, near: 900_000 },
  pumps: { many: "Pumps", one: "Pump station", shape: "square", colour: "#ffa98a", full: 1, far: Infinity, near: Infinity },
  refineries: { many: "Refineries", one: "Oil refinery", shape: "hexagon", colour: "#ff6d5a", full: 500_000, far: 90_000, near: 0 },
  crackers: { many: "Ethylene plants", one: "Ethylene plant", shape: "hexagon", colour: "#d9a6ff", full: 1, far: Infinity, near: 0 },
  rail: { many: "Rail terminals", one: "Crude oil rail terminal", shape: "bar", colour: "#ffcbb0", full: 1, far: Infinity, near: Infinity },
  reserve: { many: "Oil reserve", one: "Strategic Petroleum Reserve", shape: "diamond", colour: "#ff8f4d", full: 70_000_000, far: 0, near: 0 },
};
export const ORDER = Object.keys(KINDS) as Kind[];
/**
 * The colour of a gas store in Canada. The American ones are drawn with the months, coloured by whether they give gas or take it.
 * Nobody publishes that of a store in Canada, so it has a colour that says neither, nor that it rests.
 */
export const QUIET = "#7f98a3";
export const tint = (s: Site) => (s.kind === "stores" ? QUIET : KINDS[s.kind].colour);
/** The order they are drawn in, where one plant's mark lies on another's: a refinery over the tanks and rails that serve it. */
const DRAWN: Kind[] = ["compressors", "stores", "pumps", "power", "rail", "tanks", "processing", "crackers", "refineries", "lng", "reserve"];

/** One kind as its file has it: a column for each thing known of it, and a number for the company. */
interface Listed {
  source: string;
  year: number;
  /** Where the plants outside that source's reach are from. Each of those has its source's place here, from 1, as `elsewhere`. */
  also?: { source: string; year: number }[];
  /** Records in the source, and how many of them were left out, by reason. */
  listed: number;
  left: Record<string, number>;
  count: number;
  name: string[];
  x: number[];
  y: number[];
  company?: number[];
  [column: string]: unknown;
}
export interface SitesFile {
  unit: number;
  kinds: Partial<Record<Kind, Listed>>;
  companies: string[];
}
export interface Site {
  kind: Kind;
  name: string;
  /** Metres on the map. */
  x: number;
  y: number;
  company: string;
  /** A state's code, or for one that is `elsewhere` the province and country written out. */
  state?: string;
  elsewhere?: number;
  town?: string;
  /** 0 when it stands where it's drawn, 1 within about a mile, 2 when only its town or ZIP code is known. */
  known: number;
  size?: number;
  holds?: string;
  ways?: string;
  cave?: boolean;
  caverns?: number;
  cracks?: number;
  took?: number;
  /** The most gas a store can give in a day, million cubic feet. */
  gives?: number;
  mw?: number;
  role?: string;
  tanks?: number;
  makes?: number;
  sends?: number;
  since?: number;
  units?: number;
  /** The line a compressor station stands on. */
  link?: number;
  source: string;
  year: number;
}

/** Whose word a compressor station's figures are, and of which year. */
export const STATIONS = {
  HIFLD: { source: "HIFLD compressor stations", year: 2022 },
  both: { source: "HIFLD compressor stations, with the power that EPA lists", year: 2023 },
  EPA: { source: "EPA’s greenhouse gas reports", year: 2023 },
  FERC: { source: "FERC’s permit for the line", year: 2017 },
  NPRI: { source: "Canada’s National Pollutant Release Inventory", year: 2025 },
};
/** Every plant in the file, and the compressor stations the map already knew, which their list numbers in tens of metres too. */
export function sites(file: SitesFile, stations: Station[]): Site[] {
  const out: Site[] = stations.map((s) => ({ kind: "compressors", name: s.name, x: s.x * 10, y: s.y * 10, company: s.company, known: 0, size: s.hp, units: s.units, link: s.link, ...STATIONS[s.from ?? "HIFLD"] }));
  for (const kind of DRAWN) {
    const list = file.kinds[kind];
    if (!list) continue;
    const { source, year, also, listed: _l, left: _f, count, company, ...columns } = list;
    const names = Object.keys(columns);
    for (let i = 0; i < count; i++) {
      const site: Record<string, unknown> = { kind, source, year, known: 0, company: company && company[i]! >= 0 ? file.companies[company[i]!]! : "" };
      for (const n of names) {
        const v = (columns[n] as unknown[])[i];
        if (v !== null && v !== undefined && v !== "" && v !== false) site[n] = v;
      }
      if (site.elsewhere) Object.assign(site, also![(site.elsewhere as number) - 1]);
      site.x = list.x[i]! * file.unit;
      site.y = list.y[i]! * file.unit;
      out.push(site as unknown as Site);
    }
  }
  return out;
}

/** The map's scales, pixels to a metre, at which a desk's screen shows the country, a few states and about one. */
export const COUNTRY = 1 / 6500, FEW = 1 / 2200, ONE = 1 / 700;
/**
 * How big a plant is, to draw it by. Outside the United States no list says how much gas a power plant burns, and of a few LNG
 * terminals not what they hold. Each counts as the middle one of the country's own does: 0.048 million cubic feet a day for
 * each megawatt, and 1,000 barrels held for each million cubic feet it can move in a day.
 */
const bulk = (s: Site) => s.size ?? (s.kind === "power" ? 0.048 * (s.mw ?? 0) : s.kind === "lng" ? 1000 * Math.max(s.makes ?? 0, s.sends ?? 0) : 0);
/** The scale from which a plant shows: 0 for the ones that always do. */
export function since(s: Site): number {
  // As the American ones do, which the map draws with its months.
  if (s.kind === "stores") return 0;
  const k = KINDS[s.kind], size = bulk(s);
  // The pump stations and rail terminals all come in together, between the two.
  return size >= k.full ? 0 : size >= k.far ? COUNTRY : size >= k.near ? FEW : ONE * 0.8;
}
/** How wide a plant's mark is at the scale where one state fills the screen, pixels. */
export const wideness = (s: Site) => 9 + 10 * Math.sqrt(Math.min(1, bulk(s) / KINDS[s.kind].full));
/** How much of that width is drawn at a scale. The shader in `signs.ts` works out the same. */
export const growth = (scale: number) => Math.max(0.48, Math.min(2, 1 + 0.26 * Math.log2(scale / ONE)));

/** Which kinds are on the map now. A reader who asks for a kind gets all of it, at any zoom. */
export class Shown {
  readonly off = new Set<Kind>();
  readonly all = new Set<Kind>();
  /** The scales from which each kind has something to show, and all of it. */
  private readonly spans = new Map<Kind, [first: number, last: number]>([["stores", [0, 0]]]);
  constructor(list: Site[]) {
    for (const s of list) {
      const [first, last] = this.spans.get(s.kind) ?? [Infinity, 0], at = since(s);
      this.spans.set(s.kind, [Math.min(first, at), Math.max(last, at)]);
    }
  }
  /** How a kind's button stands: down with all of it on the map, up with none, and between with only the biggest. */
  state(kind: Kind, scale: number): "true" | "mixed" | "false" {
    const [first, last] = this.spans.get(kind) ?? [Infinity, Infinity];
    if (this.off.has(kind)) return "false";
    return this.all.has(kind) || scale >= last ? "true" : scale >= first ? "mixed" : "false";
  }
  has(kind: Kind, scale: number) {
    return this.state(kind, scale) !== "false";
  }
  site(s: Site, scale: number) {
    return !this.off.has(s.kind) && (this.all.has(s.kind) || scale >= since(s));
  }
  /** Presses a kind's button: all of it comes, or, if all of it is there, goes. */
  press(kind: Kind, scale: number) {
    if (this.state(kind, scale) === "true") {
      this.off.add(kind);
      this.all.delete(kind);
    } else {
      this.off.delete(kind);
      this.all.add(kind);
    }
  }
}

/** The plant whose mark is nearest a place on the screen and within `reach` pixels of its edge, or −1. */
export function siteAt(list: Site[], shown: Shown, scale: number, sx: number, sy: number, reach: number, toScreen: (x: number, y: number) => [number, number]): number {
  let best = -1, near = reach;
  const grown = growth(scale) / 2;
  list.forEach((s, i) => {
    const [px, py] = toScreen(s.x, s.y), dx = Math.abs(px - sx), dy = Math.abs(py - sy);
    if (dx > 40 || dy > 40 || !shown.site(s, scale)) return;
    const d = Math.hypot(dx, dy) - wideness(s) * grown;
    if (d <= near) [best, near] = [i, d];
  });
  return best;
}

// One writer of numbers for each count of decimals. Making one is slow, and there are thousands of plants.
const writers = [0, 1, 2].map((maximumFractionDigits) => new Intl.NumberFormat("en-US", { maximumFractionDigits }));
const n = (v: number, digits = 0) => writers[digits]!.format(v);
export const barrels = (v: number) => (v >= 1e6 ? `${n(v / 1e6, 1)} million barrels` : `${n(v)} barrels`);
/** Million cubic feet a day, in words. */
export const cubic = (v: number) => (v >= 1000 ? `${n(v / 1000, 2)} billion ft³ a day` : `${n(v, v < 10 ? 1 : 0)} million ft³ a day`);
/** What a gas store holds, from million cubic feet. */
export const volume = (v: number) => (v < 1000 ? `${n(v)} million cubic feet` : `${n(v / 1000, v < 20_000 ? 1 : 0)} billion cubic feet`);
const joined = (words: string[]) => (words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words.at(-1)}` : (words[0] ?? ""));
const HOLDS: Record<string, string> = { c: "crude oil", f: "fuels", l: "propane and other gas liquids", b: "biofuel", a: "asphalt", k: "chemicals" };
const WAYS: Record<string, string> = { p: "pipeline", m: "water", r: "rail", t: "truck" };
const letters = (s: string | undefined, words: Record<string, string>) => joined([...(s ?? "")].map((c) => words[c]!));
const upper = (s: string) => s.slice(0, 1).toUpperCase() + s.slice(1);

/** What kind of LNG plant it is, and what that's for. */
const ROLES: Record<string, [one: string, what: string]> = {
  export: ["LNG export terminal", "Chills gas to −260 °F, where it turns to a liquid that ships can carry."],
  import: ["LNG import terminal", "Takes liquid gas off ships and warms it back into gas."],
  both: ["LNG terminal", "Chills gas into a liquid for ships, and can warm liquid from ships back into gas."],
  peak: ["LNG peak-shaving plant", "Keeps gas as a liquid for the coldest days, when the pipes alone can’t bring enough."],
  store: ["LNG store", "Keeps liquid gas and warms it back into gas where the pipes run short."],
  makes: ["LNG plant", "Chills gas into a liquid, to go by truck or into engines."],
};
/** Plants on the lists of refineries that are no ordinary one. */
const WORKS: Record<string, [one: string, what: string]> = {
  upgrader: ["Oil sands upgrader", "Makes the tar of the oil sands into a light crude that a refinery can take."],
  asphalt: ["Asphalt refinery", "Makes asphalt for roads and roofs of heavy crude."],
  simple: ["Oil refinery", "Boils crude oil apart, into what fuels, asphalt and lubricants are made from."],
  finishing: ["Oil products plant", "Finishes oils and fuels that other plants have begun."],
};
/** What a gas store is in, in the words the American ones have. */
const ROCKS: Record<string, string> = { field: "in a worn-out oil or gas field", salt: "in caverns washed out of salt" };
const WHAT: Partial<Record<Kind, string>> = {
  compressors: "Squeezes the gas back up to pressure, so that it can go on down the line.",
  processing: "Takes the liquids and water out of raw gas, and sends dry gas on to the pipelines.",
  power: "Burns gas to make electricity.",
  refineries: "Boils crude oil apart, and makes gasoline, diesel and jet fuel of it.",
  crackers: "Cracks ethane and other gas liquids into ethylene, which most plastics start from.",
  reserve: "The country’s emergency crude, in caverns dissolved out of salt deep underground.",
};

export interface About {
  kind: string;
  what: string;
  rows: [name: string, value: string][];
}
/** What a plant's panel says of it. Every value is the source's own. */
export function about(s: Site): About {
  const rows: [string, string][] = [], add = (name: string, value: string | undefined | false | 0) => value && rows.push([name, value]);
  let kind = KINDS[s.kind].one, what = WHAT[s.kind] ?? "";
  if (s.kind === "lng") {
    [kind, what] = ROLES[s.role!]!;
    add("Can turn gas to liquid", s.makes && cubic(s.makes));
    add("Can turn liquid to gas", s.sends && cubic(s.sends));
    add(s.tanks ? (s.tanks > 1 ? `Its ${s.tanks} tanks hold` : "Its tank holds") : "It can hold", s.size && barrels(s.size));
    add("In use since", s.since && String(s.since));
  } else if (s.kind === "tanks") {
    if (s.cave) kind = "Storage caverns";
    what = s.holds ? `Holds ${letters(s.holds, HOLDS)}.` : "Holds oil or fuel.";
    add(s.cave ? "Its caverns hold" : "Its tanks hold", s.size && barrels(s.size));
    add("Goes in and out by", s.ways && upper(letters(s.ways, WAYS)));
  } else if (s.kind === "pumps") what = `Pushes ${letters(s.holds, HOLDS) || "oil or fuel"} on down the line.`;
  else if (s.kind === "refineries") {
    if (s.role) [kind, what] = WORKS[s.role]!;
    add("Can take in", s.size && `${n(s.size)} barrels a day`);
    add("Can crack", s.cracks && `${n(s.cracks)} barrels a day`);
  } else if (s.kind === "processing") {
    add("Can handle", s.size && cubic(s.size));
    add("Took in", s.took && cubic(s.took));
  } else if (s.kind === "stores") {
    what = `Gas kept for the winter ${ROCKS[s.role ?? ""] ?? "underground"}.`;
    add("Holds when full", s.size && volume(s.size));
    add("Can give back", s.gives && cubic(s.gives));
  } else if (s.kind === "power") {
    add("Burns", s.size && cubic(s.size));
    add("Its gas units can make", s.mw && `${n(s.mw)} MW`);
  } else if (s.kind === "reserve") add(`Its ${s.caverns} caverns hold`, s.size && barrels(s.size));
  else if (s.kind === "rail") what = `Crude oil ${{ l: "went onto trains", u: "came off trains" }[s.ways ?? ""] ?? "went onto trains and came off them"} here in 2017 or 2018.`;
  else if (s.kind === "compressors") {
    const many = s.units && `${n(s.units)} compressor${s.units > 1 ? "s" : ""}`;
    if (s.size) add("Can give", `${n(s.size)} hp${many ? ` from ${many}` : ""}`);
    else add("Has", many);
  }
  return { kind, what, rows };
}
/** The one figure that goes in a tip beside the pointer. */
export function brief(s: Site): string {
  const { kind, rows } = about(s);
  return rows[0] && bulk(s) ? `${kind} · ${rows.find(([k]) => /[Hh]old|Can|Burns/.test(k))?.[1] ?? rows[0][1]}` : kind;
}
/** Where a plant is, in words. */
export function whereabouts(s: Site, states: Record<string, string>): string {
  const state = s.elsewhere ? s.state! : s.state ? (states[s.state] ?? { PR: "Puerto Rico", VI: "the US Virgin Islands", DC: "Washington, DC" }[s.state] ?? s.state) : "";
  return s.town && s.town !== s.name ? `${s.town}${state ? `, ${state}` : ""}` : state;
}

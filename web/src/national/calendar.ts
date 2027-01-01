/** The year by its months: the gas that goes in and comes out at every place, and what the country's stores do with theirs. */
import type { Packed } from "./data";

export const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** A gas store underground. Volumes are in million cubic feet. */
export interface Store {
  name: string;
  company: string;
  state: string;
  /** Metres on the map. */
  x: number;
  y: number;
  /** Gas it can give back when full. */
  holds: number;
  /** What it gives a day in each month, below zero where it takes gas in: its share of what EIA reports for its state. */
  net: number[];
  rock: string[];
  /** How deep it lies, from its shallowest to its deepest. */
  feet?: [number, number];
  since?: number;
}
/** The lower 48 on an average day of a month, in million cubic feet. */
export interface Nation {
  made: number;
  used: number;
  power: number;
  gave: number;
  took: number;
}
export interface Calendar {
  year: number;
  days: number[];
  nation: Nation[];
  stores: Store[];
  /** What each state's stores hold when full, and what was in them at the end of each month. */
  holds: Record<string, number>;
  stored: Record<string, number[]>;
  /** What is put in at each place in a month, 0 to 11, in standard cubic metres a second. A copy. */
  put(month: number): Float32Array;
  /** The push of each joint between the US network and Canada's in a month, which has it carry what EIA measured there. A copy. */
  push(month: number): Float32Array;
}

export function calendar({ head, arrays }: Packed, places: number): Calendar {
  const put = arrays.put as Float32Array, push = arrays.push as Float32Array, joints = push.length / 12;
  if (head.places !== places || put.length !== places * 12) throw Error("The calendar was built for another map.");
  const { year, days, nation, stores, holds, stored } = head;
  // The file gives each place its twelve months together.
  return { year, days, nation, stores: stores.map((s: Store) => ({ ...s, x: s.x * 10, y: s.y * 10 })), holds, stored, put: (m) => Float32Array.from({ length: places }, (_, p) => put[p * 12 + m]!), push: (m) => push.slice(m * joints, (m + 1) * joints) };
}

/** What storage gives the country on a day of a month, below zero where it takes gas in. */
export const drawn = (n: Nation) => n.gave - n.took;

/** Each month's column: how tall its gas used stands, how much of that came from storage, and how far what was stored hangs
 * below, all as shares of the tallest and the longest together. */
export function columns(nation: Nation[]) {
  const top = Math.max(...nation.map((n) => n.used)), under = Math.max(0, ...nation.map((n) => -drawn(n))), all = top + under;
  return nation.map((n) => ({ used: n.used / all, from: Math.max(0, drawn(n)) / all, into: Math.max(0, -drawn(n)) / all, floor: under / all }));
}

/** How full a state's stores were when a month ended, 0 to 1, or nothing where EIA doesn't say. */
export function full(c: Calendar, state: string, month: number) {
  const now = c.stored[state]?.[month], all = c.holds[state];
  return now === undefined || !all ? undefined : Math.min(1, now / all);
}

const ROCK: Record<string, string> = { "Hydrocarbon Reservoir": "a worn-out oil or gas field", "Aquifer Reservoir": "rock that held water", "Salt Cavern": "a cavern washed out of salt", "Other: Bedded Salt Cavern": "a cavern washed out of salt" };
/** What a store is, as a person would say it. */
export const rock = (s: Store) => [...new Set(s.rock.map((r) => ROCK[r] ?? "rock underground"))].join(" and ") || "rock underground";

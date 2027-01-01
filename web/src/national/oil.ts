/**
 * How fast the oil, fuel and gas liquids in each line move. Nobody reports that. But every company reports its barrel-miles
 * for the year, and its miles of pipe by size, which give what its pipes hold. The first over the second is how far the
 * average barrel goes in a day. Crude oil has each line's own flow instead, in crude.ts, and its panel shows the report beside it.
 */
import { type Facts, type Layer, LAYERS, type Lines } from "./data";
import { bore } from "./look";

/** Cubic metres in a barrel, metres in a mile. */
const BARREL = 0.158987294928, MILE = 1609.344;
/** A typical density, kg/m³, viscosity, Pa·s, and speed of sound, m/s, for each in a buried line. */
export const LIQUID: Record<Exclude<Layer, "gas">, { rho: number; mu: number; sound: number }> = {
  crude: { rho: 850, mu: 8e-3, sound: 1350 },
  products: { rho: 780, mu: 1.2e-3, sound: 1250 },
  hgl: { rho: 510, mu: 1.3e-4, sound: 800 },
};
/** The most API RP 14E allows a liquid in steel pipe, 15 feet a second. */
const FASTEST = 15 * 0.3048;
/** 100 miles in a year. A line in use isn't that slow, so a report that says so is in some other unit. */
const SLOWEST = (100 * MILE) / (365 * 86400);

export interface Moving {
  /** The average flow in one of the company's pipes, barrels a day, and the average speed of what it moves, m/s. */
  barrels: number;
  speed: number;
}
export const volume = (inches: number, strands: number, miles: number) => ((Math.PI / 4) * bore(inches) ** 2 * strands * miles * MILE) / BARREL;

/** What each company moves of each liquid, by `company * LAYERS.length + layer`, and how many reports no pipe could match. */
export function moving(net: Lines, facts: Facts): { of: Map<number, Moving>; reports: number; left: number } {
  const holds = new Map<number, [barrels: number, pipe: number]>();
  for (let i = net.gas; i < net.links; i++) {
    const at = net.company[i]! * LAYERS.length + net.layer[i]!, miles = net.miles[i]! / 1000, sum = holds.get(at) ?? [0, 0];
    // The build spread the barrel-miles over miles of pipe, and pipes side by side each have their own.
    holds.set(at, [sum[0] + volume(net.inches[i]!, net.strands[i]!, miles), sum[1] + miles * net.strands[i]!]);
  }
  const of = new Map<number, Moving>();
  let reports = 0;
  for (const [at, [held, pipe]] of holds) {
    const barrels = facts.companies[Math.floor(at / LAYERS.length)]!.barrels_a_day?.[LAYERS[at % LAYERS.length]!];
    if (!barrels) continue;
    reports++;
    const speed = (((barrels * pipe) / held) * MILE) / 86400;
    if (speed >= SLOWEST && speed <= FASTEST) of.set(at, { barrels, speed });
  }
  return { of, reports, left: reports - of.size };
}

/** The speed of the average barrel in every line whose company's report can be used, m/s. */
export function average(net: Lines, of: Map<number, Moving>): number {
  let carried = 0, held = 0;
  for (let i = net.gas; i < net.links; i++) {
    const m = of.get(net.company[i]! * LAYERS.length + net.layer[i]!), v = m ? volume(net.inches[i]!, net.strands[i]!, net.miles[i]!) : 0;
    held += v;
    carried += v * (m?.speed ?? 0);
  }
  return carried / held;
}

/** What the solver needs to work out friction in each line past the gas ones: speed, bore, density and viscosity in turn. */
export function liquids(net: Lines, of: Map<number, Moving>): Float64Array {
  const out = new Float64Array((net.links - net.gas) * 4);
  for (let i = net.gas; i < net.links; i++) {
    const m = of.get(net.company[i]! * LAYERS.length + net.layer[i]!), { rho, mu } = LIQUID[LAYERS[net.layer[i]!] as Exclude<Layer, "gas">];
    out.set([m?.speed ?? 0, bore(net.inches[i]!), rho, mu], (i - net.gas) * 4);
  }
  return out;
}

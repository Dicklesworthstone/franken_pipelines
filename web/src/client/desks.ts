/**
 * What each reader wants to know about the same line. Pressures, space and deliveries follow the
 * simulated line; the records are the synthetic examples used further down the page.
 */
import { fmt } from "./lib";
import { CELLS, type Line } from "./line";

export type Kind = "measured" | "reported" | "modelled" | "assumed" | "unseen" | "refused";
export interface State {
  line: Line;
  trip: boolean;
  offline: boolean;
}
export interface Pin {
  /** Where on the line, in 5-mile cells. */
  cell: number;
  label: string;
  read(s: State): [value: string, kind: Kind, tag: string];
}
const END = CELLS - 1;
const share = (s: State) => s.line.delivered / Math.max(1, s.line.demand);
const pressure = (cell: number, label: string): Pin => ({ cell, label, read: (s) => [`${fmt(s.line.psig(cell))} psig`, "measured", "Measured"] });
const says = (cell: number, label: string, value: string, kind: Kind, tag: string): Pin => ({ cell, label, read: () => [value, kind, tag] });

export const DESKS: Record<string, Pin[]> = {
  operator: [
    pressure(12, "Station 1"),
    pressure(24, "Station 2"),
    { cell: 36, label: "Station 3", read: (s) => [`${fmt(s.line.psig(36))} psig`, s.trip ? "refused" : "measured", s.trip ? "Shut down" : "Measured"] },
    { cell: 48, label: "Station 4", read: (s) => [`${fmt(s.line.psig(48))} psig`, "measured", "Measured"] },
    { cell: END, label: "Delivery", read: (s) => [`${s.offline ? "≈ " : ""}${fmt(s.line.psig(END))} psig`, s.offline ? "modelled" : "measured", s.offline ? "Modeled" : "Measured"] },
  ],
  shipper: [
    says(12, "You nominated", "25,000 Dth", "reported", "Reported"),
    says(24, "Fuel kept, 1.92%", "480 Dth", "reported", "Tariff"),
    { cell: 48, label: "Your imbalance", read: (s) => [`${fmt(24_520 - 24_520 * share(s))} Dth`, s.offline ? "modelled" : "measured", s.offline ? "Modeled" : "Measured"] },
    { cell: END, label: "Delivered to you", read: (s) => [`${s.offline ? "≈ " : ""}${fmt(24_520 * share(s))} Dth`, s.offline ? "modelled" : "measured", s.offline ? "Modeled" : "Measured"] },
  ],
  scheduler: [
    says(12, "Timely nominations", "due 1 p.m.", "reported", "Tariff"),
    { cell: 36, label: "Space through station 3", read: (s) => [s.trip ? "Under review" : `${fmt(Math.max(0, 1150 - s.line.demand))} MMcf`, s.trip ? "refused" : "modelled", s.trip ? "Shut down" : "Modeled"] },
    says(48, "This gas day", "23 hours", "measured", "Calendar"),
    { cell: END, label: "Delivery", read: (s) => [s.line.demand - s.line.delivered > 5 ? `short ${fmt(s.line.demand - s.line.delivered)} MMcf` : "as scheduled", s.offline ? "modelled" : "measured", s.offline ? "Modeled" : "Measured"] },
  ],
  rates: [
    says(12, "Rate being collected", "92¢ per Dth", "reported", "Reported"),
    says(24, "Final rate, expected", "78¢ to 85¢", "assumed", "Assumed"),
    says(48, "Refund reserve", "$6.00 million", "reported", "Reported"),
    says(END, "Reserve falls short", "Feb 15, 2028", "modelled", "Calculated"),
  ],
  accountant: [
    says(12, "Owed to vendors", "$195.00", "reported", "Posted"),
    says(24, "First entry, kept", "$120.00", "unseen", "Reversed"),
    says(36, "Station 3 repair, 864", "$115.00", "reported", "Posted"),
    says(END, "March close", "waiting on gas", "assumed", "Provisional"),
  ],
  agent: [
    says(12, "fpline anchor show", "one snapshot", "measured", "Current"),
    says(24, "heating value", "not usable", "refused", "206 Stale"),
    says(36, "next_actions", "get a new sample", "modelled", "Suggested"),
    { cell: END, label: "execution_authorized", read: () => ["false", "refused", "Always"] },
  ],
};

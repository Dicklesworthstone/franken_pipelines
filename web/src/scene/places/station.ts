/**
 * The compressor station: three gas engines, each driving a four-throw compressor, in one hall (web/machines/src/unit.rs).
 * The middle unit runs and is cut open; the hall's near roof and wall are left off so that it can be seen from the yard.
 */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { fence } from "../fence";
import { crewOf, lie, set, V, type Kit, type Place } from "../set";
import { Unit } from "../unit";

/** A unit's own frame within the hall's, whose floor is 0: along, up, and the pitch between units. */
const UNIT = { x: -4, y: 1.9, pitch: 9.9 } as const;
const YARD = -0.15;
const HEADER = { suction: 19.2, discharge: 22.4, end: 14.85 } as const;
const FENCE = { x: [-27, 36], z: [-34, 38] } as const;
const COOLER = { x: -16.2, disc: 4.42, at: 2.25, rpm: 300 } as const;
export interface Options {
  /** Leaves the whole hall standing, for a view from the air. */
  whole?: boolean;
}
export async function station(kit: Kit, o: Options = {}): Promise<Place> {
  const names = ["engine", "compressor", "hall", "unit-yard", "cooler", "separator", "switchgear", "side-gate"];
  const [engine, compressor, hall, yard, cooler, filter, office, side] = await Promise.all(names.map((n) => kit.model(n)));
  const group = new THREE.Group();
  const machine = kit.machines.open("unit");
  const live = new Unit(engine!, compressor!, machine);
  live.group.position.set(UNIT.x, UNIT.y, 0);
  group.add(live.group);
  for (const n of hall!.names) if (o.whole || n === "inside") set(hall!, n, group);
  for (const k of [-1, 0, 1]) {
    for (const n of yard!.names) if (o.whole || n !== "exhaust" || k !== 0) set(yard!, n, group, [UNIT.x, UNIT.y, k * UNIT.pitch]);
    if (k === 0) continue;
    // Standing by: the same machine at rest, posed once.
    const idle = kit.machines.open("unit");
    const one = new Unit(engine!, compressor!, idle);
    one.pose();
    one.group.position.set(UNIT.x, UNIT.y, k * UNIT.pitch);
    group.add(one.group);
  }
  const fans: THREE.Mesh[] = [];
  for (const k of [-1, 0, 1]) {
    const one = new THREE.Group();
    one.position.set(COOLER.x, YARD, k * UNIT.pitch);
    group.add(one);
    for (const n of cooler!.names) if (n !== "fan") set(cooler!, n, one);
    for (const z of [-COOLER.at, COOLER.at]) {
      const fan = set(cooler!, "fan", one, [0, COOLER.disc, z], z + k);
      if (k === 0) fans.push(fan);
    }
  }
  // Gas comes in at the north end of one header and leaves by the south end of the other.
  const gate = (x: number, z: number, turn: number) => {
    set(side!, "side-gate", group, [x, YARD, z], turn);
  };
  gate(HEADER.suction, -HEADER.end - 3.6, -Math.PI / 2);
  gate(HEADER.discharge, HEADER.end + 3.6, Math.PI / 2);
  set(side!, "cap", group, [HEADER.suction, YARD + 1.2, HEADER.end]);
  set(side!, "cap", group, [HEADER.discharge, YARD + 1.2, -HEADER.end], Math.PI);
  for (const n of filter!.names) set(filter!, n, group, [29, YARD, -20], Math.PI / 2);
  for (const n of office!.names) set(office!, n, group, [-4, YARD, 26.44], Math.PI / 2);
  for (const [x, z, t] of [[13, -18.5, 0.6], [13, 19.5, -0.6], [30, 2, Math.PI / 2]] as const) set(side!, "light", group, [x, YARD, z], t);
  const [[x0, x1], [z0, z1]] = [FENCE.x, FENCE.z];
  const links = fence([[[8, z1], [x0, z1], [x0, z0], [x1, z0], [x1, z1], [16, z1]]]);
  links.position.y = YARD;
  group.add(links);
  const hands = await crewOf([{ role: "operator", at: [-2.4, 0, -4.1], to: [-2.4, 1.9, -1.9], work: "tablet", seed: 52 }, { role: "engineer", at: [4.6, 0, 4.3], to: [1.6, 1.6, 1.6], work: "point", seed: 63 }], group);
  if (kit.settle) machine.step(0.4);
  live.pose();
  return {
    site: "station",
    group,
    level: 0,
    shadow: { reach: 42, at: [3, 0, 0] },
    grade(h) {
      this.level = lie(h, "station", [34, 36]);
      h.grade({ at: [SITES.station.at[0] + 4, SITES.station.at[1] + 2], half: [36, 41], blend: 34, level: this.level + YARD });
    },
    ink(pen) {
      pen.box("gravel", [(x0 + x1) / 2, (z0 + z1) / 2], x1 - x0 + 4, z1 - z0 + 4);
      pen.line("road", [[12, z1 - 8], [12, z1 + 30], [30, 110], [60, 200]], 6);
      pen.box("road", [12, 25], 9, 22);
    },
    keep: (x, z) => Math.abs(z - SITES.station.at[1] - 2) < 52 && Math.abs(x - SITES.station.at[0] - 4) < 46,
    marks: { station: V(UNIT.x + 1.6, UNIT.y + 2.4, 0) },
    step(seconds) {
      machine.step(seconds);
      live.pose();
      // Belt-driven from motors at a fixed speed, so nothing about them needs solving.
      for (const fan of fans) fan.rotation.y -= (seconds * COOLER.rpm * 2 * Math.PI) / 60;
      hands.step(seconds);
    },
  };
}

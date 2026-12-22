/**
 * A town's gate: two meter runs side by side, one in service and one shut in and ready, with the building that samples the
 * gas (web/machines/src/meter.rs). The meter in service is cut open so that its rotor and gears can be seen turning.
 */
import { SITES } from "../../land/land";
import { plan, RUN, VALVE } from "../../models/meter-plan";
import { fence } from "../fence";
import { Meter } from "../meter";
import { crewOf, lie, many, set, V, type Kit, type Place } from "../set";
import * as THREE from "three";

const SPARE = -2.6;
const FENCE = { x: [-13, 16], z: [-11, 9] } as const;
export async function gate(kit: Kit): Promise<Place> {
  const [meter, run, yard, filter, side] = await Promise.all(["meter", "meter-run", "gate-yard", "separator", "side-gate"].map((n) => kit.model(n)));
  const { train } = plan(kit.machines.shape("meter"));
  const group = new THREE.Group();
  const machine = kit.machines.open("meter");
  machine.set("open", 1);
  const live = new Meter(meter!, machine, train);
  live.group.position.set(0, RUN.height, 0);
  set(run!, "run", live.group);
  // The run beside it is shut in, its wheel wound down and nothing in it turning.
  const spare = new THREE.Group();
  spare.position.set(0, RUN.height, SPARE);
  set(run!, "run", spare);
  set(meter!, "whole", spare);
  set(meter!, "handwheel", spare, [VALVE.x, VALVE.gear.y, (VALVE.gear.teeth * VALVE.gear.module) / 2 + VALVE.gear.worm]);
  group.add(live.group, spare);
  for (const n of filter!.names) set(filter!, n, group, [-3, 0, -7]);
  set(yard!, "building", group, [11.4, 0, -4.4], Math.PI);
  set(yard!, "cabinet", group, [7.9, 0, 1.9]);
  set(side!, "light", group, [8.2, 0, 5.4], Math.PI / 2);
  many(side!, "post", group, [[-7.6, 0, 2.6], [-5.4, 0, 2.6], [-3.2, 0, 2.6]]);
  many(yard!, "marker", group, [[-15.5, 0, -2.2], [-15.5, 0, 0.8], [19, 0, -1.2], [-48, 0, -1], [52, 0, -1]]);
  set(yard!, "test post", group, [18.6, 0, 1.1]);
  set(yard!, "sign", group, [FENCE.x[1] - 7.4, 0, FENCE.z[1] + 0.08]);
  const [[x0, x1], [z0, z1]] = [FENCE.x, FENCE.z];
  group.add(fence([[[x1 - 6, z1], [x0, z1], [x0, z0], [x1, z0], [x1, z1], [x1 - 1.1, z1]]]));
  const hands = await crewOf([{ role: "engineer", at: [-1.55, 0, 1.5], to: [-0.62, 1.9, 0.4], work: "tablet", seed: 41 }, { role: "operator", at: [6.6, 0, 0.9], to: [4.9, 1.4, 0], work: "stand", seed: 8 }], group);
  if (kit.settle) machine.step(1);
  live.pose();
  return {
    site: "gate",
    group,
    level: 0,
    shadow: { reach: 22, at: [0, 0, -1] },
    grade(h) {
      this.level = lie(h, "gate", [14, 11]);
      h.grade({ at: SITES.gate.at, half: [22, 17], blend: 22, level: this.level });
    },
    ink(pen) {
      pen.box("gravel", [(x0 + x1) / 2, (z0 + z1) / 2], x1 - x0 + 3, z1 - z0 + 3);
      pen.line("gravel", [[x1 - 3.5, z1], [x1 - 3.5, 40], [60, 90], [160, 120]], 5);
      pen.line("mown", [[-200, 0], [x0 - 4, 0]], 16);
      pen.line("mown", [[x1 + 4, 0], [200, 0]], 16);
    },
    keep: (x, z) => Math.abs(z - SITES.gate.at[1]) < 26 && Math.abs(x - SITES.gate.at[0]) < 36,
    marks: { meter: V(0.05, RUN.height + 0.35, 0), transmitter: V(-0.62, RUN.height + 0.75, 0.45) },
    step(seconds) {
      machine.step(seconds);
      live.pose();
      hands.step(seconds);
    },
  };
}

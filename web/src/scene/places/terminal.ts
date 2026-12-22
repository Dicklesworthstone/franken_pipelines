/**
 * The products terminal: a tank farm in its dike, fed from the pipeline in batches, and the rack where trucks draw it
 * down (web/machines/src/terminal.rs). The tanks and the rack are one machine, seen from two sides.
 */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { fence } from "../fence";
import { Loader } from "../loader";
import { crewOf, lie, set, V, type Kit, type Place } from "../set";
import { Terminal } from "../terminal";

/** The dike's crest. It holds more than the largest tank: 112 x 108 m by 1.83 m, less the ground the other tanks take (NFPA 30). */
const DIKE = { x: [-70, 42], z: [-126, -18], high: 1.83, crest: 0.45 } as const;
const FLOAT = [8, -50] as const;
const FENCE = { x: [-84, 56], z: [-140, 34] } as const;
export async function terminal(kit: Kit): Promise<Place> {
  const names = ["tractor", "trailer", "rack", "tank", "gate-valve", "pumps", "cone-tank", "switchgear"];
  const [tractor, trailer, rack, tank, gate, pumps, cone, office] = await Promise.all(names.map((n) => kit.model(n)));
  const machine = kit.machines.open("terminal");
  const scene = new Terminal({ tractor: tractor!, trailer: trailer!, rack: rack!, tank: tank!, gate: gate! }, machine, { tank: V(FLOAT[0], 0, FLOAT[1]), gate: V(26, 1, -9), gateTurn: 0 });
  const group = scene.group;
  set(gate!, "risers", group, [26, 1, -9]);
  // Two cone-roof tanks for heavier products, and a second floating roof that waits for its batch.
  for (const [x, z, turn] of [[-42, -46, 0.35], [-46, -92, -0.2]] as const) for (const n of cone!.names) set(cone!, n, group, [x, 0, z], turn);
  const still = new THREE.Group();
  still.position.set(4, 0, -101);
  still.rotation.y = 0.12;
  group.add(still);
  for (const n of ["shell", "stair", "trim"]) set(tank!, n, still);
  const level = 5.2;
  set(tank!, "roof", still, [0, level, 0]);
  set(tank!, "product", still, [0, level - 0.02, 0]);
  set(tank!, "ladder", still, [19.4, 13.09, 0]).rotation.z = Math.asin((13.09 - level - 0.45) / 13);
  set(pumps!, "pumps", group, [-19, 0, -7.6], -Math.PI / 2);
  set(pumps!, "light", group, [-9.5, 0, -6]);
  set(pumps!, "light", group, [16, 0, 13], Math.PI);
  for (const n of office!.names) set(office!, n, group, [30, 0, 14], 0);
  const [x0, x1, z0, z1] = [...FENCE.x, ...FENCE.z];
  // Two gates on the road side, where the lane's ends come out.
  group.add(fence([[[-39, z1], [x0, z1], [x0, z0], [x1, z0], [x1, z1], [39, z1]], [[-29, z1], [29, z1]]].map((l) => l.map(([x, z]) => [x!, z!] as const))));
  const hands = await crewOf([{ role: "operator", at: [-2, 0, 2.2], to: [-0.1, 1, 1], work: "stand", seed: 15 }, { role: "engineer", at: [24.6, 0, -7.2], to: [26, 1.4, -9], work: "tablet", seed: 27 }], group);
  const loader = new Loader(hands.miners[0]!, scene);
  if (kit.settle) for (let i = 0; i < 60 * 9; i++) {
    machine.step(1 / 60);
    scene.pose(1 / 60);
    loader.step(1 / 60);
  }
  return {
    site: "terminal",
    group,
    level: 0,
    shadow: { reach: 62, at: [-8, 0, -30] },
    grade(h) {
      const at = SITES.terminal.at;
      this.level = lie(h, "terminal", [70, 60]);
      h.grade({ at: [at[0] - 14, at[1] - 52], half: [76, 92], blend: 46, level: this.level });
      // The dike, two metres run for each metre up.
      const { x, z, high, crest } = DIKE;
      for (let j = 0; j < h.count; j++)
        for (let i = 0; i < h.count; i++) {
          const [px, pz] = [h.at[0] - h.side / 2 + i * h.step - at[0], h.at[1] - h.side / 2 + j * h.step - at[1]];
          const inside = Math.min(px - x[0], x[1] - px, pz - z[0], z[1] - pz);
          const off = inside >= 0 ? inside : Math.hypot(Math.max(0, x[0] - px, px - x[1]), Math.max(0, z[0] - pz, pz - z[1]));
          const up = high - Math.max(0, off - crest) / 2;
          if (up > 0) h.h[j * h.count + i] = Math.max(h.h[j * h.count + i]!, this.level + up);
        }
    },
    ink(pen) {
      // The yard inside the dike is graveled; so is the ground round the pumps and the valve.
      const { x, z } = DIKE;
      pen.box("gravel", [(x[0] + x[1]) / 2, (z[0] + z[1]) / 2], x[1] - x[0] - 8, z[1] - z[0] - 8);
      pen.box("gravel", [-1, -9.5], 78, 9);
      // The lane: in from the road, a quarter turn, under the canopy, and out.
      const way = (z: number, wide: number) => {
        const line: [number, number][] = [];
        const r = 15 + z;
        for (let i = 0; i <= 12; i++) line.push([-19 - r * Math.cos((i / 12) * (Math.PI / 2)), 15 - r * Math.sin((i / 12) * (Math.PI / 2))]);
        pen.line("road", [[-19 - r, 120], ...line, ...line.map(([x, y]): [number, number] => [-x, y]).reverse(), [19 + r, 120]], wide);
      };
      way(0, 8.4);
      pen.box("road", [0, 4.2], 42, 16);
      pen.box("road", [30, 14], 14, 12);
      pen.line("road", [[-120, 122], [120, 122]], 7.3);
    },
    keep: (x, z) => x - SITES.terminal.at[0] > FENCE.x[0] - 9 && x - SITES.terminal.at[0] < FENCE.x[1] + 9 && z - SITES.terminal.at[1] > FENCE.z[0] - 9 && z - SITES.terminal.at[1] < 60,
    marks: { light: V(FLOAT[0], 13, FLOAT[1]), heavy: V(-42, 14.6, -46), blend: V(-19, 2.4, -8), truck: V(-4, 2.4, 1.2), canopy: V(0, 6.6, 4) },
    step(seconds) {
      machine.step(seconds);
      scene.pose(seconds);
      loader.step(seconds);
      hands.miners[1]!.update(Math.min(seconds, 0.1));
    },
  };
}

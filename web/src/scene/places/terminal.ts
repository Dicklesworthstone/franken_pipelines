/**
 * The products terminal: a tank farm in its dike, fed from the pipeline in batches, and the rack where trucks draw it
 * down (web/machines/src/terminal.rs). The tanks and the rack are one machine, seen from two sides.
 */
import * as THREE from "three";
import { DRAIN, LANES } from "../../models/drain-plan";
import { fence } from "../fence";
import { Loader } from "../loader";
import { crewOf, set, V, type Kit, type Place } from "../set";
import { Terminal } from "../terminal";
import { TERMINAL, YARDS } from "./yards";

const FLOAT = [8, -50] as const;
/** Where each pump's shaft runs, in the pumps' own frame. */
const SHAFTS = [0, 2.4, 4.8].map((z) => [-0.35, 0.95, z] as const);
const FENCE = TERMINAL.fence;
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
  const house = new THREE.Group();
  house.position.set(-19, 0, -7.6);
  house.rotation.y = -Math.PI / 2;
  group.add(house);
  set(pumps!, "pumps", house);
  // The pumps' shafts, which turn the way their casings widen.
  const spindles = SHAFTS.map((at, i) => ({ mesh: set(pumps!, "spindle", house, at), angle: machine.index(`pump${i + 1}.angle`) }));
  const spin = () => spindles.forEach(({ mesh, angle }) => (mesh.rotation.x = machine.value(angle)));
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
  spin();
  return {
    site: "terminal",
    group,
    level: 0,
    shadow: { reach: 62, at: [-8, 0, -30] },
    grade(h) {
      this.level = YARDS.terminal.grade(h);
    },
    ink: YARDS.terminal.ink,
    keep: YARDS.terminal.keep,
    cuts: LANES.drains.map((z) => ({ at: [0, z] as const, half: [LANES.reach + DRAIN.end, DRAIN.half] as const })),
    marks: { light: V(FLOAT[0], 13, FLOAT[1]), heavy: V(-42, 14.6, -46), blend: V(-19, 2.4, -20), truck: V(-4, 2.4, 1.2), canopy: V(0, 5.6, -5) },
    step(seconds) {
      machine.step(seconds);
      scene.pose(seconds);
      spin();
      loader.step(seconds);
      hands.miners[1]!.update(Math.min(seconds, 0.1));
    },
  };
}

/** What a place in the country is made of, and the helpers every place uses. Metres from the place's middle, y up. */
import * as THREE from "three";
import type { Heights, Land, Site } from "../land/land";
import { SITES } from "../land/land";
import type { Cut, Keep, Pen, Ready } from "./country";
import type { Planted } from "./forest";
import type { Machine, Machines } from "./machines";
import type { Model } from "./model";
import type { Miner, MinerRole, MinerWork } from "./workers";

export interface Kit {
  land: Land;
  machines: Machines;
  /** The wind over the whole country, which the trees share. */
  wind: Machine;
  model(name: string): Promise<Model>;
  /** The seconds a machine has run before anyone sees it, so that no scene opens on a cold start. */
  settle: boolean;
}
/** A place, ready to stand in the country. */
export interface Place {
  site: Site;
  group: THREE.Group;
  /** Height of its ground on the survey. The country is lowered by as much, so that 0 is the ground here. */
  level: number;
  /** Middle and half side of the square with true shadows. */
  shadow: { reach: number; at: [number, number, number] };
  grade?(this: Place, h: Heights): void;
  ink?(pen: Pen): void;
  keep?: Keep;
  cuts?: Cut[];
  trees?: readonly Planted[];
  paving?: Uint8Array;
  /** Other places whose ground is laid out too. */
  also?: Ready["also"];
  marks: Record<string, THREE.Vector3>;
  /** Advances the place's machines by so many of their own seconds and puts every part where they say. */
  step(seconds: number): void;
  /** How far the camera has gone along with what it films, in metres. */
  follow?(): THREE.Vector3;
}

export const V = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z);

/** Puts a still piece of a model in the group. */
export function set(model: Model, name: string, to: THREE.Object3D, at: readonly [number, number, number] = [0, 0, 0], turn = 0): THREE.Mesh {
  const mesh = model.mesh(name);
  mesh.position.set(...at);
  mesh.rotation.y = turn;
  to.add(mesh);
  return mesh;
}
/** One draw for a piece that stands in many places: x, y, z, turn about y, and its size. */
export function many(model: Model, name: string, to: THREE.Object3D, spots: readonly (readonly [number, number, number, number?, number?])[]): THREE.InstancedMesh {
  const mesh = model.copies(name, spots.length);
  const [m, q, s] = [new THREE.Matrix4(), new THREE.Quaternion(), V()];
  spots.forEach(([x, y, z, turn = 0, size = 1], i) => mesh.setMatrixAt(i, m.compose(V(x, y, z), q.setFromAxisAngle(V(0, 1, 0), turn), s.setScalar(size))));
  mesh.instanceMatrix.setUsage(THREE.StaticDrawUsage);
  mesh.instanceMatrix.needsUpdate = true;
  mesh.computeBoundingSphere();
  to.add(mesh);
  return mesh;
}
/** Middle height of the ground a place stands on, from a ring of soundings round it. */
export function lie(h: Heights, site: Site, half: readonly [number, number]): number {
  const at = SITES[site].at;
  let sum = 0;
  for (let i = -4; i <= 4; i++) for (let j = -4; j <= 4; j++) sum += h.height(at[0] + (i / 4) * half[0], at[1] + (j / 4) * half[1]);
  return sum / 81;
}

export interface Hand {
  role: MinerRole;
  at: [number, number, number];
  /** Where they look, and what they do about it. */
  to: [number, number, number];
  work: MinerWork;
  seed: number;
}
/** People at their work. Loads the figures only where there are any. */
export async function crewOf(hands: Hand[], to: THREE.Object3D): Promise<{ miners: Miner[]; step(dt: number): void }> {
  const { makeMiner } = await import("./workers");
  const miners = hands.map((h) => {
    const one = makeMiner({ role: h.role, seed: h.seed, detail: 1, lamp: false, respirator: false });
    one.group.position.set(...h.at);
    to.add(one.group);
    const target = V(...h.to);
    one.face(target);
    if (h.work !== "stand") one.work(h.work, target);
    // Let each settle into the work before being seen.
    for (let i = 0; i < 90; i++) one.update(1 / 30);
    return one;
  });
  return {
    miners,
    step(dt) {
      for (const one of miners) one.update(Math.min(dt, 0.1));
    },
  };
}

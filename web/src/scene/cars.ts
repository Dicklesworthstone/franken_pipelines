/** Cars, parked and driving: many to a draw, each with its own paint, sitting on the ground as its four wheels find it. */
import * as THREE from "three";
import type { Model } from "./model";

export const CARS = ["saloon", "sport", "pickup", "estate"] as const;
export type CarName = (typeof CARS)[number];
/** Whole, with wheels that turn; or cut for a view across a street, or from a hundred metres off. */
export type Size = "near" | "far" | "small";
export interface Car {
  kind: CarName;
  size: Size;
  colour: string;
}
/** Colours as common as they are on American roads: white, black, grey and silver make up four cars in five. */
const COLOURS: [string, number][] = [["#dfe0dd", 0.28], ["#0d0e10", 0.21], ["#54585c", 0.2], ["#a3a7aa", 0.1], ["#1d3a62", 0.1], ["#7d1a1c", 0.07], ["#6d5c47", 0.02], ["#2b4031", 0.02]];
export const colourOf = (r: number) => {
  for (const [c, share] of COLOURS) if ((r -= share) < 0) return c;
  return COLOURS[0]![0];
};

const [AHEAD, LEFT, UP] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
const [BODY, WHEEL, ROLLED] = [new THREE.Matrix4(), new THREE.Matrix4(), new THREE.Matrix4()];

export class Cars {
  readonly group = new THREE.Group();
  private readonly slots: { body: THREE.InstancedMesh; rest: THREE.InstancedMesh; wheel?: THREE.InstancedMesh; at: number; kind: CarName }[] = [];
  private readonly axles = new Map<CarName, THREE.Matrix4[]>();
  constructor(
    private readonly model: Pick<Model, "copies" | "marks">,
    cars: readonly Car[],
  ) {
    const alike = new Map<string, number[]>();
    cars.forEach((c, i) => {
      const key = c.size === "near" ? c.kind : `${c.kind} ${c.size}`;
      alike.set(key, [...(alike.get(key) ?? []), i]);
    });
    const tint = new THREE.Color();
    for (const [key, list] of alike) {
      const kind = cars[list[0]!]!.kind;
      const body = model.copies(`${key} body`, list.length);
      const rest = model.copies(`${key} rest`, list.length);
      const wheel = key === kind ? model.copies(`${kind} wheel`, 4 * list.length) : undefined;
      list.forEach((i, at) => {
        body.setColorAt(at, tint.set(cars[i]!.colour));
        this.slots[i] = { body, rest, wheel, at, kind };
      });
      for (const mesh of [body, rest, wheel]) {
        if (!mesh) continue;
        mesh.frustumCulled = false;
        this.group.add(mesh);
      }
    }
    for (const kind of CARS) {
      const ends = [this.axle(kind, "front"), this.axle(kind, "rear")];
      // A wheel's outer face looks toward +x, so those on the right are turned about.
      this.axles.set(kind, ends.flatMap((p) => [new THREE.Matrix4().makeTranslation(p.x, p.y, p.z), new THREE.Matrix4().makeRotationY(Math.PI).setPosition(-p.x, p.y, p.z)]));
    }
  }
  /** Half the track, the wheels' radius, and how far the axle is from the middle of the wheelbase. */
  axle(kind: CarName, end: "front" | "rear"): THREE.Vector3 {
    return this.model.marks[`${kind} ${end}`]!;
  }
  /** Stands a car on the ground, heading `turn` from +x toward +z, its wheels rolled through `spin`. */
  put(i: number, height: (x: number, z: number) => number, x: number, z: number, turn: number, spin = 0) {
    const { body, rest, wheel, at, kind } = this.slots[i]!;
    const [front, rear] = [this.axle(kind, "front"), this.axle(kind, "rear")];
    const [c, s] = [Math.cos(turn), Math.sin(turn)];
    // The car's left is a quarter turn from its heading, toward +x when it heads for +z.
    const under = (along: number, left: number) => height(x + c * along + s * left, z + s * along - c * left);
    const [fl, fr, rl, rr] = [under(front.z, front.x), under(front.z, -front.x), under(rear.z, rear.x), under(rear.z, -rear.x)];
    AHEAD.set(c, (fl + fr - rl - rr) / 2 / (front.z - rear.z), s).normalize();
    LEFT.set(s, (fl + rl - fr - rr) / 4 / front.x, -c);
    UP.crossVectors(AHEAD, LEFT).normalize();
    LEFT.crossVectors(UP, AHEAD);
    BODY.makeBasis(LEFT, UP, AHEAD).setPosition(x, (fl + fr + rl + rr) / 4, z);
    body.setMatrixAt(at, BODY);
    rest.setMatrixAt(at, BODY);
    body.instanceMatrix.needsUpdate = rest.instanceMatrix.needsUpdate = true;
    if (!wheel) return;
    this.axles.get(kind)!.forEach((axle, k) => wheel.setMatrixAt(at * 4 + k, WHEEL.multiplyMatrices(BODY, axle).multiply(ROLLED.makeRotationX(k % 2 ? -spin : spin))));
    wheel.instanceMatrix.needsUpdate = true;
  }
}

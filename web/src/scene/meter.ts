/** The turbine meter and its valve, every part turned by what the solver says of it (web/machines/src/meter.rs). */
import * as THREE from "three";
import { COUNTER, LEVEL, shafts, VALVE } from "../models/meter-plan";
import type { Machine } from "./machines";
import type { Model } from "./model";

export class Meter {
  readonly group = new THREE.Group();
  private readonly turning: { mesh: THREE.Mesh; axis: "x" | "y"; at: number }[] = [];
  private readonly digits: THREE.InstancedMesh;
  private readonly digitAt: number[];
  private readonly first: THREE.Vector3;
  private readonly m = new THREE.Matrix4();
  constructor(
    model: Model,
    readonly machine: Machine,
    train: number[][],
  ) {
    const add = (name: string, at?: [number, number, number]) => {
      const mesh = model.mesh(name);
      mesh.castShadow = mesh.receiveShadow = true;
      if (at) mesh.position.set(...at);
      this.group.add(mesh);
      return mesh;
    };
    const turns = (name: string, axis: "x" | "y", at: [number, number, number], channel = name) => this.turning.push({ mesh: add(name, at), axis, at: machine.index(channel) });
    for (const name of ["body", "studs", "head", "valve", "gearbox"]) add(name);
    const s = shafts(train);
    turns("rotor", "x", [0, 0, 0]);
    turns("worm", "y", s.worm);
    turns("second", "y", s.second);
    turns("third", "y", s.third);
    turns("index", "y", s.index);
    turns("counter", "x", [s.index[0], LEVEL.counter, s.index[2]], "index");
    turns("ball", "y", [VALVE.x, 0, 0]);
    turns("handwheel", "x", [VALVE.x, VALVE.gear.y, (VALVE.gear.teeth * VALVE.gear.module) / 2 + VALVE.gear.worm], "wheel");
    this.first = new THREE.Vector3(s.index[0] + COUNTER.last, LEVEL.counter, s.index[2]);
    this.digits = model.copies("digit", COUNTER.count);
    this.digits.frustumCulled = false;
    this.group.add(this.digits);
    this.digitAt = Array.from({ length: COUNTER.count }, (_, k) => machine.index(`digit${k}`));
    this.pose();
  }
  /** Puts every part where the solver has it now. */
  pose() {
    for (const { mesh, axis, at } of this.turning) mesh.rotation[axis] = this.machine.value(at) % (Math.PI * 2);
    this.digitAt.forEach((at, k) => {
      // A figure faces the window, which leans back 52 degrees from upright.
      this.m.makeRotationX((this.machine.value(at) * Math.PI) / 5 - (52 * Math.PI) / 180);
      this.m.setPosition(this.first.x - k * COUNTER.pitch, this.first.y, this.first.z);
      this.digits.setMatrixAt(k, this.m);
    });
    this.digits.instanceMatrix.needsUpdate = true;
  }
}

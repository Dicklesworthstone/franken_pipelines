/** The person at a machine's controls: on the sprung seat, each hand closed round its stick, eyes on the work. */
import * as THREE from "three";
import { SEAT } from "../models/spread-plan";
import type { Model } from "./model";
import { DEG, newPose, sgn, SIDES, standPose, V, type Cohort } from "./people";
import { makeMiner, type MinerRole } from "./workers";

/** As far as a stick leans, radians. */
const FULL = 0.32;

export class Driver {
  /** Stands in the frame that carries the seat: +x the way the machine faces, z to the driver's right. */
  readonly group = new THREE.Group();
  private readonly staff;
  private readonly sticks: THREE.Mesh[];
  private readonly pose = newPose();
  private readonly gaze = V(6, 1, 0);
  private readonly eyes = V(6, 1, 0);
  /** How each stick leans, left then right: ahead and to the right; and how it is being asked to. */
  private readonly lean = [0, 0, 0, 0];
  private readonly want = [0, 0, 0, 0];
  private time: number;
  constructor(
    model: Model,
    private readonly seat: { readonly at: readonly [number, number, number]; readonly floor: number },
    o: { seed: number; role?: MinerRole; cohort?: Cohort },
  ) {
    const [x, y, z] = seat.at;
    this.staff = makeMiner({ role: o.role ?? "operator", seed: o.seed, cohort: o.cohort, detail: 1, lamp: false, respirator: false }).staff;
    this.staff.place(x, z, Math.PI / 2);
    this.staff.group.position.y = seat.floor;
    this.sticks = [-1, 1].map((s) => {
      const mesh = model.mesh("stick");
      mesh.position.set(x + SEAT.stick[0], y + SEAT.stick[1], z + s * SEAT.stick[2]);
      return mesh;
    });
    this.group.add(this.staff.group, ...this.sticks);
    this.time = o.seed * 2.3;
    this.step(0);
  }
  /** Leans a stick (0 the left, 1 the right) ahead and to the right, each from -1 to 1. */
  hold(stick: 0 | 1, ahead: number, right: number) {
    this.want[stick * 2] = Math.tanh(ahead) * FULL;
    this.want[stick * 2 + 1] = Math.tanh(right) * FULL;
  }
  /** What to watch, in the frame the seat is in. */
  look(at: THREE.Vector3) {
    this.gaze.copy(at);
  }
  step(seconds: number) {
    this.time += seconds;
    const { staff, pose: p, time: t, lean, want } = this;
    const { B } = staff;
    // A hand moves its stick in about a tenth of a second; the eyes follow the work more slowly.
    const quick = seconds ? 1 - Math.exp(-seconds / 0.1) : 1;
    for (let i = 0; i < 4; i++) lean[i] = lean[i]! + (want[i]! - lean[i]!) * quick;
    this.eyes.lerp(this.gaze, seconds ? 1 - Math.exp(-seconds / 0.35) : 1);

    const high = this.seat.at[1] - this.seat.floor;
    const breath = Math.sin((t * 2 * Math.PI) / 4.3);
    standPose(staff, t, p);
    p.pelvis.set(0, high - 0.02 + 0.086 * B.s, -0.07 * B.s);
    p.roll = p.yaw = p.side = 0;
    p.tilt = -9 * DEG;
    p.flex = 9 * DEG + 0.006 * breath;
    p.clav = [0.02 + 0.006 * breath, 0.03, 0.02 + 0.006 * breath, 0.03];
    SIDES.forEach((side, i) => {
      const out = sgn(side);
      const foot = p.feet[i]!;
      foot.pos.set(out * 0.13 * B.s, B.ankY, 0.47 * B.s + (i ? 0.03 : -0.02));
      foot.quat.setFromAxisAngle(V(0, 1, 0), out * 8 * DEG);
      foot.toe = 0;
      const [ahead, right] = [lean[i * 2]!, lean[i * 2 + 1]!];
      this.sticks[i]!.rotation.set(right, 0, -ahead);
      // The body faces +z with its left at +x, so the machine's right is the body's -x.
      const up = V(-Math.sin(right), Math.cos(ahead) * Math.cos(right), Math.sin(ahead)).normalize();
      const a = p.arms[i]!;
      a.ik = 1;
      a.roll = 25 * DEG;
      a.spinMax = 0;
      a.grip = "bar";
      a.pos.set(out * SEAT.stick[2], high + SEAT.stick[1], SEAT.stick[0]).addScaledVector(up, SEAT.grip);
      a.a.copy(up);
      a.b.set(-out, 0, 0.25).addScaledVector(up, out * up.x).normalize();
      a.pole.set(out * 0.5, -0.8, -0.35).normalize();
      a.shape = "bar";
      a.close = 1;
      a.radius = 0.02;
    });
    staff.toBody(V(this.eyes.x, this.eyes.y - this.seat.floor, this.eyes.z), p.gaze);
    staff.pose(p);
  }
}

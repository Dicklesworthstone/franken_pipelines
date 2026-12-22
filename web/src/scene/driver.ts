/**
 * The person at a machine's controls, on the sprung seat with eyes on the work: an operator with a hand closed round each
 * stick, or a trucker feeding a steering wheel through both hands.
 */
import * as THREE from "three";
import { SEAT } from "../models/spread-plan";
import { belt, LAP, ROAD } from "./belt";
import type { Model } from "./model";
import { DEG, newPose, plainDress, sgn, SIDES, Staff, standPose, V, type ArmPose, type Cohort } from "./people";
import { makeMiner, type MinerRole } from "./workers";

/** As far as a stick leans, radians. */
const FULL = 0.32;
/** How far round the rim a hand goes before it lets the wheel slide, radians. */
const FEED = 0.6;

/** A steering wheel: its middle in the seat's frame, its rim, and how far its axis leans back to the driver. */
export interface Wheel {
  readonly at: readonly [number, number, number];
  readonly r: number;
  readonly rim: number;
  readonly tilt: number;
}

export class Driver {
  /** Stands in the frame that carries the seat: +x the way the machine faces, z to the driver's right. */
  readonly group = new THREE.Group();
  private readonly staff;
  private readonly belt: THREE.Group;
  private readonly sticks: THREE.Mesh[] = [];
  private readonly rim: THREE.Mesh | undefined;
  private readonly wheel: Wheel | undefined;
  private turned = 0;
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
    o: { seed: number; role?: MinerRole; cohort?: Cohort; wheel?: Wheel },
  ) {
    const [x, y, z] = seat.at;
    // A trucker wears plain work clothes; an operator is dressed for the site.
    this.staff = o.wheel ? new Staff(o.cohort ?? "p50", 1, { seed: o.seed, dress: plainDress(o.seed) }) : makeMiner({ role: o.role ?? "operator", seed: o.seed, cohort: o.cohort, detail: 1, lamp: false, respirator: false }).staff;
    this.staff.place(x, z, Math.PI / 2);
    this.staff.group.position.y = seat.floor;
    this.group.add(this.staff.group);
    if (o.wheel) {
      this.wheel = o.wheel;
      const column = new THREE.Group();
      column.position.set(...o.wheel.at);
      column.rotation.z = o.wheel.tilt;
      this.rim = model.mesh("wheel");
      column.add(this.rim);
      this.group.add(column);
    } else
      for (const s of [-1, 1]) {
        const mesh = model.mesh("stick");
        mesh.position.set(x + SEAT.stick[0], y + SEAT.stick[1], z + s * SEAT.stick[2]);
        this.sticks.push(mesh);
        this.group.add(mesh);
      }
    this.time = o.seed * 2.3;
    this.step(0);
    // Buckled up once seated: nothing the hands do moves the hips.
    this.belt = belt(this.staff, seat.at, o.wheel ? ROAD : LAP);
    this.group.add(this.belt);
  }
  /** Leans a stick (0 the left, 1 the right) ahead and to the right, each from -1 to 1. */
  hold(stick: 0 | 1, ahead: number, right: number) {
    this.want[stick * 2] = Math.tanh(ahead) * FULL;
    this.want[stick * 2 + 1] = Math.tanh(right) * FULL;
  }
  /** Turns the steering wheel to `angle`, clockwise as the driver sees it. */
  steer(angle: number) {
    this.turned = angle;
  }
  /** Whether anyone is in the seat. */
  set here(yes: boolean) {
    this.staff.group.visible = this.belt.visible = yes;
  }
  /** What to watch, in the frame the seat is in. */
  look(at: THREE.Vector3) {
    this.gaze.copy(at);
  }
  /**
   * A hand on the rim. The two feed the wheel through as drivers are taught to: while one closes and carries the rim
   * round, the other slides back along it, each a mirror of the other, and then they change over.
   */
  private feed(a: ArmPose, out: number, wheel: Wheel) {
    const t = THREE.MathUtils.euclideanModulo(this.turned + FEED, 4 * FEED);
    const carried = out * (t < 2 * FEED ? t - FEED : 3 * FEED - t);
    const [s, c] = [Math.sin(carried), Math.cos(carried)];
    const [lean, stand] = [Math.sin(wheel.tilt), Math.cos(wheel.tilt)];
    const [x, , z] = this.seat.at;
    // From the wheel's own frame (x away from the driver along the rim's plane, y up its axis) to the body's.
    const turn = (px: number, py: number, pz: number, to: THREE.Vector3) => to.set(-pz, px * lean + py * stand, px * stand - py * lean);
    turn(out * wheel.r * s, 0, -out * wheel.r * c, a.pos);
    a.pos.add(V(-(wheel.at[2] - z), wheel.at[1] - this.seat.floor, wheel.at[0] - x));
    turn(c, 0, s, a.a);
    turn(-out * s, -0.3, out * c, a.b);
    a.b.addScaledVector(a.a, -a.a.dot(a.b)).normalize();
    a.radius = wheel.rim;
  }
  step(seconds: number) {
    this.time += seconds;
    if (this.rim) this.rim.rotation.y = -this.turned;
    if (!this.staff.group.visible) return;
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
      const a = p.arms[i]!;
      a.ik = 1;
      a.roll = 25 * DEG;
      a.spinMax = 0;
      a.grip = "bar";
      a.pole.set(out * 0.5, -0.8, -0.35).normalize();
      a.shape = "bar";
      a.close = 1;
      if (this.wheel) {
        this.feed(a, out, this.wheel);
        return;
      }
      const [ahead, right] = [lean[i * 2]!, lean[i * 2 + 1]!];
      this.sticks[i]!.rotation.set(right, 0, -ahead);
      // The body faces +z with its left at +x, so the machine's right is the body's -x.
      const up = V(-Math.sin(right), Math.cos(ahead) * Math.cos(right), Math.sin(ahead)).normalize();
      a.pos.set(out * SEAT.stick[2], high + SEAT.stick[1], SEAT.stick[0]).addScaledVector(up, SEAT.grip);
      a.a.copy(up);
      a.b.set(-out, 0, 0.25).addScaledVector(up, out * up.x).normalize();
      a.radius = 0.02;
    });
    staff.toBody(V(this.eyes.x, this.eyes.y - this.seat.floor, this.eyes.z), p.gaze);
    staff.pose(p);
  }
}

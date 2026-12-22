/**
 * The person who couples the hoses at the loading rack. Their hands stay on the coupler wherever the solver has it, and
 * their feet are planted: a foot lifts only when the body has turned or moved too far from it.
 */
import * as THREE from "three";
import { barGrips, fitHips, newPose, standPose, TOE_OUT, type Staff } from "./people";
import { inHand, STAND, swing, type Terminal } from "./terminal";
import type { Miner } from "./workers";

/** Out of the lane, between the island's end posts, while a truck is moving. */
const REFUGE = new THREE.Vector2(-2.0, 2.2);
const Y = new THREE.Vector3(0, 1, 0);
const ease = (t: number) => {
  const x = Math.min(1, Math.max(0, t));
  return x * x * (3 - 2 * x);
};
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));

interface Foot {
  at: THREE.Vector2;
  yaw: number;
  from: THREE.Vector2;
  yawFrom: number;
  /** Seconds into a step, or -1 while planted. */
  step: number;
}

export class Loader {
  private readonly staff: Staff;
  private readonly body = REFUGE.clone();
  private yaw = 0;
  private readonly feet: [Foot, Foot];
  private clock = 0;
  private readonly p = newPose();
  constructor(
    miner: Miner,
    private readonly terminal: Terminal,
  ) {
    this.staff = miner.staff;
    const foot = (s: number): Foot => ({ at: this.home(s), yaw: s * TOE_OUT, from: new THREE.Vector2(), yawFrom: 0, step: -1 });
    this.feet = [foot(1), foot(-1)];
  }
  /** Where a foot belongs under the body as it now stands: the left at +1. */
  private home(side: number, lead = new THREE.Vector2()): THREE.Vector2 {
    const h = side * this.staff.B.standHalf;
    return new THREE.Vector2(this.body.x + Math.cos(this.yaw) * h + lead.x, this.body.y - Math.sin(this.yaw) * h + lead.y);
  }
  step(dt: number) {
    const { staff, terminal, feet } = this;
    this.clock += dt;
    const truck = terminal.loading;
    const hose = truck?.hose ?? 0;
    const waiting = terminal.trucks.some((t) => t.standing);
    const spot = (k: number) => terminal.stand(Math.max(0, k));
    const [k, u] = inHand(hose);
    // Between hoses the loader steps along to the next one and turns back to the island.
    const along = ease(u / 0.16);
    const goal = waiting ? new THREE.Vector2(spot(k - 1) + (spot(k) - spot(k - 1)) * along, STAND) : REFUGE;
    const way = goal.clone().sub(this.body);
    const pace = Math.min(1.25, way.length() / Math.max(dt, 1e-3));
    const go = way.lengthSq() > 1e-9 ? way.normalize().multiplyScalar(pace) : way.set(0, 0);
    this.body.addScaledVector(go, dt);
    // Angles run from +x towards +z on the plan; a body's own yaw runs from +z towards +x.
    const angle = hose > 0 ? (k > 0 && u < 0.16 ? -Math.PI / 2 + Math.PI * along : swing(u).angle) : Math.PI / 2;
    const face = !waiting && go.length() > 0.3 ? Math.atan2(go.x, go.y) : Math.PI / 2 - angle;
    this.yaw = hose > 0 ? face : this.yaw + wrap(face - this.yaw) * Math.min(1, dt * 5);

    for (let i = 0; i < 2; i++) {
      const [f, other] = [feet[i]!, feet[1 - i]!];
      const side = i === 0 ? 1 : -1;
      const home = this.home(side, go.clone().multiplyScalar(0.2));
      const toe = this.yaw + side * TOE_OUT;
      if (f.step < 0 && other.step < 0 && (f.at.distanceTo(home) > 0.13 || Math.abs(wrap(toe - f.yaw)) > 0.42)) {
        f.from.copy(f.at);
        f.yawFrom = f.yaw;
        f.step = 0;
      }
      if (f.step >= 0) {
        f.step += dt;
        const t = ease(f.step / 0.3);
        f.at.copy(f.from).lerp(home, t);
        f.yaw = f.yawFrom + wrap(toe - f.yawFrom) * t;
        if (f.step >= 0.3) f.step = -1;
      }
    }

    staff.place(this.body.x, this.body.y, this.yaw);
    staff.group.updateMatrixWorld();
    const p = standPose(staff, this.clock, this.p);
    feet.forEach((f, i) => {
      const lift = f.step >= 0 ? Math.sin(Math.PI * Math.min(1, f.step / 0.3)) : 0;
      const [dx, dz] = [f.at.x - this.body.x, f.at.y - this.body.y];
      const [c, s] = [Math.cos(this.yaw), Math.sin(this.yaw)];
      p.feet[i]!.pos.set(dx * c - dz * s, staff.B.ankY + 0.07 * lift, dx * s + dz * c);
      p.feet[i]!.quat.setFromAxisAngle(Y, wrap(f.yaw - this.yaw));
    });
    // Over the feet, however they stand.
    p.pelvis.x += (p.feet[0]!.pos.x + p.feet[1]!.pos.x) * 0.25;
    p.pelvis.z += (p.feet[0]!.pos.z + p.feet[1]!.pos.z) * 0.25;
    if (truck && u > 0.12 && u < 0.97) {
      const [face, way] = [new THREE.Vector3(), new THREE.Vector3()];
      terminal.coupler(k, truck, face, way);
      // The grab bar runs across the coupler's tail.
      const bar = this.local(face.clone().addScaledVector(way, -0.2));
      const turn = Math.atan2(way.x, way.z) - this.yaw;
      barGrips(staff, p, bar, new THREE.Quaternion().setFromAxisAngle(Y, turn), 0.115, 0.011);
      const hold = ease((u - 0.12) / 0.06) * (1 - ease((u - 0.9) / 0.07));
      for (const arm of p.arms) arm.ik = hold;
      p.flex += 0.16 * hold;
      p.tilt += 0.06 * hold;
      p.gaze.copy(bar);
    }
    fitHips(staff, p);
    staff.pose(p);
  }
  private local(v: THREE.Vector3): THREE.Vector3 {
    const [dx, dz] = [v.x - this.body.x, v.z - this.body.y];
    const [c, s] = [Math.cos(this.yaw), Math.sin(this.yaw)];
    return new THREE.Vector3(dx * c - dz * s, v.y, dx * s + dz * c);
  }
}

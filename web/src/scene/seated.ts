/** People sitting at a desk: hips on the seat, feet flat on the floor, hands on the keys, solved by the body's own joints. */
import * as THREE from "three";
import { DEG, lerp, plainDress, setPalm, sgn, SIDES, smooth, Staff, standPose, newPose, V, type Cohort } from "./people";

export interface Sitting {
  cohort: Cohort;
  seed: number;
  /** Height of the seat's top with nobody on it. */
  seat: number;
  /** The keys: height of their tops, and how far ahead of the seat's middle they lie. */
  keys: { high: number; ahead: number };
  /** What they look at in turn, in the parent's metres. */
  watch: THREE.Vector3[];
  /** Whether the right hand rests on the mouse beside the keys. */
  mouse?: boolean;
}

export class Seated {
  readonly group: THREE.Group;
  private readonly body: Staff;
  private readonly pose = newPose();
  private readonly gaze = V();
  private time: number;
  constructor(private readonly o: Sitting, at: readonly [number, number, number], turn: number) {
    this.body = new Staff(o.cohort, 2, { seed: o.seed, dress: plainDress(o.seed) });
    this.group = this.body.group;
    this.body.place(at[0], at[2], turn);
    this.group.position.y = at[1];
    this.time = o.seed * 3.7;
    this.step(0);
  }
  step(seconds: number) {
    this.time += seconds;
    const { body, pose: p, o, time: t } = this;
    const { B } = body;
    standPose(body, t, p);
    // Seven and a half centimetres of thigh lie under the hip joint, and the cushion gives by two.
    const breath = Math.sin((t * 2 * Math.PI) / 4.1);
    p.pelvis.set(0.004 * Math.sin(t * 0.31), o.seat - 0.02 + 0.086 * B.s, -0.075 * B.s);
    p.roll = 0;
    p.yaw = 0;
    p.side = 0.012 * Math.sin(t * 0.21);
    p.tilt = -7 * DEG;
    p.flex = 13 * DEG + 0.006 * breath;
    p.clav = [0.015 + 0.006 * breath, 0.05, 0.015 + 0.006 * breath, 0.05];
    SIDES.forEach((side, i) => {
      const out = sgn(side);
      const foot = p.feet[i]!;
      // One foot a little ahead of the other.
      foot.pos.set(out * 0.125 * B.s, B.ankY, B.thigh - 0.075 * B.s + (i ? 0.05 : -0.05));
      foot.quat.setFromAxisAngle(V(0, 1, 0), out * 9 * DEG);
      foot.toe = 0;
    });
    // Bursts of typing with pauses to read.
    const cycle = (t * 0.11 + o.seed * 0.37) % 1;
    const typing = smooth(0.05, 0.1, cycle) * (1 - smooth(0.52, 0.58, cycle));
    SIDES.forEach((side, i) => {
      const out = sgn(side);
      const mouse = o.mouse && side === "R";
      const tap = typing * 0.0035 * Math.max(0, Math.sin(t * (i ? 17.3 : 15.1) + i)) * (mouse ? 0 : 1);
      const reach = V(out * (mouse ? 0.33 : 0.105), o.keys.high + (mouse ? 0.03 : 0.026) + tap, o.keys.ahead - 0.075 + (mouse ? 0.03 : 0));
      if (mouse) reach.add(V(0.018 * Math.sin(t * 0.9) * (1 - typing), 0, 0.014 * Math.sin(t * 1.3 + 1) * (1 - typing)));
      else reach.x += 0.012 * Math.sin(t * 2.1 + i * 2) * typing;
      setPalm(p.arms[i]!, reach, V(-out * (mouse ? 0.05 : 0.2), -0.1, 1), V(out * 0.1, -1, -0.12), V(out * 0.55, -0.8, -0.35), "relax", 1);
    });
    // The eyes stay on one thing for a few seconds and then go to the next.
    const each = 5.5;
    const n = Math.floor(t / each);
    const [from, to] = [n, n + 1].map((k) => o.watch[((k * 7 + o.seed) >>> 0) % o.watch.length]!);
    const k = smooth(0.86, 1, (t / each) % 1);
    this.gaze.set(lerp(from!.x, to!.x, k), lerp(from!.y, to!.y, k) - this.group.position.y, lerp(from!.z, to!.z, k));
    body.toBody(this.gaze, p.gaze);
    body.pose(p);
  }
}

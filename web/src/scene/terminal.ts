/**
 * The products terminal, moving: trucks on their springs, the floating roof and its ladder, the receipt valve, and the
 * loading arms with their hoses, each where the solver (web/machines/src/terminal.rs) says it is.
 */
import * as THREE from "three";
import { CAB } from "../models/truck-plan";
import { Driver } from "./driver";
import type { Machine } from "./machines";
import { material } from "./material";
import type { Model } from "./model";

/* The sizes the page needs from the model shop, which it may not import because that brings the solid modeller along. */
const TRUCK = { base: 4.52, fifth: 0.35, pin: 11.0, load: 1.75, axles: 0.6225, drive: 0.65, tyre: 0.472, steer: 1.02, dual: 0.93 } as const;
export const RACK = { arms: [1.45, 0.7, -0.05, -0.8], riser: [2.5, 2.78, 2.5, 2.78], z: 2.75, reach: 1.52, hose: 2.18, park: 2.5, coupled: 1.1, y: 0.88 } as const;
const ADAPTERS = [5.86, 5.56, 5.26, 4.96] as const;
const GATE = { travel: 0.318, lead: 0.0254 } as const;
export const TANK = { r: 20.42, ladder: 19.4, platform: 13.09 } as const;
const TAU = Math.PI * 2;

/** One truck: the tractor and its trailer on their springs over wheels that roll as far as they have gone. */
class Truck {
  private readonly tractor = new THREE.Group();
  private readonly trailer = new THREE.Group();
  private readonly cab: THREE.Mesh;
  private readonly barrel: THREE.Mesh;
  private readonly steer: { hub: THREE.Group; wheel: THREE.Mesh; way: number }[] = [];
  private readonly wheels: { wheel: THREE.Mesh; way: number }[] = [];
  private readonly driver: Driver;
  private readonly ahead = new THREE.Vector3();
  private readonly at: Record<"x" | "z" | "tractor" | "tailx" | "tailz" | "trailer" | "steer" | "wheels" | "sink" | "nod" | "trailernod" | "hose" | "along" | "speed", number>;
  constructor(
    models: { tractor: Model; trailer: Model },
    into: THREE.Object3D,
    private readonly machine: Machine,
    name: string,
    /** The pose the models are drawn in: an empty truck, settled. */
    private readonly rest: { plate: number; sink: number; nod: number; trailernod: number },
  ) {
    this.at = Object.fromEntries((["x", "z", "tractor", "tailx", "tailz", "trailer", "steer", "wheels", "sink", "nod", "trailernod", "hose", "along", "speed"] as const).map((k) => [k, machine.index(`${name}.${k}`)])) as typeof this.at;
    this.cab = models.tractor.mesh("tractor");
    this.barrel = models.trailer.mesh("trailer");
    this.tractor.name = "tractor";
    this.trailer.name = "trailer";
    this.tractor.add(this.cab);
    // The driver rides on the cab's springs, out of the wind and into every nod.
    this.driver = new Driver(models.tractor, CAB.seat, { seed: name === "t1" ? 21 : 34, cohort: name === "t1" ? "p50" : "p95", wheel: CAB.wheel });
    this.cab.add(this.driver.group);
    this.trailer.add(this.barrel);
    into.add(this.tractor, this.trailer);
    for (const s of [1, -1]) {
      const hub = new THREE.Group();
      hub.position.set(TRUCK.base, TRUCK.tyre, s * TRUCK.steer);
      const wheel = models.trailer.mesh("steer");
      hub.add(wheel);
      this.tractor.add(hub);
      this.steer.push({ hub, wheel, way: s });
      for (const [to, x] of [[this.tractor, TRUCK.drive], [this.tractor, -TRUCK.drive], [this.trailer, TRUCK.axles], [this.trailer, -TRUCK.axles]] as const) {
        const dual = models.trailer.mesh("dual");
        dual.position.set(x, TRUCK.tyre, s * TRUCK.dual);
        to.add(dual);
        this.wheels.push({ wheel: dual, way: s });
      }
    }
  }
  /** Where the trailer's couplers are, in the terminal's own frame. */
  adapter(k: number, out: THREE.Vector3): THREE.Vector3 {
    this.trailer.updateMatrixWorld();
    out.set(ADAPTERS[k]!, RACK.y, RACK.coupled).applyMatrix4(this.barrel.matrix).applyMatrix4(this.trailer.matrix);
    return out;
  }
  /** Stopped at the arms, or about to be. */
  get standing() {
    return Math.abs(this.machine.value(this.at.along) - 9.2) < 0.4 && this.machine.value(this.at.speed) < 0.3;
  }
  /** Hoses on: 0 with all four parked, 4 with all four coupled. */
  get hose() {
    return this.machine.value(this.at.hose);
  }
  pose(dt: number) {
    const v = (k: keyof typeof this.at) => this.machine.value(this.at[k]);
    this.tractor.position.set(v("x"), 0, v("z"));
    this.tractor.rotation.y = -v("tractor");
    this.trailer.position.set(v("tailx"), 0, v("tailz"));
    this.trailer.rotation.y = -v("trailer");
    // How far each body has gone from the pose it was drawn in. A nod drops what stands ahead of the middle.
    const nod = v("nod") - this.rest.nod;
    this.cab.position.y = -(v("sink") - this.rest.sink) + nod * (TRUCK.base - TRUCK.load);
    this.cab.rotation.z = -nod;
    const plate = v("sink") - v("nod") * (TRUCK.base - TRUCK.fifth - TRUCK.load) - this.rest.plate;
    const tip = v("trailernod") - this.rest.trailernod;
    this.barrel.position.y = -plate + tip * TRUCK.pin;
    this.barrel.rotation.z = -tip;
    const turned = v("wheels");
    const spin = (wheel: THREE.Mesh, way: number) => wheel.rotation.set(0, way > 0 ? 0 : Math.PI, -way * turned, "YXZ");
    for (const { hub, wheel, way } of this.steer) {
      hub.rotation.y = -v("steer");
      spin(wheel, way);
    }
    for (const { wheel, way } of this.wheels) spin(wheel, way);
    // The steering box turns the road wheels a degree for every eighteen of the steering wheel; eyes lead into the bend.
    this.driver.steer(v("steer") * CAB.ratio);
    this.driver.look(this.ahead.set(20 * Math.cos(1.4 * v("steer")), 1.7, 20 * Math.sin(1.4 * v("steer")) - 0.5));
    // While the truck loads, its driver is out at the hoses.
    this.driver.here = !this.standing;
    this.driver.step(dt);
  }
}

/**
 * A rubber hose, hung between a swivel that points down and a coupler that points along the hose's tail: a chain of
 * links that keep their length, pulled down by their weight and kept from kinking by the hose's own stiffness, stepped
 * at 240 Hz.
 */
class Hose {
  private static readonly LINKS = 26;
  private static readonly ROUND = 12;
  private readonly now: Float64Array;
  private readonly was: Float64Array;
  private readonly link: number;
  readonly mesh: THREE.Mesh;
  private left = 0;
  private quiet = 0;
  constructor(
    into: THREE.Object3D,
    long: number,
    private readonly thick: number,
  ) {
    const n = Hose.LINKS + 1;
    this.link = long / Hose.LINKS;
    this.now = new Float64Array(n * 3);
    this.was = new Float64Array(n * 3);
    const g = new THREE.BufferGeometry();
    const k = Hose.ROUND + 1;
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(n * k * 3), 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(n * k * 3), 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(n * k * 4), 4, true));
    const index: number[] = [];
    for (let i = 0; i + 1 < n; i++) for (let j = 0; j + 1 < k; j++) index.push(i * k + j, (i + 1) * k + j, i * k + j + 1, i * k + j + 1, (i + 1) * k + j, (i + 1) * k + j + 1);
    g.setIndex(index);
    this.mesh = new THREE.Mesh(g, material("rubber"));
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.mesh.frustumCulled = false;
    into.add(this.mesh);
  }
  /** Lays the hose on a straight line between its ends, from which it falls into place. */
  lay(from: THREE.Vector3, to: THREE.Vector3, tail: THREE.Vector3) {
    for (let i = 0; i <= Hose.LINKS; i++) {
      const t = i / Hose.LINKS;
      for (let a = 0; a < 3; a++) this.now[i * 3 + a] = this.was[i * 3 + a] = from.getComponent(a) * (1 - t) + to.getComponent(a) * t - (a === 1 ? Math.sin(Math.PI * t) * 0.3 : 0);
    }
    this.quiet = 0;
    this.step(3, from, to, tail);
  }
  /** Moves the hose on by `dt` with its ends at `from` and `to`; `tail` is the way it leaves the coupler. */
  step(dt: number, from: THREE.Vector3, to: THREE.Vector3, tail: THREE.Vector3) {
    const n = Hose.LINKS;
    const { now, was, link } = this;
    const h = 1 / 240;
    const pin = () => {
      for (let i = 0; i < 2; i++) {
        now[i * 3] = from.x;
        now[i * 3 + 1] = from.y - i * link;
        now[i * 3 + 2] = from.z;
        for (let a = 0; a < 3; a++) now[(n - i) * 3 + a] = to.getComponent(a) + tail.getComponent(a) * i * link;
      }
    };
    // A hose at rest with its ends still needs no work.
    const moved = Math.hypot(now[n * 3]! - to.x, now[n * 3 + 1]! - to.y, now[n * 3 + 2]! - to.z) + Math.hypot(now[0]! - from.x, now[1]! - from.y, now[2]! - from.z);
    if (moved > 1e-5) this.quiet = 0;
    if (this.quiet > 3) return;
    this.left = Math.min(this.left + dt, 4);
    while (this.left >= h) {
      this.left -= h;
      this.quiet += h;
      for (let i = 2; i < n - 1; i++)
        for (let a = 0; a < 3; a++) {
          const k = i * 3 + a;
          const go = (now[k]! - was[k]!) * 0.992;
          was[k] = now[k]!;
          now[k] = now[k]! + go - (a === 1 ? 9.81 * h * h : 0);
        }
      pin();
      for (let turn = 0; turn < 14; turn++) {
        // Bending: each joint gives way until its pull matches the hose's stiffness (4 in rubber, bend radius 0.35 m).
        for (let i = 1; i < n; i++)
          for (let a = 0; a < 3; a++) {
            const k = i * 3 + a;
            const off = (now[k - 3]! + now[k + 3]!) / 2 - now[k]!;
            now[k] = now[k]! + off * 0.16;
            now[k - 3] = now[k - 3]! - off * 0.08;
            now[k + 3] = now[k + 3]! - off * 0.08;
          }
        for (let i = 0; i < n; i++) {
          const [p, q] = [i * 3, i * 3 + 3];
          const [x, y, z] = [now[q]! - now[p]!, now[q + 1]! - now[p + 1]!, now[q + 2]! - now[p + 2]!];
          const d = Math.hypot(x, y, z) || 1e-9;
          const by = (0.5 * (d - link)) / d;
          now[p] = now[p]! + x * by;
          now[p + 1] = now[p + 1]! + y * by;
          now[p + 2] = now[p + 2]! + z * by;
          now[q] = now[q]! - x * by;
          now[q + 1] = now[q + 1]! - y * by;
          now[q + 2] = now[q + 2]! - z * by;
        }
        pin();
      }
      // The ground, and the lip of the island.
      for (let i = 2; i < n - 1; i++) now[i * 3 + 1] = Math.max(now[i * 3 + 1]!, this.thick);
    }
    this.skin();
  }
  private skin() {
    const { now, thick } = this;
    const [n, k] = [Hose.LINKS, Hose.ROUND];
    const place = this.mesh.geometry.attributes.position as THREE.BufferAttribute;
    const normal = this.mesh.geometry.attributes.normal as THREE.BufferAttribute;
    const [t, u, w, p] = [new THREE.Vector3(), new THREE.Vector3(1, 0, 0), new THREE.Vector3(), new THREE.Vector3()];
    for (let i = 0; i <= n; i++) {
      const [a, b] = [Math.max(0, i - 1) * 3, Math.min(n, i + 1) * 3];
      t.set(now[b]! - now[a]!, now[b + 1]! - now[a + 1]!, now[b + 2]! - now[a + 2]!).normalize();
      // Carried along the hose, so that its skin does not twist.
      u.addScaledVector(t, -u.dot(t)).normalize();
      w.crossVectors(t, u);
      p.fromArray(now, i * 3);
      for (let j = 0; j <= k; j++) {
        const [c, s] = [Math.cos((j * TAU) / k), Math.sin((j * TAU) / k)];
        const o = i * (k + 1) + j;
        const [x, y, z] = [u.x * c + w.x * s, u.y * c + w.y * s, u.z * c + w.z * s];
        place.setXYZ(o, p.x + x * thick, p.y + y * thick, p.z + z * thick);
        normal.setXYZ(o, x, y, z);
      }
    }
    place.needsUpdate = normal.needsUpdate = true;
  }
}

const ease = (t: number) => {
  const x = Math.min(1, Math.max(0, t));
  return x * x * x * (10 - 15 * x + 6 * x * x);
};
/**
 * Where one coupler is as the driver works: `u` runs 0 to 1 from parked to coupled. The driver pulls it off, swings it
 * round in front of them, and pushes it on.
 */
export function swing(u: number): { angle: number; reach: number } {
  const round = ease((u - 0.3) / 0.45);
  const off = ease((u - 0.18) / 0.12) - ease((u - 0.75) / 0.12);
  // The driver faces the island first, then the truck.
  return { angle: Math.PI / 2 - Math.PI * round, reach: 0.7 - 0.14 * off };
}
/** The hose in the driver's hands, and how far along it is. */
export const inHand = (hose: number): [k: number, u: number] => {
  const k = Math.min(3, Math.floor(hose));
  return [k, hose - k];
};
/** Halfway between the truck's side and the island's rail, where the driver stands. */
export const STAND = (RACK.park + RACK.coupled) / 2;

export class Terminal {
  readonly group = new THREE.Group();
  readonly trucks: Truck[];
  private readonly roof: THREE.Mesh;
  private readonly ladder: THREE.Mesh;
  private readonly product: THREE.Mesh;
  private readonly gate: THREE.Mesh;
  private readonly nut: THREE.Mesh;
  private readonly arms: { arm: THREE.Mesh; coupler: THREE.Mesh; hose: Hose }[];
  private readonly at: { roof: number; ladder: number; gate: number };
  private laid = false;
  constructor(
    models: { tractor: Model; trailer: Model; rack: Model; tank: Model; gate: Model },
    readonly machine: Machine,
    /** Middle of the tank and of the receipt valve's bore. */
    spots: { tank: THREE.Vector3; gate: THREE.Vector3; gateTurn: number },
  ) {
    const v = (name: string) => machine.value(name);
    // The second truck opens the scene empty and settled, which is how the models are drawn.
    const rest = { sink: v("t2.sink"), nod: v("t2.nod"), trailernod: v("t2.trailernod"), plate: v("t2.sink") - v("t2.nod") * (TRUCK.base - TRUCK.fifth - TRUCK.load) };
    this.trucks = ["t1", "t2"].map((name) => new Truck(models, this.group, machine, name, rest));
    const put = (model: Model, name: string, to: THREE.Object3D = this.group) => {
      const mesh = model.mesh(name);
      to.add(mesh);
      return mesh;
    };
    const tank = new THREE.Group();
    tank.position.copy(spots.tank);
    this.group.add(tank);
    for (const name of ["shell", "stair", "trim"]) put(models.tank, name, tank);
    this.roof = put(models.tank, "roof", tank);
    this.product = put(models.tank, "product", tank);
    this.ladder = put(models.tank, "ladder", tank);
    this.ladder.position.set(TANK.ladder, TANK.platform, 0);
    const valve = new THREE.Group();
    valve.position.copy(spots.gate);
    valve.rotation.y = spots.gateTurn;
    this.group.add(valve);
    put(models.gate, "gate-body", valve);
    this.gate = put(models.gate, "gate", valve);
    this.nut = put(models.gate, "nut", valve);
    put(models.rack, "rack");
    this.arms = RACK.arms.map((x, k) => {
      const arm = put(models.rack, "arm");
      arm.position.set(x, RACK.riser[k]!, RACK.z);
      return { arm, coupler: put(models.rack, "coupler"), hose: new Hose(this.group, RACK.hose - 0.2, 0.056) };
    });
    this.at = { roof: machine.index("roof"), ladder: machine.index("ladder"), gate: machine.index("gate") };
    this.pose(0);
  }
  /** The truck at the arms, if one is there. */
  get loading(): Truck | undefined {
    return this.trucks.find((t) => t.hose > 0);
  }
  /** Where along the rack the loader stands for a hose. */
  stand(k: number): number {
    return TRUCK.fifth + 9.2 - TRUCK.base - TRUCK.pin + ADAPTERS[k]!;
  }
  /** Where a coupler's face is, and the way it points, for `hose` hoses on. */
  coupler(k: number, truck: Truck | undefined, face: THREE.Vector3, way: THREE.Vector3) {
    const hose = truck?.hose ?? 0;
    const u = Math.min(1, Math.max(0, hose - k));
    const x = this.stand(k);
    const { angle, reach } = swing(u);
    way.set(Math.cos(angle), 0, Math.sin(angle));
    face.set(x, RACK.y, STAND).addScaledVector(way, reach);
    if (truck && u > 0.5) {
      // Coupled, it rides with the trailer as the trailer settles.
      const on = truck.adapter(k, new THREE.Vector3());
      const t = ease((u - 0.5) / 0.35);
      face.x += (on.x - x) * t;
      face.y += (on.y - RACK.y) * t;
      face.z += (on.z - RACK.coupled) * t;
    }
  }
  pose(dt: number) {
    const { machine } = this;
    for (const truck of this.trucks) truck.pose(dt);
    const roof = machine.value(this.at.roof);
    this.roof.position.y = roof;
    this.product.position.y = roof - 0.02;
    this.ladder.rotation.z = machine.value(this.at.ladder);
    const lift = machine.value(this.at.gate) * GATE.travel;
    this.gate.position.y = lift;
    // The stem's thread is right-handed and cannot turn, so the nut turns clockwise from above to raise it.
    this.nut.rotation.y = -(lift / GATE.lead) * TAU;
    const truck = this.loading;
    const [face, way, tip, tail, end] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    this.arms.forEach(({ arm, coupler, hose }, k) => {
      this.coupler(k, truck, face, way);
      tail.copy(way).negate();
      // The hose pulls the free arm round until it points at what the hose holds.
      const [dx, dz] = [face.x + tail.x * 0.2 - arm.position.x, face.z + tail.z * 0.2 - arm.position.z];
      arm.rotation.y = Math.atan2(-dz, dx);
      const d = Math.hypot(dx, dz);
      tip.set(arm.position.x + (dx / d) * RACK.reach, arm.position.y + 0.1, arm.position.z + (dz / d) * RACK.reach);
      coupler.position.copy(face);
      // The model's coupler points along -z.
      coupler.rotation.y = Math.atan2(-way.x, -way.z);
      end.copy(face).addScaledVector(tail, 0.2);
      if (this.laid) hose.step(dt, tip, end, tail);
      else hose.lay(tip, end, tail);
    });
    this.laid = true;
  }
}

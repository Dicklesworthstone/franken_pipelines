/**
 * The construction spread, moving: the excavator and the sidebooms, every pin, rod, rope and shoe where the solvers
 * (web/machines/src/digger.rs and lowering.rs) say it is, and the soil and the pipe in the shape they were solved to.
 */
import * as THREE from "three";
import { barrel, BESIDE, LINES, PORT, RIG, rolling, scoop, type Crew, type Linkage } from "../models/spread-plan";
import { EXCAVATOR, path, PIPELAYER, type Track } from "../models/track";
import type { Driver } from "./driver";
import { ACROSS, clods, lumpy, Sheet, steady, trench, type Clod } from "./earth";
import { Hose, type End, type Rest } from "./hose";
import type { Machine } from "./machines";
import { material, rng } from "./material";
import type { Model } from "./model";

const TAU = Math.PI * 2;
const X = new THREE.Vector3(1, 0, 0);
const Y = new THREE.Vector3(0, 1, 0);
const Z = new THREE.Vector3(0, 0, 1);

/** Two tracks: the chain runs round its wheels as far as the machine has gone, and turns the sprockets with it. */
class Tracks {
  private readonly shoes: THREE.InstancedMesh;
  private readonly sprockets: THREE.InstancedMesh;
  private readonly path;
  /** Where along the chain a pin stands at the sprocket's far side, and at what angle. */
  private readonly seat: [distance: number, angle: number];
  private gone = NaN;
  private readonly m = new THREE.Matrix4();
  private readonly q = new THREE.Quaternion();
  private readonly p = new THREE.Vector3();
  private readonly one = new THREE.Vector3(1, 1, 1);
  constructor(
    model: Model,
    into: THREE.Object3D,
    private readonly t: Track,
  ) {
    this.path = path(t);
    this.shoes = model.copies("shoe", t.shoes * 2);
    this.sprockets = model.copies("sprocket", 2);
    this.shoes.frustumCulled = this.sprockets.frustumCulled = false;
    into.add(this.shoes, this.sprockets);
    // The chain's distance runs on round the sprocket last, so its middle is found by looking for the farthest pin.
    const { x, y, r } = t.sprocket;
    let best: [number, number] = [0, -1];
    for (let i = 0; i < 4000; i++) {
      const s = (i / 4000) * this.path.length;
      const [px, py] = this.path.at(s);
      const on = Math.abs(Math.hypot(px - x, py - y) - r) < 1e-6 ? 1 - Math.abs(Math.atan2(py - y, px - x) - Math.PI * 0.6) : -1;
      if (on > best[1]) best = [s, on];
    }
    const [px, py] = this.path.at(best[0]);
    this.seat = [best[0], Math.atan2(py - y, px - x)];
  }
  /** `gone` is how far the machine has driven forward along its tracks. */
  pose(gone: number) {
    if (gone === this.gone) return;
    this.gone = gone;
    const { t } = this;
    const step = this.path.length / t.shoes;
    for (const [k, side] of [-1, 1].entries()) {
      for (let i = 0; i < t.shoes; i++) {
        // Pins on the ground stand still while the machine passes over them.
        const s = i * step + gone;
        const [x, y] = this.path.at(s);
        const [bx, by] = this.path.at(s - step);
        this.q.setFromAxisAngle(Z, Math.atan2(by - y, bx - x));
        this.shoes.setMatrixAt(k * t.shoes + i, this.m.compose(this.p.set(x, y, (side * t.gauge) / 2), this.q, this.one));
      }
      // Whichever pin is nearest the seat sits in the middle of a gap; the rest of the wheel follows from it.
      const past = ((((gone - this.seat[0]) % step) + step) % step) / step;
      this.q.setFromAxisAngle(Z, this.seat[1] - (past * 2 * TAU) / t.sprocket.teeth);
      if (side < 0) this.q.multiply(new THREE.Quaternion().setFromAxisAngle(X, Math.PI));
      this.sprockets.setMatrixAt(k, this.m.compose(this.p.set(t.sprocket.x, t.sprocket.y, (side * t.gauge) / 2), this.q, this.one));
    }
    this.shoes.instanceMatrix.needsUpdate = this.sprockets.instanceMatrix.needsUpdate = true;
  }
}

/* ---------- Excavator ---------- */

/** Rows of the trench to each of the solver's cells, and the metres between rows past them. */
const [FINER, FAR] = [2, 0.2];
export class Digger {
  /** Stands at the trench's own origin: x along the trench, y up from the ground, z towards the heap. */
  readonly group = new THREE.Group();
  private readonly body = new THREE.Group();
  readonly house = new THREE.Group();
  private readonly boom = new THREE.Group();
  private readonly arm = new THREE.Group();
  private readonly bucket = new THREE.Group();
  private readonly tracks: Tracks;
  private readonly rams: { barrel: THREE.Mesh; rod: THREE.Mesh; foot: readonly [number, number]; long: number; lean: number }[] = [];
  private readonly side: THREE.Mesh;
  private readonly link: THREE.Mesh;
  /** Hydraulic hoses, each with the fittings at its two ends in the frames of the parts that carry them. */
  private readonly hoses: { hose: Hose; ends: { on: THREE.Object3D; at: THREE.Vector3; way: THREE.Vector3; now: End }[] }[] = [];
  private hung = false;
  private readonly n: Record<string, number>;
  private readonly ground: number;
  private readonly heap: number;
  private readonly trench: Sheet;
  private readonly spoil: Sheet;
  private readonly soil: Sheet;
  private readonly inside: [number, number][];
  private readonly lumps: THREE.InstancedMesh;
  private readonly lying: Clod[] = [];
  /** Crumbs along the trench: each keeps its distance from the lip, or from the foot of the wall inside. */
  private readonly crumbs: (Clod & { off: number; side: 1 | -1; inside: boolean })[] = [];
  /** The depth each row of the trench was last drawn at. */
  private readonly cutTo: Float32Array;
  private readonly falling: (Clod & { speed: THREE.Vector3 })[] = [];
  private readonly next = rng(77);
  private readonly m = new THREE.Matrix4();
  private readonly v = new THREE.Vector3();
  private was = { load: 0, dug: -1, loads: -1 };

  constructor(
    model: Model,
    readonly machine: Machine,
    private readonly k: Linkage,
    /** How far the finished trench and its spoil go on past what the solver works, in metres. */
    private readonly beyond = 60,
  ) {
    const add = (name: string, to: THREE.Object3D, at: readonly [number, number, number] = [0, 0, 0]) => {
      const mesh = model.mesh(name);
      mesh.position.set(...at);
      to.add(mesh);
      return mesh;
    };
    for (const name of ["left track", "right track", "frame"]) add(name, this.body);
    this.tracks = new Tracks(model, this.body, EXCAVATOR);
    add("house", this.house);
    add("boom", this.boom);
    add("arm", this.arm);
    add("bucket", this.bucket);
    this.boom.position.set(...k.boomFoot, 0);
    this.arm.position.set(k.boom, 0, 0);
    this.bucket.position.set(k.arm, 0, 0);
    this.arm.add(this.bucket);
    this.boom.add(this.arm);
    this.house.add(this.boom);
    this.body.add(this.house);
    this.side = add("side", this.arm, [...k.sidePin, 0]);
    this.link = add("link", this.arm);
    const ram = (name: string, to: THREE.Object3D, foot: readonly [number, number], z: number) =>
      this.rams.push({ barrel: add(`${name} barrel`, to, [...foot, z]), rod: add(`${name} rod`, to, [...foot, z]), foot, long: machine.index(`${name}.rod`), lean: machine.index(`${name}.lean`) });
    ram("boom", this.house, k.cylinderFoot, -BESIDE);
    ram("boom", this.house, k.cylinderFoot, BESIDE);
    ram("arm", this.boom, k.armFoot, 0);
    ram("bucket", this.arm, k.bucketFoot, 0);
    const hose = (long: number, thick: number, on: Rest, ...ends: [on: THREE.Object3D, at: readonly number[], way: readonly number[]][]) =>
      this.hoses.push({
        hose: new Hose(this.house, long, thick, on, 16),
        // Each hose starts inside its fitting's sleeve.
        ends: ends.map(([on, at, way]) => {
          const to = new THREE.Vector3(...(way as [number, number, number])).normalize();
          return { on, at: new THREE.Vector3(...(at as [number, number, number])).addScaledVector(to, 0.02), way: to, now: { at: new THREE.Vector3(), way: new THREE.Vector3() } };
        }),
      });
    const port = (bored: number, z: number) => [PORT.x + 0.03, barrel(bored) + PORT.up, z];
    for (const z of LINES.boom) hose(1.6, 0.018, { over: [...k.boomFoot, 0.29] }, [this.house, [...LINES.valve, z], [0, 1, 0]], [this.boom, [...LINES.foot, z], [-0.86, -0.51, 0]]);
    for (const s of [-1, 1]) LINES.ram.forEach((z, i) => hose(0.88, 0.016, { ground: 1.2, between: s < 0 ? [-0.44, -0.32] : [0.32, 0.44] }, [this.house, [...LINES.deck, s * z], [1, 0, 0]], [this.rams[s < 0 ? 0 : 1]!.barrel, port(0.14, s * (i ? 1 : -1) * PORT.apart), [-1, 0, 0]]));
    for (const s of [-1, 1]) {
      hose(0.98, 0.016, {}, [this.boom, [...LINES.ends, s * 0.09], [1, 0, 0]], [this.rams[2]!.barrel, port(0.16, s * PORT.apart), [-1, 0, 0]]);
      hose(2.7, 0.018, {}, [this.boom, [...LINES.elbow, s * LINES.wide], [0.943, -0.333, 0]], [this.arm, [LINES.plate[0] - 0.01, LINES.plate[1], s * LINES.wide], [-1, 0, 0]]);
      hose(0.345, 0.016, {}, [this.arm, [LINES.plate[0] + 0.09, LINES.plate[1], s * LINES.port], [1, 0, 0]], [this.rams[3]!.barrel, port(0.14, s * PORT.apart), [-1, 0, 0]]);
    }
    this.n = Object.fromEntries(["swing", "boom", "arm", "bucket", "side.lean", "link.x", "link.y", "link.lean", "tracks", "at", "load", "dug", "loads"].map((name) => [name, machine.index(name)]));
    this.ground = machine.index("ground0");
    this.heap = machine.index("heap0");

    // Across the trench: level ground, a shoulder that has crumbled, walls that lean out a little, and the floor.
    this.trench = new Sheet((k.trench.cells - 1) * FINER + 1 + Math.round(beyond / FAR), ACROSS);
    this.cutTo = new Float32Array(this.trench.along).fill(-1);
    this.spoil = new Sheet(k.heap.long * 2 - 1 + Math.round(beyond / 0.25), k.heap.wide * 2 - 1);
    this.soil = new Sheet(13, 11);
    this.bucket.add(this.soil.mesh);
    this.group.add(this.body, this.trench.mesh, this.spoil.mesh);
    const curve = scoop(k.tip);
    this.inside = curve.map(([x, y], i) => {
      const [a, b] = [curve[Math.max(0, i - 1)]!, curve[Math.min(curve.length - 1, i + 1)]!];
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
      return [x - ((b[1] - a[1]) / l) * 0.032, y + ((b[0] - a[0]) / l) * 0.032];
    });
    // The side plates carry the mouth on to the bucket's own pin.
    this.inside.push([0.02, 0.3], [0.08, 0.02]);
    this.lumps = clods(560 + 620 + 340, 5);
    this.group.add(this.lumps);
    const { from, long, wide, grain } = k.heap;
    for (let i = 0; i < 560; i++) this.lying.push({ at: new THREE.Vector3(from[0] + this.next() * long * grain, 0, from[1] + this.next() * wide * grain), size: 0.02 + 0.075 * this.next() ** 3, turn: new THREE.Quaternion().setFromEuler(new THREE.Euler(this.next() * 6, this.next() * 6, this.next() * 6)) });
    const { cells, pitch, from: start } = k.trench;
    for (let i = 0; i < 620; i++) {
      const inside = i % 5 === 0;
      const x = start + this.next() * (cells * pitch + 14);
      this.crumbs.push({ at: new THREE.Vector3(x, -9, 0), size: 0.012 + 0.06 * this.next() ** 3, turn: new THREE.Quaternion().setFromEuler(new THREE.Euler(this.next() * 6, this.next() * 6, this.next() * 6)), off: inside ? this.next() ** 2 * 0.4 : 0.04 + this.next() ** 2.4 * 0.95, side: this.next() < 0.5 ? -1 : 1, inside });
    }
    this.pose(0);
  }

  /** Puts every part where the solver has it. `dt` moves only the soil that is in the air. */
  pose(dt: number) {
    const v = (name: string) => this.machine.value(this.n[name]!);
    this.body.position.x = v("at");
    this.tracks.pose(v("tracks"));
    this.house.rotation.y = -v("swing");
    this.boom.rotation.z = v("boom");
    this.arm.rotation.z = v("arm");
    this.bucket.rotation.z = v("bucket");
    this.side.rotation.z = v("side.lean");
    this.link.position.set(v("link.x"), v("link.y"), 0);
    this.link.rotation.z = v("link.lean");
    for (const r of this.rams) {
      const [long, lean] = [this.machine.value(r.long), this.machine.value(r.lean)];
      r.barrel.rotation.z = r.rod.rotation.z = lean;
      r.rod.position.x = r.foot[0] + long * Math.cos(lean);
      r.rod.position.y = r.foot[1] + long * Math.sin(lean);
    }
    this.group.updateMatrixWorld();
    this.m.copy(this.house.matrixWorld).invert();
    for (const { hose, ends } of this.hoses) {
      for (const { on, at, way, now } of ends) {
        now.way.copy(way).add(now.at.copy(at)).applyMatrix4(on.matrixWorld).applyMatrix4(this.m);
        now.at.applyMatrix4(on.matrixWorld).applyMatrix4(this.m);
        now.way.sub(now.at);
      }
      if (this.hung) hose.step(dt, ends[0]!.now, ends[1]!.now);
      else hose.lay(ends[0]!.now, ends[1]!.now);
    }
    this.hung = true;
    const [load, dug, loads] = [v("load"), v("dug"), v("loads")];
    this.fill(load, v("boom") + v("arm") + v("bucket"));
    if (dug !== this.was.dug || loads !== this.was.loads) this.cut();
    const tipped = this.was.load - load;
    if (tipped > 0 && dt > 0) this.drop(tipped);
    if (tipped > 0 || this.was.loads < 0) this.pile();
    this.was = { load, dug, loads };
    this.fly(dt);
  }

  private before: number[] = [];
  /**
   * The operator's hands do what the machine is doing: ISO 10968's pattern, with swing and arm on the left stick, boom
   * and bucket on the right.
   */
  drive(driver: Driver, dt: number) {
    const now = ["swing", "arm", "boom", "bucket"].map((name) => this.machine.value(this.n[name]!));
    const rate = (i: number) => (dt > 0 && this.before.length ? (now[i]! - this.before[i]!) / dt : 0);
    driver.hold(0, rate(1) / 0.5, rate(0) / 0.7);
    driver.hold(1, -rate(2) / 0.35, rate(3) / 0.8);
    this.before = now;
    this.bucket.localToWorld(this.v.set(this.k.tip * 0.6, 0, 0));
    driver.look(this.house.worldToLocal(this.v));
    driver.step(dt);
  }

  /** How deep the trench is at `x`. Past what the solver works it goes on as deep, and stops at a plug of soil left in place. */
  private deep(x: number): number {
    const { cells, pitch, from } = this.k.trench;
    const at = Math.max(0, (x - from) / pitch);
    const i = Math.min(cells - 1, Math.floor(at));
    const [a, b] = [i, Math.min(cells - 1, i + 1)].map((n) => -this.machine.value(this.ground + n)) as [number, number];
    const end = from + (cells - 1) * pitch + this.beyond;
    return Math.max(0, a + (b - a) * Math.min(1, at - i)) * Math.min(1, Math.max(0, (end - 0.4 - x) / 2.2));
  }
  /** The trench as it has been cut. Only the rows whose depth has changed are shaped again. */
  private cut() {
    const { cells, pitch, from } = this.k.trench;
    const near = (cells - 1) * FINER;
    let [first, last] = [Infinity, -1];
    for (let i = 0; i < this.trench.along; i++) {
      const x = from + (Math.min(i, near) * pitch) / FINER + Math.max(0, i - near) * FAR;
      const deep = this.deep(x);
      if (Math.abs(deep - this.cutTo[i]!) < 1e-4) continue;
      this.cutTo[i] = deep;
      [first, last] = [Math.min(first, i), i];
      for (let k = 0; k < ACROSS; k++) {
        const p = trench(x, k, { deep, half: this.k.width / 2, lean: 0.09 });
        this.trench.put(i, k, x, p.y, p.z, p.shade, p.cut, -p.y);
      }
    }
    if (last < 0) return;
    this.trench.done(first, last);
    for (const c of this.crumbs) {
      const deep = this.deep(c.at.x);
      const wall = this.k.width / 2;
      c.at.z = c.side * (c.inside ? wall - 0.03 - c.off : wall + 0.09 * deep + 0.05 + c.off);
      c.at.y = deep < 0.25 ? -9 : (c.inside ? 0.05 * (1 - c.off / 0.4) - deep : 0.05 * (1 - c.off)) + c.size * 0.3;
    }
  }

  private height(x: number, z: number): number {
    const { from, long, wide, grain } = this.k.heap;
    const [i, k] = [(x - from[0]) / grain - 0.5, (z - from[1]) / grain - 0.5];
    // Past the solver's grid the ridge goes on as it stands at the grid's end, only less even.
    const at = (a: number, b: number) => (a < 0 || b < 0 || b >= wide || a > long + this.beyond * 4 ? 0 : this.machine.value(this.heap + Math.min(a, long - 1) * wide + b) * (a < long ? 1 : 0.86 + 0.28 * steady(a >> 2, 3)));
    const [i0, k0] = [Math.floor(i), Math.floor(k)];
    const [u, w] = [i - i0, k - k0];
    return (at(i0, k0) * (1 - u) + at(i0 + 1, k0) * u) * (1 - w) + (at(i0, k0 + 1) * (1 - u) + at(i0 + 1, k0 + 1) * u) * w;
  }
  /** The spoil heap as it lies now, and the stones on it. */
  private pile() {
    const { from, grain } = this.k.heap;
    for (let i = 0; i < this.spoil.along; i++)
      for (let k = 0; k < this.spoil.across; k++) {
        const [x, z] = [from[0] + ((i + 1) / 2) * grain, from[1] + ((k + 1) / 2) * grain];
        const h = this.height(x, z);
        const rough = lumpy(x, z);
        this.spoil.put(i, k, x, h > 0.015 ? h + rough * Math.min(0.075, h * 0.3) : -0.06, z + rough * 0.03, h > 0.015 ? 0.12 * Math.max(0, -rough) : 0);
      }
    this.spoil.done();
    for (const c of this.lying) {
      const h = this.height(c.at.x, c.at.z);
      c.at.y = h > 0.03 ? h + c.size * 0.25 : -1;
    }
  }

  /** Soil settles in the bucket as level as its slope of rest allows, to the volume the solver says is there. */
  private fill(load: number, lean: number) {
    this.soil.mesh.visible = load > 0.02;
    if (!this.soil.mesh.visible) return;
    const area = load / this.k.width;
    const shape = this.inside;
    /** The bucket's section on the low side of a line, as an area and the line's two ends. */
    const under = (nx: number, ny: number, d: number) => {
      const kept: [number, number][] = [];
      const ends: [number, number][] = [];
      shape.forEach((a, i) => {
        const b = shape[(i + 1) % shape.length]!;
        const [da, db] = [a[0] * nx + a[1] * ny - d, b[0] * nx + b[1] * ny - d];
        if (da <= 0) kept.push(a);
        if (da <= 0 !== db <= 0) {
          const t = da / (da - db);
          const p: [number, number] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
          kept.push(p);
          ends.push(p);
        }
      });
      const size = Math.abs(kept.reduce((s, a, i) => s + a[0] * kept[(i + 1) % kept.length]![1] - kept[(i + 1) % kept.length]![0] * a[1], 0)) / 2;
      return { size, ends };
    };
    const [lip, back] = [shape[0]!, shape[shape.length - 1]!];
    // Straight out of the mouth, in the bucket's frame, and straight up.
    const out = Math.atan2(-(back[0] - lip[0]), back[1] - lip[1]) + Math.PI;
    const up = Math.PI / 2 - lean;
    let turn = up - out;
    turn = Math.atan2(Math.sin(turn), Math.cos(turn));
    // From level, lean towards the mouth's own plane until what is there would not run over the lip.
    let best = { nx: Math.cos(out), ny: Math.sin(out) };
    for (let s = 0; s <= 20; s++) {
      const a = out + turn * (1 - s / 20);
      const [nx, ny] = [Math.cos(a), Math.sin(a)];
      const full = under(nx, ny, Math.min(lip[0] * nx + lip[1] * ny, back[0] * nx + back[1] * ny)).size;
      best = { nx, ny };
      if (full >= area * 0.8) break;
    }
    const { nx, ny } = best;
    let [low, high] = [-3, 3];
    for (let i = 0; i < 24; i++) {
      const d = (low + high) / 2;
      if (under(nx, ny, d).size < Math.min(area, under(nx, ny, 9).size * 0.98)) low = d;
      else high = d;
    }
    const { ends } = under(nx, ny, low);
    if (ends.length < 2) return void (this.soil.mesh.visible = false);
    let [a, b] = [ends[0]!, ends[1]!];
    // Seen from above, the sheet's face must be the soil's top.
    if ((b[0] - a[0]) * ny - (b[1] - a[1]) * nx > 0) [a, b] = [b, a];
    const half = this.k.width / 2 - 0.03;
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
    for (let i = 0; i < 13; i++)
      for (let k = 0; k < 11; k++) {
        const [u, w] = [i / 12, k / 10];
        const crown = Math.min(0.2 * long, 0.3) * (1 - (2 * u - 1) ** 2) * (1 - (2 * w - 1) ** 2 * 0.85) + lumpy(u * long, w * 2) * 0.035;
        this.soil.put(i, k, a[0] + (b[0] - a[0]) * u + nx * crown, a[1] + (b[1] - a[1]) * u + ny * crown, (1 - 2 * w) * half, 0.12);
      }
    this.soil.done();
  }

  /** Soil leaving the bucket's lip falls freely until it meets the heap. */
  private drop(volume: number) {
    const lip = this.inside[0]!;
    // Lumps stand for the coarse part of what falls: about one for each three litres.
    for (let n = Math.min(24, volume * 330 + this.next()); n >= 1; n--) {
      const at = new THREE.Vector3(lip[0] - 0.15 - this.next() * 0.35, lip[1] - 0.05, (this.next() - 0.5) * this.k.width * 0.9);
      this.bucket.localToWorld(at);
      this.group.worldToLocal(at);
      const clod = { at, size: 0.025 + 0.07 * this.next() ** 2, turn: new THREE.Quaternion().setFromEuler(new THREE.Euler(this.next() * 6, this.next() * 6, 0)), speed: new THREE.Vector3((this.next() - 0.5) * 0.7, -0.4 - this.next() * 0.8, (this.next() - 0.5) * 0.7) };
      if (this.falling.length < 340) this.falling.push(clod);
    }
  }
  private fly(dt: number) {
    for (let i = this.falling.length - 1; i >= 0; i--) {
      const c = this.falling[i]!;
      c.at.addScaledVector(c.speed, dt);
      c.at.y -= 0.5 * 9.81 * dt * dt;
      c.speed.y -= 9.81 * dt;
      if (c.at.y < this.height(c.at.x, c.at.z)) this.falling.splice(i, 1);
    }
    let n = 0;
    const put = (c: Clod) => this.lumps.setMatrixAt(n++, this.m.compose(c.at, c.turn, this.v.setScalar(c.size)));
    for (const c of this.lying) if (c.at.y > -0.5) put(c);
    for (const c of this.crumbs) if (c.at.y > -8) put(c);
    for (const c of this.falling) put(c);
    this.lumps.count = n;
    this.lumps.instanceMatrix.needsUpdate = true;
  }
}

/* ---------- Lowering-in ---------- */

/** Straight, taut lengths of wire rope, and the half turns they take round sheaves. */
class Ropes {
  private readonly lines: THREE.InstancedMesh;
  private readonly turns: THREE.InstancedMesh;
  private l = 0;
  private t = 0;
  private readonly m = new THREE.Matrix4();
  private readonly q = new THREE.Quaternion();
  private readonly d = new THREE.Vector3();
  private readonly s = new THREE.Vector3();
  constructor(into: THREE.Object3D, lines: number, turns: number) {
    const r = RIG.rope / 2;
    const line = new THREE.CylinderGeometry(r, r, 1, 8, 1, true).translate(0, 0.5, 0);
    const half = new THREE.TorusGeometry(RIG.sheave + r, r, 6, 14, Math.PI).rotateY(Math.PI / 2);
    for (const g of [line, half]) (g.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(g.attributes.position!.count * 4), 4, true)), g.deleteAttribute("uv"));
    this.lines = new THREE.InstancedMesh(line, material("iron"), lines);
    this.turns = new THREE.InstancedMesh(half, material("iron"), turns);
    for (const mesh of [this.lines, this.turns]) {
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      mesh.castShadow = true;
      mesh.frustumCulled = false;
      into.add(mesh);
    }
  }
  start() {
    this.l = this.t = 0;
  }
  line(a: THREE.Vector3, b: THREE.Vector3) {
    this.d.subVectors(b, a);
    const long = this.d.length();
    this.q.setFromUnitVectors(Y, this.d.divideScalar(long));
    this.lines.setMatrixAt(this.l++, this.m.compose(a, this.q, this.s.set(1, long, 1)));
  }
  /** A half turn over a sheave at `at`, whose crown points `up`. */
  over(at: THREE.Vector3, up: THREE.Vector3) {
    this.q.setFromAxisAngle(X, Math.atan2(up.z, up.y));
    this.turns.setMatrixAt(this.t++, this.m.compose(at, this.q, this.s.set(1, 1, 1)));
  }
  done() {
    this.lines.count = this.l;
    this.turns.count = this.t;
    this.lines.instanceMatrix.needsUpdate = this.turns.instanceMatrix.needsUpdate = true;
  }
}

const SHEAVES = 4;
/** One sideboom: tractor, boom, blocks, both winches and all their rope. */
class Rig {
  readonly tractor = new THREE.Group();
  private readonly boom: THREE.Mesh;
  private readonly weight: THREE.Mesh;
  private readonly slide: THREE.Mesh;
  private readonly block: THREE.Mesh;
  private readonly pendant: THREE.Mesh;
  private readonly sling: THREE.Mesh;
  private readonly hookDrum: THREE.Mesh;
  private readonly boomDrum: THREE.Mesh;
  private readonly tracks: Tracks;
  private readonly n: Record<string, number>;
  constructor(
    model: Model,
    into: THREE.Object3D,
    private readonly machine: Machine,
    name: string,
    private readonly line: number,
  ) {
    const add = (piece: string, to: THREE.Object3D) => {
      const mesh = model.mesh(piece);
      to.add(mesh);
      return mesh;
    };
    for (const piece of ["left track", "right track", "body"]) add(piece, this.tractor);
    this.tracks = new Tracks(model, this.tractor, PIPELAYER);
    this.weight = add("weight", this.tractor);
    this.slide = add("slide", this.tractor);
    this.boom = add("boom", this.tractor);
    this.boom.position.set(RIG.along, RIG.high, -RIG.foot);
    this.hookDrum = add("hook drum", this.tractor);
    this.hookDrum.position.set(RIG.along, ...(RIG.hookDrum.at as unknown as [number, number]));
    this.boomDrum = add("boom drum", this.tractor);
    this.boomDrum.position.set(RIG.along, ...(RIG.boomDrum.at as unknown as [number, number]));
    [this.block, this.pendant, this.sling] = [add("block", into), add("pendant", into), add("sling", into)];
    into.add(this.tractor);
    this.n = Object.fromEntries(["high", "boom", "hook", "boomed", "pitch", "weight"].map((c) => [c, machine.index(`${name}.${c}`)]));
  }
  /** `x` is where the sling hangs, `pipe` the pipe's middle under it, `walked` how far the crew has gone. */
  pose(x: number, walked: number, pipe: THREE.Vector3, ropes: Ropes, sheave: (at: THREE.Vector3, turn: number) => void) {
    const v = (c: string) => this.machine.value(this.n[c]!);
    const angle = v("boom");
    const { tractor } = this;
    tractor.position.set(x - RIG.along, v("high") - RIG.high - RIG.boom * Math.sin(angle), this.line);
    tractor.rotation.z = v("pitch");
    tractor.updateMatrixWorld();
    this.tracks.pose(walked);
    this.boom.rotation.x = angle - Math.PI / 2;
    this.weight.position.z = v("weight");
    // The middle tube of each slide is drawn out half as far as the inner.
    this.slide.position.z = v("weight") / 2;
    this.hookDrum.rotation.x = -v("hook");
    this.boomDrum.rotation.x = -v("boomed");

    const place = (y: number, z: number) => new THREE.Vector3(x, tractor.position.y + y, this.line + z);
    const head = place(RIG.high + RIG.boom * Math.sin(angle), -RIG.foot - RIG.boom * Math.cos(angle));
    const r = RIG.sheave + RIG.rope / 2;
    const on = (at: THREE.Vector3, dx: number, side: THREE.Vector3, k: number) => at.clone().add(new THREE.Vector3(dx, 0, 0)).addScaledVector(side, k * r);

    // The hook block hangs in line between the boom's head and the pipe, as the pull straightens it.
    const pull = new THREE.Vector3().subVectors(head, pipe).setX(0).normalize();
    const hang = Math.atan2(pull.z, pull.y);
    const seat = pipe.clone().addScaledVector(pull, RIG.seat);
    const block = seat.clone().addScaledVector(pull, RIG.block);
    this.sling.position.copy(seat);
    this.block.position.copy(block);
    this.sling.rotation.x = this.block.rotation.x = hang;
    // Eight parts: from the drum over the first sheave, down and up through the rest, and made fast at the head.
    const out = new THREE.Vector3(0, -pull.z, pull.y);
    const dx = (i: number) => (i - (SHEAVES - 1) / 2) * RIG.between;
    const paid = v("hook") * RIG.hookDrum.r;
    for (let i = 0; i < SHEAVES; i++) {
      ropes.line(on(block, dx(i), out, -1), on(head, dx(i), out, -1));
      ropes.line(on(block, dx(i), out, 1), on(head, i + 1 < SHEAVES ? dx(i + 1) : dx(i) + 0.05, out, i + 1 < SHEAVES ? 1 : 0.2));
      ropes.over(on(block, dx(i), out, 0), pull.clone().negate());
      ropes.over(on(head, dx(i), out, 0), pull);
      // Each sheave turns by the rope that passes it, less than the one before.
      sheave(on(head, dx(i), out, 0), hang + ((paid * (SHEAVES - i)) / SHEAVES / r) * 1);
      sheave(on(block, dx(i), out, 0), hang - (paid * (SHEAVES - i - 0.5)) / SHEAVES / r);
    }
    const drum = place(...(RIG.hookDrum.at as unknown as [number, number]));
    // Rope lies on the drum in close turns, so the lead walks across as the drum turns, and back in the next layer.
    const across = (turned: number) => {
      const lanes = RIG.wide / RIG.rope - 1;
      const t = (((turned / TAU + lanes / 2) % (2 * lanes)) + 2 * lanes) % (2 * lanes);
      return (Math.min(t, 2 * lanes - t) - lanes / 2) * RIG.rope;
    };
    this.tangent(ropes, drum, across(v("hook")), RIG.hookDrum.r + RIG.rope / 2, head, dx(0), r);

    // The boom's own line: six parts between fixed sheaves on the winch frame and floating ones on pendants.
    const gantry = place(...(RIG.gantry as unknown as [number, number]));
    const slope = new THREE.Vector3().subVectors(head, gantry).setX(0).normalize();
    const float = head.clone().addScaledVector(slope, -RIG.pendant);
    this.pendant.position.copy(float);
    this.pendant.rotation.x = Math.atan2(slope.z, slope.y);
    const beside = new THREE.Vector3(0, -slope.z, slope.y);
    const wound = v("boomed") * RIG.boomDrum.r;
    const bx = (i: number) => (i - 1) * RIG.between;
    for (let i = 0; i < 3; i++) {
      ropes.line(on(gantry, bx(i), beside, 1), on(float, bx(i), beside, 1));
      ropes.line(on(gantry, i ? bx(i - 1) : bx(0) - 0.05, beside, i ? -1 : -0.2), on(float, bx(i), beside, -1));
      ropes.over(on(float, bx(i), beside, 0), slope);
      ropes.over(on(gantry, bx(i), beside, 0), slope.clone().negate());
      sheave(on(float, bx(i), beside, 0), this.pendant.rotation.x + (wound * (i + 0.5)) / 3 / r);
      sheave(on(gantry, bx(i), beside, 0), this.pendant.rotation.x - (wound * (i + 1)) / 3 / r);
    }
    this.tangent(ropes, place(...(RIG.boomDrum.at as unknown as [number, number])), across(v("boomed")), RIG.boomDrum.r + RIG.rope / 2, gantry, bx(2), r);
  }
  private before: [hook: number, boom: number] | null = null;
  /** The right hand works both winches: ahead lowers the hook, to the right raises the boom. The left steers. */
  drive(driver: Driver, dt: number) {
    const now: [number, number] = [this.machine.value(this.n.hook!), this.machine.value(this.n.boomed!)];
    const rate = (i: 0 | 1) => (dt > 0 && this.before ? (now[i] - this.before[i]) / dt : 0);
    driver.hold(1, rate(0) / 1.2, rate(1) / 1.2);
    this.before = now;
    driver.look(this.tractor.worldToLocal(this.sling.getWorldPosition(new THREE.Vector3())));
    driver.step(dt);
  }
  /** Rope from a drum's back to a sheave's back: the line that just touches both. */
  private tangent(ropes: Ropes, a: THREE.Vector3, ax: number, ra: number, b: THREE.Vector3, bx: number, rb: number) {
    const [dy, dz] = [b.y - a.y, b.z - a.z];
    const lean = Math.atan2(dz, dy) + Math.asin((rb - ra) / Math.hypot(dy, dz));
    const [ny, nz] = [-Math.sin(lean), Math.cos(lean)];
    ropes.line(new THREE.Vector3(a.x + ax, a.y + ny * ra, a.z + nz * ra), new THREE.Vector3(b.x + bx, b.y + ny * rb, b.z + nz * rb));
  }
}

export class Lowering {
  /** Stands at the trench's own origin: x the way the crew walks, y up from the ground's mean, z to the working side. */
  readonly group = new THREE.Group();
  readonly rigs: Rig[];
  private readonly ropes: Ropes;
  private readonly sheaves: THREE.InstancedMesh;
  private readonly pipe: THREE.Mesh;
  private readonly sleeves: THREE.InstancedMesh;
  private readonly skids: THREE.InstancedMesh;
  private readonly high: number;
  private readonly walked: number;
  private readonly m = new THREE.Matrix4();
  private readonly q = new THREE.Quaternion();
  private readonly one = new THREE.Vector3(1, 1, 1);
  private static readonly ROUND = 28;
  /** Rings of the pipe's skin to each of the solver's lengths, and metres from one girth weld to the next. */
  private static readonly RINGS = 2;
  static readonly JOINT = 12.2;

  constructor(
    layer: Model,
    timber: Model,
    readonly machine: Machine,
    readonly crew: Crew,
  ) {
    this.rigs = crew.stations.map((_, i) => new Rig(layer, this.group, machine, `r${i + 1}`, crew.line));
    this.ropes = new Ropes(this.group, 4 * 18, 4 * 16);
    this.sheaves = layer.copies("sheave", 4 * (2 * SHEAVES + 6));
    this.skids = timber.copies("skid", Math.ceil((crew.elements * crew.size) / crew.skids.apart) + 30);
    const rings = crew.elements * Lowering.RINGS + 1;
    const g = new THREE.BufferGeometry();
    const n = Lowering.ROUND;
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(rings * (n + 1) * 3), 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(rings * (n + 1) * 3), 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(rings * (n + 1) * 4), 4, true));
    const index: number[] = [];
    for (let i = 0; i + 1 < rings; i++) for (let k = 0; k < n; k++) {
      const a = i * (n + 1) + k;
      index.push(a, a + 1, a + n + 1, a + 1, a + n + 2, a + n + 1);
    }
    g.setIndex(index);
    this.pipe = new THREE.Mesh(g, material("epoxy"));
    // Shrink sleeves over the field welds.
    const sleeve = new THREE.CylinderGeometry(crew.od / 2 + 0.004, crew.od / 2 + 0.004, 0.46, 32, 1, true).rotateZ(Math.PI / 2);
    sleeve.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(sleeve.attributes.position!.count * 4), 4, true));
    sleeve.deleteAttribute("uv");
    this.sleeves = new THREE.InstancedMesh(sleeve, material("black"), Math.ceil((crew.elements * crew.size) / Lowering.JOINT) + 1);
    for (const mesh of [this.pipe, this.sleeves, this.sheaves, this.skids]) {
      mesh.castShadow = mesh.receiveShadow = true;
      mesh.frustumCulled = false;
      this.group.add(mesh);
    }
    this.high = machine.index("p0.y");
    this.walked = machine.index("walked");
    this.pose();
  }
  /** The pipe's middle and slope a distance `s` along the solved length: a smooth curve through the solver's points. */
  at(s: number, out = new THREE.Vector3(), slope = new THREE.Vector3()): THREE.Vector3 {
    const { elements, size, od } = this.crew;
    const e = Math.min(elements - 1, Math.max(0, Math.floor(s / size)));
    const t = s / size - e;
    const q = (i: number, k: number) => this.machine.value(this.high + 2 * Math.min(elements, Math.max(0, i)) + k);
    const on = (k: number): [number, number] => {
      const [a, b, c, d] = [q(e - 1, k), q(e, k), q(e + 1, k), q(e + 2, k)];
      return [0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t * t * t), (0.5 * (c - a + 2 * (2 * a - 5 * b + 4 * c - d) * t + 3 * (3 * b - a - 3 * c + d) * t * t)) / size];
    };
    const [[y, dy], [z, dz]] = [on(0), on(1)];
    slope.set(1, dy, dz).normalize();
    return out.set(this.machine.value(this.walked) + s, y + od / 2, z);
  }
  pose() {
    const walked = this.machine.value(this.walked);
    const { crew } = this;
    const place = this.pipe.geometry.attributes.position as THREE.BufferAttribute;
    const normal = this.pipe.geometry.attributes.normal as THREE.BufferAttribute;
    const [p, t, u, w] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    const n = Lowering.ROUND;
    const rings = crew.elements * Lowering.RINGS + 1;
    for (let i = 0; i < rings; i++) {
      this.at((i * crew.size) / Lowering.RINGS, p, t);
      u.copy(Y).addScaledVector(t, -t.y).normalize();
      w.crossVectors(t, u);
      for (let k = 0; k <= n; k++) {
        const [c, s] = [Math.cos((k * TAU) / n), Math.sin((k * TAU) / n)];
        const [x, y, z] = [u.x * c + w.x * s, u.y * c + w.y * s, u.z * c + w.z * s];
        const o = i * (n + 1) + k;
        place.setXYZ(o, p.x + (x * crew.od) / 2, p.y + (y * crew.od) / 2, p.z + (z * crew.od) / 2);
        normal.setXYZ(o, x, y, z);
      }
    }
    place.needsUpdate = normal.needsUpdate = true;
    // Welds belong to the pipe, which stays where it is while the crew walks along it.
    let count = 0;
    for (let x = Math.ceil(walked / Lowering.JOINT) * Lowering.JOINT; x < walked + crew.elements * crew.size && count < this.sleeves.instanceMatrix.count; x += Lowering.JOINT) {
      this.at(x - walked, p, t);
      this.sleeves.setMatrixAt(count++, this.m.compose(p, this.q.setFromUnitVectors(X, t), this.one));
    }
    this.sleeves.count = count;
    this.sleeves.instanceMatrix.needsUpdate = true;
    count = 0;
    for (let k = Math.ceil(walked / crew.skids.apart); count < this.skids.instanceMatrix.count; k++) {
      const x = k * crew.skids.apart;
      this.q.setFromAxisAngle(Z, Math.atan((rolling(crew, x + 0.5) - rolling(crew, x - 0.5)) / 1));
      this.skids.setMatrixAt(count++, this.m.compose(p.set(x, rolling(crew, x), crew.skids.line), this.q, this.one));
    }
    this.skids.instanceMatrix.needsUpdate = true;

    this.ropes.start();
    let wheels = 0;
    const sheave = (at: THREE.Vector3, turn: number) => this.sheaves.setMatrixAt(wheels++, this.m.compose(at, this.q.setFromAxisAngle(X, turn), this.one));
    this.rigs.forEach((rig, i) => rig.pose(walked + crew.stations[i]!, walked, this.at(crew.stations[i]!, new THREE.Vector3()), this.ropes, sheave));
    this.ropes.done();
    this.sheaves.count = wheels;
    this.sheaves.instanceMatrix.needsUpdate = true;
  }
}

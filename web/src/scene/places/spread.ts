/** Lowering-in: four sidebooms lay a welded 24-inch line in its trench across a farm field (web/machines/src/lowering.rs). */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { crew as read, DRIVER, rolling } from "../../models/spread-plan";
import { crewOf, lie, many, V, type Kit, type Place } from "../set";
import { ACROSS, crumb, lumpy, scatter, Sheet, trench as cutAt } from "../earth";
import { Lowering } from "../spread";

const LONG = 190;
export async function spread(kit: Kit): Promise<Place> {
  const plan = read(kit.machines.shape("lowering"));
  const [layer, timber] = await Promise.all([kit.model("pipelayer"), kit.model("timber")]);
  const machine = kit.machines.open("lowering");
  const line = new Lowering(layer, timber, machine, plan);
  const { Driver } = await import("../driver");
  const drivers = line.rigs.map((rig, i) => {
    const driver = new Driver(layer, DRIVER.pipelayer, { seed: 31 + i * 5 });
    rig.tractor.add(driver.group);
    return driver;
  });
  const drive = (seconds: number) => line.rigs.forEach((rig, i) => rig.drive(drivers[i]!, seconds));
  const group = new THREE.Group();
  const inner = new THREE.Group();
  group.add(inner);
  // The solved length runs from well behind the last sideboom to well ahead of the first; the crew stands at the middle.
  const middle = (plan.stations[0]! + plan.stations[3]!) / 2 + 8;
  inner.position.x = -middle;
  inner.add(line.group, trench(plan, middle));
  const ground = (x: number) => rolling(plan, x);
  // Stakes along both edges of the right-of-way, and through the field ahead where no pipe is strung yet.
  many(timber, "stake", inner, Array.from({ length: 30 }, (_, i) => [middle - LONG + 10 + i * 13, 0, i % 2 ? 11.6 : -11.4] as const).map(([x, , z]) => [x, ground(x), z, 0.3] as const));
  const hands = await crewOf(
    [
      { role: "supervisor", at: [middle + 13, ground(middle + 13), 1.9], to: [middle + 4, 1, 2.6], work: "radio", seed: 4 },
      { role: "operator", at: [middle - 23, ground(middle - 23), 2.4], to: [middle - 29, -0.4, 0], work: "point", seed: 9 },
      { role: "surveyor", at: [middle + 30, ground(middle + 30), 5.2], to: [middle + 24, 1, 3], work: "tablet", seed: 12 },
    ],
    inner,
  );
  if (kit.settle) machine.step(4);
  line.pose();
  drive(0);
  return {
    site: "spread",
    group,
    level: 0,
    shadow: { reach: 46, at: [0, 0, 0] },
    grade(h) {
      this.level = lie(h, "spread", [120, 12]);
      h.grade({ at: SITES.spread.at, half: [LONG, 13], blend: 30, level: this.level, shape: (along, across) => (Math.abs(across) < 26 ? ground(along + middle) : 0) });
    },
    ink(pen) {
      pen.line("earth", [[-LONG - 80, 0], [LONG + 80, 0]], 24);
      // Topsoil stripped from the working side is windrowed along the edge, and the tractors' way is beaten bare.
      for (const z of [5, 7.6]) pen.line("earth", [[-LONG, z], [LONG, z]], 1.6);
    },
    keep: (x, z) => Math.abs(z - SITES.spread.at[1]) < 24 && Math.abs(x - SITES.spread.at[0]) < LONG + 60,
    cuts: [{ at: [0, 0], half: [LONG - 1, 1.55] }],
    marks: { laid: V(-34, -0.9, 0), strung: V(44, 0.9, 3), staked: V(76, 1, 11.6) },
    step(seconds) {
      machine.step(seconds);
      line.pose();
      drive(seconds);
      hands.step(seconds);
    },
    follow: () => V(machine.value("walked"), 0, 0),
  };
}

/** The open trench, its floor graded to the solver's, and the spoil thrown up on the side away from the crew. */
function trench(plan: ReturnType<typeof read>, middle: number): THREE.Group {
  const out = new THREE.Group();
  const { deep, half } = plan.trench;
  const [long, short] = plan.roll;
  const floor = (x: number) => long![0] * Math.sin(x / long![1] + long![2]) + (0.05 / 0.12) * short![0] * Math.sin(x / short![1] + short![2]) - deep;
  // Rows a hand and a half apart where the crew works, wider apart towards the ends.
  const rows = [middle - LONG];
  while (rows[rows.length - 1]! < middle + LONG) rows.push(rows[rows.length - 1]! + 0.14 + 0.36 * Math.min(1, Math.max(0, Math.abs(rows[rows.length - 1]! - middle) - 50) / 40));
  const cut = new Sheet(rows.length, ACROSS);
  rows.forEach((x, i) => {
    const [top, low] = [rolling(plan, x), floor(x)];
    for (let k = 0; k < ACROSS; k++) {
      const p = cutAt(x, k, { deep: top - low, half, lean: 0.36 / deep, teeth: 7, seed: 300 });
      cut.put(i, k, x, top + p.y, p.z, p.shade, p.cut, -p.y);
    }
  });
  cut.done();
  // The soil that came out, swollen by a quarter and lying at its slope of rest, bucket by bucket.
  const area = deep * (2 * half + 0.36) * 1.25;
  const rest = 0.67;
  const high = (x: number) => Math.sqrt(area * rest) * (0.84 + 0.2 * crumb(x / 3.1, 5) + 0.12 * crumb(x / 1.3, 15));
  const mid = (x: number) => -4.3 + 0.35 * (crumb(x / 2.6, 25) - 0.5);
  const heaped = (x: number, z: number) => {
    const h = high(x);
    return Math.min(h - rest * Math.abs(z - mid(x)) * (0.93 + 0.14 * crumb(x / 0.9, z > mid(x) ? 35 : 45)), h * 0.93);
  };
  const over = 41;
  const heap = new Sheet(rows.length, over);
  rows.forEach((x, i) => {
    const wide = high(x) / rest / 0.93 + 0.15;
    for (let k = 0; k < over; k++) {
      const z = mid(x) + ((k / (over - 1)) * 2 - 1) * wide;
      const [y, rough] = [heaped(x, z), lumpy(x, z + 60)];
      heap.put(i, k, x, rolling(plan, x) + (y > 0.02 ? y + rough * Math.min(0.07, y * 0.3) : -0.08), z, 0.12 * Math.max(0, -rough));
    }
  });
  heap.done();
  // Clods that rolled to the heap's foot and along the trench's edge, thickest where the crew works.
  const loose = scatter(1500, 63, (next, size) => {
    const x = middle + (next() * 2 - 1) ** 3 * 75;
    const onHeap = next() < 0.72;
    const z = onHeap ? mid(x) + (next() + next() - 1) * 3.4 : (next() < 0.5 ? -1 : 1) * (half + 0.45 + next() ** 2 * 0.9);
    return new THREE.Vector3(x, rolling(plan, x) + (onHeap ? Math.max(0, heaped(x, z)) + 0.03 : 0.03) + size * 0.25, z);
  });
  out.add(cut.mesh, heap.mesh, loose);
  return out;
}

/** Lowering-in: four sidebooms lay a welded 24-inch line in its trench across a farm field (web/machines/src/lowering.rs). */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { crew as read, DRIVER, rolling } from "../../models/spread-plan";
import { material } from "../material";
import { crewOf, lie, many, V, type Kit, type Place } from "../set";
import { Lowering, Sheet, steady } from "../spread";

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
  const [step, count] = [0.4, Math.round((2 * LONG) / 0.4) + 1];
  const { deep, half } = plan.trench;
  const [long, short] = plan.roll;
  const floor = (x: number) => long![0] * Math.sin(x / long![1] + long![2]) + (0.05 / 0.12) * short![0] * Math.sin(x / short![1] + short![2]) - deep;
  const cut = new Sheet(count, 37, material("soil"));
  for (let i = 0; i < count; i++) {
    const x = middle - LONG + i * step;
    const [top, low] = [rolling(plan, x), floor(x)];
    for (let k = 0; k < 37; k++) {
      const s = Math.sign(k - 18);
      const n = Math.abs(k - 18);
      const rough = (steady(i, k) - 0.5) * 2;
      let [y, z, shade] = [0, 0, 0];
      if (n <= 5) [y, z, shade] = [low - 0.01 + rough * 0.012, (n / 5) * half, 0.42];
      else if (n <= 13) {
        const up = (n - 5) / 8;
        [y, z, shade] = [low + (top - low) * up, half + 0.02 + up * 0.36 + rough * 0.035, 0.42 * (1 - up)];
        if (n === 13) y -= 0.05 * (1 + rough);
      } else [y, z] = [top + 0.03 * (1 + rough) * (1 - (n - 13) / 5) - 0.06 * ((n - 13) / 5), half + 0.42 + ((n - 13) / 5) * 0.85];
      cut.put(i, k, x + (steady(k, i) - 0.5) * 0.12, y, s * z, shade);
    }
  }
  cut.done();
  // The soil that came out, swollen by a quarter and lying at its slope of rest.
  const area = deep * (2 * half + 0.36) * 1.25;
  const rest = 0.67;
  const heap = new Sheet(count, 23, material("soil"));
  for (let i = 0; i < count; i++) {
    const x = middle - LONG + i * step;
    const high = Math.sqrt(area * rest) * (0.86 + 0.3 * steady(i >> 3, 5) * 0.5 + 0.12 * Math.sin(i * 0.21) * steady(i >> 5, 2));
    const wide = high / rest;
    for (let k = 0; k < 23; k++) {
      const t = (k - 11) / 11;
      const rough = steady(i, k + 40) - 0.5;
      const y = high * (1 - Math.abs(t) * 1.03);
      heap.put(i, k, x + rough * 0.2, rolling(plan, x) + (y > 0.02 ? Math.min(y, high * 0.93) + rough * 0.13 : -0.08), -4.3 + t * (wide + 0.1) + rough * 0.12, Math.abs(t) > 0.8 ? 0.15 : 0);
    }
  }
  heap.done();
  out.add(cut.mesh, heap.mesh);
  return out;
}

/**
 * An integrity dig beside a loop under construction: the line in service lies open in a bell hole with a weld cleaned for
 * inspection, while an excavator opens the loop's trench next to it (web/machines/src/digger.rs).
 */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { DRIVER, HOLE, linkage } from "../../models/spread-plan";
import { material } from "../material";
import { crewOf, lie, many, set, V, type Kit, type Place } from "../set";
import { Digger, Sheet, steady } from "../spread";

export async function dig(kit: Kit): Promise<Place> {
  const plan = linkage(kit.machines.shape("digger"));
  const [model, timber, line] = await Promise.all([kit.model("excavator"), kit.model("timber"), kit.model("bell-hole")]);
  const machine = kit.machines.open("digger");
  const digger = new Digger(model, machine, plan);
  const { Driver } = await import("../driver");
  const driver = new Driver(model, DRIVER.excavator, { seed: 14 });
  digger.house.add(driver.group);
  const group = new THREE.Group();
  group.add(digger.group, hole());
  const [hx, hz] = HOLE.at;
  for (const name of line.names) set(line, name, group, [hx, 0, hz]);
  many(timber, "stake", group, Array.from({ length: 12 }, (_, i) => [-52 + i * 11, 0, i % 2 ? 11 : -16] as const));
  const floor = -HOLE.deep + 0.02;
  const hands = await crewOf(
    [
      { role: "engineer", at: [hx + 0.35, floor, hz + 0.95], to: [hx + 0.35, HOLE.pipe.y, hz], work: "inspect", seed: 21 },
      { role: "surveyor", at: [hx - 1.9, floor, hz + 1.1], to: [hx, HOLE.pipe.y, hz], work: "tablet", seed: 33 },
      { role: "supervisor", at: [hx + 6.5, 0, hz + 5.6], to: [hx - 6, 1, 0], work: "stand", seed: 7 },
    ],
    group,
  );
  if (kit.settle) machine.step(9);
  digger.pose(0);
  digger.drive(driver, 0);
  return {
    site: "dig",
    group,
    level: 0,
    shadow: { reach: 26, at: [8, 0, -3] },
    grade(h) {
      this.level = lie(h, "dig", [60, 14]);
      h.grade({ at: SITES.dig.at, half: [78, 17], blend: 24, level: this.level });
    },
    ink(pen) {
      pen.line("earth", [[-90, -3], [90, -3]], 27);
    },
    keep: (x, z) => Math.abs(z - SITES.dig.at[1]) < 30 && Math.abs(x - SITES.dig.at[0]) < 110,
    cuts: [
      { at: [30.2, 0], half: [43, 1.35] },
      { at: [hx, hz], half: [HOLE.half[0] + HOLE.deep + 0.35, HOLE.half[1] + HOLE.deep + 0.35] },
    ],
    marks: { pipe: V(hx + 0.4, HOLE.pipe.y + 0.3, hz), beyond: V(hx - 9.5, 0.3, hz) },
    step(seconds) {
      machine.step(seconds);
      digger.pose(seconds);
      digger.drive(driver, seconds);
      hands.step(seconds);
    },
  };
}

/** The bell hole's floor and laid-back walls, and the soil that came out of it. */
function hole(): THREE.Group {
  const out = new THREE.Group();
  const { at, half, deep, back } = HOLE;
  const [n, m] = [65, 45];
  const pit = new Sheet(n, m, material("soil"));
  const edge = [half[0] + deep * back + 0.6, half[1] + deep * back + 0.6];
  for (let i = 0; i < n; i++)
    for (let k = 0; k < m; k++) {
      const [x, z] = [((i / (n - 1)) * 2 - 1) * edge[0]!, ((k / (m - 1)) * 2 - 1) * edge[1]!];
      const off = Math.max(0, Math.abs(x) - half[0], Math.abs(z) - half[1]);
      const y = Math.min(0, -deep + off / back);
      const rough = steady(i, k) - 0.5;
      // Its lip lies a finger's width over the ground, and its outermost edge turns down into it, so no daylight shows.
      const rim = i === 0 || k === 0 || i === n - 1 || k === m - 1;
      const lip = y >= -0.001 ? (rim ? -0.4 : 0.02 + rough * 0.02) : off > 0 && y < -0.02 ? rough * 0.16 : rough * 0.05;
      pit.put(i, k, at[0] + x + rough * 0.1, y + lip, at[1] + z + (steady(k, i) - 0.5) * 0.1, Math.min(0.45, (-y / deep) * 0.45));
    }
  pit.done();
  const heap = new Sheet(41, 31, material("soil"));
  for (let i = 0; i < 41; i++)
    for (let k = 0; k < 31; k++) {
      const [x, z] = [((i / 40) * 2 - 1) * 6.4, ((k / 30) * 2 - 1) * 3.1];
      const rough = steady(i + 7, k) - 0.5;
      const y = 1.75 - 0.67 * Math.hypot(Math.max(0, Math.abs(x) - 3.2), z);
      heap.put(i, k, at[0] + x + rough * 0.15, y > 0.03 ? Math.min(y, 1.6 + 0.12 * Math.sin(x)) + rough * 0.14 : -0.1, at[1] - 7.7 + z, 0);
    }
  heap.done();
  out.add(pit.mesh, heap.mesh);
  return out;
}

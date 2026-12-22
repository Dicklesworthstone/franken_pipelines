/**
 * An integrity dig beside a loop under construction: the line in service lies open in a bell hole with a weld cleaned for
 * inspection, while an excavator opens the loop's trench next to it (web/machines/src/digger.rs).
 */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { DRIVER, HOLE, linkage } from "../../models/spread-plan";
import { crewOf, lie, many, set, V, type Kit, type Place } from "../set";
import { crumb, lumpy, scatter, Sheet } from "../earth";
import { Digger } from "../spread";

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
      { role: "supervisor", at: [hx - 3.4, 0, hz + 5.6], to: [hx, HOLE.pipe.y, hz], work: "stand", seed: 7 },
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
    marks: { pipe: V(hx + 0.4, HOLE.pipe.y + 0.3, hz), beyond: V(-60, 0.3, hz) },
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
  const top = half.map((h) => h + deep * back) as [number, number];
  const edge = top.map((t) => t + 0.7) as [number, number];
  const pitch = 0.1;
  const [n, m] = edge.map((e) => Math.round((e * 2) / pitch) + 1) as [number, number];
  const pit = new Sheet(n, m);
  /** Height of the dug ground at a place measured from the hole's middle, and how far outside its floor that is. */
  const dug = (x: number, z: number) => {
    // Corners are swept round by the bucket, and the walls were not cut dead straight.
    const [a, b] = [Math.max(0, Math.abs(x) - half[0]), Math.max(0, Math.abs(z) - half[1])];
    const off = Math.hypot(a, b) + (a + b > 0 ? 0.16 * (crumb(x / 1.4 + 3, z / 1.4) - 0.5) : 0);
    return { off, y: Math.min(0, -deep + off / back) };
  };
  for (let i = 0; i < n; i++)
    for (let k = 0; k < m; k++) {
      const [x, z] = [((i / (n - 1)) * 2 - 1) * edge[0], ((k / (m - 1)) * 2 - 1) * edge[1]];
      const { off, y } = dug(x, z);
      const rough = lumpy(x, z);
      // Its lip lies a finger's width over the ground, and its outermost edge turns down into it, so no daylight shows.
      const rim = i === 0 || k === 0 || i === n - 1 || k === m - 1;
      const wall = off > 0 && y < -0.02;
      const lip = y >= -0.001 ? (rim ? -0.4 : 0.03 + 0.03 * rough) : wall ? 0.055 * rough + 0.035 * Math.sin((off * 5.2 + 0.3 * crumb(x / 2, z / 2)) * Math.PI * 2 * 0.55) : 0.02 * rough;
      pit.put(i, k, at[0] + x, y + lip, at[1] + z, Math.min(0.45, (-y / deep) * 0.45), y < -0.05 ? Math.min(1, -y * 2) * 0.8 : 0, -y);
    }
  pit.done();
  const [long, wide] = [6.4, 3.2];
  const [p, q] = [Math.round((long * 2) / 0.12) + 1, Math.round((wide * 2) / 0.12) + 1];
  const heap = new Sheet(p, q);
  /** The heap: two truckloads side by side at their slope of rest. */
  const piled = (x: number, z: number) => {
    const slope = 1.72 + 0.2 * (crumb(x / 1.6, 4) - 0.5) - 0.67 * Math.hypot(Math.max(0, Math.abs(x) - 3.2), z * (1 + 0.1 * (crumb(x / 1.1, 9) - 0.5)));
    return Math.min(slope, 1.52 + 0.1 * Math.sin(x) - 0.04 * z * z);
  };
  for (let i = 0; i < p; i++)
    for (let k = 0; k < q; k++) {
      const [x, z] = [((i / (p - 1)) * 2 - 1) * long, ((k / (q - 1)) * 2 - 1) * wide];
      const y = piled(x, z);
      const rough = lumpy(x + 20, z);
      heap.put(i, k, at[0] + x, y > 0.02 ? y + 0.06 * rough : -0.1, at[1] - 7.7 + z, y > 0.02 ? 0.12 * Math.max(0, -rough) : 0);
    }
  heap.done();
  // Clods that rolled down to the heap's foot, lie on it, or fell back into the hole.
  const loose = scatter(520, 31, (next, size) => {
    const pick = next();
    if (pick < 0.7) {
      const [x, z] = [(next() * 2 - 1) * (long + 0.9), (next() * 2 - 1) * (wide + 0.6)];
      return new THREE.Vector3(at[0] + x, Math.max(0, piled(x, z)) + 0.04 + size * 0.25, at[1] - 7.7 + z);
    }
    const [x, z] = [(next() * 2 - 1) * edge[0], (next() * 2 - 1) * edge[1]];
    const { off, y } = dug(x, z);
    // Few stay on the slope; most reach its foot.
    if (off > 0.5 && y < -0.05 && next() < 0.75) return undefined;
    return new THREE.Vector3(at[0] + x, y + 0.03 + size * 0.25, at[1] + z);
  });
  out.add(pit.mesh, heap.mesh, loose);
  return out;
}

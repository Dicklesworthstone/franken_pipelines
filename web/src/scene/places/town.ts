/**
 * Where the gas is used: Jersey Shore as a laser survey found it, every roof, chimney, tree and parked car in its place,
 * and the small station in an open lot off the main street where a pipeline's gas is metered and handed to the town's mains.
 */
import * as THREE from "three";
import { SITES } from "../../land/land";
import { RUN, VALVE } from "../../models/meter-plan";
import { Cars, colourOf, type Car, type CarName } from "../cars";
import { Sheet, tint } from "../cladding";
import { paving } from "../country";
import { fence } from "../fence";
import { office, OFFICE } from "../office";
import { poles } from "../poles";
import { crewOf, many, set, V, type Kit, type Place } from "../set";
import { buildTown } from "../town";
import { Traffic } from "../traffic";

/** The station's yard: its middle, its bearing (it lies square to the streets), and its fence about that middle. */
const YARD = { at: [34.5, -61], turn: -0.349, half: [14.5, 7.5] } as const;
/** Where whoever looks at the town mostly stands. */
const EYE = [14, -88] as const;
/** And whoever looks at the office. */
const CORNER = [104, 50] as const;
/** Stalls along the office's west end: how far out, how many and how wide. */
const STALLS = { out: 9.5, count: 8, wide: 2.75, long: 5.5 } as const;
const chance = (n: number) => {
  const s = Math.sin(n * 78.233 + 4.7) * 43758.5453;
  return s - Math.floor(s);
};

/** `office` puts the true shadows on the office instead of the regulator yard. */
export async function town(kit: Kit, o: { office?: boolean } = {}): Promise<Place> {
  const at = SITES.town.at;
  const [ground, all_, paved, meter, run, yard, filter, side, cars, plant, things] = await Promise.all([kit.land.approach("town"), kit.land.town(), paving(), kit.model("meter"), kit.model("meter-run"), kit.model("gate-yard"), kit.model("separator"), kit.model("side-gate"), kit.model("cars"), kit.model("office-yard"), kit.model("furniture")]);
  // The office takes the lot of what stands there.
  const data = { ...all_, blocks: all_.blocks.filter((b) => !(OFFICE.houses as readonly number[]).includes(b.house)) };
  const [c, s] = [Math.cos(YARD.turn), Math.sin(YARD.turn)];
  /** From the yard's own axes to metres from the place. */
  const out = (u: number, v: number): [number, number] => [YARD.at[0] + u * c - v * s, YARD.at[1] + u * s + v * c];
  let sum = 0;
  for (let i = -4; i <= 4; i++) for (let j = -4; j <= 4; j++) (([x, z]) => (sum += ground.height(at[0] + x, at[1] + z)))(out((i / 4) * YARD.half[0], (j / 4) * YARD.half[1]));
  const level = sum / 81;
  ground.grade({ at: [at[0] + YARD.at[0], at[1] + YARD.at[1]], half: [YARD.half[0] + 1, YARD.half[1] + 1], turn: YARD.turn, blend: 7, level });

  const [oc, os] = [Math.cos(OFFICE.turn), Math.sin(OFFICE.turn)];
  const lotAt = (u: number, v: number): [number, number] => [OFFICE.at[0] + u * oc - v * os, OFFICE.at[1] + u * os + v * oc];
  const inOffice = (x: number, z: number, more = 0) => Math.abs((x - OFFICE.at[0]) * oc + (z - OFFICE.at[1]) * os) < OFFICE.half[0] + more && Math.abs((z - OFFICE.at[1]) * oc - (x - OFFICE.at[0]) * os) < OFFICE.half[1] + more;
  const floor = ground.height(at[0] + OFFICE.at[0], at[1] + OFFICE.at[1]);
  ground.grade({ at: [at[0] + OFFICE.at[0], at[1] + OFFICE.at[1]], half: [OFFICE.half[0] + 3, OFFICE.half[1] + 2.6], turn: OFFICE.turn, blend: 6, level: floor });

  const group = new THREE.Group();
  const built = buildTown(kit.land, data, { at, level, eye: EYE, also: CORNER });
  const home = office(plant, things);
  home.group.position.set(OFFICE.at[0], floor - level + 0.02, OFFICE.at[1]);
  home.group.rotation.y = -OFFICE.turn;
  home.group.updateMatrixWorld(true);
  group.add(home.group);
  group.add(built.group);
  const { height } = built;
  const inYard = (x: number, z: number, more = 0) => Math.abs((x - YARD.at[0]) * c + (z - YARD.at[1]) * s) < YARD.half[0] + more && Math.abs((z - YARD.at[1]) * c - (x - YARD.at[0]) * s) < YARD.half[1] + more;
  group.add(poles(built, { height, level, eye: EYE, reach: 430, clear: (x, z) => !inYard(x, z, 2) && !inOffice(x, z, 4) && !built.inside(x, z, 0.8) && !built.onStreet(x, z, 0.3) }));

  /* The station: two meter runs, one in service and one shut in, behind a filter. */
  const lot = new THREE.Group();
  lot.position.set(YARD.at[0], 0, YARD.at[1]);
  lot.rotation.y = -YARD.turn;
  group.add(lot);
  for (const z of [2.6, 0]) {
    const one = new THREE.Group();
    one.position.set(-1.5, RUN.height, z);
    set(run, "run", one);
    set(meter, "whole", one);
    set(meter, "handwheel", one, [VALVE.x, VALVE.gear.y, (VALVE.gear.teeth * VALVE.gear.module) / 2 + VALVE.gear.worm]);
    lot.add(one);
  }
  for (const n of filter.names) set(filter, n, lot, [-4.5, 0, -4.4]);
  set(yard, "building", lot, [9.9, 0, -1.8], Math.PI);
  set(yard, "cabinet", lot, [6.4, 0, 4.5]);
  set(side, "light", lot, [6.7, 0, -6.4], Math.PI / 2);
  many(side, "post", lot, [[-9.1, 0, 5.2], [-6.9, 0, 5.2], [-4.7, 0, 5.2]]);
  many(yard, "marker", lot, [[-15.6, 0, 2.6], [-15.6, 0, 0], [15.6, 0, 2.4]]);
  set(yard, "test post", lot, [-15.7, 0, 1.3]);
  const [X, Z] = YARD.half;
  set(yard, "sign", lot, [X - 7.4, 0, Z + 0.08]);
  lot.add(fence([[[X - 6, Z], [-X, Z], [-X, -Z], [X, -Z], [X, Z], [X - 1.1, Z]]]));
  const hands = await crewOf([{ role: "operator", at: [5.6, 0, 5.3], to: [6.4, 1.4, 4.5], work: "tablet", seed: 23 }], lot);

  /* Every car the survey saw, by its length and height; the company's own truck at the gate; and the traffic. */
  const main = built.through([44, 21], [-286, 91], [857, -260]);
  const parked = data.cars.map((p, i) => {
    const [x, z] = [p.x - at[0], p.z - at[1]];
    const kind: CarName = p.long > 5.15 && p.tall > 1.5 ? "pickup" : p.tall > 1.56 ? "sport" : p.long > 4.6 && chance(i) < 0.3 ? "estate" : "saloon";
    const far = Math.hypot(x - EYE[0], z - EYE[1]);
    return { x, z, turn: p.turn + (chance(i + 0.5) < 0.5 ? Math.PI : 0), kind, colour: colourOf(chance(i + 0.25)), size: far < 60 ? "near" : far < 170 ? "far" : "small", far } as const;
  }).filter((p) => {
    // What the survey took for a car on a bank is brush.
    const steep = Math.hypot(height(p.x + 2, p.z) - height(p.x - 2, p.z), height(p.x, p.z + 2) - height(p.x, p.z - 2)) / 4;
    return p.far < 1100 && steep < 0.16 && !inYard(p.x, p.z, 1) && !inOffice(p.x, p.z, 2 + STALLS.out) && !built.onStreet(p.x, p.z, -1.9);
  });
  const [tx, tz] = out(X - 3.4, Z + 5.2);
  const own = { x: tx, z: tz, turn: YARD.turn, kind: "pickup", colour: "#e4e5e2", size: "near" } as const;
  const driving: CarName[] = ["saloon", "sport", "pickup", "sport", "estate", "saloon", "pickup", "sport", "saloon", "pickup"];
  // Whoever works at the office has parked by its door.
  const stall = (i: number) => lotAt(-OFFICE.half[0] - STALLS.out, (i - (STALLS.count - 1) / 2) * STALLS.wide - 1.5);
  const staff = ([[0, "sport"], [1, "saloon"], [3, "pickup"], [4, "sport"], [6, "estate"], [7, "saloon"]] as const).map(([i, kind], k) => {
    const [x, z] = stall(i);
    return { x, z, turn: OFFICE.turn + (chance(k + 300) < 0.8 ? 0 : Math.PI), kind, colour: colourOf(chance(k * 1.7 + 321)), size: "near" } as const;
  });
  const still = [...parked, own, ...staff];
  const all = new Cars(cars, [...still, ...driving.map((kind, i): Car => ({ kind, size: "near", colour: colourOf(chance(i + 900)) }))]);
  still.forEach((p, i) => all.put(i, height, p.x, p.z, p.turn, 6 * chance(i + 0.75)));
  group.add(all.group);
  /** Whether a place is in the office's own car park. */
  const stripes = (x: number, z: number) => {
    const [px, pz] = lotAt(-OFFICE.half[0] - STALLS.out - 2, -1.5);
    return Math.abs((x - px) * oc + (z - pz) * os) < 7.5 && Math.abs((z - pz) * oc - (x - px) * os) < (STALLS.count * STALLS.wide) / 2 + 3;
  };
  const paint = new Sheet();
  for (let i = 0; i <= STALLS.count; i++) {
    const [z, mid] = [(i - STALLS.count / 2) * STALLS.wide - 1.5, -OFFICE.half[0] - STALLS.out];
    // Each stripe follows the ground in short lengths.
    for (let k = 0; k < 6; k++) {
      const [a, b] = [k, k + 1].map((q) => mid - STALLS.long / 2 + (q * STALLS.long) / 6) as [number, number];
      const corner = (u: number, v: number): [number, number, number] => (([x, y]) => [x, height(x, y) + 0.012, y] as [number, number, number])(lotAt(u, v));
      paint.poly("paint", tint("#dcdcd4"), [corner(a, z + 0.05), corner(b, z + 0.05), corner(b, z - 0.05), corner(a, z - 0.05)], [0, 0, 0]);
    }
  }
  const lines = paint.mesh();
  lines.castShadow = false;
  group.add(lines);
  const traffic = new Traffic(all, driving, still.length, main, height, 1.6);

  return {
    site: "town",
    group,
    level,
    shadow: o.office ? { reach: 46, at: [134, floor - level, 36] } : { reach: 62, at: [48, 0, -44] },
    ink(pen) {
      for (const b of built.bridges) pen.clear([b.x, b.z], 2 * b.long, 2 * b.wide + 9, b.turn);
      pen.clear(YARD.at, 2 * X + 2.4, 2 * Z + 2.4, YARD.turn);
      pen.box("gravel", YARD.at, 2 * X + 2.4, 2 * Z + 2.4, YARD.turn);
      pen.clear(OFFICE.at, 2 * OFFICE.half[0] + 7, 2 * OFFICE.half[1] + 6, OFFICE.turn);
      // Stone under the building and its walks; what is left of the lot is lawn.
      pen.box("gravel", OFFICE.at, 2 * OFFICE.half[0] + 1.6, 2 * OFFICE.half[1] + 4.4, OFFICE.turn);
      pen.box("gravel", lotAt(-OFFICE.half[0] - 1.8, OFFICE.half[1] - 3), 4, 11, OFFICE.turn);
      pen.box("road", lotAt(-OFFICE.half[0] - STALLS.out - 2, -1.5), 13, STALLS.count * STALLS.wide + 4, OFFICE.turn);
    },
    paving: paved,
    keep: (x, z) => built.holds(x, z) || inOffice(x - at[0], z - at[1], 4.6),
    trees: built.trees.filter((t) => !inYard(t.at[0] - at[0], t.at[2] - at[1], 2) && !inOffice(t.at[0] - at[0], t.at[2] - at[1], 5) && !stripes(t.at[0] - at[0], t.at[2] - at[1])),
    marks: { town: V(150, height(150, 40) + 12, 40), station: V(YARD.at[0], RUN.height + 1.2, YARD.at[1]), roof: home.group.localToWorld(home.marks.roof), door: home.group.localToWorld(home.marks.door) },
    step(seconds) {
      traffic.step(seconds);
      hands.step(seconds);
    },
  };
}

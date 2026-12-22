/**
 * The gas-fired power plant: one gas turbine with its boiler and stack, the steam turbine's hall, the cooling tower, and
 * the line that takes the power away over the hills. What turns, steams and swings is solved (web/machines/src/plant.rs
 * and wind.rs). The hall's near wall and roof are left off, and the turbine is cut open, so that its rotor can be seen.
 */
import * as THREE from "three";
import { ROUTES, SITES } from "../../land/land";
import { SUN } from "../../land/sun";
import { AXLE, CELL, FAN, GSU, HOUSE, INLET, LEADS, STACK } from "../../models/power-plan";
import { fence } from "../fence";
import { Plume } from "../plume";
import { crewOf, lie, many, set, V, type Kit, type Place } from "../set";
import { Line, slack, strands, type Strand } from "../wires";

/** Everything is set out from the turbine's first wheel, which stands this far east of the site's middle. */
const EAST = -LEADS.x;
const YARD = -0.12;
/** Ground the plant stands on: middle and half sides. */
const PAD = { at: [52, -32], half: [100, 80] } as const;
const STEAM = { at: [47, -50], half: [19, 13] } as const;
const TOWER = { x: 32, z: -92 } as const;
/** The switchyard: the frame the wires come down on, the three tubes of the bus, then breaker, switch and frame of each bay. */
const GRID = { first: -58, bus: [-64, -67, -70], breaker: -79, open: -87, last: -97, bays: [-8, 8], phase: 3 } as const;

export interface Options {
  /** Leaves the whole hall standing, for a view from the air. */
  whole?: boolean;
}
export async function power(kit: Kit, o: Options = {}): Promise<Place> {
  const names = ["gas-turbine", "generator", "turbine-hall", "intake", "boiler", "cooling-cell", "transformer", "lattice-tower", "switchyard", "steam-hall", "pipe-rack", "side-gate", "separator", "gate-yard"];
  const [turbine, generator, hall, intake, boiler, cell, transformer, pylon, yard, steam, rack, side, filter, small] = await Promise.all(names.map((n) => kit.model(n)));
  const group = new THREE.Group();
  const plant = kit.machines.open("plant");

  /* The gas turbine and what it drives, in their hall. */
  const turning: THREE.Mesh[] = [];
  for (const [model, moving] of [[turbine!, "rotor"], [generator!, "shaft"]] as const)
    for (const n of model.names) {
      const mesh = set(model, n, group, [EAST, AXLE, 0]);
      if (n === moving) turning.push(mesh);
    }
  for (const n of hall!.names) if (o.whole || n === "inside") set(hall!, n, group, [EAST + HOUSE.at, 0, 0]);
  set(intake!, "intake", group, [EAST + INLET, 0, 0]);
  for (const n of boiler!.names) set(boiler!, n, group, [EAST, 0, 0]);

  /* The steam side. */
  set(steam!, "steam-hall", group, [STEAM.at[0], 0, STEAM.at[1]]);
  many(rack!, "bay", group, [-38.8, -32.8, -26.8, -20.8].map((z) => [EAST + 26.6, 0, z] as const));
  const cells = Array.from({ length: CELL.count }, (_, i) => TOWER.x + i * CELL.side);
  many(cell!, "cell", group, cells.map((x) => [x, 0, TOWER.z] as const));
  set(cell!, "end", group, [TOWER.x + (CELL.count - 0.5) * CELL.side, 0, TOWER.z]);
  set(cell!, "end", group, [TOWER.x - 0.5 * CELL.side, 0, TOWER.z], Math.PI);
  set(cell!, "steps", group, [TOWER.x - 0.5 * CELL.side + 14.9, 0, TOWER.z + CELL.side / 2 + 1.2], Math.PI);
  const fans = cell!.copies("fan", cells.length);
  fans.frustumCulled = false;
  group.add(fans);
  const ages = kit.machines.shape("plant").slice(7);
  const [h, b] = [THREE.MathUtils.degToRad(SUN.height), THREE.MathUtils.degToRad(SUN.bearing)];
  const plume = new Plume(plant, ages, cells.map((x) => V(x, 0, TOWER.z)), V(Math.cos(h) * Math.sin(b), Math.sin(h), -Math.cos(h) * Math.cos(b)));
  group.add(plume.mesh);

  /* The switchyard. */
  const step = LEADS.to - 1.6 - GSU.stub;
  for (const n of transformer!.names) set(transformer!, n, group, [0, YARD, step], Math.PI);
  const second: [number, number, number] = [STEAM.at[0] - STEAM.half[0] - 3, YARD, -52];
  set(transformer!, "transformer", group, second, -Math.PI / 2);
  many(yard!, "gantry", group, [[0, YARD, GRID.first, Math.PI / 2], ...GRID.bays.map((x) => [x, YARD, GRID.last, Math.PI / 2] as const)]);
  many(yard!, "breaker", group, GRID.bays.map((x) => [x, YARD, GRID.breaker, Math.PI / 2] as const));
  many(yard!, "switch", group, GRID.bays.map((x) => [x, YARD, GRID.open, Math.PI / 2] as const));
  many(yard!, "post", group, GRID.bus.flatMap((z) => [-14, -4.6, 4.6, 14].map((x) => [x, YARD, z] as const)));
  const wires: Strand[] = GRID.bus.map((z) => ({ r: 0.05, points: [V(-15, YARD + 6.45, z), V(0, YARD + 6.45, z), V(15, YARD + 6.45, z)] }));
  const beam = YARD + 13.4;
  const phases = [-GRID.phase, 0, GRID.phase];
  const hang = (at: THREE.Vector3, way: THREE.Vector3) => {
    const s = set(pylon!, "string", group, [at.x, at.y, at.z]);
    s.quaternion.setFromUnitVectors(V(0, -1, 0), way.clone().normalize());
    return at.clone().addScaledVector(way.clone().normalize(), 2.5);
  };
  phases.forEach((x, i) => {
    // From the turbine's transformer over the first frame and down to its tube of the bus.
    const top = V(GSU.high[i]!, YARD + 7.95, step - 0.35);
    const eye = V(x, beam, GRID.first);
    const [south, north] = [hang(V(eye.x, eye.y, eye.z + 0.42), V(0, -0.25, 1)), hang(V(eye.x, eye.y, eye.z - 0.42), V(0, -0.7, -1))];
    wires.push(slack(top, south, 0.35), slack(south, north, 1.7), slack(north, V(x, YARD + 6.5, GRID.bus[i]!), 0.15));
    // The steam turbine's joins at the end of the bus.
    wires.push(slack(V(second[0] + 0.35, YARD + 7.95, second[2] + GSU.high[2 - i]!), V(14.9, YARD + 6.45, GRID.bus[i]!), 0.5));
    for (const bay of GRID.bays) {
      const at = bay + x;
      const near = V(at, YARD + 5.35, GRID.breaker + 1.72);
      const far = V(at, YARD + 5.35, GRID.breaker - 1.72);
      wires.push(slack(V(at, YARD + 6.45, GRID.bus[i]!), near, 0.25), slack(far, V(at, YARD + 6.5, GRID.open + 1.5), 0.15), slack(V(at, YARD + 6.5, GRID.open - 1.5), V(at, beam - 0.9, GRID.last - 1.9), 0.4));
    }
  });
  const starts = GRID.bays.flatMap((bay) => phases.map((x) => hang(V(bay + x, beam, GRID.last - 0.42), V(0, -0.3, -1))));
  group.add(strands(wires, "#a4a8a9"));
  // Outer wires go to the long middle arms, so that none crosses another: arms from the bottom up, left then right.
  const first: [number, number] = [1.5, GRID.last - 48];
  const route: [number, number][] = [first, ...ROUTES.wires.line.slice(1).map(([x, z]): [number, number] => [x - SITES.power.at[0], z - SITES.power.at[1]])];
  const line = new Line(pylon!, route, [starts[2]!, starts[3]!, starts[0]!, starts[5]!, starts[1]!, starts[4]!], kit.wind);
  group.add(line.group);
  const [y0, y1] = [GRID.first + 3, GRID.last - 3];
  const links = fence([[[-4, y0], [-18, y0], [-18, y1], [19, y1], [19, y0], [4, y0]]]);
  links.position.y = YARD;
  group.add(links);

  /* The gas comes in by its own valves and filter. */
  set(side!, "side-gate", group, [EAST + 24, YARD, 27]);
  for (const n of filter!.names) set(filter!, n, group, [EAST + 36, YARD, 27]);
  for (const [x, z] of [[-20, 24], [EAST + 54, 24], [EAST + 60, -30], [-20, -40]] as const) set(side!, "light", group, [x, YARD, z], 0.4);
  set(small!, "cabinet", group, [EAST + 17, YARD, 22]);
  const hands = await crewOf([{ role: "engineer", at: [EAST - 4.6, 0, 5.1], to: [EAST - 3, 4.6, 0], work: "point", seed: 21 }, { role: "operator", at: [EAST - 6.1, 0, 5.6], to: [EAST - 4, 3.4, 0], work: "tablet", seed: 34 }], group);

  const [shown, fan] = [plant.index("shown"), plant.index("fan")];
  const [m, q] = [new THREE.Matrix4(), new THREE.Quaternion()];
  const pose = () => {
    // The gas drives the wheels the way their blades are cut: clockwise seen from the generator.
    for (const part of turning) part.rotation.x = plant.value(shown);
    cells.forEach((x, i) => fans.setMatrixAt(i, m.compose(V(x, FAN.at, TOWER.z), q.setFromAxisAngle(V(0, 1, 0), -plant.value(fan) + i * 1.7), V(1, 1, 1))));
    fans.instanceMatrix.needsUpdate = true;
  };
  if (kit.settle) plant.step(0.2);
  pose();
  const place: Place = {
    site: "power",
    group,
    level: 0,
    shadow: { reach: 74, at: [EAST + 8, 0, -18] },
    grade(heights) {
      this.level = lie(heights, "power", [90, 80]);
      const [x, z] = SITES.power.at;
      heights.grade({ at: [x + PAD.at[0], z + PAD.at[1]], half: PAD.half, blend: 60, level: this.level + YARD });
      line.stand((a, c) => (heights.holds(x + a, z + c, 4) ? heights : kit.land.far).height(x + a, z + c) - this.level);
    },
    ink(pen) {
      const [[cx, cz], [hx, hz]] = [PAD.at, PAD.half];
      pen.box("mown", [cx, cz], hx * 2, hz * 2);
      pen.box("gravel", [0.5, (y0 + y1) / 2], 41, y0 - y1 + 4);
      pen.box("gravel", [EAST + 20, -8], 104, 52);
      pen.box("gravel", [TOWER.x + ((CELL.count - 1) / 2) * CELL.side, TOWER.z], CELL.count * CELL.side + 12, CELL.side + 12);
      pen.line("road", [[-30, 34], [128, 34], [128, -76], [14.5, -76.5]], 7);
      pen.line("road", [[-30, 34], [-30, -50], [22, -50]], 7);
      pen.line("road", [[40, 34], [40, 200]], 7);
    },
    keep: (x, z) => Math.abs(x - SITES.power.at[0] - PAD.at[0]) < PAD.half[0] + 26 && Math.abs(z - SITES.power.at[1] - PAD.at[1]) < PAD.half[1] + 26,
    marks: { turbine: V(EAST - 2.5, AXLE + 1.4, 1.2), stack: V(EAST + STACK.x + STACK.r, STACK.tall - 3, 0), line: V(first[0], 36, first[1]) },
    step(seconds) {
      plant.step(seconds);
      pose();
      plume.step(seconds);
      line.step();
      hands.step(seconds);
    },
  };
  return place;
}

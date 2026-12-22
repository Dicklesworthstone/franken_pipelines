/**
 * The company's office, on a real lot by the town's main street: two storeys of brick piers and precast bands with a glazed
 * corner over the door. Windows stand in true openings with the floors, ceilings, columns and desks behind them.
 */
import * as THREE from "three";
import { Frame, Sheet, tint, type P3 } from "./cladding";
import type { Model } from "./model";
import { many, set, V } from "./set";

/** Middle of the building from the town's own, its bearing, half its length and depth, and the surveyed houses it replaces. */
export const OFFICE = { at: [145, 28.5], turn: -0.3, half: [22, 11.5], houses: [1747, 1770, 1813] } as const;
const [LONG, DEEP] = [OFFICE.half[0] * 2, OFFICE.half[1] * 2];
/** Floors, the ceilings over them, sills and heads of the windows, the roof and the top of its parapet. */
const FLOORS = [{ floor: 0.15, ceiling: 3.0, sill: 0.95, head: 2.85 }, { floor: 4.25, ceiling: 7.2, sill: 5.1, head: 7.0 }] as const;
const [ROOF, TOP] = [8.25, 9.1];
/** How far the glazed corner runs along the south side and the west end, in panes. */
const CORNER = { south: 8.25, west: 5.75, panes: [6, 4], top: 7.45 } as const;
const PIER = 0.62;
const WALL = 0.36;
/** The light of the rooms against the sky's: a lit office looks dim from a sunny street. */
const ROOMS = 0.075;

const C = {
  brick: tint("#6f3a2d"),
  precast: tint("#c3bcae"),
  bronze: tint("#2e2b28"),
  panel: tint("#54575a"),
  roof: tint("#c9cac6"),
  walk: tint("#a9a69e"),
  wall: tint("#d9d5cb"),
  tile: tint("#e6e5df"),
  carpet: tint("#5b6167"),
  oak: tint("#8d6b47"),
  blind: tint("#dedbd2"),
  accent: tint("#2f5d62"),
};
const chance = (n: number) => {
  const s = Math.sin(n * 91.17 + 2.3) * 43758.5453;
  return s - Math.floor(s);
};

let glazing: THREE.MeshPhysicalMaterial | undefined;
/** Coated double glazing: a third of the light inside gets out, and an eighth of what falls on it is thrown back. */
const glass = () => {
  if (glazing) return glazing;
  glazing = new THREE.MeshPhysicalMaterial({ color: 0x070b0b, roughness: 0.02, ior: 2.05, transparent: true, opacity: 0.42, depthWrite: false, side: THREE.DoubleSide });
  // What it reflects is as bright as on solid glass; only what lies behind it is dimmed.
  glazing.blending = THREE.CustomBlending;
  glazing.blendSrc = THREE.OneFactor;
  glazing.blendDst = THREE.OneMinusSrcAlphaFactor;
  return glazing;
};

export function office(yard: Model, things: Model): { group: THREE.Group; marks: { roof: THREE.Vector3; door: THREE.Vector3 } } {
  const group = new THREE.Group();
  const [shell, rooms, panes] = [new Sheet(), new Sheet(), new Sheet()];
  const [hx, hz] = OFFICE.half;
  /** The four walls, each seen from outside with x to the right and z toward the street. */
  const sides = [
    { o: [-hx, 0, hz], turn: 0, long: LONG, bays: 8, glazed: [0, CORNER.south], panes: CORNER.panes[0] },
    { o: [-hx, 0, -hz], turn: Math.PI / 2, long: DEEP, bays: 4, glazed: [DEEP - CORNER.west, DEEP], panes: CORNER.panes[1] },
    { o: [hx, 0, -hz], turn: Math.PI, long: LONG, bays: 8 },
    { o: [hx, 0, hz], turn: -Math.PI / 2, long: DEEP, bays: 4 },
  ] as const;
  sides.forEach((side, n) => {
    const out = new Frame(shell, side.o as P3, side.turn);
    const inside = new Frame(rooms, side.o as P3, side.turn);
    const pane = new Frame(panes, side.o as P3, side.turn);
    const bay = side.long / side.bays;
    const [g0, g1] = "glazed" in side ? side.glazed : [-1, -1];
    const clear = (x: number) => x > g0 - 1e-6 && x < g1 + 1e-6;
    /* Piers run the wall's full height; a glazed corner takes the place of those it meets. */
    for (let i = 0; i <= side.bays; i++) {
      const x = i * bay;
      if (g0 >= 0 && x > g0 - 0.1 && x < g1 + 0.1) continue;
      const [a, b] = [Math.max(0, x - PIER), Math.min(side.long, x + PIER)];
      out.box("brick", C.brick, a, b, 0, TOP, -WALL, 0, `yYz${i === 0 ? "x" : ""}${i === side.bays ? "X" : ""}`);
      // The foot of the pier is stone, as is the wall's between them.
      out.box("paint", C.precast, Math.max(0, a - 0.02), Math.min(side.long, b + 0.02), 0, 0.42, -WALL, 0.03, "yz");
      for (const f of FLOORS) inside.box("paint", C.wall, a, b, f.floor, f.ceiling, -WALL - 0.02, -WALL, "yYZ");
    }
    if (g0 >= 0) {
      // Where the glazing ends, a pier closes the brick.
      const x = g0 === 0 ? g1 : g0;
      const [a, b] = g0 === 0 ? [x, x + PIER] : [x - PIER, x];
      out.box("brick", C.brick, a, b, 0, TOP, -WALL, 0, "yYz");
      out.box("paint", C.precast, a, b, 0, 0.42, -WALL, 0.03, "yz");
    }
    for (let i = 0; i < side.bays; i++) {
      let [a, b] = [i * bay + PIER, (i + 1) * bay - PIER];
      if (clear((a + b) / 2)) {
        // A bay the corner cuts in two keeps what is left of it.
        if (g0 === 0 && b > g1 + PIER + 0.5) a = g1 + PIER;
        else continue;
      }
      const back = -WALL;
      const face = -0.11;
      const [low, high] = FLOORS;
      for (const [y0, y1] of [[0, low.sill], [low.head, high.sill], [high.head, TOP]] as const) out.box("brick", C.brick, a, b, y0, y1, back, face, "xXyYz");
      out.box("paint", C.precast, a, b, 0, 0.42, back, face + 0.03, "xXyz");
      // Precast: a band at the upper floor, sills that shed water, and lintels.
      out.box("paint", C.precast, a, b, 3.86, 4.16, back, face + 0.05, "xXz");
      out.box("paint", C.precast, a, b, 8.28, 8.5, back, face + 0.05, "xXz");
      for (const f of FLOORS) {
        out.box("paint", C.precast, a, b, f.sill - 0.11, f.sill, back, face + 0.07, "xXz");
        out.box("paint", C.precast, a, b, f.head, f.head + 0.2, back, face + 0.02, "xXz");
        // The sides of the opening are the piers; the window stands halfway back in it.
        const [z0, z1] = [-0.27, -0.19];
        const bar = 0.055;
        const lights = b - a > 3 ? 3 : b - a > 1.6 ? 2 : 1;
        out.box("paint", C.bronze, a, b, f.sill, f.sill + bar, z0, z1, "xXy");
        out.box("paint", C.bronze, a, b, f.head - bar, f.head, z0, z1, "xXY");
        for (let k = 0; k <= lights; k++) {
          const x = a + bar / 2 + (k * (b - a - bar)) / lights;
          out.box("paint", C.bronze, x - bar / 2, x + bar / 2, f.sill + bar, f.head - bar, z0, z1, "yY");
        }
        pane.poly("paint", C.panel, [[a, f.sill, -0.23], [b, f.sill, -0.23], [b, f.head, -0.23], [a, f.head, -0.23]]);
        // Roller shades, each where somebody left it.
        for (let k = 0; k < lights; k++) {
          const pulled = chance(n * 97 + i * 13 + k * 3 + f.floor);
          if (pulled < 0.45) continue;
          const [x0, x1] = [a + (k * (b - a)) / lights + 0.04, a + ((k + 1) * (b - a)) / lights - 0.04];
          const y = f.head - (f.head - f.sill) * (pulled - 0.4) * 1.1;
          inside.box("paint", C.blind, x0, x1, y, f.head, -0.33, -0.325, "xXY");
          inside.box("paint", C.wall, x0, x1, y - 0.03, y, -0.337, -0.318, "xX");
        }
        inside.box("paint", C.wall, a, b, f.floor, f.sill, back - 0.02, back, "xXyZ");
        inside.box("paint", C.wall, a, b, f.head, f.ceiling, back - 0.02, back, "xXYZ");
      }
    }
    /* The glazed corner: mullions a hand deep, a sash line at each floor, dark glass over the floor's edge. */
    if ("panes" in side) {
      const wide = (g1 - g0) / side.panes;
      const door = n === 1;
      const levels = [0.15, 2.45, 3.05, 4.25, 5.75, CORNER.top];
      for (let k = 0; k <= side.panes; k++) {
        const x = g0 + k * wide;
        // The corner's own post is built once, by the south side.
        if (door && k === side.panes) continue;
        out.box("paint", C.bronze, x - 0.032, x + 0.032, 0.15, CORNER.top, -0.16, 0.015, "yY");
      }
      if (n === 0) out.box("paint", C.bronze, -0.02, 0.07, 0, CORNER.top, -0.07, 0.02, "yY");
      for (const y of levels) out.box("paint", C.bronze, g0, g1, y - 0.032, y + 0.032, -0.15, 0.008, "xX");
      out.box("walk", C.walk, g0, g1, 0, 0.12, -WALL, 0.02, "xXyz");
      pane.poly("paint", C.panel, [[g0, 0.15, -0.05], [g1, 0.15, -0.05], [g1, CORNER.top, -0.05], [g0, CORNER.top, -0.05]]);
      // The edge of the upper floor and the space over the ceiling show as dark panels behind the glass.
      rooms.poly("paint", C.panel, [[g0, 3.05, -0.12], [g1, 3.05, -0.12], [g1, 4.25, -0.12], [g0, 4.25, -0.12]].map((p) => out.at(...(p as [number, number, number]))), side.o as P3);
      out.box("seam", C.panel, g0, g1, CORNER.top, TOP, -WALL, -0.02, "xXyYz");
      out.box("paint", C.bronze, g0, g1, CORNER.top, CORNER.top + 0.12, -0.1, 0.05, "xXz");
      if (door) {
        // A pair of doors in the second and third panes, with full-height pulls, under a steel canopy hung from rods.
        const [d0, d1] = [g0 + wide, g0 + 3 * wide];
        const middle = (d0 + d1) / 2;
        for (const x of [d0 + 0.05, middle - 0.045, middle + 0.045, d1 - 0.05]) out.box("paint", C.bronze, x - 0.045, x + 0.045, 0.15, 2.4, -0.09, 0.02, "yY");
        for (const [a, b] of [[d0, middle], [middle, d1]] as const) for (const [y0, y1] of [[0.15, 0.36], [2.3, 2.42]] as const) out.box("paint", C.bronze, a, b, y0, y1, -0.09, 0.018, "xX");
        for (const x of [middle - 0.14, middle + 0.14]) {
          out.box("paint", C.precast, x - 0.013, x + 0.013, 0.75, 1.75, 0.075, 0.1, "");
          for (const y of [0.85, 1.65]) out.box("paint", C.precast, x - 0.01, x + 0.01, y - 0.01, y + 0.01, 0.015, 0.08, "zZ");
        }
        const [c0, c1, reach] = [d0 - 0.55, d1 + 0.55, 2.3];
        out.box("paint", C.panel, c0, c1, 2.72, 2.98, reach - 0.09, reach, "");
        for (const x of [c0, c1 - 0.09]) out.box("paint", C.panel, x, x + 0.09, 2.72, 2.98, 0.02, reach - 0.09, "Z");
        out.box("seam", C.panel, c0, c1, 2.93, 2.96, 0.02, reach, "");
        for (let k = 1; k < 6; k++) out.box("paint", C.panel, c0 + (k * (c1 - c0)) / 6 - 0.03, c0 + (k * (c1 - c0)) / 6 + 0.03, 2.76, 2.93, 0.02, reach - 0.09, "zZ");
        for (const x of [c0 + 0.3, c1 - 0.3]) {
          const [y0, z0, y1, z1] = [2.98, reach - 0.3, 4.95, 0.02];
          for (const [a, b] of [[-0.012, 0], [0.012, 0]] as const) out.poly("paint", C.bronze, [[x + a, y0, z0 + b], [x - a, y0, z0 + b], [x - a, y1, z1 + b], [x + a, y1, z1 + b]]);
          out.poly("paint", C.bronze, [[x, y0 + 0.014, z0], [x, y0 - 0.014, z0], [x, y1 - 0.014, z1], [x, y1 + 0.014, z1]]);
        }
        out.box("walk", C.walk, g0 - 1, g1 + 1.6, -0.3, 0.1, 0, 3.4, "yz");
      }
    }
    // The parapet's cap, and its back seen from the roof.
    out.box("paint", C.bronze, n % 2 ? 0 : -0.04, n % 2 ? side.long : side.long + 0.04, TOP, TOP + 0.06, -WALL - 0.04, 0.04, "y");
    out.box("paint", C.panel, 0, side.long, ROOF, TOP, -WALL - 0.01, -WALL, "yYZxX");
    // A walk along the wall, and a bed of stone between them.
    if (n !== 1) out.box("walk", C.walk, -1.6, side.long + (n === 0 ? 1.6 : 0), -0.3, 0.06, 0.7, 2.1, "y");
    out.box("gravel", C.precast, 0, side.long, -0.3, 0.03, 0.03, 0.72, "yz");
  });

  /* The roof: a pale membrane falling to its drains, with the air units on it. */
  const top = new Frame(shell, [0, 0, 0], 0);
  top.laid("paint", C.roof, [[-hx + WALL, ROOF, hz - WALL], [hx - WALL, ROOF, hz - WALL], [hx - WALL, ROOF, -hz + WALL], [-hx + WALL, ROOF, -hz + WALL]]);
  top.box("paint", C.panel, 12.2, 13.4, ROOF, ROOF + 0.7, -4.4, -3.2);
  const units = [[-12.6, 2.2, 0], [-1.4, -1.6, Math.PI], [8.6, 2.6, 0]] as const;
  many(yard, "air unit", group, units.map(([x, z, turn]) => [x, ROOF, z, turn] as const));
  for (const [x, z] of [[-7, -5], [3.5, 6], [16, 1]] as const) top.box("paint", C.bronze, x - 0.05, x + 0.05, ROOF, ROOF + 0.5, z - 0.05, z + 0.05);

  /* Inside: two floors, the upper one held back from the glazed corner to make a tall lobby. */
  const room = new Frame(rooms, [0, 0, 0], 0);
  const [ix, iz] = [hx - WALL - 0.02, hz - WALL - 0.02];
  const [vx, vz] = [-hx + CORNER.south, hz - CORNER.west];
  const lamps: [number, number, number][] = [];
  FLOORS.forEach((f, level) => {
    const parts: [number, number, number, number][] = level ? [[vx, ix, -iz, iz], [-ix, vx, -iz, vz]] : [[-hx + 0.1, hx - 0.1, -iz, hz - 0.1]];
    for (const [x0, x1, z0, z1] of parts) room.laid("paint", C.carpet, [[x0, f.floor, z1], [x1, f.floor, z1], [x1, f.floor, z0], [x0, f.floor, z0]]);
    // The lobby's ceiling is the upper floor's.
    const over: [number, number, number, number][] = level ? [[-ix, ix, -iz, iz]] : [[vx, ix, -iz, iz], [-ix, vx, -iz, vz]];
    for (const [x0, x1, z0, z1] of over) room.laid("paint", C.tile, [[x0, f.ceiling, z0], [x1, f.ceiling, z0], [x1, f.ceiling, z1], [x0, f.ceiling, z1]]);
    for (let x = -20.4; x < 21; x += 2.4) for (const z of [-8.9, -6, 6, 8.9]) if (level || x > vx + 0.6 || z < vz - 0.6) lamps.push([x, f.ceiling - 0.012, z]);
    // Columns on the bay lines, and the core with its stairs, lifts and washrooms.
    for (let i = 1; i < 8; i++) for (const z of [-4.6, 4.6]) if (level || i > 1 || z < 0) room.box("paint", C.wall, -hx + i * 5.5 - 0.2, -hx + i * 5.5 + 0.2, f.floor, f.ceiling, z - 0.2, z + 0.2, "yY");
    room.box("paint", C.wall, -9.5, 13, f.floor, f.ceiling, -2.9, 2.9, "yY");
    for (const x of [-6, -1.4, 4.2, 9.6]) for (const s of [-1, 1]) room.box("paint", C.oak, x - 0.46, x + 0.46, f.floor, f.floor + 2.13, s * 2.93 - 0.02, s * 2.93 + 0.02, "y");
  });
  // The lobby: a tiled floor, a panelled wall behind the desk, and a glass guard on the floor above.
  room.laid("walk", C.tile, [[-hx + 0.1, FLOORS[0].floor + 0.004, hz - 0.1], [vx + 1.4, FLOORS[0].floor + 0.004, hz - 0.1], [vx + 1.4, FLOORS[0].floor + 0.004, vz - 1.4], [-hx + 0.1, FLOORS[0].floor + 0.004, vz - 1.4]]);
  room.box("boards", C.oak, vx + 1.4, vx + 1.5, FLOORS[0].floor, FLOORS[0].ceiling, vz - 1.4, hz - 2.2, "y");
  room.box("boards", C.oak, vx - 0.9, vx - 0.2, FLOORS[0].floor, 1.2, vz + 0.4, vz + 3.4, "y");
  room.box("paint", C.tile, vx - 1.0, vx - 0.1, 1.2, 1.24, vz + 0.3, vz + 3.5);
  room.box("paint", C.panel, vx - 0.02, vx + 0.02, 3.05, FLOORS[1].floor + 0.05, vz, hz - 0.15, "");
  room.box("paint", C.panel, -hx + 0.15, vx, 3.05, FLOORS[1].floor + 0.05, vz - 0.02, vz + 0.02, "");
  for (let k = 0; k <= 5; k++) room.box("paint", C.bronze, vx - 0.015, vx + 0.015, FLOORS[1].floor, FLOORS[1].floor + 1.07, vz + k * 1.08, vz + k * 1.08 + 0.03, "y");
  for (let k = 0; k <= 7; k++) room.box("paint", C.bronze, vx - k * 1.12, vx - k * 1.12 + 0.03, FLOORS[1].floor, FLOORS[1].floor + 1.07, vz - 0.015, vz + 0.015, "y");
  room.box("paint", C.bronze, vx - 0.025, vx + 0.025, FLOORS[1].floor + 1.05, FLOORS[1].floor + 1.09, vz, hz - 0.15);
  room.box("paint", C.bronze, -hx + 0.15, vx, FLOORS[1].floor + 1.05, FLOORS[1].floor + 1.09, vz - 0.025, vz + 0.025);

  /* Desks along the windows, two to a bay, side on to the light. */
  type Spot = readonly [number, number, number, number];
  const desks: Spot[] = [];
  FLOORS.forEach((f, level) => {
    for (let i = 0; i < 8; i++)
      for (const s of [-1, 1])
        for (const k of [-1, 1]) {
          const x = -hx + (i + 0.5) * 5.5 + k * 1.15;
          if (!level && s > 0 && x < vx + 2.6) continue;
          if (level && s > 0 && x < vx + 1.2) continue;
          desks.push([x, f.floor, s * 9.3, k > 0 ? Math.PI / 2 : -Math.PI / 2]);
        }
    for (const z of [-7.6, -4.4, -1.2, 2.0]) for (const k of [-1, 1]) desks.push([-20.0 + (k > 0 ? 1.7 : 0), f.floor, z, k > 0 ? Math.PI / 2 : -Math.PI / 2]);
  });
  const from = ([x, y, z, turn]: Spot, a: number, up: number, b: number, more = 0): Spot => [x + a * Math.cos(turn) + b * Math.sin(turn), y + up, z - a * Math.sin(turn) + b * Math.cos(turn), turn + more];
  many(things, "desk", group, desks);
  many(things, "desk monitor", group, desks.flatMap((d, i) => (chance(i) < 0.7 ? [from(d, -0.31, 0.737, -0.14, 0.12), from(d, 0.31, 0.737, -0.14, -0.12)] : [from(d, 0, 0.737, -0.14)])));
  many(things, "keyboard", group, desks.map((d) => from(d, 0, 0.737, 0.14)));
  // Only the chairs that can be seen from the corner and the south side.
  many(things, "chair", group, desks.filter((d) => d[2] > 0 || d[0] < -12).map((d, i) => from(d, 0.1 * (chance(i + 50) - 0.5), 0, 0.72 + 0.25 * chance(i + 70), Math.PI + 1.1 * (chance(i + 90) - 0.5))));
  many(things, "mug", group, desks.filter((_, i) => chance(i + 20) < 0.5).map((d, i) => from(d, 0.55, 0.737, 0.05, i)));

  const outside = shell.mesh();
  outside.name = "office";
  const within = rooms.mesh(ROOMS);
  const glazed = new THREE.Mesh(panes.geometry(), glass());
  glazed.renderOrder = 2;
  group.add(outside, within, glazed);
  const panel = new THREE.InstancedMesh(new THREE.BoxGeometry(1.2, 0.02, 0.3), new THREE.MeshBasicMaterial({ color: new THREE.Color(1, 0.96, 0.88).multiplyScalar(1.5) }), lamps.length);
  const m = new THREE.Matrix4();
  lamps.forEach((p, i) => panel.setMatrixAt(i, m.makeTranslation(...p)));
  panel.computeBoundingSphere();
  group.add(panel);

  /* At the walls: the gas service on the south side, and the transformer that feeds the building. */
  set(yard, "gas service", group, [9.6, 0, hz], 0);
  set(yard, "transformer pad", group, [19.4, 0, hz + 4.4], 0);
  const [ux, uz] = units[0];
  return { group, marks: { roof: V(ux, ROOF + 1.9, uz), door: V(-hx - 1.2, 2.98, hz - CORNER.west / 2) } };
}

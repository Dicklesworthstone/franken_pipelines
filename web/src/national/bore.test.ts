/** The clear length of pipe in the 3D view: that its parts meet, and that each product lets through the light it should. */
import { expect, test } from "bun:test";
import * as THREE from "three";
import { clear, DYE, LEFT, OPENING, profile, Stream } from "./bore";
import { LAYERS } from "./data";

const OD = 1.0668, BORE = 1.0414, LONG = 5.5, PIPE = 13, DIG = { half: [6.5, 1.9] as [number, number], turn: 0.4, rise: 1.44 };
/** Every corner of a mesh with the pipe's middle as its middle: x along it, then distance from it and angle from level. */
function corners(mesh: THREE.Mesh) {
  mesh.updateMatrixWorld(true);
  const at = mesh.geometry.getAttribute("position"), v = new THREE.Vector3();
  return Array.from({ length: at.count }, (_, i) => {
    v.fromBufferAttribute(at, i).applyMatrix4(mesh.matrix);
    return { x: v.x, far: Math.hypot(v.y, v.z), angle: Math.atan2(v.y, v.z) };
  });
}
const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
const parts = (layer: "gas" | "crude") => clear(layer, OD, BORE, LONG, PIPE, DIG, new THREE.Color(0.24, 0.15, 0.09)).group.children as THREE.Mesh[];

test("steel and clear wall make one round pipe, with the steel's cut edges along the opening", () => {
  expect(LEFT[1] + 2 * OPENING.half).toBeCloseTo(2 * Math.PI, 12);
  const all = parts("gas");
  const edges = all.filter((m) => m.geometry.type === "PlaneGeometry"), ends = all.filter((m) => m.geometry.type === "RingGeometry"), round = all.filter((m) => m.geometry.type === "CylinderGeometry");
  // An edge drawn on the wrong side of the pipe lay across the opening as a bright line.
  expect(edges.length).toBe(2);
  edges.forEach((edge, i) => {
    for (const c of corners(edge)) {
      expect(apart(c.angle, OPENING.middle + (i ? -1 : 1) * OPENING.half)).toBeLessThan(1e-6);
      expect(Math.min(Math.abs(c.far - OD / 2), Math.abs(c.far - BORE / 2))).toBeLessThan(1e-6);
      expect(Math.abs(c.x)).toBeCloseTo(LONG / 2, 6);
    }
  });
  expect(ends.map((m) => corners(m)[0]!.x).sort((a, b) => a - b).map((x) => +x.toFixed(6))).toEqual([-LONG / 2, LONG / 2]);
  // Coated steel, its bare inside, the bore going on to the pipe's two ends, and the clear wall. Of the three that lie along
  // the clear length only the clear wall is within the opening.
  expect(round.length).toBe(5);
  const reach = (m: THREE.Mesh) => corners(m).map((c) => c.x);
  const [middle, rest] = [round.filter((m) => Math.max(...reach(m)) < LONG / 2 + 1e-6 && Math.min(...reach(m)) > -LONG / 2 - 1e-6), round.filter((m) => Math.max(...reach(m).map(Math.abs)) > LONG / 2 + 1e-6)];
  expect(middle.map((m) => corners(m).some((c) => apart(c.angle, OPENING.middle) < OPENING.half - 1e-6))).toEqual([false, false, true]);
  expect(rest.map((m) => [Math.min(...reach(m)), Math.max(...reach(m))].map((x) => +x.toFixed(6)))).toEqual([[-PIPE / 2, -LONG / 2], [LONG / 2, PIPE / 2]]);
});

test("crude hides what is behind it, and the rest can be seen through", () => {
  const through = (layer: (typeof LAYERS)[number], long: number) => (DYE[layer]?.takes ?? [0, 0, 0]).map((k) => Math.exp(-k * long));
  // A hand's breadth of crude lets through a tenth of the red and nothing to speak of in blue; the whole pipe, nothing.
  expect(through("crude", 0.1)[0]).toBeCloseTo(0.11, 2);
  expect(through("crude", 0.1)[2]).toBeLessThan(1e-3);
  expect(Math.max(...through("crude", BORE))).toBeLessThan(1e-9);
  const fuel = through("products", 0.5);
  expect(fuel[0]).toBeGreaterThan(0.9);
  expect(fuel[2]).toBeLessThan(0.3);
  expect(Math.min(...through("hgl", BORE))).toBeGreaterThan(0.85);
  // Gas has no body of its own to draw. A liquid is drawn twice: for the light it takes, and for what it gives back.
  expect(parts("crude").length - parts("gas").length).toBe(2);
});

test("the marks go round and round the clear length at the speed of what they show, slower by the wall", () => {
  const speed = 2, stream = new Stream(LONG, BORE, speed, "#3fd9c7", "gas"), at = () => {
    const m = new THREE.Matrix4();
    return Array.from({ length: stream.mesh.count }, (_, i) => (stream.mesh.getMatrixAt(i, m), new THREE.Vector3().setFromMatrixPosition(m)));
  };
  const before = at(), dt = 0.25;
  stream.step(dt);
  let sum = 0;
  at().forEach((p, i) => {
    const b = before[i]!, r = Math.hypot(b.y, b.z) / ((BORE / 2) * 0.96), gone = (((p.x - b.x) % LONG) + LONG) % LONG;
    expect(Math.abs(p.x)).toBeLessThanOrEqual(LONG / 2 + 1e-6);
    expect(gone).toBeCloseTo(speed * profile(r) * dt, 4);
    sum += gone;
  });
  // Spread evenly over the pipe, they carry on average what the line does.
  expect(sum / before.length / dt).toBeGreaterThan(speed * 0.97);
  expect(sum / before.length / dt).toBeLessThan(speed * 1.05);
});

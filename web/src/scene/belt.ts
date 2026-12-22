/**
 * Seat belts. Webbing drawn tight round a body touches only its convex outline, so each strap lies along that outline
 * where the strap's own plane cuts the posed body, from the point it leaves the seat to the point it is made fast.
 */
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import type { Staff } from "./people";

type Vec3 = readonly [number, number, number];
/** One strap: where it starts, a place it passes over (which sets its plane), where it ends, and its width, in metres. */
export interface Strap {
  readonly from: Vec3;
  readonly over: Vec3;
  readonly to: Vec3;
  readonly wide: number;
  /** How far short of its end the buckle sits, if it has one. */
  readonly buckle?: number;
}

/** From the middle of a seat's cushion: a machine's 3 in lap belt from hip to hip, buckled off the middle. */
export const LAP: readonly Strap[] = [{ from: [-0.2, -0.02, -0.275], over: [0.07, 0.17, 0], to: [-0.2, -0.02, 0.275], wide: 0.0762, buckle: 0.4 }];
/** A road truck's 2 in belt: across the lap, and from the seat back over the shoulder by the door to the same buckle. */
export const ROAD: readonly Strap[] = [
  { from: [-0.2, -0.02, -0.275], over: [0.07, 0.17, 0], to: [-0.2, -0.02, 0.275], wide: 0.048, buckle: 0.16 },
  { from: [-0.37, 0.64, -0.15], over: [0.06, 0.4, 0.02], to: [-0.13, 0.05, 0.25], wide: 0.048 },
];

const THICK = 0.0014;
/** What a strap lies on. It runs under the arms and beside the neck. */
const TRUNK = /^(pelvis|spine_0\d|thigh_[LR]|clavicle_[LR])$/;
const WEBBING = new THREE.MeshStandardMaterial({ color: "#25282b", roughness: 0.8, side: THREE.DoubleSide });
const SHELL = new THREE.MeshStandardMaterial({ color: "#141516", roughness: 0.45 });
const PRESS = new THREE.MeshStandardMaterial({ color: "#a3231b", roughness: 0.45 });

/** Every point of the trunk's surface as the body is posed, clothes and all, in the frame its group stands in. */
function trunk(staff: Staff): THREE.Vector3[] {
  staff.group.updateMatrixWorld(true);
  const home = staff.group.parent ? staff.group.parent.matrixWorld.clone().invert() : new THREE.Matrix4();
  const out: THREE.Vector3[] = [];
  for (const mesh of staff.meshes) {
    const { skinIndex, skinWeight, position } = mesh.geometry.attributes as Record<string, THREE.BufferAttribute>;
    const held = mesh.skeleton.bones.map((b) => TRUNK.test(b.name));
    const place = home.clone().multiply(mesh.matrixWorld);
    for (let i = 0; i < position!.count; i++) {
      let most = 0;
      for (let k = 1; k < 4; k++) if (skinWeight!.getComponent(i, k) > skinWeight!.getComponent(i, most)) most = k;
      if (held[skinIndex!.getComponent(i, most)]) out.push(mesh.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(place));
    }
  }
  return out;
}

/** A strap's middle line over the body, and which way is out from the body at each point of it. */
function drawn(body: readonly THREE.Vector3[], at: THREE.Vector3, s: Strap) {
  const [from, over, to] = [s.from, s.over, s.to].map((p) => new THREE.Vector3(...p).add(at)) as [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  const along = to.clone().sub(from);
  const long = along.length();
  along.normalize();
  const across = along.clone().cross(over.sub(from)).normalize();
  const out = across.clone().cross(along);
  // The outline's upper hull, by Andrew's monotone chain.
  const near = body.map((p) => p.clone().sub(from)).filter((p) => Math.abs(p.dot(across)) < s.wide / 2);
  const flat = near.map((p): [number, number] => [p.dot(along), p.dot(out) + THICK]).filter(([a, h]) => a > 0.005 && a < long - 0.005 && h > 0);
  const hull: [number, number][] = [];
  for (const p of [[0, 0] as [number, number], ...flat.sort((a, b) => a[0] - b[0]), [long, 0] as [number, number]]) {
    while (hull.length > 1) {
      const [a, b] = [hull[hull.length - 2]!, hull[hull.length - 1]!];
      if ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) < 0) break;
      hull.pop();
    }
    hull.push(p);
  }
  // Webbing bends in a curve, so the outline's corners are rounded into one.
  const curve = new THREE.CatmullRomCurve3(hull.map(([a, h]) => from.clone().addScaledVector(along, a).addScaledVector(out, h)), false, "centripetal");
  const n = Math.max(24, Math.round(curve.getLength() / 0.012));
  const line = curve.getSpacedPoints(n);
  const up = line.map((_, i) => across.clone().cross(line[Math.min(n, i + 1)]!.clone().sub(line[Math.max(0, i - 1)]!)).normalize());
  return { line, up, across };
}

/** The belt on whoever is in the seat, whose cushion's middle is `at`, in the frame that the body's group stands in. */
export function belt(staff: Staff, at: Vec3, straps: readonly Strap[]): THREE.Group {
  const group = new THREE.Group();
  const body = trunk(staff);
  for (const s of straps) {
    const { line, up, across } = drawn(body, new THREE.Vector3(...at), s);
    const [position, normal, index]: [number[], number[], number[]] = [[], [], []];
    // The face, then each edge: two rows of corners apiece.
    const strip = (a: (i: number) => THREE.Vector3, b: (i: number) => THREE.Vector3, face: (i: number) => THREE.Vector3) => {
      const base = position.length / 3;
      line.forEach((_, i) => {
        position.push(...a(i), ...b(i));
        normal.push(...face(i), ...face(i));
        if (i) index.push(...[-2, -1, 0, -1, 1, 0].map((k) => base + 2 * i + k));
      });
    };
    const corner = (side: number, high: number) => (i: number) => line[i]!.clone().addScaledVector(across, (side * s.wide) / 2).addScaledVector(up[i]!, high);
    strip(corner(-1, THICK), corner(1, THICK), (i) => up[i]!);
    for (const side of [-1, 1]) strip(corner(side, 0), corner(side, THICK), () => across.clone().multiplyScalar(side));
    const web = new THREE.BufferGeometry();
    web.setAttribute("position", new THREE.Float32BufferAttribute(position, 3));
    web.setAttribute("normal", new THREE.Float32BufferAttribute(normal, 3));
    web.setIndex(index);
    group.add(new THREE.Mesh(web, WEBBING));
    if (s.buckle === undefined) continue;
    let k = line.length - 1;
    for (let gone = 0; k > 1 && gone < s.buckle; k--) gone += line[k]!.distanceTo(line[k - 1]!);
    const buckle = new THREE.Group();
    buckle.add(new THREE.Mesh(new RoundedBoxGeometry(0.078, 0.02, s.wide + 0.014, 2, 0.005), SHELL));
    const press = new THREE.Mesh(new RoundedBoxGeometry(0.02, 0.006, s.wide * 0.62, 2, 0.002), PRESS);
    press.position.set(0.018, 0.0105, 0);
    buckle.add(press);
    const ahead = up[k]!.clone().cross(across);
    buckle.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(ahead, up[k]!, ahead.clone().cross(up[k]!)));
    buckle.position.copy(line[k]!).addScaledVector(up[k]!, 0.008);
    group.add(buckle);
  }
  return group;
}

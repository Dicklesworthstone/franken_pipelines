/** Storage tanks on the real ground: each where it is, as wide as it is, and with the roof's colour from the photograph. */
import * as THREE from "three";
import type { Ground } from "./ground";
import type { Tank } from "./tanks";

/** A tank on the ground of the 3D view: metres east and south of the middle, and how high the ground is under it. */
export interface Stood extends Tank {
  z: number;
  base: number;
}

/** Sets tanks on the ground. They stand level, at the middle height of the ground round their foot. */
export function settle(tanks: Tank[], land: Pick<Ground, "height">, local: (x: number, y: number) => [number, number]): Stood[] {
  return tanks.map((t) => {
    const [x, z] = local(t.x, t.y), round = Array.from({ length: 8 }, (_, i) => land.height(x + (Math.cos((i * Math.PI) / 4) * t.wide) / 2, z + (Math.sin((i * Math.PI) / 4) * t.wide) / 2));
    round.sort((a, b) => a - b);
    return { ...t, x, z, base: (round[3]! + round[4]!) / 2 };
  });
}
/** No tree is drawn with its trunk nearer than this to a tank's wall, metres. Owners keep the ground there bare. */
export const CLEAR = 14;
export type Under = (x: number, z: number, by?: number) => Stood | undefined;
/** How near a tank `footprints` can find it, metres. */
const BY = CLEAR + 2;
/** Finds the tank that stands over a place, or closer to it than `by` metres, up to BY. */
export function footprints(tanks: Stood[]): Under {
  const SIDE = 64, cells = new Map<string, Stood[]>();
  for (const t of tanks) {
    const r = t.wide / 2 + BY;
    for (let i = Math.floor((t.x - r) / SIDE); i <= Math.floor((t.x + r) / SIDE); i++)
      for (let j = Math.floor((t.z - r) / SIDE); j <= Math.floor((t.z + r) / SIDE); j++) {
        const key = `${i},${j}`, cell = cells.get(key);
        if (cell) cell.push(t);
        else cells.set(key, [t]);
      }
  }
  return (x, z, by = 0) => cells.get(`${Math.floor(x / SIDE)},${Math.floor(z / SIDE)}`)?.find((t) => Math.hypot(t.x - x, t.z - z) < t.wide / 2 + by);
}

/** How far the wall goes on under the ground, where that falls away. */
const ROOTS = 3;
/** How far a floating roof lies below the rim. How full the tanks are nobody says. */
const FREE = 1.6;
const ROUND = 64;

/** Steel plates go round a tank in rings 8 feet high, and the seams between them show. */
function plated(material: THREE.MeshStandardMaterial) {
  material.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nvarying float vUp, vRound;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvUp = position.y * length(instanceMatrix[1].xyz);\nvRound = uv.x;");
    shader.fragmentShader = shader.fragmentShader.replace("#include <common>", "#include <common>\nvarying float vUp, vRound;").replace(
      "#include <color_fragment>",
      `#include <color_fragment>
	float seen = fwidth(vUp), up = mod(vUp - ${ROOTS.toFixed(1)}, 2.44);
	float seam = 1.0 - smoothstep(0.0, max(0.035, seen), min(up, 2.44 - up));
	diffuseColor.rgb *= 1.0 - 0.28 * seam * min(1.0, 0.07 / max(seen, 0.001));
	// Rain splashes dust on the lowest plates, and runs down the wall in streaks.
	diffuseColor.rgb *= mix(vec3(0.8, 0.74, 0.66), vec3(1.0), smoothstep(0.0, 1.8, vUp - ${ROOTS.toFixed(1)}));
	float round = vRound * 90.0, streak = fract(sin(floor(round) * 12.9898) * 43758.5453), next = fract(sin((floor(round) + 1.0) * 12.9898) * 43758.5453);
	diffuseColor.rgb *= 1.0 - 0.1 * mix(streak, next, smoothstep(0.0, 1.0, fract(round))) * min(1.0, 0.7 / max(fwidth(round), 0.001));`,
    );
  };
  return material;
}

/** Stairs wind up round a tank at 45 degrees, from a place on its foot that differs from tank to tank: open steps, the beam that carries them, two rails and their posts. */
export function stairs(tanks: Stood[]): THREE.BufferGeometry {
  const at: number[] = [], index: number[] = [], WIDE = 0.8;
  const four = (corners: [number, number, number][]) => {
    const first = at.length / 3;
    for (const c of corners) at.push(...c);
    index.push(first, first + 1, first + 2, first, first + 2, first + 3);
  };
  for (const t of tanks) {
    const r = t.wide / 2 + 0.06, steps = Math.round(t.high / 0.21), turn = t.high / r / steps, rise = t.high / steps, start = (((t.x * 0.37 + t.z * 0.61) % 6.28) + 6.28) % 6.28;
    const on = (step: number, out: number, up: number): [number, number, number] => [t.x + Math.cos(start + step * turn) * (r + out), t.base + step * rise + up, t.z + Math.sin(start + step * turn) * (r + out)];
    for (let i = 0; i < steps; i++) {
      const flat = (step: number, out: number) => on(step, out, (i + 1 - step) * rise);
      four([flat(i, 0), flat(i, WIDE), flat(i + 1.25, WIDE), flat(i + 1.25, 0)]);
      for (const [low, high] of [[-0.12, 0.1], [0.55, 0.6], [1.04, 1.1]] as const) four([on(i, WIDE, low), on(i + 1, WIDE, low), on(i + 1, WIDE, high), on(i, WIDE, high)]);
      if (i % 6 === 0) four([on(i, WIDE, 0), on(i + 0.25, WIDE, 0), on(i + 0.25, WIDE, 1.08), on(i, WIDE, 1.08)]);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(at, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

/** White paint after some years in the weather. */
const PAINT = new THREE.Color(0.6, 0.6, 0.57);
/** The colour of a tank's roof in the photograph, from five places on it, or the white that most are painted. */
function painted(land: Pick<Ground, "colour" | "grid">, t: Stood): THREE.Color {
  const { side, pixel } = land.grid, sum = [0, 0, 0];
  let n = 0;
  for (const [dx, dz] of [[0, 0], [0.22, 0], [-0.22, 0], [0, 0.22], [0, -0.22]] as const) {
    const x = t.x + dx * t.wide, z = t.z + dz * t.wide, [i, j] = pixel(x, z);
    if (i < 0 || j < 0 || i >= side || j >= side) continue;
    land.colour(x, z).forEach((c, k) => (sum[k] = sum[k]! + c));
    n++;
  }
  if (!n) return PAINT.clone();
  const c = new THREE.Color().setRGB(sum[0]! / n / 255, sum[1]! / n / 255, sum[2]! / n / 255, THREE.SRGBColorSpace);
  // The photograph has the light of its own day in it, so only as much is taken as tells one tank from another.
  return c.lerp(PAINT, 0.4);
}

/** The tanks, ready to be drawn. The stairs are only on those near enough to see them. */
export function farm(tanks: Stood[], land: Pick<Ground, "colour" | "grid">): THREE.Group {
  const group = new THREE.Group(), m = new THREE.Matrix4(), q = new THREE.Quaternion();
  if (!tanks.length) return group;
  const roofs = tanks.map((t) => painted(land, t));
  const make = (of: number[], geometry: THREE.BufferGeometry, material: THREE.Material, place: (t: Stood) => [y: number, wide: number, high: number], colour?: (i: number) => THREE.Color) => {
    if (!of.length) return;
    const mesh = new THREE.InstancedMesh(geometry, material, of.length);
    of.forEach((i, k) => {
      const t = tanks[i]!, [y, wide, high] = place(t);
      mesh.setMatrixAt(k, m.compose(new THREE.Vector3(t.x, t.base + y, t.z), q, new THREE.Vector3(wide, high, wide)));
      if (colour) mesh.setColorAt(k, colour(i));
    });
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    group.add(mesh);
  };
  const steel = (more: THREE.MeshStandardMaterialParameters = {}) => new THREE.MeshStandardMaterial({ roughness: 0.55, metalness: 0.08, side: THREE.DoubleSide, ...more });
  const every = tanks.map((_, i) => i), such = (roof: Tank["roof"]) => every.filter((i) => tanks[i]!.roof === roof);
  make(every, new THREE.CylinderGeometry(0.5, 0.5, 1, ROUND, 1, true).translate(0, 0.5, 0), plated(steel()), (t) => [-ROOTS, t.wide, t.high + ROOTS], (i) => roofs[i]!.clone().lerp(PAINT, 0.6));
  // The angle iron round the rim, which on an open tank keeps the wind from bending the wall.
  make(every, new THREE.TorusGeometry(0.5, 0.0032, 6, ROUND).rotateX(Math.PI / 2), steel(), (t) => [t.high - (t.roof === "float" ? 0.9 : 0.05), t.wide, t.wide], (i) => roofs[i]!.clone().lerp(PAINT, 0.5).multiplyScalar(0.85));
  // A cone roof rises one foot in sixteen, and a dome about a seventh of its width.
  make(such("cone"), new THREE.ConeGeometry(0.505, 1, ROUND, 1, true).translate(0, 0.5, 0), steel(), (t) => [t.high, t.wide, t.wide / 32], (i) => roofs[i]!);
  make(such("float"), new THREE.CircleGeometry(0.5, ROUND).rotateX(-Math.PI / 2), steel({ roughness: 0.8 }), (t) => [t.high - FREE, t.wide, 1], (i) => roofs[i]!);
  make(such("float"), new THREE.RingGeometry(0.46, 0.485, ROUND).rotateX(-Math.PI / 2), steel({ roughness: 0.8 }), (t) => [t.high - FREE + 0.12, t.wide, 1], (i) => roofs[i]!.clone().multiplyScalar(0.72));
  const dome = 2 * Math.atan(2 / 7), ball = 0.5 / Math.sin(dome);
  make(such("dome"), new THREE.SphereGeometry(ball, ROUND, 12, 0, 2 * Math.PI, 0, dome).translate(0, -ball * Math.cos(dome), 0), steel({ roughness: 0.85, metalness: 0 }), (t) => [t.high, t.wide, t.wide], (i) => roofs[i]!);
  const near = tanks.filter((t) => t.wide > 8 && Math.hypot(t.x, t.z) < 1500).slice(0, 700);
  if (near.length) {
    const mesh = new THREE.Mesh(stairs(near), steel({ color: "#a9aaa4", roughness: 0.6, metalness: 0.3 }));
    mesh.castShadow = true;
    mesh.frustumCulled = false;
    group.add(mesh);
  }
  return group;
}

/** Where a visitor stands to look up at a tank: outside the others and off the water, with the sun to one side if there is room. */
export function foot(under: Under, t: Stood, sun: { x: number; z: number }, wet: (x: number, z: number) => boolean): { yaw: number; far: number } {
  const best = Math.atan2(sun.z, sun.x) + 0.95;
  for (let far = 22 + 1.5 * t.high; far > 8; far *= 0.75)
    for (let i = 0; i < 24; i++) {
      const yaw = best + (i % 2 ? -1 : 1) * Math.ceil(i / 2) * (Math.PI / 12), r = t.wide / 2 + far, x = t.x + Math.cos(yaw) * r, z = t.z + Math.sin(yaw) * r;
      if (!under(x, z, 2) && !wet(x, z)) return { yaw, far };
    }
  return { yaw: best, far: 8 };
}

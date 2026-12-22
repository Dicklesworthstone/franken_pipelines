/**
 * The whole company from the air: the terminal, the power plant, the station, the gate and the town, each on its own site
 * and as src/models/afar.ts baked it from its full models. The plume is the plant solver's, the cars and tank trucks keep
 * to the country's real roads by the same driving model as the town's, and the trailers follow as a trailer does.
 */
import * as THREE from "three";
import { SITES, type Site } from "../../land/land";
import { SUN } from "../../land/sun";
import { CELL } from "../../models/power-plan";
import { fetchAfar, type Afar } from "../afar";
import { crossings, deckHeight } from "../bridges";
import { Cars, colourOf, type CarName } from "../cars";
import { paving } from "../country";
import { Plume } from "../plume";
import { route } from "../routes";
import { V, type Kit, type Place } from "../set";
import { townTrees } from "../town";
import { Traffic, type Fleet } from "../traffic";
import { BASE, SHOWN } from "./valley-plan";
import { POWER, YARDS } from "./yards";

type P = readonly [number, number];
/** A tank truck's pin ahead of the tractor's rear axles and of the trailer's, in metres, and its tires. */
const RIG = { fifth: 0.35, pin: 11, tyre: 0.508, long: 18.5 } as const;
/** The lane through the rack, from src/scene/places/yards.ts: east to the way out, or back from the way in. */
const quarter = (way: 1 | -1): P[] => Array.from({ length: 13 }, (_, i) => [way * (19 + 15 * Math.sin((i / 12) * (Math.PI / 2))), 15 - 15 * Math.cos((i / 12) * (Math.PI / 2))]);
const DRIVE: P[] = [[100, 121], [109, 118.5], [115, 112], [117, 103], [117, -132], [114, -148], [104, -164]];
const chance = (n: number) => {
  const s = Math.sin(n * 41.17 + 2.9) * 43758.5453;
  return s - Math.floor(s);
};

/** Tractors that drive, and trailers whose own axles roll after the pin that pulls them. */
class Rigs implements Fleet<"rig"> {
  readonly group = new THREE.Group();
  private readonly tractors: THREE.InstancedMesh;
  private readonly trailers: THREE.InstancedMesh;
  private readonly tails: { x: number; z: number }[] = [];
  constructor(afar: Afar, count: number) {
    this.tractors = afar.copies("tractor", count);
    this.trailers = afar.copies("trailer", count);
    for (const m of [this.tractors, this.trailers]) {
      m.frustumCulled = false;
      this.group.add(m);
    }
  }
  axle() {
    return { y: RIG.tyre };
  }
  put(i: number, height: (x: number, z: number) => number, x: number, z: number, turn: number) {
    const [c, s] = [Math.cos(turn), Math.sin(turn)];
    const pin = { x: x + c * RIG.fifth, z: z + s * RIG.fifth };
    const back = this.tails[i];
    let tail = { x: pin.x - c * RIG.pin, z: pin.z - s * RIG.pin };
    if (back && Math.hypot(back.x - tail.x, back.z - tail.z) < 9) {
      const l = Math.hypot(pin.x - back.x, pin.z - back.z) || 1;
      tail = { x: pin.x - ((pin.x - back.x) / l) * RIG.pin, z: pin.z - ((pin.z - back.z) / l) * RIG.pin };
    }
    this.tails[i] = tail;
    const [here, at, behind] = [height(x + c * 4, z + s * 4), height(x, z), height(tail.x, tail.z)];
    this.stand(this.tractors, i, x, at, z, V(c * 4, here - at, s * 4));
    this.stand(this.trailers, i, tail.x, behind, tail.z, V(pin.x - tail.x, at - behind, pin.z - tail.z));
  }
  private stand(mesh: THREE.InstancedMesh, i: number, x: number, y: number, z: number, ahead: THREE.Vector3) {
    const side = V(-ahead.z, 0, ahead.x).normalize();
    ahead.normalize();
    mesh.setMatrixAt(i, new THREE.Matrix4().makeBasis(ahead, V().crossVectors(side, ahead), side).setPosition(x, y, z));
    mesh.instanceMatrix.needsUpdate = true;
  }
}

export async function valley(kit: Kit): Promise<Place> {
  const { land } = kit;
  const at = SITES[BASE].at;
  const sites = ["terminal", "power", "station", "gate"] as const;
  const [afar, data, paved] = await Promise.all([fetchAfar(undefined, true), land.town(), paving(), land.approach("town")]);
  const floor = {} as Record<(typeof sites)[number], number>;
  for (const s of sites) floor[s] = YARDS[s].grade(await land.approach(s));
  const level = floor[BASE];
  const group = new THREE.Group();
  group.add(afar.mesh("still"));

  /* The cooling tower's plume. */
  const plant = kit.machines.open("plant");
  const [h, b] = [THREE.MathUtils.degToRad(SUN.height), THREE.MathUtils.degToRad(SUN.bearing)];
  const cells = Array.from({ length: CELL.count }, (_, i) => V(POWER.tower.x + i * CELL.side, 0, POWER.tower.z));
  const plume = new Plume(plant, kit.machines.shape("plant").slice(7), cells, V(Math.cos(h) * Math.sin(b), Math.sin(h), -Math.cos(h) * Math.cos(b)));
  plume.mesh.position.set(SITES.power.at[0] - at[0], floor.power - level, SITES.power.at[1] - at[1]);
  group.add(plume.mesh);

  /* The roads that show, and who is on them. */
  const near = (points: readonly P[]) => points.map(([x, z]): P => [x - at[0], z - at[1]]);
  const country = (x: number, z: number): P => [x + at[0], z + at[1]];
  const highway = route(land, [country(3835, -909), country(1444, -573), country(-39, -1217), country(-2337, -654)]);
  const north = route(land, [country(1444, -573), country(-394, -1018), country(-2900, 604), country(-4788, 639)]);
  // From the rack to the township road, over the river by the state's bridge, and east on the highway.
  const haul = route(land, [country(34, -213), country(1444, -573), country(3800, -1000)]);
  const spans = [highway, north, haul].flatMap((line) => crossings(land, line.flat(), 9));
  const over = deckHeight(land, spans);
  const height = (x: number, z: number) => over(x + at[0], z + at[1]) - level;
  const kinds = (n: number, seed: number) => Array.from({ length: n }, (_, i): CarName => (["saloon", "sport", "pickup", "sport", "estate", "pickup"] as const)[Math.floor(6 * chance(i + seed))]!);
  const [fast, local] = [kinds(72, 3), kinds(22, 500)];
  const cars = new Cars(afar, [...fast, ...local].map((kind, i) => ({ kind, size: "small", colour: colourOf(chance(i + 900)) })));
  const [out, home] = [5, 5];
  const rigs = new Rigs(afar, out + home);
  group.add(cars.group, rigs.group);
  const away = [[0, 0] as P, ...quarter(1), ...DRIVE, ...near(haul)];
  // Whoever comes back turns off the drive early and into the lane from its west end.
  const back = [...near(haul).reverse(), ...[...DRIVE].reverse(), [-20, 121] as P, [-30, 118] as P, [-34, 110] as P, ...quarter(-1).reverse(), [0, 0] as P];
  const traffic = [
    new Traffic(cars, fast, 0, near(highway), height, 2.6, { likes: 25, spread: 4.5 }),
    new Traffic(cars, local, fast.length, near(north), height, 1.9, { likes: 19, spread: 4 }),
    new Traffic<"rig">(rigs, Array(out).fill("rig"), 0, away, height, 1.7, { likes: 20, spread: 2, long: RIG.long, pull: 0.35, oneWay: true }),
    new Traffic<"rig">(rigs, Array(home).fill("rig"), out, back, height, 1.7, { likes: 20, spread: 2, long: RIG.long, pull: 0.45, oneWay: true }),
  ];

  /* The town's trees are its own; elsewhere none stands in a house. */
  const streets = land.roads.map((r) => r.line).filter((l) => Math.hypot(l[0]! - SITES.town.at[0], l[1]! - SITES.town.at[1]) < 2500);
  const { trees, holds } = townTrees(land, data, (x, z) =>
    streets.some((l) => {
      for (let i = 0; i + 3 < l.length; i += 2) {
        const [ax, az, dx, dz] = [l[i]!, l[i + 1]!, l[i + 2]! - l[i]!, l[i + 3]! - l[i + 1]!];
        const s = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1)));
        if (Math.hypot(ax + s * dx - x, az + s * dz - z) < 12) return true;
      }
      return false;
    }),
  );
  const CLOSE = 64;
  const houses = new Map<string, { x: number; z: number; r: number }[]>();
  for (const { line } of land.buildings) {
    let [x, z] = [0, 0];
    const n = line.length / 2;
    for (let i = 0; i < line.length; i += 2) ((x += line[i]! / n), (z += line[i + 1]! / n));
    let r = 0;
    for (let i = 0; i < line.length; i += 2) r = Math.max(r, Math.hypot(line[i]! - x, line[i + 1]! - z));
    for (const [i, j] of [[-1, -1], [1, -1], [-1, 1], [1, 1]] as const) {
      const key = `${Math.floor((x + i * (r + 4)) / CLOSE)}/${Math.floor((z + j * (r + 4)) / CLOSE)}`;
      const cell = houses.get(key);
      if (!cell) houses.set(key, [{ x, z, r }]);
      else if (cell.at(-1)!.x !== x) cell.push({ x, z, r });
    }
  }
  const built = (x: number, z: number) => (houses.get(`${Math.floor(x / CLOSE)}/${Math.floor(z / CLOSE)}`) ?? []).some((q) => Math.hypot(q.x - x, q.z - z) < q.r + 3);

  const yard = (site: Site & keyof typeof YARDS) => ({ site, ink: YARDS[site].ink, keep: YARDS[site].keep });
  return {
    site: BASE,
    group,
    level,
    shadow: { reach: SHOWN.reach, at: [...SHOWN.at] },
    ink: YARDS[BASE].ink,
    keep: (x, z) => YARDS[BASE].keep(x, z) || built(x, z),
    also: [...sites.filter((s) => s !== BASE).map(yard), { site: "town", paving: paved, keep: holds }],
    trees,
    marks: afar.marks,
    step(seconds) {
      plant.step(seconds);
      plume.step(seconds);
      for (const t of traffic) t.step(seconds);
    },
  };
}

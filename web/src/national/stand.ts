/**
 * Standing beside a line, anywhere on the map: the real ground and photograph of the place, with the pipe laid in it at
 * its estimated size and the gas inside moving at the speed the network solver gives.
 */
import * as THREE from "three";
import { Line2 } from "three/examples/jsm/lines/Line2.js";
import { LineGeometry } from "three/examples/jsm/lines/LineGeometry.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { $, esc, fmt, reduced } from "../client/lib";
import { unzipped } from "../land/unzip";
import { Machines } from "../scene/machines";
import { fetchModel } from "../scene/model";
import { station as compressors } from "../scene/places/station";
import { soilTint } from "../scene/earth";
import { grains } from "../scene/soil";
import { crewOf } from "../scene/set";
import { clouds, Stage } from "../scene/stage";
import { clear, shell, Stream } from "./bore";
import type { Layer, Station } from "./data";
import { earthworks, type Heap, heap, rounded } from "./earthwork";
import { CLEAR, farm, foot, footprints, settle } from "./farm";
import { grass } from "./grass";
import { type Cut, flat, type Ground, ground, laid, shores } from "./ground";
import { albers, basis, drag, gasFlow, lonlat, MOST, oilFlow, PRODUCT, PSI, sized, sizeTag, speed, stroll } from "./look";
import type { Moving } from "./oil";
import type { Tank } from "./tanks";
import { ashore } from "./water";
import { outlook, Woods } from "./woods";

declare const SOLVER_URL: string;

export interface Spot {
  /** On the map, metres, and the way the line is drawn there. */
  at: { x: number; y: number; along: number };
  link: number;
  layer: Layer;
  owner: string;
  /** The size in inches of each of the pipes side by side, the widest first. */
  pipes: readonly number[];
  /** Whether the size is from pipe the company itself reports, 1 or 0. */
  known: number;
  /** Inside diameter of the widest, m. */
  bore: number;
  /** Gas flow along the way the line is drawn, standard m³/s, and pressure, Pa. */
  flow: number;
  pressure: number;
  /** The most pressure a gas line may hold, lb/in², and how that is known. */
  most?: { psi: number; kind: string; says: string };
  /** What the company moves on average in a liquids line, and what friction takes there, Pa a metre. */
  oil?: Moving;
  /** What a crude line carries itself, barrels a day, and how fast, m/s, along the way it is drawn. */
  crude?: { barrels: number; speed: number };
  loss?: number;
  gas: { rho: number; zrt: number };
  /** A compressor station listed close by, and whether it is running. */
  station?: Station;
  running: boolean;
  lines: { link: number; layer: Layer; points: Float32Array }[];
  /** The storage tanks round about. */
  tanks: Tank[];
  /** The plant whose tanks are looked at, if it isn't the line that is. Then no pipe is dug up, and `link` is the nearest line. */
  visit?: Visit;
}
export interface Visit {
  name: string;
  kind: string;
  colour: string;
  /** How far its tanks reach from the middle, metres. */
  reach: number;
  rows: [name: string, value: string, flag: string, text: string][];
}

/** Metres of soil over the pipe. Federal rules ask for 30 to 36 inches over most lines, 49 CFR 192.327 and 195.248. */
const COVER = 0.91;
/** Fine soil under the pipe. */
const BED = 0.12;
const LENGTH = 13;
/** Room to work beside the pipe, each side. */
const ROOM = 1.35;

/** Between the sides of two pipes, m. */
const APART = 0.9;

/** Half the length and half the width of the cut and its corners' radius, how deep it is, and how far across it and how wide each of up to
 *  four pipes lies, the widest of them nearest to the visitor. */
export function dig(pipes: readonly number[]) {
  const ods = pipes.slice(0, 4).map(outside).reverse(), od = ods.at(-1)!, deep = COVER + od + BED, wide = ods.reduce((sum, d) => sum + d, 0) + APART * (ods.length - 1);
  let z = -wide / 2;
  const lies = ods.map((d) => {
    z += d + APART;
    return { od: d, z: z - APART - d / 2 };
  });
  return { od, lies, deep, long: LENGTH, round: rounded(deep), half: [LENGTH / 2, wide / 2 + ROOM] as [number, number] };
}

/** Outside diameter in metres of a nominal size: pipe of 14 inches and more is as wide as its name, smaller is wider. */
export const outside = (inches: number) => (inches < 14 ? ({ 2: 2.375, 3: 3.5, 4: 4.5, 6: 6.625, 8: 8.625, 10: 10.75, 12: 12.75 }[inches] ?? inches + 0.625) : inches) * 0.0254;

function frame(spot: Spot) {
  const [lon, lat] = lonlat(spot.at.x, spot.at.y), plane = flat(lon, lat);
  const local = (x: number, y: number) => plane.to(...lonlat(x, y));
  // The map's north leans away from true north towards the coasts, so the way of the line is measured on the ground.
  const [dx, dz] = local(spot.at.x + Math.cos(spot.at.along) * 50, spot.at.y + Math.sin(spot.at.along) * 50);
  return { lon, lat, plane, local, turn: Math.atan2(dz, dx) };
}

/** The floor of the cut and the middle of its widest pipe above it, along the line. Both keep the slope of the ground there. */
export function lie({ od, deep, half }: Pick<ReturnType<typeof dig>, "od" | "deep" | "half">, top: (x: number, z: number) => number) {
  const [a, b] = [top(-half[0], 0), top(half[0], 0)], grade = (b - a) / (2 * half[0]);
  const floor = (x: number) => (a + b) / 2 - deep + grade * x;
  return { grade, floor, axis: (x: number) => floor(x) + BED + od / 2 };
}
/** The open cut with the pipe lying in it. */
function trench(spot: Spot, land: Ground, turn: number, spoil: Heap) {
  const hole = dig(spot.pipes), { od, lies, deep, long, round, half } = hole;
  const group = new THREE.Group();
  group.rotation.y = -turn;
  const top = (x: number, z: number) => land.height(x * Math.cos(turn) - z * Math.sin(turn), x * Math.sin(turn) + z * Math.cos(turn));
  const { grade, floor, axis } = lie(hole, top);
  group.add(earthworks({ half, round, deep, top, bottom: floor }, spoil));

  // Coated steel. The pipe nearest the visitor has a clear length in the middle.
  const pipe = new THREE.Group(), y = axis(0), window_ = 5.5, end = (long - window_) / 2;
  const earth = new THREE.Color(0.243, 0.149, 0.088).multiply(soilTint.value);
  const seen = clear(spot.layer, od, spot.bore, window_, long, { half, turn, rise: deep - BED - od / 2 }, earth);
  const add = (geometry: THREE.BufferGeometry, x: number, z: number, up = 0) => {
    const mesh = new THREE.Mesh(geometry, seen.coat);
    mesh.position.set(x, up, z);
    mesh.receiveShadow = mesh.castShadow = true;
    pipe.add(mesh);
  };
  // They all lie on the one floor, so a thinner one's middle is lower.
  const near = lies.at(-1)!.z;
  for (const p of lies.slice(0, -1)) add(shell(p.od / 2, long), 0, p.z, (p.od - od) / 2);
  for (const s of [-1, 1]) add(shell(od / 2, end), (s * (window_ + end)) / 2, near);
  seen.group.position.z = near;
  pipe.add(seen.group);
  pipe.position.y = y;
  pipe.rotation.z = Math.atan(grade);
  group.add(pipe);
  return { group, pipe, half, y, z: near, window: window_ };
}

/** The earth's own colour, as far as bare ground in the photograph tells it: half of the way there from the valley's brown. */
export function soilOf(land: Pick<Ground, "colour">): THREE.Color {
  const sum = new THREE.Color(0, 0, 0), one = new THREE.Color(), brown = [0.243, 0.149, 0.088];
  let bare = 0;
  for (let i = 0; i < 400; i++) {
    const far = 30 * Math.sqrt((i + 0.5) / 400), [r, g, b] = land.colour(Math.cos(i * 2.399963) * far, Math.sin(i * 2.399963) * far);
    // Where plants stand the photograph says nothing of what is under them.
    const weight = Math.max(0, 1 - Math.max(0, (g - (r + b) / 2) / Math.max(30, g)) / 0.06);
    sum.add(one.setRGB(r / 255, g / 255, b / 255, THREE.SRGBColorSpace).multiplyScalar(weight));
    bare += weight;
  }
  if (bare < 1) return one.setRGB(1, 1, 1);
  const share = (0.5 * bare) / 400, to = [sum.r, sum.g, sum.b].map((c, k) => Math.min(2.2, Math.max(0.5, c / bare / brown[k]!)) ** share);
  return one.setRGB(to[0]!, to[1]!, to[2]!);
}

/** The lines of the map laid over the ground, the chosen one with dashes that run the way its product goes. */
function routes(spot: Spot, land: Ground, local: (x: number, y: number) => [number, number]) {
  const group = new THREE.Group(), materials: LineMaterial[] = [];
  let run: LineMaterial | undefined;
  for (const line of spot.lines) {
    const at = laid(line.points, local).flatMap(([x, z]) => (Math.hypot(x, z) < 30_000 ? [x, land.height(x, z) + 1.2, z] : []));
    if (at.length < 6) continue;
    const chosen = line.link === spot.link, moving = chosen && spot.flow;
    // The dashes of the chosen line run from its first point to its last, so gas going the other way needs it reversed.
    if (moving && spot.flow < 0) for (let i = 0, j = at.length - 3; i < j; i += 3, j -= 3) for (let k = 0; k < 3; k++) [at[i + k], at[j + k]] = [at[j + k]!, at[i + k]!];
    const m = new LineMaterial({ color: new THREE.Color(PRODUCT[line.layer].colour).getHex(), linewidth: chosen ? 4 : 2.2, transparent: true, opacity: chosen ? 1 : 0.7, fog: true, ...(moving ? { dashed: true, dashSize: 60, gapSize: 22 } : {}) });
    const mesh = new Line2(new LineGeometry().setPositions(at), m);
    mesh.computeLineDistances();
    group.add(mesh);
    materials.push(m);
    if (moving) run = m;
  }
  return { group, size: (w: number, h: number) => materials.forEach((m) => m.resolution.set(w, h)), run };
}

/** Yellow posts like the ones that stand along every line, 120 m apart. */
function posts(spot: Spot, land: Ground, local: (x: number, y: number) => [number, number]) {
  const own = spot.lines.find((l) => l.link === spot.link), group = new THREE.Group();
  if (!own) return group;
  const spots: [number, number, number][] = [];
  const path = laid(own.points, local);
  for (let i = 1, gone = 0; i < path.length; i++) {
    const [ax, az] = path[i - 1]!, [bx, bz] = path[i]!, long = Math.hypot(bx - ax, bz - az);
    for (; gone < long; gone += 120) {
      const x = ax + ((bx - ax) * gone) / long - ((bz - az) / long) * 2.2, z = az + ((bz - az) * gone) / long + ((bx - ax) / long) * 2.2;
      if (Math.hypot(x, z) < 1500 && Math.hypot(x, z) > 11 && !land.water(x, z)) spots.push([x, z, Math.atan2(bz - az, bx - ax)]);
    }
    gone -= long;
  }
  const make = (g: THREE.BufferGeometry, colour: string, lift: number) => {
    const mesh = new THREE.InstancedMesh(g, new THREE.MeshStandardMaterial({ color: colour, roughness: 0.5 }), spots.length), m = new THREE.Matrix4(), q = new THREE.Quaternion();
    spots.forEach(([x, z, t], i) => mesh.setMatrixAt(i, m.compose(new THREE.Vector3(x, land.height(x, z) + lift, z), q.setFromAxisAngle(new THREE.Vector3(0, 1, 0), -t), new THREE.Vector3(1, 1, 1))));
    mesh.castShadow = true;
    mesh.frustumCulled = false;
    group.add(mesh);
  };
  make(new THREE.CylinderGeometry(0.045, 0.045, 1.35, 12), "#f0f0ea", 0.67);
  make(new THREE.CylinderGeometry(0.055, 0.055, 0.42, 12), "#f3c500", 1.45);
  return group;
}

let sky: Promise<THREE.Texture> | undefined;
/** A sky that didn't come is asked for afresh by the next view. */
const again = (e: unknown) => {
  sky = undefined;
  throw e;
};
/** Resolves once the view is closed. */
export async function open(spot: Spot): Promise<void> {
  let { lon, lat, plane, local, turn } = frame(spot), moved = 0, afloat = false;
  const box = document.createElement("dialog");
  box.className = "nat-stand";
  const visit = spot.visit;
  box.setAttribute("aria-label", `${visit?.name ?? spot.owner} in 3D`);
  const canvas = document.createElement("canvas"), stage = new Stage({ place: "day", clouds: await (sky ??= clouds().catch(again)), detail: 2048, haze: 0.000028 }, canvas);
  const { renderer, scene, camera } = stage;
  // A browser keeps about sixteen of these at once and then drops the oldest, which is the map's own.
  const free = () => {
    renderer.dispose();
    renderer.forceContextLoss();
  };
  const hole = dig(spot.pipes), { half, round } = hole, spoil = heap(hole, hole.lies.map((p) => p.od)), own = visit ? undefined : spot.lines.find((l) => l.link === spot.link);
  // Cut nowhere, if nothing is dug up.
  const none: [number, number] = [-1e5, -1e5], cut: Cut = { turn, half: visit ? none : half, round };
  let land: Ground;
  try {
    const path = own ? laid(own.points, local) : [], asked = shores(lon, lat), here = ground(renderer, lon, lat, cut, stage.towards, path, asked);
    // Whether it fails is asked further down, and not at all if the view moves.
    here.catch(() => undefined);
    // Under a river or a lake no trench is open. The nearest dry ground on the line is where a visitor could stand by one.
    // Its shores say so first, and out at sea the finished ground does.
    let bank = own && ashore(path, (await asked).water), there: Ground | undefined;
    if (own && !bank?.gone) bank = ashore(path, (there = await here).water);
    if (own && bank?.gone) {
      const [x, z] = bank.at, [a, b] = [albers(...plane.from(x, z)), albers(...plane.from(x + bank.way[0] * 50, z + bank.way[1] * 50))];
      spot = { ...spot, at: { x: a[0], y: a[1], along: Math.atan2(b[1] - a[1], b[0] - a[0]) } };
      ({ lon, lat, local, turn } = frame(spot));
      cut.turn = turn;
      moved = bank.gone;
      there = await ground(renderer, lon, lat, cut, stage.towards, laid(own.points, local));
    } else if (own && !bank) {
      // Far out there is none, and the sea is left whole.
      afloat = true;
      cut.half = none;
    }
    land = there ?? (await here);
  } catch (e) {
    free();
    throw e;
  }
  scene.add(land.group);
  // The soil's tiles are drawn before anything that wears them, and not in the middle of the first frame.
  grains(renderer);
  soilTint.value.copy(soilOf(land));
  const dug = trench(spot, land, turn, spoil), lines = routes(spot, land, local), bare = afloat || !!visit;
  // The map's line may cross a tank that the pipe goes round. None is drawn over the cut.
  const tanks = settle(spot.tanks, land, local).filter((t) => bare || Math.hypot(t.x, t.z) > t.wide / 2 + 12), under = footprints(tanks);
  scene.add(farm(tanks, land));
  if (!bare) scene.add(dug.group, grass(land, cut, spoil, matchMedia("(pointer: coarse)").matches), posts(spot, land, local));
  scene.add(lines.group);

  let dirty = true, over = false, finer = false;
  const gone = new AbortController();
  /* Speed of what is in the pipe, along the way the line is drawn. */
  const gas = spot.layer === "gas";
  const pace = gas ? (spot.pressure && spot.flow ? speed(spot.flow, spot.pressure, spot.pipes, spot.gas) * Math.sign(spot.flow) : 0) : (spot.crude?.speed ?? spot.oil?.speed ?? 0);
  const stream = pace && !bare ? new Stream(dug.window, spot.bore, pace, PRODUCT[spot.layer].colour, spot.layer) : undefined;
  if (stream) {
    stream.mesh.position.set(0, 0, dug.z);
    dug.pipe.add(stream.mesh);
  }
  let rows: [string, string, string, string][] = [];
  if (gas && spot.flow) rows.push(["Gas moving", gasFlow(spot.flow), "modelled", "Simulated"]);
  if (gas && spot.pressure) rows.push(["Pressure", `${fmt(spot.pressure / PSI)} psi`, "modelled", "Simulated"]);
  if (spot.most) rows.push([MOST, `${fmt(spot.most.psi)} psi`, spot.most.kind, spot.most.says]);
  if (gas && pace) rows.push(["Gas speed", `${fmt(Math.abs(pace) * 2.23694, 1)} mph`, "modelled", "Simulated"]);
  if (spot.crude) rows.push(["Oil moving", oilFlow(spot.crude.barrels), "modelled", "Simulated"], ["Oil speed", stroll(Math.abs(spot.crude.speed)), "modelled", "Simulated"]);
  else if (spot.oil) rows.push(["In the company’s average pipe", `${fmt(spot.oil.barrels)} barrels a day`, "reported", "Reported"], ["Average speed", stroll(spot.oil.speed), "modelled", "Worked out"]);
  if (spot.loss) rows.push(["Lost to friction", drag(spot.loss), "modelled", "Simulated"]);
  rows.push([basis(spot.known), sized(spot.pipes), ...sizeTag(spot.known)], ...(afloat ? [] : ([["Soil over it", "3 feet, the usual depth", "assumed", "Assumed"], ["Ground here", `${fmt(land.sea * 3.28084)} feet above the sea`, "reported", "Surveyed"]] as [string, string, string, string][])));
  if (visit) rows = [...visit.rows, ...rows.filter(([name]) => name === "Ground here")];
  const usgs = [land.aerial && "real photographs", land.shored && (land.aerial ? "shores" : "real shores")].filter(Boolean).join(" and ");
  box.innerHTML = `<div class="nat-stand-top"><div><p class="nat-kind" style="--c:${visit?.colour ?? PRODUCT[spot.layer].colour}"><i></i>${visit?.kind ?? PRODUCT[spot.layer].name}</p><h2>${esc(visit?.name ?? spot.owner)}</h2></div><button type="button" class="nat-x" data-do="close" aria-label="Close the 3D view">×</button></div>
<div class="nat-stand-foot"><dl>${rows.map(([k, v, kind, t]) => `<div><dt>${k}</dt><dd>${v}</dd><span class="flag ${kind}">${t}</span></div>`).join("")}</dl>
<div class="nat-acts">${visit ? `<button type="button" class="btn sm" data-view="tanks" aria-pressed="true">Its tanks</button><button type="button" class="btn sm" data-view="foot" aria-pressed="false">Beside one</button>` : `${afloat ? "" : `<button type="button" class="btn sm" data-view="pipe" aria-pressed="true">At the pipe</button>`}<button type="button" class="btn sm" data-view="hill" aria-pressed="${afloat}">${afloat ? "Over the water" : "From a hill"}</button>`}<button type="button" class="btn sm" data-view="air" aria-pressed="false">From the air</button>${spot.station ? `<button type="button" class="btn sm" data-view="station" aria-pressed="false">${esc(spot.station.name)} station</button>` : ""}</div>
<p>${moved ? `The line runs under water here, so this is the nearest dry ground on it, ${moved < 300 ? `${fmt(moved * 3.28084)} feet` : `${fmt(moved / 1609.344, 1)} miles`} along. ` : ""}Real ground from <a href="https://registry.opendata.aws/terrain-tiles/">Terrain Tiles</a>${usgs ? `, ${usgs} from the <a href="https://basemap.nationalmap.gov/">USGS National Map</a>` : ""}. ${tanks.length ? `Each tank stands where <a href="https://www.openstreetmap.org/copyright">OpenStreetMap contributors</a> drew it, as wide as they drew it. ${tanks.every((t) => t.measured) ? "They gave its height too" : tanks.some((t) => t.measured) ? "Most heights are estimated from the widths" : "Heights are estimated from the widths"}${tanks.some((t) => t.roof === "dome" && !t.measured) ? ", or under a dome from what the terminal says its tanks hold" : ""}, and roofs and stairs are drawn in. ` : ""}${visit ? "" : "The line follows EIA’s map, so the pipe itself can lie some way off. "}${visit ? "The inspector is drawn in, and so are the trees, which stand where the photograph shows them." : afloat ? "The pipe is on the bottom, under open water." : "The dig, the clear length of pipe, the clearing round it, posts, inspector and any station are drawn in, and so are the trees, which stand where the photograph shows them."}${land.orbit ? ' The ground’s picture is from space, ten metres to a pixel: © <a href="https://esa-worldcover.org/en/data-access">ESA WorldCover project 2021</a>, with modified Copernicus Sentinel data processed by the ESA WorldCover consortium.' : land.aerial ? "" : " No aerial photograph covers this place, so its colours come from pictures from space and the nearest photographs."}${land.shored || bare ? "" : " The shores didn’t come this time, so the dig may stand in water."}${land.whole ? "" : " Some of the photographs didn’t come, and coarser ones stand in for them."}</p></div>`;
  box.prepend(canvas);
  document.body.append(box);

  // The widest tank, and where a visitor stands to look up at it.
  const great = tanks.reduce<(typeof tanks)[number] | undefined>((a, t) => (Math.hypot(t.x, t.z) + t.wide / 2 < Math.min(1100, visit?.reach ?? 0) + 1 && t.wide > (a?.wide ?? 0) ? t : a), undefined) ?? tanks[0];
  const beside = great && foot(under, great, stage.towards, (x, z) => land.water(x, z));
  // An inspector on the far bank gives the pipe its scale, or the tank.
  let inspector: { step(seconds: number): void } | undefined;
  const bank = half[1] + 1, [bx, bz] = [-2.1 * Math.cos(turn) + bank * Math.sin(turn), -2.1 * Math.sin(turn) - bank * Math.cos(turn)];
  let post: { at: [number, number, number]; to: [number, number, number] } | undefined;
  if (!bare) post = { at: [bx, land.height(bx, bz), bz], to: [0, dug.y, 0] };
  else if (visit && great && beside) {
    const a = beside.yaw + 3 / great.wide, r = great.wide / 2 + 3.5, x = great.x + Math.cos(a) * r, z = great.z + Math.sin(a) * r;
    post = { at: [x, land.height(x, z), z], to: [great.x, great.base + 2, great.z] };
  }
  if (post) void crewOf([{ role: "operator", ...post, work: "tablet", seed: 31 }], scene)
    .then((c) => {
      inspector = c;
      dirty = true;
    })
    .catch((e) => console.error("The inspector didn’t load.", e));

  /* ---------- The station, if one is listed here ---------- */
  let works: { step(seconds: number): void } | undefined;
  const stand = new THREE.Vector3();
  if (spot.station) {
    let [x, z] = local(spot.station.x * 10, spot.station.y * 10);
    // The list places stations to a street address or a tract. Keep the yard clear of the cut.
    const over = z * Math.cos(turn) - x * Math.sin(turn), clear = 75, push = Math.abs(over) < clear ? (over < 0 ? -clear : clear) - over : 0;
    x -= Math.sin(turn) * push;
    z += Math.cos(turn) * push;
    let level = -Infinity;
    for (let i = -3; i <= 3; i++) for (let j = -3; j <= 3; j++) level = Math.max(level, land.height(x + i * 14, z + j * 14));
    stand.set(x, level + 0.2, z);
    const pad = new THREE.Mesh(new THREE.BoxGeometry(70, 30, 80), new THREE.MeshStandardMaterial({ color: "#8d8a80", roughness: 1 }));
    pad.position.set(4, -15.15, 2);
    pad.receiveShadow = true;
    void Promise.all([unzipped(SOLVER_URL)]).then(async ([code]) => {
      const machines = await Machines.from(code as Uint8Array<ArrayBuffer>), models = new Map<string, ReturnType<typeof fetchModel>>();
      const place = await compressors({ machines, settle: true, model: (name) => models.get(name) ?? models.set(name, fetchModel(name)).get(name)! }, { whole: false });
      place.group.add(pad);
      place.group.position.copy(stand);
      // The headers run along the station's own z, and the line runs along x.
      place.group.rotation.y = -turn + Math.PI / 2;
      scene.add(place.group);
      works = place;
      dirty = true;
    }).catch((e) => console.error("The station didn’t load.", e));
  }

  /* ---------- Trees where the photograph has them ---------- */
  let woods: Woods | undefined, growing: Promise<void> = Promise.resolve();
  const plant = async () => {
    const from = [new THREE.Vector3(), ...(spot.station ? [stand] : [])], yard = spot.station ? 62 : 0;
    const keep = (x: number, z: number) => (!bare && Math.hypot(x, z) < 12) || Math.hypot(x - stand.x, z - stand.z) < yard || !!under(x, z, CLEAR);
    woods = await Woods.plant(renderer, scene, camera, land, { lon, lat, from, keep, light: matchMedia("(pointer: coarse)").matches, over: () => over });
    if (over) return woods?.stop();
    if (woods) scene.add(woods.group);
    box.dataset.trees = String(woods?.count ?? 0);
    dirty = true;
  };

  /* ---------- Looking about ---------- */
  const see = { target: new THREE.Vector3(), yaw: 0, pitch: 0, far: 10 };
  const views: Record<string, () => void> = {
    // The visitor stands on the open side of the cut, which is across +z in its own frame.
    pipe: () => Object.assign(see, { target: new THREE.Vector3(-0.4, dug.y + 0.75, 0), yaw: Math.PI / 2 + turn - 0.5, pitch: 0.58, far: 7.6 + half[1] * 1.3 }),
    hill: () => Object.assign(see, { target: new THREE.Vector3(0, 2, 0), ...outlook(land, turn, 210), far: 210 }),
    air: () => Object.assign(see, { target: new THREE.Vector3(0, 0, 0), yaw: Math.PI / 2, pitch: 0.82, far: 3400 }),
    station: () => Object.assign(see, { target: stand.clone().add(new THREE.Vector3(0, 3, 0)), yaw: Math.PI / 2 + turn + 0.6, pitch: 0.3, far: 62 }),
  };
  if (visit && great && beside) {
    const middle = land.height(0, 0), far = Math.max(110, Math.min(1500, visit.reach * 1.5)), sunny = Math.atan2(stage.towards.z, stage.towards.x);
    views.tanks = () => Object.assign(see, { target: new THREE.Vector3(0, middle + 4, 0), yaw: sunny + 0.75, pitch: 0.36, far });
    // At eye level, or as near to it as the middle of the wall allows.
    views.foot = () => {
      const at = new THREE.Vector3(great.x + (Math.cos(beside.yaw) * great.wide) / 2, great.base + great.high * 0.4, great.z + (Math.sin(beside.yaw) * great.wide) / 2);
      Object.assign(see, { target: at, yaw: beside.yaw, pitch: 0.03, far: beside.far });
    };
    views.air = () => Object.assign(see, { target: new THREE.Vector3(0, middle, 0), yaw: Math.PI / 2, pitch: 1.1, far: Math.max(700, visit.reach * 3.2) });
  }
  views[visit ? "tanks" : afloat ? "hill" : "pipe"]!();
  let last = performance.now(), dash = 0, lift = 0;
  const aim = () => {
    see.pitch = Math.max(0.03, Math.min(1.5, see.pitch));
    see.far = Math.max(2.2, Math.min(24_000, see.far));
    const c = Math.cos(see.pitch), eye = new THREE.Vector3(Math.cos(see.yaw) * c, Math.sin(see.pitch), Math.sin(see.yaw) * c).multiplyScalar(see.far).add(see.target);
    const on = under(eye.x, eye.z, 1);
    eye.y = Math.max(eye.y, (on ? on.base + on.high * 1.2 : land.height(eye.x, eye.z)) + 1.5);
    stage.aim({ eye: eye.toArray(), look: see.target.toArray(), fov: 46, wide: 1.2 }, 0, lift);
    camera.near = Math.max(0.05, Math.min(30, see.far * 0.015));
    camera.far = 140_000;
    camera.updateProjectionMatrix();
    stage.shade({ reach: Math.max(20, Math.min(tanks.length ? 900 : 120, see.far * 0.9)), at: see.target.toArray() });
    // Close to, the map's lines would lie across the view of the pipe.
    lines.group.visible = see.far > 40;
  };
  const size = () => {
    const w = box.clientWidth, h = box.clientHeight;
    if (!w || !h) return;
    // The middle of the picture goes to the middle of what the panels leave clear, which on a phone is its upper half.
    lift = 0.5 - ($(box, ".nat-stand-top").getBoundingClientRect().bottom + $(box, ".nat-stand-foot").getBoundingClientRect().top) / 2 / h;
    stage.size(w, h, Math.min(2, devicePixelRatio || 1));
    lines.size(w, h);
    dirty = true;
  };
  const tick = (now: number) => {
    if (over) return;
    requestAnimationFrame(tick);
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    if (!reduced) {
      stream?.step(dt);
      if (lines.run) lines.run.dashOffset = dash -= dt * 60;
      inspector?.step(dt);
      if (works && spot.running) for (let left = dt; left > 1e-6; left -= 1 / 60) works.step(Math.min(left, 1 / 60));
      woods?.step(dt);
      dirty ||= land.waves(now / 1000) || !!stream || !!lines.run || !!works || !!inspector || !!woods;
    }
    if (finer && land.sharp.value < 1) {
      land.sharp.value = reduced ? 1 : Math.min(1, land.sharp.value + dt / 1.5);
      dirty = true;
    }
    if (!dirty) return;
    dirty = false;
    aim();
    woods?.face(camera, stage.towards, see.far);
    stage.draw();
  };
  const fingers = new Map<number, [number, number]>();
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
  });
  canvas.addEventListener("pointermove", (e) => {
    const was = fingers.get(e.pointerId);
    if (!was) return;
    const other = [...fingers].find(([id]) => id !== e.pointerId)?.[1];
    if (other) see.far *= Math.hypot(was[0] - other[0], was[1] - other[1]) / Math.max(1, Math.hypot(e.clientX - other[0], e.clientY - other[1]));
    else {
      see.yaw += (e.clientX - was[0]) * 0.005;
      see.pitch += (e.clientY - was[1]) * 0.004;
    }
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    dirty = true;
  });
  for (const up of ["pointerup", "pointercancel"] as const) canvas.addEventListener(up, (e) => fingers.delete(e.pointerId));
  canvas.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      see.far *= Math.exp(e.deltaY * (e.deltaMode ? 0.05 : 0.0014));
      dirty = true;
    },
    { passive: false },
  );
  box.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft") see.yaw -= 0.1;
    else if (e.key === "ArrowRight") see.yaw += 0.1;
    else if (e.key === "ArrowUp") see.pitch += 0.06;
    else if (e.key === "ArrowDown") see.pitch -= 0.06;
    else if (e.key === "+" || e.key === "=") see.far /= 1.25;
    else if (e.key === "-") see.far *= 1.25;
    else return;
    e.preventDefault();
    dirty = true;
  });
  box.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLElement>("button");
    if (b?.dataset.do === "close") return box.close();
    if (!b?.dataset.view) return;
    views[b.dataset.view]!();
    for (const o of box.querySelectorAll("[data-view]")) o.setAttribute("aria-pressed", String(o === b));
    dirty = true;
  });
  const watch = new ResizeObserver(size);
  const closed = new Promise<void>((done) => box.addEventListener("close", () => done(), { once: true }));
  box.showModal();
  $<HTMLButtonElement>(box, '[data-view][aria-pressed="true"]').focus();
  watch.observe(box);
  size();
  requestAnimationFrame(tick);
  // Once the view is up, so that the pipe is there to look at while the woods grow.
  requestAnimationFrame(() => setTimeout(() => {
    if (!over) growing = plant().catch((e) => console.error("The trees didn’t load.", e));
  }, 60));
  // A sharper photograph takes the service up to a minute. Without it the ground stays as it is.
  if (land.aerial) land.sharpen(matchMedia("(pointer: coarse)").matches ? 1024 : 2048, gone.signal).then((came) => {
    finer = came;
    if (came) box.dataset.sharp = "";
  }, () => undefined);
  await closed;
  over = true;
  gone.abort();
  woods?.stop();
  watch.disconnect();
  scene.traverse((o) => {
    if (!(o instanceof THREE.Mesh)) return;
    o.geometry.dispose();
    for (const m of [o.material].flat() as (THREE.Material & { map?: THREE.Texture })[]) {
      m.map?.dispose();
      m.dispose();
    }
  });
  scene.environment?.dispose();
  box.remove();
  // The trees may still be on their way to the graphics card, and three.js goes on asking the renderer whether they are there.
  void growing.then(free);
}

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
import { grains } from "../scene/soil";
import { crewOf } from "../scene/set";
import { clouds, Stage } from "../scene/stage";
import type { Layer, Station } from "./data";
import { flat, type Ground, ground } from "./ground";
import { gasFlow, lonlat, PRODUCT, PSI, speed } from "./look";
import { Woods } from "./woods";

declare const SOLVER_URL: string;

export interface Spot {
  /** On the map, metres, and the way the line is drawn there. */
  at: { x: number; y: number; along: number };
  link: number;
  layer: Layer;
  owner: string;
  inches: number;
  strands: number;
  /** Inside diameter, m. */
  bore: number;
  /** Gas flow along the way the line is drawn, standard m³/s, and pressure, Pa. */
  flow: number;
  pressure: number;
  /** The company's average for a liquids line, barrels a day. */
  barrels?: number;
  gas: { rho: number; zrt: number };
  /** A compressor station listed close by, and whether it is running. */
  station?: Station;
  running: boolean;
  lines: { link: number; layer: Layer; points: Float32Array }[];
}

/** Metres of soil over the pipe. Federal rules ask for 30 to 36 inches over most lines, 49 CFR 192.327 and 195.248. */
const COVER = 0.91;
const LENGTH = 13;
/** Room to work beside the pipe, each side. */
const ROOM = 1.15;
const BARREL = 0.158987294928;

/** Half the length and half the width of the cut, and the pitch between pipes side by side. */
function dig(inches: number, strands: number) {
  const od = outside(inches), pitch = od + 0.9, pipes = Math.min(4, strands);
  return { od, pitch, pipes, half: [LENGTH / 2, (pitch * (pipes - 1) + od) / 2 + ROOM] as [number, number] };
}

/** Speed at a share `r` of the radius from the middle, over the average: the one-seventh power law for rough flow. */
export const profile = (r: number) => (1 - Math.min(0.999, r)) ** (1 / 7) / 0.8167;

/** Outside diameter in metres of a nominal size: pipe of 14 inches and more is as wide as its name, smaller is wider. */
export const outside = (inches: number) => (inches < 14 ? ({ 2: 2.375, 3: 3.5, 4: 4.5, 6: 6.625, 8: 8.625, 10: 10.75, 12: 12.75 }[inches] ?? inches + 0.625) : inches) * 0.0254;

function frame(spot: Spot) {
  const [lon, lat] = lonlat(spot.at.x, spot.at.y), plane = flat(lon, lat);
  const local = (x: number, y: number) => plane.to(...lonlat(x, y));
  // The map's north leans away from true north towards the coasts, so the way of the line is measured on the ground.
  const [dx, dz] = local(spot.at.x + Math.cos(spot.at.along) * 50, spot.at.y + Math.sin(spot.at.along) * 50);
  return { lon, lat, local, turn: Math.atan2(dz, dx) };
}

/** The open cut: earth walls that meet the ground, the pipe lying in it, and a window through the pipe's near side. */
function trench(spot: Spot, land: Ground, turn: number, renderer: THREE.WebGLRenderer) {
  const { od, pitch, pipes, half } = dig(spot.inches, spot.strands), floor = -(COVER + od + 0.12);
  const group = new THREE.Group();
  group.rotation.y = -turn;
  const top = (x: number, z: number) => land.height(x * Math.cos(turn) - z * Math.sin(turn), x * Math.sin(turn) + z * Math.cos(turn));
  // The pipe and the floor under it keep the slope of the ground along the line.
  const grade = (top(half[0], 0) - top(-half[0], 0)) / LENGTH, mid = (top(half[0], 0) + top(-half[0], 0)) / 2, bottom = (x: number) => mid + floor + grade * x;
  const at: number[] = [], uv: number[] = [], tint: number[] = [], index: number[] = [];
  const layers = [0, 0.12, 0.3, 0.7, 1.2, 2, 4];
  const wall = (x0: number, z0: number, x1: number, z1: number) => {
    const n = Math.ceil(Math.hypot(x1 - x0, z1 - z0) / 0.4), first = at.length / 3;
    for (let i = 0; i <= n; i++) {
      const x = x0 + ((x1 - x0) * i) / n, z = z0 + ((z1 - z0) * i) / n, y0 = top(x, z), deep = Math.max(0, y0 - bottom(x));
      layers.forEach((d, j) => {
        const down = j === layers.length - 1 ? deep : Math.min(d, deep), lean = j && deep - down > 0.01 ? 0.05 * Math.sin(x * 3.1 + z * 4.7 + j * 2.3) * Math.sin((Math.PI * i) / n) : 0;
        at.push(x + (z0 === z1 ? 0 : lean), y0 - down, z + (z0 === z1 ? lean : 0));
        uv.push((x + z) / 1.9, down / 1.9);
        // Topsoil is dark with roots and turns to paler subsoil within a spade's depth.
        const c = new THREE.Color().lerpColors(new THREE.Color("#4a3a29"), new THREE.Color("#9c7c56"), Math.min(1, down / 0.55));
        tint.push(c.r, c.g, c.b);
      });
    }
    const m = layers.length;
    for (let i = 0; i < n; i++) for (let j = 0; j < m - 1; j++) index.push(first + i * m + j, first + (i + 1) * m + j, first + i * m + j + 1, first + (i + 1) * m + j, first + (i + 1) * m + j + 1, first + i * m + j + 1);
  };
  const [a, b] = half;
  wall(-a, -b, a, -b);
  wall(a, b, -a, b);
  wall(a, -b, a, b);
  wall(-a, b, -a, -b);
  const base = at.length / 3, bed = new THREE.Color("#8f7350");
  for (const [x, z] of [[-a, -b], [-a, b], [a, b], [a, -b]] as const) {
    at.push(x, bottom(x), z);
    uv.push(x / 1.9, z / 1.9);
    tint.push(bed.r, bed.g, bed.b);
  }
  index.push(base, base + 1, base + 2, base, base + 2, base + 3);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(at, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setAttribute("color", new THREE.Float32BufferAttribute(tint, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  const dirt = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, side: THREE.DoubleSide, envMapIntensity: 0.5 });
  dirt.onBeforeCompile = (s) => {
    s.uniforms.uSoil = { value: grains(renderer).dirt };
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec2 vSoil;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvSoil = uv;");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vSoil;\nuniform sampler2D uSoil;")
      .replace("#include <color_fragment>", "#include <color_fragment>\nvec4 crumb = 0.5 * texture2D(uSoil, vSoil * 2.3) + 0.5 * texture2D(uSoil, mat2(0.79, 0.61, -0.61, 0.79) * vSoil * 5.7);\ndiffuseColor.rgb *= 0.3 + 1.05 * crumb.b;")
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = normalize(normal + vec3(crumb.rg - 0.5, 0.0) * 1.8);");
  };
  const earth = new THREE.Mesh(g, dirt);
  earth.receiveShadow = earth.castShadow = true;
  group.add(earth);

  // Coated steel, with a length of the near side taken out to show the inside.
  const pipe = new THREE.Group(), y = mid + floor + 0.12 + od / 2, window_ = 5.5, thick = (od - spot.bore) / 2;
  const coat = new THREE.MeshStandardMaterial({ color: "#2d6a57", roughness: 0.42, metalness: 0.05 });
  const steel = new THREE.MeshStandardMaterial({ color: "#8d9396", roughness: 0.38, metalness: 0.85, side: THREE.DoubleSide });
  const lip = new THREE.MeshStandardMaterial({ color: "#c9cfd1", roughness: 0.3, metalness: 0.9, side: THREE.DoubleSide });
  const add = (geometry: THREE.BufferGeometry, material: THREE.Material, x: number, z: number) => {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.position.set(x, 0, z);
    mesh.castShadow = mesh.receiveShadow = true;
    pipe.add(mesh);
    return mesh;
  };
  /** A round shell along x. The opening faces up and towards +z, where the visitor stands. */
  const shell = (radius: number, length: number, open: boolean) => {
    const g = open ? new THREE.CylinderGeometry(radius, radius, length, 64, 1, true, Math.PI * 0.62, Math.PI * 1.28) : new THREE.CylinderGeometry(radius, radius, length, 64, 1, true);
    return g.rotateZ(Math.PI / 2);
  };
  const lines: number[] = Array.from({ length: pipes }, (_, i) => (i - (pipes - 1) / 2) * pitch);
  lines.forEach((z, i) => {
    const cutaway = i === pipes - 1, end = (LENGTH - window_) / 2;
    if (!cutaway) return void add(shell(od / 2, LENGTH, false), coat, 0, z);
    for (const s of [-1, 1]) {
      add(shell(od / 2, end, false), coat, (s * (window_ + end)) / 2, z);
      add(shell(spot.bore / 2, end, false), steel, (s * (window_ + end)) / 2, z);
      const ring = add(new THREE.RingGeometry(spot.bore / 2, od / 2, 64), lip, (s * window_) / 2, z);
      ring.rotation.y = Math.PI / 2;
    }
    const open = shell(od / 2, window_, true);
    add(open, coat, 0, z);
    add(shell(spot.bore / 2, window_, true), steel, 0, z);
    for (const angle of [Math.PI * 0.62, Math.PI * 1.9]) {
      const edge = add(new THREE.PlaneGeometry(window_, thick), lip, 0, z), r = (od + spot.bore) / 4;
      // The cylinder's own angles, turned with it to lie along x.
      const [py, pz] = [-Math.sin(angle) * r, Math.cos(angle) * r];
      edge.position.y += py;
      edge.position.z += pz;
      edge.rotation.x = Math.atan2(pz, py) + Math.PI;
    }
  });
  pipe.position.y = y;
  pipe.rotation.z = Math.atan(grade);
  group.add(pipe);
  return { group, pipe, half, y, z: lines[pipes - 1]!, window: window_ };
}

/** Marks carried by the gas or oil. Each keeps its own distance from the wall, and nearer the wall it goes slower. */
class Stream {
  readonly mesh: THREE.InstancedMesh;
  private readonly at: { x: number; y: number; z: number; pace: number }[] = [];
  constructor(private readonly length: number, radius: number, private readonly speed: number, colour: string, count = 420) {
    const g = new THREE.SphereGeometry(1, 8, 6), long = Math.min(0.5, 0.05 + Math.abs(speed) * 0.022);
    this.mesh = new THREE.InstancedMesh(g, new THREE.MeshBasicMaterial({ color: new THREE.Color(colour).multiplyScalar(1.6), transparent: true, opacity: 0.5, depthWrite: false }), count);
    this.mesh.frustumCulled = false;
    const m = new THREE.Matrix4();
    for (let i = 0; i < count; i++) {
      const r = Math.sqrt(((i * 0.7548776662) % 1) * 0.94), t = i * 2.399963, x = ((i * 0.5698402909) % 1) * length;
      this.at.push({ x, y: Math.cos(t) * r * radius, z: Math.sin(t) * r * radius, pace: profile(r) });
      this.mesh.setMatrixAt(i, m.makeScale(long / 2, radius * 0.012 + 0.0016, radius * 0.012 + 0.0016));
    }
    this.size = [long / 2, radius * 0.012 + 0.0016];
    this.step(0);
  }
  private readonly size: [number, number];
  step(dt: number) {
    const m = new THREE.Matrix4(), { length } = this;
    this.at.forEach((p, i) => {
      p.x = (((p.x + this.speed * p.pace * dt) % length) + length) % length;
      m.makeScale(this.size[0], this.size[1], this.size[1]).setPosition(p.x - length / 2, p.y, p.z);
      this.mesh.setMatrixAt(i, m);
    });
    this.mesh.instanceMatrix.needsUpdate = true;
  }
}

/** Grass where the photograph is green, in the photograph's own colours, so that a desert stays bare. */
function grass(land: Ground, cut: { turn: number; half: [number, number] }) {
  const reach = 34, count = 26000, blade = new THREE.BufferGeometry();
  blade.setAttribute("position", new THREE.Float32BufferAttribute([-0.012, 0, 0, 0.012, 0, 0, 0.007, 0.55, 0.05, -0.007, 0.55, 0.05, 0, 1, 0.2], 3));
  blade.setAttribute("normal", new THREE.Float32BufferAttribute([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0], 3));
  blade.setIndex([0, 1, 2, 0, 2, 3, 3, 2, 4]);
  const mesh = new THREE.InstancedMesh(blade, new THREE.MeshStandardMaterial({ roughness: 0.9, side: THREE.DoubleSide, envMapIntensity: 0.6 }), count);
  const m = new THREE.Matrix4(), q = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0), colour = new THREE.Color();
  let n = 0;
  for (let i = 0; i < count * 2 && n < count; i++) {
    const far = reach * Math.sqrt((i * 0.7548776662) % 1) ** 1.35, t = i * 2.399963, x = Math.cos(t) * far, z = Math.sin(t) * far;
    const along = x * Math.cos(cut.turn) + z * Math.sin(cut.turn), over = z * Math.cos(cut.turn) - x * Math.sin(cut.turn);
    if (Math.abs(along) < cut.half[0] + 0.1 && Math.abs(over) < cut.half[1] + 0.1) continue;
    const [r, g, b] = land.colour(x, z), green = (g - (r + b) / 2) / Math.max(30, g);
    if (green < 0.03 + 0.1 * ((i * 0.3819) % 1)) continue;
    const tall = 0.07 + 0.2 * ((i * 0.6180339) % 1);
    q.setFromAxisAngle(up, i * 1.7);
    m.compose(new THREE.Vector3(x, land.height(x, z) - 0.01, z), q, new THREE.Vector3(1, tall, 1));
    mesh.setMatrixAt(n, m);
    mesh.setColorAt(n, colour.setRGB(r / 255, g / 255, b / 255, THREE.SRGBColorSpace).multiplyScalar(0.9 + 0.7 * ((i * 0.4142) % 1)));
    n++;
  }
  mesh.count = n;
  mesh.receiveShadow = true;
  mesh.frustumCulled = false;
  return mesh;
}

/** The lines of the map laid over the ground, the chosen one with dashes that run the way its product goes. */
function routes(spot: Spot, land: Ground, local: (x: number, y: number) => [number, number]) {
  const group = new THREE.Group(), materials: LineMaterial[] = [];
  let run: LineMaterial | undefined;
  for (const line of spot.lines) {
    const at: number[] = [], p = line.points, last: [number, number] = local(p[0]!, p[1]!);
    for (let i = 2; i < p.length; i += 2) {
      const [x, z] = local(p[i]!, p[i + 1]!), steps = Math.max(1, Math.min(400, Math.ceil(Math.hypot(x - last[0], z - last[1]) / 25)));
      for (let s = i === 2 ? 0 : 1; s <= steps; s++) {
        const px = last[0] + ((x - last[0]) * s) / steps, pz = last[1] + ((z - last[1]) * s) / steps;
        if (Math.hypot(px, pz) < 30_000) at.push(px, land.height(px, pz) + 1.2, pz);
      }
      last[0] = x;
      last[1] = z;
    }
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
  const path = Array.from({ length: own.points.length / 2 }, (_, i) => local(own.points[i * 2]!, own.points[i * 2 + 1]!));
  for (let i = 1, gone = 0; i < path.length; i++) {
    const [ax, az] = path[i - 1]!, [bx, bz] = path[i]!, long = Math.hypot(bx - ax, bz - az);
    for (; gone < long; gone += 120) {
      const x = ax + ((bx - ax) * gone) / long - ((bz - az) / long) * 2.2, z = az + ((bz - az) * gone) / long + ((bx - ax) / long) * 2.2;
      if (Math.hypot(x, z) < 1500 && Math.hypot(x, z) > 11) spots.push([x, z, Math.atan2(bz - az, bx - ax)]);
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
/** Resolves once the view is closed. */
export async function open(spot: Spot): Promise<void> {
  const { lon, lat, local, turn } = frame(spot);
  const box = document.createElement("dialog");
  box.className = "nat-stand";
  box.setAttribute("aria-label", `${spot.owner} in 3D`);
  const canvas = document.createElement("canvas"), stage = new Stage({ place: "day", clouds: await (sky ??= clouds()), detail: 2048, haze: 0.000028 }, canvas);
  const { renderer, scene, camera } = stage;
  const { half } = dig(spot.inches, spot.strands), own = spot.lines.find((l) => l.link === spot.link)?.points ?? [];
  let land: Ground;
  try {
    land = await ground(renderer, lon, lat, { turn, half }, Array.from({ length: own.length / 2 }, (_, i) => local(own[i * 2]!, own[i * 2 + 1]!)));
  } catch (e) {
    renderer.dispose();
    throw e;
  }
  scene.add(land.group);
  const dug = trench(spot, land, turn, renderer), lines = routes(spot, land, local);
  scene.add(dug.group, grass(land, { turn, half }), lines.group, posts(spot, land, local));

  let dirty = true, over = false;
  /* Speed of what is in the pipe, along the way the line is drawn. */
  const gas = spot.layer === "gas";
  const pace = gas ? (spot.pressure && spot.flow ? speed(spot.flow, spot.pressure, spot.inches, spot.strands, spot.gas) * Math.sign(spot.flow) : 0) : ((spot.barrels ?? 0) * BARREL) / 86400 / ((Math.PI / 4) * spot.bore ** 2 * spot.strands);
  const stream = pace ? new Stream(dug.window, (spot.bore / 2) * 0.96, pace, PRODUCT[spot.layer].colour) : undefined;
  if (stream) {
    stream.mesh.position.set(0, 0, dug.z);
    dug.pipe.add(stream.mesh);
  }
  const rows: [string, string, string, string][] = [];
  if (gas && spot.flow) rows.push(["Gas moving", gasFlow(spot.flow), "modelled", "Simulated"]);
  if (gas && spot.pressure) rows.push(["Pressure", `${fmt(spot.pressure / PSI)} psi`, "modelled", "Simulated"]);
  if (!gas && spot.barrels) rows.push(["Company’s average flow", `${fmt(spot.barrels)} barrels a day`, "reported", "Reported"]);
  if (pace) rows.push([gas ? "Gas speed" : "Speed at that flow", `${fmt(Math.abs(pace) * 2.23694, 1)} mph`, "modelled", "Simulated"]);
  rows.push(["Pipe", `${spot.inches} inches${spot.strands > 1 ? `, ${spot.strands} side by side` : ""}`, "assumed", "Estimated"], ["Soil over it", "3 feet, the usual depth", "assumed", "Assumed"], ["Ground here", `${fmt(land.sea * 3.28084)} feet above the sea`, "reported", "Surveyed"]);
  box.innerHTML = `<div class="nat-stand-top"><div><p class="nat-kind" style="--c:${PRODUCT[spot.layer].colour}"><i></i>${PRODUCT[spot.layer].name}</p><h2>${esc(spot.owner)}</h2></div><button type="button" class="nat-x" data-do="close" aria-label="Close the 3D view">×</button></div>
<div class="nat-stand-foot"><dl>${rows.map(([k, v, kind, t]) => `<div><dt>${k}</dt><dd>${v}</dd><span class="flag ${kind}">${t}</span></div>`).join("")}</dl>
<div class="nat-acts"><button type="button" class="btn sm" data-view="pipe" aria-pressed="true">At the pipe</button><button type="button" class="btn sm" data-view="hill" aria-pressed="false">From a hill</button><button type="button" class="btn sm" data-view="air" aria-pressed="false">From the air</button>${spot.station ? `<button type="button" class="btn sm" data-view="station" aria-pressed="false">${esc(spot.station.name)} station</button>` : ""}</div>
<p>Real ground from <a href="https://registry.opendata.aws/terrain-tiles/">Terrain Tiles</a>, real photographs from the <a href="https://basemap.nationalmap.gov/">USGS National Map</a>. The line follows EIA’s map, so the pipe itself can lie some way off. The cut, the clearing round it, posts, inspector and any station are drawn in, and so are the trees, which stand where the photograph shows them.${land.whole ? "" : " Some of the photographs didn’t come, and coarser ones stand in for them."}</p></div>`;
  box.prepend(canvas);
  document.body.append(box);

  // An inspector on the far bank gives the pipe its scale.
  let inspector: { step(seconds: number): void } | undefined;
  const bank = half[1] + 0.75, [bx, bz] = [-2.1 * Math.cos(turn) + bank * Math.sin(turn), -2.1 * Math.sin(turn) - bank * Math.cos(turn)];
  void crewOf([{ role: "operator", at: [bx, land.height(bx, bz), bz], to: [0, dug.y, 0], work: "tablet", seed: 31 }], scene)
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
  let woods: Woods | undefined;
  const plant = async () => {
    const from = [new THREE.Vector3(), ...(spot.station ? [stand] : [])], yard = spot.station ? 62 : 0;
    const keep = (x: number, z: number) => Math.hypot(x, z) < 12 || Math.hypot(x - stand.x, z - stand.z) < yard;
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
    pipe: () => Object.assign(see, { target: new THREE.Vector3(-0.4, dug.y + 0.75, 0), yaw: Math.PI / 2 + turn - 0.5, pitch: 0.56, far: 6.6 + half[1] * 1.3 }),
    hill: () => Object.assign(see, { target: new THREE.Vector3(0, 2, 0), yaw: Math.PI / 2 + turn + 0.75, pitch: 0.2, far: 210 }),
    air: () => Object.assign(see, { target: new THREE.Vector3(0, 0, 0), yaw: Math.PI / 2, pitch: 0.82, far: 3400 }),
    station: () => Object.assign(see, { target: stand.clone().add(new THREE.Vector3(0, 3, 0)), yaw: Math.PI / 2 + turn + 0.6, pitch: 0.3, far: 62 }),
  };
  views.pipe!();
  let last = performance.now(), dash = 0;
  const aim = () => {
    see.pitch = Math.max(0.03, Math.min(1.5, see.pitch));
    see.far = Math.max(2.2, Math.min(24_000, see.far));
    const c = Math.cos(see.pitch), eye = new THREE.Vector3(Math.cos(see.yaw) * c, Math.sin(see.pitch), Math.sin(see.yaw) * c).multiplyScalar(see.far).add(see.target);
    eye.y = Math.max(eye.y, land.height(eye.x, eye.z) + 1.5);
    stage.aim({ eye: eye.toArray(), look: see.target.toArray(), fov: 46, wide: 1.2 });
    camera.near = Math.max(0.05, Math.min(30, see.far * 0.015));
    camera.far = 140_000;
    camera.updateProjectionMatrix();
    stage.shade({ reach: Math.max(9, Math.min(120, see.far * 0.9)), at: see.target.toArray() });
    // Close to, the map's lines would lie across the view of the pipe.
    lines.group.visible = see.far > 40;
  };
  const size = () => {
    const w = box.clientWidth, h = box.clientHeight;
    if (!w || !h) return;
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
      dirty ||= !!stream || !!lines.run || !!works || !!inspector || !!woods;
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
  $<HTMLButtonElement>(box, '[data-view="pipe"]').focus();
  watch.observe(box);
  size();
  requestAnimationFrame(tick);
  // Once the view is up, so that the pipe is there to look at while the woods grow.
  requestAnimationFrame(() => setTimeout(() => plant().catch((e) => console.error("The trees didn’t load.", e)), 60));
  await closed;
  over = true;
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
  renderer.dispose();
  renderer.forceContextLoss();
  box.remove();
}

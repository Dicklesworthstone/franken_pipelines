/** The opening scene: a gas line across the real Appalachians to New York harbour, coloured by its own pressure. */
import * as THREE from "three";
import { fetchAfar } from "../scene/afar";
import { DESKS, type Pin } from "./desks";
import { EAST, East } from "./east";
import { clamp, coalesce, fmt, loop, mix, range, read, reduced, seg, slot, toggle } from "./lib";
import { CELLS, Line, STATIONS } from "./line";

/* ---------- Country ---------- */

const ROUTE = new THREE.CatmullRomCurve3(
  [
    [-7, -16.5],
    [2, -14.4],
    [11, -12.2],
    [14.2, -8.8],
    [8, -6.4],
    [3.4, -4.1],
    [5.4, -2],
    [8.6, -2.2],
    [11, -1.5],
  ].map(([x, z]) => new THREE.Vector3(x, 0, z)),
  false,
  "centripetal",
);
const TRACE = ROUTE.getSpacedPoints(300);
/** A station's yard on the map, and how long its engine and compressor stand there. */
const [YARD, UNIT] = [0.92, 1.5];
/** Distance to the route. */
const nearest = (x: number, z: number) => {
  let best = 1e9;
  for (let i = 0; i < TRACE.length - 6; i += 6) {
    const [a, b] = [TRACE[i]!, TRACE[i + 6]!];
    const [dx, dz] = [b.x - a.x, b.z - a.z];
    const t = clamp(((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz), 0, 1);
    best = Math.min(best, (a.x + dx * t - x) ** 2 + (a.z + dz * t - z) ** 2);
  }
  return Math.sqrt(best);
};
/** Grades a flat yard for each station into the hills. */
function yards(east: East) {
  const { west, north, wide, deep, across, down } = EAST;
  for (const cell of STATIONS) {
    const { x, z } = TRACE[Math.round((cell / CELLS) * (TRACE.length - 1))]!;
    const [i, j] = [((x - west) / wide) * (across - 1), ((z - north) / deep) * (down - 1)];
    const [a, b] = [(across - 1) / wide, (down - 1) / deep];
    const flat = east.steps[Math.round(j) * across + Math.round(i)]!;
    const reach = YARD * 2.1;
    for (let q = Math.ceil(j - reach * b); q <= j + reach * b; q++)
      for (let p = Math.ceil(i - reach * a); p <= i + reach * a; p++) {
        if (p < 0 || q < 0 || p >= across || q >= down) continue;
        const off = clamp((Math.hypot((p - i) / a, (q - j) / b) - YARD * 1.12) / (reach - YARD * 1.12), 0, 1);
        const k = q * across + p;
        east.steps[k] = Math.round(mix(flat, east.steps[k]!, off * off * (3 - 2 * off)));
      }
  }
}
/** The height the line runs at: over the ground, bending no more than a pipe would. */
function graded(east: East): number[] {
  const ground = TRACE.map((p) => east.height(p.x, p.z));
  return ground.map((_, i) => {
    let [sum, n, most] = [0, 0, 0];
    for (let k = Math.max(0, i - 7); k <= Math.min(ground.length - 1, i + 7); k++) {
      const w = 8 - Math.abs(k - i);
      sum += ground[k]! * w;
      n += w;
      if (Math.abs(k - i) < 3) most = Math.max(most, ground[k]!);
    }
    return Math.max(sum / n, most - 0.06);
  });
}

const LAND_VERTEX = `attribute float way; varying float vWay; varying vec3 vP; varying vec2 vAt;
void main(){ vWay=way; vAt=uv; vec4 w=modelMatrix*vec4(position,1.); vP=w.xyz; gl_Position=projectionMatrix*viewMatrix*w; }`;
const LAND_FRAGMENT = `varying float vWay; varying vec3 vP; varying vec2 vAt; uniform vec3 ink; uniform vec3 eye; uniform sampler2D high; uniform vec3 grid;
float line(float v,float w){ float d=abs(fract(v-.5)-.5)/max(fwidth(v),1e-5); return 1.-smoothstep(w-.6,w+.6,d); }
void main(){
  float h=texture2D(high,vAt).r; vec2 e=grid.xy;
  float dx=texture2D(high,vAt+vec2(e.x,0.)).r-texture2D(high,vAt-vec2(e.x,0.)).r;
  float dz=texture2D(high,vAt+vec2(0.,e.y)).r-texture2D(high,vAt-vec2(0.,e.y)).r;
  vec3 n=normalize(vec3(-dx*grid.z,1.,-dz*grid.z)); float light=clamp(dot(n,normalize(vec3(-.74,.42,.38))),0.,1.);
  float far=distance(vP,eye);
  float land=smoothstep(.5,2.5,h);
  float k=h/50.; float fine=line(k,.5)*smoothstep(.85,.25,fwidth(k)); float bold=line(k*.2,.85)*smoothstep(.7,.3,fwidth(k*.2));
  vec3 c=mix(vec3(.010,.030,.036),vec3(.245,.505,.490),pow(light,1.7))*(.85+.0006*h);
  c+=(vec3(.16,.50,.48)*fine*.20+vec3(.24,.74,.68)*bold*.34)*land;
  c=mix(vec3(.010,.034,.046),c,land);
  float shore=1.-smoothstep(.4,1.5,abs(h-1.6)/max(fwidth(h),1e-4)); c+=vec3(.24,.74,.68)*shore*.55*step(h,14.);
  float edge=smoothstep(.09,.0,abs(vWay-.62)); c+=vec3(1.,.86,.28)*edge*.10*step(.5,fract((vP.x+vP.z)*2.2));
  c+=vec3(1.,.82,.25)*exp(-vWay*vWay*5.)*.085;
  float fade=smoothstep(33.,13.,far)*smoothstep(-26.,-14.,vP.z);
  gl_FragColor=vec4(mix(ink,c,fade),1.);
}`;

/** The survey's heights in metres, eased between its six-metre steps. */
function heights(east: East): THREE.DataTexture {
  const { across, down, rise } = EAST;
  const out = new Float32Array(across * down);
  for (let j = 0; j < down; j++)
    for (let i = 0; i < across; i++) {
      let sum = 0;
      for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) sum += east.steps[Math.min(down - 1, Math.max(0, j + b)) * across + Math.min(across - 1, Math.max(0, i + a))]! * (2 - Math.abs(a)) * (2 - Math.abs(b));
      out[j * across + i] = (sum / 16) * rise;
    }
  const t = new THREE.DataTexture(Uint16Array.from(out, (v) => THREE.DataUtils.toHalfFloat(v)), across, down, THREE.RedFormat, THREE.HalfFloatType);
  t.magFilter = t.minFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  return t;
}
function country(east: East) {
  const { west, north, wide, deep, across, down } = EAST;
  const geometry = new THREE.PlaneGeometry(wide, deep, 386, 280);
  geometry.rotateX(-Math.PI / 2);
  geometry.translate(west + wide / 2, 0, north + deep / 2);
  const [at, uv] = [geometry.getAttribute("position") as THREE.BufferAttribute, geometry.getAttribute("uv") as THREE.BufferAttribute];
  const way = new Float32Array(at.count);
  for (let i = 0; i < at.count; i++) {
    const [x, z] = [at.getX(i), at.getZ(i)];
    at.setY(i, east.height(x, z));
    // The heights' own grid has its posts on the edges.
    uv.setXY(i, (((x - west) / wide) * (across - 1) + 0.5) / across, (((z - north) / deep) * (down - 1) + 0.5) / down);
    way[i] = nearest(x, z);
  }
  geometry.setAttribute("way", new THREE.BufferAttribute(way, 1));
  return geometry;
}
/** The big rivers, lying on their valley floors. */
function rivers(east: East) {
  const at: number[] = [];
  for (const r of east.rivers)
    for (let i = 0; i + 3 < r.length; i += 2) for (const k of [i, i + 2]) at.push(r[k]!, east.height(r[k]!, r[k + 1]!) + 0.015, r[k + 1]!);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(at, 3));
  return g;
}
const RIVER_VERTEX = `varying vec3 vP; void main(){ vP=(modelMatrix*vec4(position,1.)).xyz; gl_Position=projectionMatrix*viewMatrix*vec4(vP,1.); gl_Position.z-=.0006*gl_Position.w; }`;
const RIVER_FRAGMENT = `varying vec3 vP; uniform vec3 eye; void main(){ float a=smoothstep(33.,13.,distance(vP,eye))*smoothstep(-26.,-14.,vP.z); gl_FragColor=vec4(.20,.55,.72,a*.75); }`;

/* ---------- Pipe ---------- */

const PIPE_VERTEX = `varying float vU; varying vec3 vN; varying vec3 vV;
void main(){ vU=uv.x; vec4 p=modelViewMatrix*vec4(position,1.); vN=normalize(normalMatrix*normal); vV=normalize(-p.xyz); gl_Position=projectionMatrix*p; }`;
const RAMP = `vec3 ramp(float t){ vec3 a=vec3(.32,.55,1.); vec3 b=vec3(.24,.85,.78); vec3 c=vec3(1.,.88,.29); return t<.5?mix(a,b,t*2.):mix(b,c,t*2.-1.); }`;
const PIPE_FRAGMENT = `varying float vU; varying vec3 vN; varying vec3 vV; uniform sampler2D pressure; uniform float phase; ${RAMP}
void main(){ float p=texture2D(pressure,vec2(vU,.5)).r; vec3 c=ramp(p); float f=max(dot(vN,vV),0.);
  float s=fract(vU*46.-phase); float pulse=smoothstep(.0,.10,s)*smoothstep(.55,.12,s);
  vec3 lit=c*(.34+.62*f)+vec3(1.)*pow(f,18.)*.35+c*pulse*.75; gl_FragColor=vec4(lit,1.); }`;
const GLOW_FRAGMENT = `varying float vU; varying vec3 vN; varying vec3 vV; uniform sampler2D pressure; ${RAMP}
void main(){ float p=texture2D(pressure,vec2(vU,.5)).r; float f=max(dot(vN,vV),0.); gl_FragColor=vec4(ramp(p),pow(f,3.2)*.30); }`;

// The type marks Curve's constructor protected, though it is meant to be extended.
const Curve = THREE.Curve as unknown as new () => THREE.Curve<THREE.Vector3>;
class Track extends Curve {
  constructor(private readonly grade: number[]) {
    super();
  }
  override getPoint(t: number, target = new THREE.Vector3()) {
    const x = clamp(t, 0, 1) * (TRACE.length - 1);
    const i = Math.min(TRACE.length - 2, Math.floor(x));
    const f = x - i;
    return target.set(mix(TRACE[i]!.x, TRACE[i + 1]!.x, f), mix(this.grade[i]!, this.grade[i + 1]!, f) + 0.2, mix(TRACE[i]!.z, TRACE[i + 1]!.z, f));
  }
}

/* The company's own compressor station in little, in its true colours by the light of the map. */
const SMALL_VERTEX = `varying vec3 vN; varying vec3 vC;
void main(){ vN=normalize(mat3(modelMatrix)*normal); vC=color*color; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }`;
const SMALL_FRAGMENT = `varying vec3 vN; varying vec3 vC; uniform vec3 tint;
void main(){ vec3 n=normalize(vN); float sun=max(dot(n,normalize(vec3(-.74,.62,.38))),0.); float sky=.5+.5*n.y;
  vec3 lit=(vC*.88+.05)*(sky*vec3(.62,.80,.82)+sun*vec3(1.7,1.5,1.2)); gl_FragColor=vec4(sqrt(lit)*.94+tint*(.10+.25*sun),1.); }`;

/** Every colour in this scene is a display value, passed straight through. */
const display = (hex: number) => new THREE.Color().setHex(hex, THREE.LinearSRGBColorSpace);

interface Scene {
  draw(line: Line, dt: number): void;
  /** Says whether the canvas changed size, and so was emptied. */
  resize(): boolean;
  /** Settles once the graphics driver has compiled every shader, which it does without holding up the page. */
  ready(): Promise<unknown>;
  point(cell: number): { x: number; y: number };
  aim(x: number, y: number): void;
}

function build(host: HTMLElement, east: East, small: THREE.BufferGeometry): Scene {
  const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
  renderer.outputColorSpace = THREE.LinearSRGBColorSpace;
  renderer.setClearColor(display(0x050f11));
  host.append(renderer.domElement);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(36, 1, 0.1, 90);
  yards(east);
  const eye = new THREE.Vector3();
  const land = new THREE.Mesh(
    country(east),
    new THREE.ShaderMaterial({
      vertexShader: LAND_VERTEX,
      fragmentShader: LAND_FRAGMENT,
      uniforms: {
        ink: { value: new THREE.Vector3(5 / 255, 15 / 255, 17 / 255) },
        eye: { value: eye },
        high: { value: heights(east) },
        // A step of the grid as a share of the picture, and the slope a metre's difference across two steps makes.
        grid: { value: new THREE.Vector3(1 / EAST.across, 1 / EAST.down, ((EAST.tall / EAST.unit) * (EAST.across - 1)) / (2 * EAST.wide)) },
      },
    }),
  );
  const water = new THREE.LineSegments(rivers(east), new THREE.ShaderMaterial({ vertexShader: RIVER_VERTEX, fragmentShader: RIVER_FRAGMENT, uniforms: { eye: { value: eye } }, transparent: true, depthWrite: false }));
  const levels = new Uint8Array(CELLS * 4);
  const pressure = new THREE.DataTexture(levels, CELLS, 1);
  pressure.magFilter = pressure.minFilter = THREE.LinearFilter;
  const uniforms = { pressure: { value: pressure }, phase: { value: 0 } };
  const track = new Track(graded(east));
  const pipe = new THREE.Mesh(new THREE.TubeGeometry(track, 520, 0.115, 14), new THREE.ShaderMaterial({ vertexShader: PIPE_VERTEX, fragmentShader: PIPE_FRAGMENT, uniforms }));
  const glow = new THREE.Mesh(
    new THREE.TubeGeometry(track, 260, 0.46, 14),
    new THREE.ShaderMaterial({ vertexShader: PIPE_VERTEX, fragmentShader: GLOW_FRAGMENT, uniforms, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }),
  );
  scene.add(land, water, pipe, glow);

  const at = (cell: number) => track.getPoint(cell / CELLS);
  const up = new THREE.MeshBasicMaterial({ color: display(0xffe04a) });
  const down = new THREE.MeshBasicMaterial({ color: display(0xff6b6b) });
  const dark = new THREE.Color(0);
  small.computeBoundingBox();
  const middle = small.boundingBox!.getCenter(new THREE.Vector3());
  const little = UNIT / (small.boundingBox!.max.x - small.boundingBox!.min.x);
  const stations = STATIONS.map((cell) => {
    const group = new THREE.Group();
    const tint = { value: new THREE.Color(0) };
    const yard = new THREE.Mesh(small, new THREE.ShaderMaterial({ vertexShader: SMALL_VERTEX, fragmentShader: SMALL_FRAGMENT, uniforms: { tint }, vertexColors: true }));
    yard.scale.setScalar(little);
    yard.position.set(-middle.x, -small.boundingBox!.min.y, -middle.z).multiplyScalar(little);
    const turned = new THREE.Group();
    turned.rotation.y = 0.5;
    turned.add(yard);
    const floor = new THREE.Mesh(new THREE.CylinderGeometry(YARD, YARD + 0.05, 0.3, 64), new THREE.MeshBasicMaterial({ color: display(0x0d1f22) }));
    floor.position.y = -0.155;
    const pad = new THREE.Mesh(new THREE.RingGeometry(YARD, YARD + 0.05, 96), up);
    pad.rotation.x = -Math.PI / 2;
    pad.position.y = 0.004;
    group.add(turned, floor, pad);
    group.position.copy(at(cell)).y += 0.1;
    scene.add(group);
    return { tint, pad };
  });
  // The delivery point: two rings and a riser at the end of the line.
  const ring = new THREE.MeshBasicMaterial({ color: display(0xeaf3f1), side: THREE.DoubleSide });
  for (const r of [0.34, 0.62]) {
    const mesh = new THREE.Mesh(new THREE.RingGeometry(r, r + 0.05, 48), ring);
    mesh.rotation.x = -Math.PI / 2;
    mesh.position.copy(track.getPoint(1)).y += 0.02;
    scene.add(mesh);
  }

  const aim = { x: 0, y: 0 };
  const look = { x: 0, y: 0 };
  let [w, h] = [1, 1];
  let sized = "";
  const place = () => {
    const narrow = w < 700;
    const t = new THREE.Vector3(narrow ? 7.6 : 4, 0.9, narrow ? -6.4 : -3.6);
    // A squarer window gets a wider lens, so the delivery end stays in the frame.
    const squeeze = narrow ? 1 : Math.max(1, 1.4 / camera.aspect);
    camera.fov = narrow ? 40 : (360 / Math.PI) * Math.atan(Math.tan(Math.PI / 10) * squeeze);
    eye.set((narrow ? 7.4 : 5) + look.x * 0.9, (narrow ? 17.6 : 12.1) - look.y * 0.5, narrow ? 15.5 : 14.4);
    camera.position.copy(eye);
    camera.lookAt(t);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  };
  const v = new THREE.Vector3();
  return {
    aim(x, y) {
      aim.x = x;
      aim.y = y;
    },
    resize() {
      [w, h] = [host.clientWidth, host.clientHeight];
      const ratio = Math.min(devicePixelRatio, w < 700 ? 2 : 1.6);
      // Setting a canvas's size empties it, even to the size it has: only when something changed.
      if (`${w} ${h} ${ratio}` === sized) return false;
      sized = `${w} ${h} ${ratio}`;
      renderer.setPixelRatio(ratio);
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      place();
      return true;
    },
    ready: () => renderer.compileAsync(scene, camera),
    point(cell) {
      v.copy(track.getPoint(cell === CELLS - 1 ? 1 : cell / CELLS)).project(camera);
      return { x: ((v.x + 1) / 2) * w, y: ((1 - v.y) / 2) * h };
    },
    draw(line, dt) {
      look.x = mix(look.x, aim.x, 0.05);
      look.y = mix(look.y, aim.y, 0.05);
      place();
      for (let i = 0; i < CELLS; i++) levels[i * 4] = clamp(((line.psig(i) - 470) / 520) * 255, 0, 255);
      pressure.needsUpdate = true;
      uniforms.phase.value = (uniforms.phase.value + (dt * line.delivered) / 1100) % 1;
      stations.forEach(({ tint, pad }, i) => {
        const off = line.tripped.has(i);
        tint.value.copy(off ? down.color : dark);
        pad.material = off ? down : up;
      });
      renderer.render(scene, camera);
    },
  };
}

/* ---------- Console ---------- */

interface Shown extends Pin {
  el: HTMLElement;
  value: HTMLElement;
  flag: HTMLElement;
}

export function hero(root: HTMLElement) {
  const host = slot(root, "scene");
  const line = new Line();
  let scene: Scene | undefined;
  const [pressure, pack, known, time] = [read(root, "pressure"), read(root, "pack"), read(root, "known"), slot(root, "time")];
  let pins: Shown[] = [];
  /** Replaces the pins with the ones this reader would look at. */
  const pinUp = () => {
    for (const pin of pins) pin.el.remove();
    pins = (scene ? DESKS[role.value]! : []).map((pin) => {
      const el = document.createElement("div");
      el.className = "pin";
      el.dataset.cell = String(pin.cell);
      el.innerHTML = `<i></i><div><small>${pin.label}</small><b></b><span class="flag"></span></div>`;
      host.append(el);
      return { ...pin, el, value: el.querySelector("b")!, flag: el.querySelector<HTMLElement>(".flag")! };
    });
  };
  const role = seg(root, "role", () => {
    pinUp();
    pinned();
    show();
  });
  let hours = -1; // since the last change; negative before the first
  let blind = 0; // hours without the delivery meter
  let before = line.psig(CELLS - 1);
  let slope = 0;

  const show = () => {
    const p = line.psig(CELLS - 1);
    const off = Math.min(60, 6 + 7 * Math.sqrt(blind));
    const settled = Math.abs(slope) < 0.6;
    const shortfall = line.demand - line.delivered;
    pressure(
      `${offline.on ? "≈ " : ""}${fmt(p)} <small>psig</small>`,
      shortfall > 5 ? `Deliveries cut back by ${fmt(shortfall)} MMcf a day` : settled ? "Holding steady" : `${slope < 0 ? "Falling" : "Rising"} ${fmt(Math.abs(slope))} psi an hour`,
      shortfall > 5 ? "bad" : p < 500 ? "warn" : "",
    );
    pack(`${fmt(line.pack)} <small>MMcf</small>`, `About ${fmt((line.pack / Math.max(1, line.delivered)) * 24)} hours of deliveries`);
    if (offline.on) known('<span class="flag assumed">Estimated, unchecked</span>', `Worked out from station 4. Could be off by ${fmt(off)} psi${off < 60 ? ", and growing" : ""}`);
    else known('<span class="flag modelled">Simulated</span>', "Read at the simulated line’s delivery meter");
    time.textContent = hours < 0 ? "Steady" : reduced ? "After it settles" : settled && hours > 2 ? `Steady again after ${fmt(hours)} hours` : `${fmt(hours)} ${Math.round(hours) === 1 ? "hour" : "hours"} after the change`;
    for (const pin of pins) {
      const [value, kind, tag] = pin.read({ line, trip: trip.on, offline: offline.on });
      pin.value.textContent = value;
      pin.el.dataset.kind = kind;
      pin.flag.className = `flag ${kind}`;
      pin.flag.textContent = tag;
    }
  };
  const pinned = () => {
    if (!scene) return;
    for (const pin of pins) {
      const { x, y } = scene.point(pin.cell);
      pin.el.toggleAttribute("data-left", x > host.clientWidth - (host.clientWidth < 700 ? 150 : 270));
      pin.el.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
    }
  };
  const still = coalesce(() => {
    scene?.draw(line, 0);
    pinned();
    show();
  });
  const changed = () => {
    if (trip.on) line.tripped.add(2);
    else line.tripped.delete(2);
    line.demand = demand.value;
    hours = 0;
    if (!offline.on) blind = 0;
    if (reduced) {
      line.settle();
      slope = 0;
      if (offline.on) blind = 60;
      still();
    }
  };
  const demand = range(root, "demand", (v) => `${fmt(v)} MMcf a day`, changed);
  const trip = toggle(root, "trip", changed);
  const offline = toggle(root, "offline", () => {
    if (hours < 0) hours = 0;
    if (!offline.on) blind = 0;
    if (reduced) {
      blind = offline.on ? 60 : 0;
      still();
    }
  });

  let since = 0;
  const RATE = 0.85; // hours of line time per second on the page
  loop(root, (dt) => {
    line.advance(dt * RATE);
    if (hours >= 0) hours += dt * RATE;
    if (offline.on) blind += dt * RATE;
    scene?.draw(line, dt);
    pinned();
    since += dt;
    if (since < 0.2) return;
    const now = line.psig(CELLS - 1);
    slope = mix(slope, (now - before) / (since * RATE), 0.5);
    before = now;
    since = 0;
    show();
  });
  void Promise.all([East.fetch(), fetchAfar("/media/models/mini.bin.gz")])
    .then(async ([east, afar]) => {
      const made = build(host, east, afar.mesh("station").geometry);
      made.resize();
      // Compiled on the first draw instead, the shaders would hold the page still for as long as the driver takes,
      // a few hundred milliseconds on a phone. The poster covers the canvas until the scene goes live.
      await made.ready();
      scene = made;
      // The browser paints straight after this callback, before the next frame: an emptied canvas is drawn again
      // here, or it shows dark for a frame.
      new ResizeObserver(() => {
        if (!made.resize()) return;
        made.draw(line, 0);
        pinned();
      }).observe(host);
      if (!reduced && matchMedia("(hover: hover)").matches)
        root.addEventListener("pointermove", (e) => made.aim((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1), { passive: true });
      pinUp();
      still();
      requestAnimationFrame(() => requestAnimationFrame(() => (root.dataset.live = "")));
    })
    // Without WebGL or the country the still picture stays, and the console works.
    .catch((error) => console.warn("The opening scene stays a picture", error));
  still();
}

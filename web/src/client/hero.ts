/** The opening scene: a gas line across contour-mapped country, coloured by its own pressure. */
import * as THREE from "three";
import { DESKS, type Pin } from "./desks";
import { clamp, coalesce, fmt, loop, mix, range, read, reduced, seg, slot, toggle } from "./lib";
import { CELLS, Line, STATIONS } from "./line";

/* ---------- Country ---------- */

const hashed = (x: number, z: number) => {
  const s = Math.sin(x * 127.1 + z * 311.7) * 43758.5453;
  return s - Math.floor(s);
};
const noise = (x: number, z: number) => {
  const [i, j] = [Math.floor(x), Math.floor(z)];
  const [u, v] = [x - i, z - j].map((t) => t * t * t * (t * (t * 6 - 15) + 10)) as [number, number];
  return mix(mix(hashed(i, j), hashed(i + 1, j), u), mix(hashed(i, j + 1), hashed(i + 1, j + 1), u), v);
};
const rough = (x: number, z: number) => {
  let [h, a, f] = [0, 1, 0.11];
  for (let o = 0; o < 4; o++) {
    h += a * (noise(x * f + o * 19.3, z * f - o * 7.1) - 0.5);
    a *= 0.44;
    f *= 2.03;
  }
  // Hills rise toward the horizon and stay low where the line comes near.
  return h * (3.1 + clamp((-z - 2) / 9, 0, 1) * 3.6);
};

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
/** Distance to the route, and how far along it the closest point is. */
const nearest = (x: number, z: number) => {
  let best = 1e9;
  let at = 0;
  for (let i = 0; i < TRACE.length - 6; i += 6) {
    const [a, b] = [TRACE[i]!, TRACE[i + 6]!];
    const [dx, dz] = [b.x - a.x, b.z - a.z];
    const t = clamp(((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz), 0, 1);
    const d = (a.x + dx * t - x) ** 2 + (a.z + dz * t - z) ** 2;
    if (d < best) {
      best = d;
      at = i + 6 * t;
    }
  }
  return [Math.sqrt(best), at] as const;
};
/** The grade along the right of way, smoothed so the pipe never kinks. */
const GRADE = TRACE.map((_, i) => {
  let [sum, n] = [0, 0];
  for (let k = Math.max(0, i - 22); k <= Math.min(TRACE.length - 1, i + 22); k++) {
    sum += rough(TRACE[k]!.x, TRACE[k]!.z);
    n++;
  }
  return sum / n;
});
const ground = (x: number, z: number) => {
  const [d, at] = nearest(x, z);
  const t = clamp((d - 0.35) / 2.6, 0, 1);
  const i = Math.min(GRADE.length - 2, Math.floor(at));
  const bench = mix(GRADE[i]!, GRADE[i + 1]!, at - i);
  return [mix(bench, rough(x, z), t * t * (3 - 2 * t)), d] as const;
};

const LAND_VERTEX = `attribute float way; varying float vH; varying float vWay; varying vec3 vN; varying vec3 vP;
void main(){ vH=position.y; vWay=way; vN=normal; vec4 w=modelMatrix*vec4(position,1.); vP=w.xyz; gl_Position=projectionMatrix*viewMatrix*w; }`;
const LAND_FRAGMENT = `varying float vH; varying float vWay; varying vec3 vN; varying vec3 vP; uniform vec3 ink; uniform vec3 eye;
float line(float v,float w){ float d=abs(fract(v-.5)-.5)/max(fwidth(v),1e-5); return 1.-smoothstep(w-.6,w+.6,d); }
void main(){
  vec3 n=normalize(vN); float light=clamp(dot(n,normalize(vec3(-.5,.75,-.35))),0.,1.);
  float far=distance(vP,eye); float k=vH*4.4;
  float fine=line(k,.55)*smoothstep(1.1,.35,fwidth(k)); float bold=line(k*.2,.95);
  vec3 c=mix(vec3(.018,.052,.060),vec3(.050,.125,.135),light*light);
  c+=vec3(.16,.50,.48)*fine*.42+vec3(.24,.74,.68)*bold*.62;
  float edge=smoothstep(.09,.0,abs(vWay-.62)); c+=vec3(1.,.86,.28)*edge*.10*step(.5,fract((vP.x+vP.z)*2.2));
  c+=vec3(1.,.82,.25)*exp(-vWay*vWay*5.)*.085;
  float fade=smoothstep(33.,13.,far)*smoothstep(-24.,-13.,vP.z);
  gl_FragColor=vec4(mix(ink,c,fade),1.);
}`;

function country() {
  const geometry = new THREE.PlaneGeometry(58, 42, 300, 220);
  geometry.rotateX(-Math.PI / 2);
  geometry.translate(3, 0, -7);
  const at = geometry.getAttribute("position") as THREE.BufferAttribute;
  const way = new Float32Array(at.count);
  for (let i = 0; i < at.count; i++) {
    const [h, d] = ground(at.getX(i), at.getZ(i));
    at.setY(i, h);
    way[i] = d;
  }
  geometry.setAttribute("way", new THREE.BufferAttribute(way, 1));
  geometry.computeVertexNormals();
  return geometry;
}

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
  override getPoint(t: number, target = new THREE.Vector3()) {
    const x = clamp(t, 0, 1) * (TRACE.length - 1);
    const i = Math.min(TRACE.length - 2, Math.floor(x));
    const f = x - i;
    return target.set(mix(TRACE[i]!.x, TRACE[i + 1]!.x, f), mix(GRADE[i]!, GRADE[i + 1]!, f) + 0.2, mix(TRACE[i]!.z, TRACE[i + 1]!.z, f));
  }
}

interface Scene {
  draw(line: Line, dt: number): void;
  resize(): void;
  point(cell: number): { x: number; y: number };
  aim(x: number, y: number): void;
}

function build(host: HTMLElement): Scene {
  THREE.ColorManagement.enabled = false; // every colour here is a display value, passed straight through
  const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
  renderer.outputColorSpace = THREE.LinearSRGBColorSpace;
  renderer.setClearColor(0x050f11);
  host.append(renderer.domElement);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(36, 1, 0.1, 90);
  const eye = new THREE.Vector3();
  const land = new THREE.Mesh(
    country(),
    new THREE.ShaderMaterial({ vertexShader: LAND_VERTEX, fragmentShader: LAND_FRAGMENT, uniforms: { ink: { value: new THREE.Vector3(5 / 255, 15 / 255, 17 / 255) }, eye: { value: eye } } }),
  );
  const levels = new Uint8Array(CELLS * 4);
  const pressure = new THREE.DataTexture(levels, CELLS, 1);
  pressure.magFilter = pressure.minFilter = THREE.LinearFilter;
  const uniforms = { pressure: { value: pressure }, phase: { value: 0 } };
  const track = new Track();
  const pipe = new THREE.Mesh(new THREE.TubeGeometry(track, 520, 0.115, 14), new THREE.ShaderMaterial({ vertexShader: PIPE_VERTEX, fragmentShader: PIPE_FRAGMENT, uniforms }));
  const glow = new THREE.Mesh(
    new THREE.TubeGeometry(track, 260, 0.46, 14),
    new THREE.ShaderMaterial({ vertexShader: PIPE_VERTEX, fragmentShader: GLOW_FRAGMENT, uniforms, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }),
  );
  scene.add(land, pipe, glow);

  const at = (cell: number) => track.getPoint(cell / CELLS);
  const up = new THREE.MeshBasicMaterial({ color: 0xffe04a });
  const down = new THREE.MeshBasicMaterial({ color: 0xff6b6b });
  const dark = new THREE.MeshBasicMaterial({ color: 0x12282c });
  const stations = STATIONS.map((cell) => {
    const group = new THREE.Group();
    const box = new THREE.Mesh(new THREE.CylinderGeometry(0.36, 0.42, 0.34, 6), dark);
    const wire = new THREE.LineSegments(new THREE.EdgesGeometry(box.geometry), new THREE.LineBasicMaterial({ color: 0xffe04a }));
    const pad = new THREE.Mesh(new THREE.RingGeometry(0.58, 0.63, 48), up);
    pad.rotation.x = -Math.PI / 2;
    pad.position.y = -0.1;
    group.add(box, wire, pad);
    group.position.copy(at(cell));
    scene.add(group);
    return { wire, pad };
  });
  // The delivery point: two rings and a riser at the end of the line.
  const ring = new THREE.MeshBasicMaterial({ color: 0xeaf3f1, side: THREE.DoubleSide });
  for (const r of [0.34, 0.62]) {
    const mesh = new THREE.Mesh(new THREE.RingGeometry(r, r + 0.05, 48), ring);
    mesh.rotation.x = -Math.PI / 2;
    mesh.position.copy(track.getPoint(1)).y += 0.02;
    scene.add(mesh);
  }

  const aim = { x: 0, y: 0 };
  const look = { x: 0, y: 0 };
  let [w, h] = [1, 1];
  const place = () => {
    const narrow = w < 700;
    const t = new THREE.Vector3(narrow ? 7.6 : 4, 0, narrow ? -6.4 : -3.6);
    // A squarer window gets a wider lens, so the delivery end stays in the frame.
    const squeeze = narrow ? 1 : Math.max(1, 1.4 / camera.aspect);
    camera.fov = narrow ? 40 : (360 / Math.PI) * Math.atan(Math.tan(Math.PI / 10) * squeeze);
    eye.set((narrow ? 7.4 : 5) + look.x * 0.9, (narrow ? 17 : 11.2) - look.y * 0.5, narrow ? 15.5 : 14.4);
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
      renderer.setPixelRatio(Math.min(devicePixelRatio, w < 700 ? 2 : 1.6));
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      place();
    },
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
      stations.forEach(({ wire, pad }, i) => {
        const off = line.tripped.has(i);
        (wire.material as THREE.LineBasicMaterial).color.set(off ? 0xff6b6b : 0xffe04a);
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
  try {
    scene = build(host);
  } catch {
    // No WebGL: the still picture stays, and the console works.
  }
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
    if (offline.on) known('<span class="flag modelled">Modeled, unchecked</span>', `Worked out from station 4. Could be off by ${fmt(off)} psi${off < 60 ? ", and growing" : ""}`);
    else known('<span class="flag measured">Measured</span>', "Read from the delivery meter");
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
  if (scene) {
    new ResizeObserver(() => {
      scene.resize();
      still();
    }).observe(host);
    scene.resize();
    if (!reduced && matchMedia("(hover: hover)").matches)
      root.addEventListener("pointermove", (e) => scene.aim((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1), { passive: true });
  }
  pinUp();
  still();
  requestAnimationFrame(() => requestAnimationFrame(() => scene && (root.dataset.live = "")));
}

/**
 * The compressor unit, moving. The solver (web/machines) works out the gas in every cylinder and the shaft it turns;
 * this puts each part where the solver's mechanism says it is. Nothing here has a motion of its own.
 */
import * as THREE from "three";
import { CAM, COUNT, LIFTER, LOBES, PITCH, PIVOT, ROCKER, SPRING, VALVE } from "../models/engine-plan";
import { ENDS, OUT, POCKET, SEAT, SIDES, THROWS, TILT } from "../models/compressor-plan";
import type { Machine } from "./machines";
import { used } from "./material";
import type { Model } from "./model";

const X = new THREE.Vector3(1, 0, 0);
const UP = new THREE.Vector3(0, 1, 0);

/** Copies of one piece, each put in its own place every frame. */
class Copies {
  readonly mesh: THREE.InstancedMesh;
  private readonly m = new THREE.Matrix4();
  private readonly one = new THREE.Vector3(1, 1, 1);
  constructor(model: Model, name: string, count: number) {
    this.mesh = model.copies(name, count);
    // The parts move inside a machine that is always in view as a whole.
    this.mesh.frustumCulled = false;
  }
  put(i: number, at: THREE.Vector3, turn: THREE.Quaternion, size = this.one) {
    this.mesh.setMatrixAt(i, this.m.compose(at, turn, size));
  }
  done() {
    this.mesh.instanceMatrix.needsUpdate = true;
  }
}

/** The flame in one cylinder: a volume that fills from the prechamber outwards as the charge burns. */
function flame(): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    side: THREE.DoubleSide,
    uniforms: { glow: { value: 0 }, spread: { value: 0 } },
    vertexShader: `varying vec3 vAt; varying vec3 vEye; void main(){ vAt=position; vec4 p=modelViewMatrix*vec4(position,1.); vEye=-p.xyz; gl_Position=projectionMatrix*p; }`,
    fragmentShader: `uniform float glow; uniform float spread; varying vec3 vAt; varying vec3 vEye;
void main(){
  float r=length(vAt.xz)/0.15; float front=smoothstep(spread+.12,spread-.12,r);
  float jets=.75+.25*cos(6.*atan(vAt.z,vAt.x));
  vec3 lean=mix(vec3(.20,.42,1.),vec3(1.,.62,.30),smoothstep(.25,1.,glow)*(1.-.6*r));
  gl_FragColor=vec4(lean*front*jets*glow*1.6,1.);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`,
  });
}

export class Unit {
  readonly group = new THREE.Group();
  private readonly still = new THREE.Quaternion();
  private readonly q = new THREE.Quaternion();
  private readonly p = new THREE.Vector3();
  private readonly crank: THREE.Mesh;
  private readonly cam: THREE.Mesh;
  private readonly cluster: THREE.Mesh;
  private readonly idler: THREE.Mesh;
  private readonly shaft: THREE.Mesh;
  private readonly coupling: THREE.Mesh;
  private readonly pockets: THREE.Mesh[];
  private readonly rods: Copies;
  private readonly pistons: Copies;
  private readonly valves: Copies;
  private readonly springs: Copies;
  private readonly bridges: Copies;
  private readonly rockers: Copies;
  private readonly lifters: Copies;
  private readonly pushrods: Copies;
  private readonly links: Copies;
  private readonly sliders: Copies;
  private readonly plates: Copies;
  private readonly squash: THREE.InstancedBufferAttribute;
  private readonly flames: { mesh: THREE.Mesh; material: THREE.ShaderMaterial; light: THREE.PointLight | undefined }[] = [];
  private readonly at: Record<string, number>;

  constructor(
    engine: Model,
    compressor: Model,
    private readonly machine: Machine,
  ) {
    const { group } = this;
    const add = (model: Model, name: string, y = 0, z = 0) => {
      const mesh = model.mesh(name);
      mesh.position.set(0, y, z);
      group.add(mesh);
      return mesh;
    };
    for (const name of ["block", "doors", "heads", "pipes", "turbo", "gearcase"]) add(engine, name);
    this.crank = add(engine, "crank");
    this.cam = add(engine, "cam", CAM[0], CAM[1]);
    this.cluster = add(engine, "cluster", engine.marks.cluster!.y, engine.marks.cluster!.z);
    this.idler = add(engine, "idler", engine.marks.idler!.y, engine.marks.idler!.z);
    add(compressor, "frame");
    add(compressor, "first");
    const whole = new Copies(compressor, "throw", 3);
    [1, 2, 3].forEach((t, i) => whole.put(i, this.p.set(THROWS[t]!, 0, 0), this.facing(SIDES[t]!)));
    whole.done();
    group.add(whole.mesh);
    this.shaft = add(compressor, "shaft");
    this.coupling = add(compressor, "coupling");
    this.pockets = THROWS.map((x, i) => {
      const mesh = add(compressor, "pocket");
      mesh.position.x = x;
      mesh.quaternion.copy(this.facing(SIDES[i]!));
      return mesh;
    });
    const many = (model: Model, name: string, count: number) => {
      const c = new Copies(model, name, count);
      group.add(c.mesh);
      return c;
    };
    this.rods = many(engine, "rod", COUNT);
    this.pistons = many(engine, "piston", COUNT);
    this.valves = many(engine, "valve", COUNT * 4);
    this.springs = many(engine, "spring", COUNT * 4);
    this.bridges = many(engine, "bridge", COUNT * 2);
    this.rockers = many(engine, "rocker", COUNT * 2);
    this.lifters = many(engine, "lifter", COUNT * 2);
    this.pushrods = many(engine, "pushrod", COUNT * 2);
    this.links = many(compressor, "link", THROWS.length);
    this.sliders = many(compressor, "slider", THROWS.length);
    this.plates = many(compressor, "plate", 4);
    this.squash = new THREE.InstancedBufferAttribute(new Float32Array(COUNT * 4), 1);
    this.springs.mesh.geometry.setAttribute("squash", this.squash);
    this.springs.mesh.material = (this.springs.mesh.material as THREE.Material[]).map((m) => {
      const own: THREE.MeshStandardMaterial & { defines?: Record<string, unknown> } = (m as THREE.MeshStandardMaterial).clone();
      own.defines = { ...own.defines, SQUASH: "" };
      return used(own, { uneven: 0.4 });
    });
    for (let i = 0; i < 4; i++) {
      const material = flame();
      const mesh = new THREE.Mesh(new THREE.CylinderGeometry(0.147, 0.147, 1, 48, 1, false), material);
      mesh.position.set(i * PITCH, 0, 0);
      mesh.renderOrder = 5;
      group.add(mesh);
      this.flames.push({ mesh, material, light: undefined });
    }
    const names = ["engine", "shaft", "cluster", "idler", "cam"];
    for (let i = 1; i <= COUNT; i++) names.push(...["pin", "across", "along", "glow", "exhaust", "inlet", "angle"].map((n) => `e${i}.${n}`));
    THROWS.forEach((_, i) => names.push(...["pin", "across", "along"].map((n) => `c${i + 1}.${n}`)));
    names.push("c1.head.suction", "c1.head.discharge", "c1.crank.suction", "c1.crank.discharge");
    this.at = Object.fromEntries(names.map((n) => [n, machine.index(n)]));
    this.clearance(0);
    this.pose();
  }

  private facing(side: number) {
    return new THREE.Quaternion().setFromAxisAngle(UP, side < 0 ? Math.PI : 0);
  }
  /** Backs every pocket's piston out to add this share of the swept volume as clearance. */
  clearance(share: number) {
    this.machine.set("clearance", share);
    this.pockets.forEach((p, i) => (p.position.z = SIDES[i]! * (OUT.far + 0.0008 + share * POCKET)));
  }

  /** Puts every part where the machine now stands. */
  pose() {
    const { machine, at, p, q, still } = this;
    const v = (name: string) => machine.value(at[name]!);
    this.crank.rotation.x = v("engine") % (Math.PI * 4);
    this.cluster.rotation.x = v("cluster") % (Math.PI * 2);
    this.idler.rotation.x = v("idler") % (Math.PI * 2);
    this.cam.rotation.x = v("cam") % (Math.PI * 2);
    this.shaft.rotation.x = v("shaft") % (Math.PI * 2);
    this.coupling.rotation.x = v("engine") % (Math.PI * 2);
    for (let i = 0; i < COUNT; i++) {
      const x = i * PITCH;
      const [pin, across, along] = [v(`e${i + 1}.pin`), v(`e${i + 1}.across`), v(`e${i + 1}.along`)];
      this.rods.put(i, p.set(x, along, across), q.setFromAxisAngle(X, Math.atan2(-across, pin - along)));
      this.pistons.put(i, p.set(x, pin, 0), still);
      (["exhaust", "inlet"] as const).forEach((which, k) => {
        const lift = v(`e${i + 1}.${which}`);
        const vx = x + (k ? VALVE : -VALVE);
        [-VALVE, VALVE].forEach((vz, j) => {
          const n = i * 4 + k * 2 + j;
          // Ahead of the section the near valves went with the metal they stood in.
          const gone = i < 4 && j === 1;
          this.valves.put(n, p.set(vx, gone ? -50 : SPRING.face - lift, vz), still);
          this.springs.put(n, p.set(vx, gone ? -50 : SPRING.seat, vz), still);
          this.squash.array[n] = lift;
        });
        this.bridges.put(i * 2 + k, p.set(vx, SPRING.face + SPRING.stem - lift, 0), still);
        const lean = Math.asin(lift / ROCKER[0]);
        const rx = x + LOBES[which];
        this.rockers.put(i * 2 + k, p.set(rx, PIVOT[0], PIVOT[1]), q.setFromAxisAngle(X, lean));
        const foot = CAM[0] + LIFTER.base + LIFTER.roller + (lift * ROCKER[1]) / ROCKER[0];
        this.lifters.put(i * 2 + k, p.set(rx, foot, CAM[1]), still);
        // The pushrod stands between the lifter's cup and the ball under the rocker's adjusting screw.
        const [by, bz] = [PIVOT[0] - 0.028 * Math.cos(lean) + ROCKER[1] * Math.sin(lean), PIVOT[1] - ROCKER[1] * Math.cos(lean) - 0.028 * Math.sin(lean)];
        const [dy, dz] = [by - (foot + 0.152), bz - CAM[1]];
        this.pushrods.put(i * 2 + k, p.set(rx, foot + 0.152, CAM[1]), q.setFromAxisAngle(X, Math.atan2(dz, dy)), new THREE.Vector3(1, Math.hypot(dy, dz), 1));
      });
      const fire = this.flames[i];
      if (fire) {
        const glow = v(`e${i + 1}.glow`);
        const crown = pin + 0.17;
        const roof = 0.971;
        fire.mesh.visible = glow > 0.004;
        fire.mesh.scale.y = Math.max(0.004, roof - crown);
        fire.mesh.position.y = (roof + crown) / 2;
        fire.material.uniforms.glow!.value = glow;
        const since = v(`e${i + 1}.angle`);
        const burning = since > Math.PI * 3 ? since - Math.PI * 4 : since;
        fire.material.uniforms.spread!.value = Math.min(1.2, Math.max(0, (burning + 0.21) / 0.42));
      }
    }
    THROWS.forEach((x, i) => {
      const side = SIDES[i]!;
      const [pin, across, along] = [v(`c${i + 1}.pin`), v(`c${i + 1}.across`), v(`c${i + 1}.along`)];
      const [y, z] = [-across * side, along * side];
      this.links.put(i, p.set(x, y, z), q.setFromAxisAngle(X, Math.atan2(side * pin - z, -y)));
      this.sliders.put(i, p.set(x, 0, side * pin), this.facing(side));
    });
    const tilt = (TILT * Math.PI) / 180;
    (["crank", "head"] as const).forEach((end, i) => {
      // Suction plates open towards the bore, discharge plates away from it.
      const inwards = SEAT.suction - v(`c1.${end}.suction`);
      this.plates.put(i, p.set(THROWS[0] - Math.sin(tilt) * inwards, Math.cos(tilt) * inwards, ENDS[i]!), q.setFromEuler(new THREE.Euler(0, 0, tilt)).multiply(new THREE.Quaternion().setFromAxisAngle(X, Math.PI)));
      const outwards = SEAT.discharge + 0.0155 + v(`c1.${end}.discharge`);
      this.plates.put(i + 2, p.set(THROWS[0] - Math.sin(tilt) * outwards, -Math.cos(tilt) * outwards, ENDS[i]!), q.setFromEuler(new THREE.Euler(0, 0, Math.PI - tilt)).multiply(new THREE.Quaternion().setFromAxisAngle(UP, Math.PI)));
    });
    for (const c of [this.rods, this.pistons, this.valves, this.springs, this.bridges, this.rockers, this.lifters, this.pushrods, this.links, this.sliders, this.plates]) c.done();
    this.squash.needsUpdate = true;
  }
  /** Runs the machine for `dt` of its own seconds and shows where that leaves it. */
  run(dt: number) {
    if (dt > 0) this.machine.step(dt);
    this.pose();
  }
}

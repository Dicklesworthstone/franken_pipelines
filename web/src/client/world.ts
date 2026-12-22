/**
 * The model company: one real valley in Pennsylvania with a pipeline company built in it, every machine solved by
 * FrankenSim. A place is loaded when it is first asked for. The page runs this in a worker (world-worker.ts), and
 * src/places.ts photographs it for the chapter openings and share cards.
 */
import * as THREE from "three";
import { fetchLand, SITES, type Land } from "../land/land";
import { unzipped } from "../land/unzip";
import { Country } from "../scene/country";
import { Machines, type Machine } from "../scene/machines";
import { fetchModel, type Model } from "../scene/model";
import { control } from "../scene/places/control";
import { dig } from "../scene/places/dig";
import { drawn, INK } from "../scene/places/drawn";
import { gate } from "../scene/places/gate";
import { power } from "../scene/places/power";
import { spread } from "../scene/places/spread";
import { station } from "../scene/places/station";
import { terminal } from "../scene/places/terminal";
import { town } from "../scene/places/town";
import { valley } from "../scene/places/valley";
import { OVER } from "../scene/places/valley-plan";
import type { Kit, Place as Built } from "../scene/set";
import { clouds, Stage, type Shot } from "../scene/stage";

export type { Shot };
export type Place = "all" | "meter" | "station" | "trench" | "power" | "control" | "office" | "tanks" | "rack" | "spread" | "town" | "model";
/** Where a place is seen from first, in metres from its own middle. */
export const SHOTS: Record<Place, Shot> = {
  all: OVER,
  model: OVER,
  meter: { eye: [1.9, 1.95, 2.35], look: [-0.05, 1.15, 0.1], fov: 40, wide: 1.7 },
  station: { eye: [-6.5, 3.6, -6.4], look: [-0.6, 1.9, 0.4], fov: 46, wide: 1.7 },
  trench: { eye: [27, 6.8, 1.5], look: [8.5, 0.2, -5], fov: 42, wide: 1.7 },
  power: { eye: [22, 14, 92], look: [30, 15, -20], fov: 46, wide: 1.7 },
  control: { eye: [2.9, 2.05, 4.75], look: [-0.35, 1.35, -3.4], fov: 44, wide: 1.6 },
  office: { eye: [101, 11.2, 50.5], look: [140, 10.6, 27.5], fov: 42, wide: 1.7 },
  tanks: { eye: [52, 26, 34], look: [-10, 3, -52], fov: 40, wide: 1.7 },
  rack: { eye: [12.5, 3.3, 12.5], look: [-1.8, 1.4, 0.2], fov: 44, wide: 1.7 },
  spread: { eye: [30, 9, 34], look: [-8, 0, 0], fov: 38, wide: 1.7 },
  town: { eye: [14, 13, -92], look: [48, 1, -40], fov: 42, wide: 1.7 },
};
/** Points worth a label. Each belongs to the places that have it. */
export type Mark = "meter" | "transmitter" | "station" | "pipe" | "beyond" | "turbine" | "stack" | "line" | "town" | "screens" | "desk" | "roof" | "door" | "light" | "heavy" | "blend" | "truck" | "canopy" | "laid" | "strung" | "staked";

/** Scenes. Some hold two places the page tells apart. */
type Outdoor = "valley" | "gate" | "station" | "dig" | "power" | "office" | "terminal" | "spread" | "town";
type Scene = Outdoor | "control" | "drawn";
const SCENE: Record<Place, Scene> = { all: "valley", model: "drawn", meter: "gate", station: "station", trench: "dig", power: "power", control: "control", office: "office", tanks: "terminal", rack: "terminal", spread: "spread", town: "town" };
const MAKE: Record<Outdoor, (kit: Kit) => Promise<Built>> = { valley, gate, station, dig, power, terminal, spread, town, office: (kit) => town(kit, { office: true }) };

interface Ready {
  stage: Stage;
  marks: Record<string, THREE.Vector3>;
  step(seconds: number): void;
  /** Puts the scene on its stage. */
  enter?(): void;
  /** How far the camera has gone along with what it films. */
  follow?(): THREE.Vector3;
  /** Once a frame, when the camera stands. */
  before?(): void;
}
export interface Options {
  /** For a photograph: finer shadows. */
  fine?: boolean;
}
/** The longest step a machine is given, in seconds, and the most time it makes up after a stall. */
const STEP = 1 / 60;
const STALL = 0.1;

export class World {
  readonly renderer: THREE.WebGLRenderer;
  private readonly made = new Map<Scene, Promise<Ready>>();
  private readonly models = new Map<string, Promise<Model>>();
  private outdoors: Promise<{ stage: Stage; country: Country }> | undefined;
  private now: Ready | undefined;
  private shot: { at: Shot; right: number; up: number } | undefined;
  private box: [w: number, h: number, ratio: number] = [16, 9, 1];
  /** Share of the full detail a slow graphics card is asked for; a small picture needs less by itself. */
  detail = 1;
  private get spared() {
    return this.o.fine ? 1 : this.detail * Math.min(1, Math.max(0.6, (this.box[1] * this.box[2]) / 860));
  }

  private constructor(
    canvas: HTMLCanvasElement | OffscreenCanvas | undefined,
    private readonly land: Land,
    private readonly machines: Machines,
    private readonly wind: Machine,
    private readonly o: Options,
  ) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: "high-performance" });
  }
  /** `solver` is where machines.wasm is served. */
  static async open(solver: string, canvas?: HTMLCanvasElement | OffscreenCanvas, o: Options = {}): Promise<World> {
    const [land, code] = await Promise.all([fetchLand(), unzipped(solver)]);
    const machines = await Machines.from(code as Uint8Array<ArrayBuffer>);
    return new World(canvas, land, machines, machines.open("wind"), o);
  }

  private kit(): Kit {
    const model = (name: string) => {
      let m = this.models.get(name);
      if (!m) this.models.set(name, (m = fetchModel(name)));
      return m;
    };
    return { land: this.land, machines: this.machines, wind: this.wind, settle: true, model };
  }
  /** The daylight and the country, which every place out of doors shares. */
  private outside() {
    return (this.outdoors ??= (async () => {
      const stage = new Stage({ place: "day", clouds: await clouds(), detail: this.o.fine ? 8192 : this.box[1] * this.box[2] < 640 ? 2048 : 4096, haze: 0.00007 }, this.renderer);
      stage.camera.far = 60_000;
      const country = new Country(this.renderer, this.land, { wind: this.wind });
      stage.scene.add(country.group);
      return { stage, country };
    })());
  }
  private async outdoor(scene: Outdoor): Promise<Ready> {
    const [place, { stage, country }] = await Promise.all([MAKE[scene](this.kit()), this.outside()]);
    const ground = await country.prepare(place.site, { ...place, grade: place.grade && ((h) => place.grade!(h)) }, scene);
    const at = SITES[place.site].at;
    // The country's own clock runs the river and the grass.
    let time = 0;
    return {
      stage,
      marks: place.marks,
      follow: place.follow && (() => place.follow!()),
      step(seconds) {
        time += seconds;
        place.step(seconds);
      },
      enter() {
        for (const o of stage.scene.children.filter((o) => o.userData.place)) stage.scene.remove(o);
        place.group.userData.place = true;
        stage.scene.add(place.group);
        country.enter(ground);
        country.group.position.set(-at[0], -place.level, -at[1]);
        stage.shade(place.shadow);
      },
      before: () => {
        country.spare(this.spared);
        country.update(stage.camera, time, stage.towards, place.shadow);
      },
    };
  }
  private async indoor(): Promise<Ready> {
    const room = await control(this.kit());
    const stage = new Stage({ place: "room" }, this.renderer);
    stage.scene.add(room.group);
    room.light(stage);
    return { stage, marks: room.marks, step: (s) => room.step(s) };
  }
  private async lines(): Promise<Ready> {
    const { group, marks } = await drawn(this.land);
    const stage = new Stage({ place: "room" }, this.renderer);
    stage.camera.far = 60_000;
    stage.sun.visible = false;
    stage.scene.background = new THREE.Color(INK);
    stage.scene.add(group);
    return { stage, marks, step() {} };
  }

  /** Builds a place's scene, if that is still to do. */
  private built(place: Place): Promise<Ready> {
    const scene = SCENE[place];
    let made = this.made.get(scene);
    if (!made) {
      this.made.set(scene, (made = scene === "control" ? this.indoor() : scene === "drawn" ? this.lines() : this.outdoor(scene)));
      // What failed to load may load the next time.
      made.catch(() => this.made.delete(scene));
    }
    return made;
  }
  async ready(place: Place): Promise<void> {
    await this.built(place);
  }
  /** Shows a place from now on. */
  async show(place: Place): Promise<void> {
    const next = await this.built(place);
    if (next !== this.now) next.enter?.();
    this.now = next;
    next.stage.size(...this.box);
  }
  size(w: number, h: number, ratio = 1) {
    this.box = [w, h, ratio];
    this.now?.stage.size(w, h, ratio);
  }
  /** Points the camera; `right` and `up` move the subject off centre, as shares of the picture. */
  aim(at: Shot, right = 0, up = 0) {
    this.shot = { at, right, up };
  }
  /** Where a labelled point of this place falls, as shares of the picture from its top left. */
  spot(mark: string): { x: number; y: number } {
    const at = this.now?.marks[mark];
    if (!at) throw new Error(`This place has no point called ${mark}`);
    const { x, y } = this.now!.stage.spot(at);
    return { x, y };
  }
  /** Moves everything on by `seconds` without drawing it. */
  run(seconds: number) {
    for (let left = seconds; left > 1e-6; left -= STEP) this.now?.step(Math.min(left, STEP));
  }
  /** Moves everything on by `dt` seconds and draws it. */
  draw(dt: number) {
    const { now, shot } = this;
    if (!now || !shot) return;
    this.run(Math.min(dt, STALL));
    const gone = now.follow?.();
    const move = (p: Shot["eye"]): Shot["eye"] => (gone ? [p[0] + gone.x, p[1] + gone.y, p[2] + gone.z] : p);
    now.stage.aim({ ...shot.at, eye: move(shot.at.eye), look: move(shot.at.look) }, shot.right, shot.up);
    now.before?.();
    now.stage.draw();
  }
}

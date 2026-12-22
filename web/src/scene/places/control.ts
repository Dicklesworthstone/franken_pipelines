/**
 * The control room. Its screens read the solved compressor, meter, turbine and tank as they run; two people watch them.
 * It is a room with its own light, so it has a stage to itself instead of a spot in the country.
 */
import * as THREE from "three";
import { BAYS, CONSOLE, DISPLAY, from, MONITOR, MONITORS, OWN, ROOM, SEATS, type Stood } from "../../models/room-plan";
import { Boards, screens, SHEETS } from "../boards";
import { set, V, type Kit } from "../set";
import type { Stage } from "../stage";

export interface Room {
  group: THREE.Group;
  marks: Record<string, THREE.Vector3>;
  /** Puts the room's own light on the stage. Call once the room stands on it. */
  light(stage: Stage): void;
  step(seconds: number): void;
}
const stand = (s: Stood, up = 0, out = 0): THREE.Matrix4 =>
  new THREE.Matrix4()
    .makeTranslation(...s.at)
    .multiply(new THREE.Matrix4().makeRotationY(s.turn))
    .multiply(new THREE.Matrix4().makeTranslation(0, up, 0))
    .multiply(new THREE.Matrix4().makeRotationX(s.lean ?? 0))
    .multiply(new THREE.Matrix4().makeTranslation(0, 0, out));

/** Which page of the desks' sheet each monitor shows, bay by bay and then the supervisor's two. */
const PAGES = [0, 1, 4, 5, 11, 3, 6, 10, 2, 13];

export async function control(kit: Kit): Promise<Room> {
  const [room, { Seated }] = await Promise.all([kit.model("control-room"), import("../seated")]);
  const group = new THREE.Group();
  for (const n of room.names) set(room, n, group);
  const open = (kind: "unit" | "meter" | "plant" | "terminal") => kit.machines.open(kind);
  const feed = { unit: open("unit"), meter: open("meter"), plant: open("plant"), terminal: open("terminal") };
  feed.meter.set("open", 1);
  const boards = new Boards(feed, kit.land);

  /* The screens. */
  const { across, down } = SHEETS.wall;
  const wall = Array.from({ length: across * down }, (_, i) => {
    const [a, b] = [i % across, Math.floor(i / across)];
    const at = new THREE.Matrix4().makeTranslation((a - (across - 1) / 2) * (DISPLAY.wide + 2 * DISPLAY.bezel), DISPLAY.middle + (0.5 - b) * (DISPLAY.high + 2 * DISPLAY.bezel), ROOM.front + 0.2686);
    return { at, wide: DISPLAY.wide, high: DISPLAY.high, part: [a / across, b / down, (a + 1) / across, (b + 1) / down] as const };
  });
  const part = (i: number) => {
    const { across: n, down: m } = SHEETS.desks;
    const [a, b] = [i % n, Math.floor(i / n) % m];
    return [a / n, b / m, (a + 1) / n, (b + 1) / m] as const;
  };
  const small = [...MONITORS, ...OWN].map((s, i) => ({ at: stand(s, MONITOR.middle, 0.0099), wide: MONITOR.wide, high: MONITOR.high, part: part(PAGES[i]!) }));
  group.add(screens(wall, boards.wall, 1.25), screens(small, boards.desks, 1.35));

  /* The people. */
  const wallAt = (x: number, y: number) => V(x, y, ROOM.front + 0.27);
  const people = SEATS.map((s, i) => {
    const bay = i ? 3 : 1;
    const near = MONITORS.slice(bay * 2, bay * 2 + 2).map((m) => V(m.at[0], m.at[1] + MONITOR.middle, m.at[2]));
    return new Seated({ cohort: i ? "p50" : "p05", seed: i ? 5 : 12, seat: 0.5, keys: { high: CONSOLE.top + 0.022, ahead: 0.47 }, watch: [near[0]!, near[1]!, wallAt(i ? 1.2 : -1.6, 2), near[1]!, near[0]!, wallAt(i ? 2.4 : 0.6, 1.7)], mouse: i === 1 }, s.at, s.turn);
  });
  for (const one of people) group.add(one.group);

  const run = (seconds: number) => {
    for (const m of Object.values(feed)) m.step(seconds);
    boards.sample(seconds);
  };
  // Long enough for the trends to have something to say, in steps short enough to trace the indicator cards.
  if (kit.settle) for (let i = 0; i < 480; i++) run(1 / 120);
  boards.draw(0, true);

  return {
    group,
    marks: { screens: wallAt(0.6, DISPLAY.middle), desk: V(...from(BAYS[3]!, 0, CONSOLE.top + 0.1, 0.3)) },
    light(stage) {
      const { scene } = stage;
      stage.sun.intensity = 0;
      stage.sun.castShadow = false;
      stage.exposure = 1;
      // A row of slot lights throws its light down as one lamp with a wide beam; shadows come from these.
      for (const [x, z, power] of [[-3.1, 1.55, 34], [3.1, 1.55, 34], [-3.1, -1.7, 30], [3.1, -1.7, 30]] as const) {
        const lamp = new THREE.SpotLight(0xfff1df, power, 0, 1.22, 0.9, 2);
        lamp.position.set(x, ROOM.high - 0.03, z);
        lamp.target.position.set(x, 0, z);
        lamp.castShadow = true;
        lamp.shadow.mapSize.setScalar(1024);
        lamp.shadow.camera.near = 0.3;
        lamp.shadow.camera.far = 6;
        lamp.shadow.bias = -0.0006;
        lamp.shadow.normalBias = 0.012;
        lamp.shadow.radius = 5;
        group.add(lamp, lamp.target);
      }
      const racks = new THREE.PointLight(0xe8f1ff, 9, 0, 2);
      racks.position.set(ROOM.wide / 2 + 0.9, 2.9, -1.4);
      group.add(racks);
      // The rest of its light is its own: the room is seen from its middle, and what is seen there lights it, twice over.
      stage.bounce([0.3, 1.7, 0.6], 2);
      scene.environmentIntensity = 0.85;
    },
    step(seconds) {
      run(seconds);
      boards.draw(seconds);
      for (const one of people) one.step(seconds);
    },
  };
}

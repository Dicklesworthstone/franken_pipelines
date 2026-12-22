/**
 * What the control room's screens show. Every figure is read from the solved machines (web/machines) as they run: the
 * compressor's pressures, its indicator cards, the meter's flow, the power plant's fuel and the tank's level. The map is
 * the valley the site stands in, from the same survey as its ground.
 */
import * as THREE from "three";
import { ROUTES, SITES, type Land } from "../land/land";
import type { Machine } from "./machines";

export interface Feed {
  unit: Machine;
  meter: Machine;
  plant: Machine;
  terminal: Machine;
}
const PSI = 6894.757;
const ATM = 101_325;
/** Millions of standard cubic feet a day in a kilogram a second of this gas (443 J/kg K), at 14.73 psia and 60 F. */
const MMCFD = ((443 * 288.706) / 101_560) * 35.314_667 * 0.0864;

const FACE = "'Helvetica Neue', Arial, sans-serif";
const C = { back: "#14191d", pane: "#1b2227", rule: "#2f3a41", dim: "#8b9aa3", text: "#d5dde1", bright: "#ffffff", gas: "#5fc9b0", warm: "#e0a04a", blue: "#6aa9de", line: "#f0c04c" } as const;

interface Tag {
  name: string;
  unit: string;
  digits: number;
  colour: string;
  read(f: Feed): number;
}
const TAGS = {
  suction: { name: "Suction", unit: "psig", digits: 1, colour: C.blue, read: (f) => (f.unit.value("suctionLeft") - ATM) / PSI },
  discharge: { name: "Discharge", unit: "psig", digits: 1, colour: C.warm, read: (f) => (f.unit.value("dischargeLeft") - ATM) / PSI },
  speed: { name: "Unit speed", unit: "rpm", digits: 0, colour: C.text, read: (f) => f.unit.value("rpm") },
  through: { name: "Station flow", unit: "MMcf/d", digits: 1, colour: C.gas, read: (f) => f.unit.value("flow") * MMCFD },
  brake: { name: "Engine power", unit: "hp", digits: 0, colour: C.text, read: (f) => f.unit.value("brake") / 745.7 },
  outlet: { name: "Discharge gas", unit: "°F", digits: 0, colour: C.warm, read: (f) => f.unit.value("outlet") * 1.8 - 459.67 },
  gate: { name: "City gate", unit: "MMcf/d", digits: 1, colour: C.gas, read: (f) => f.meter.value("mmcfd") },
  rotor: { name: "Meter rotor", unit: "rpm", digits: 0, colour: C.text, read: (f) => f.meter.value("rpm") },
  burn: { name: "Plant gas", unit: "Dth/h", digits: 0, colour: C.gas, read: (f) => f.plant.value("dth") },
  power: { name: "Plant output", unit: "MW", digits: 1, colour: C.warm, read: (f) => f.plant.value("gas") + f.plant.value("steam") },
  grid: { name: "Turbine", unit: "rpm", digits: 0, colour: C.text, read: (f) => f.plant.value("rpm") },
  tank: { name: "Tank 1", unit: "bbl", digits: 0, colour: C.blue, read: (f) => f.terminal.value("tank") },
  sold: { name: "Loaded today", unit: "gal", digits: 0, colour: C.text, read: (f) => f.terminal.value("sold") },
} satisfies Record<string, Tag>;
type Name = keyof typeof TAGS;
const NAMES = Object.keys(TAGS) as Name[];

type Pen = OffscreenCanvasRenderingContext2D;
type Box = readonly [x: number, y: number, w: number, h: number];
const says = (v: number, digits: number) => v.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
const write = (g: Pen, text: string, x: number, y: number, size: number, colour: string, o: { bold?: boolean; align?: CanvasTextAlign } = {}) => {
  g.font = `${o.bold ? 600 : 400} ${size}px ${FACE}`;
  g.fillStyle = colour;
  g.textAlign = o.align ?? "left";
  g.fillText(text, x, y);
};

/** How many samples a trend holds, and the seconds between them. */
const TREND = { count: 240, every: 0.5 } as const;
/** The spans a trend may show, in samples: the shortest that holds all there is, so a line always crosses its chart. */
const SPANS = [
  [20, "10 seconds"],
  [60, "30 seconds"],
  [120, "1 minute"],
  [TREND.count, "2 minutes"],
] as const;
const DOTS = 720;
/** The wall is 5 by 2 displays drawn as one picture; the desks share a sheet of 4 by 4. */
const WALL = { w: 3040, h: 684, cell: [608, 342] } as const;
const DESKS = { w: 2048, h: 1152, across: 4, down: 4 } as const;

const sheet = (w: number, h: number): [Pen, THREE.CanvasTexture] => {
  const c = new OffscreenCanvas(w, h);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 8;
  t.generateMipmaps = true;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  return [c.getContext("2d")!, t];
};

export class Boards {
  readonly wall: THREE.CanvasTexture;
  readonly desks: THREE.CanvasTexture;
  private readonly wallPen: Pen;
  private readonly deskPen: Pen;
  private readonly map: OffscreenCanvas;
  private readonly past = Object.fromEntries(NAMES.map((n) => [n, [] as number[]])) as Record<Name, number[]>;
  /** Gas volume and pressure at both ends of the first compressor cylinder, as an indicator would plot them. */
  private readonly cards = [0, 1].map(() => ({ v: new Float32Array(DOTS), p: new Float32Array(DOTS), next: 0, held: 0 }));
  private due = 0;
  private drawn = 0;
  private turn = 0;
  constructor(
    private readonly feed: Feed,
    land: Land,
  ) {
    [this.wallPen, this.wall] = sheet(WALL.w, WALL.h);
    [this.deskPen, this.desks] = sheet(DESKS.w, DESKS.h);
    this.map = valley(land, WALL.cell[0] * 2, WALL.h);
  }
  /** Notes the machines' values; call after every step. */
  sample(seconds: number) {
    const { unit } = this.feed;
    ["head", "crank"].forEach((end, i) => {
      const c = this.cards[i]!;
      c.v[c.next] = unit.value(`c1.${end}.volume`);
      c.p[c.next] = unit.value(`c1.${end}.pressure`);
      c.next = (c.next + 1) % DOTS;
      c.held = Math.min(DOTS, c.held + 1);
    });
    this.due -= seconds;
    if (this.due > 0) return;
    this.due += TREND.every;
    for (const n of NAMES) {
      const list = this.past[n];
      list.push(TAGS[n].read(this.feed));
      if (list.length > TREND.count) list.shift();
    }
  }
  /** Redraws the wall and the desks by turns, as a control system polls: twice a second. */
  draw(seconds: number, all = false) {
    this.drawn += seconds;
    if (!all && this.drawn < 0.5) return;
    this.drawn = 0;
    this.turn ^= 1;
    if (all || this.turn) (this.paintWall(), (this.wall.needsUpdate = true));
    if (all || !this.turn) (this.paintDesks(), (this.desks.needsUpdate = true));
  }

  private paintWall() {
    const g = this.wallPen;
    const [w, h] = WALL.cell;
    g.fillStyle = C.back;
    g.fillRect(0, 0, WALL.w, WALL.h);
    this.valleyBoard(g, [0, 0, w * 2, h * 2]);
    this.station(g, [w * 2, 0, w * 2, h]);
    this.card(g, [w * 2, h, w, h]);
    this.cylinders(g, [w * 3, h, w, h]);
    this.trends(g, [w * 4, 0, w, h], ["discharge", "suction"], "Station pressure");
    this.trends(g, [w * 4, h, w, h], ["burn"], "Plant gas");
  }
  private paintDesks() {
    const g = this.deskPen;
    const [w, h] = [DESKS.w / DESKS.across, DESKS.h / DESKS.down];
    g.fillStyle = C.back;
    g.fillRect(0, 0, DESKS.w, DESKS.h);
    const pages: ((b: Box) => void)[] = [
      (b) => this.table(g, b, ["suction", "discharge", "speed", "through", "brake", "outlet"], "Compressor unit 2"),
      (b) => this.trends(g, b, ["discharge", "suction"], "Station pressure"),
      (b) => this.valleyBoard(g, b),
      (b) => this.card(g, b),
      (b) => this.table(g, b, ["gate", "rotor"], "City gate meter 1"),
      (b) => this.trends(g, b, ["gate"], "City gate flow"),
      (b) => this.table(g, b, ["burn", "power", "grid"], "Power plant"),
      (b) => this.cylinders(g, b),
      (b) => this.trends(g, b, ["through"], "Station flow"),
      (b) => this.table(g, b, ["tank", "sold"], "Products terminal"),
      (b) => this.trends(g, b, ["burn"], "Plant gas"),
      (b) => this.station(g, b),
      (b) => this.trends(g, b, ["speed"], "Unit speed"),
      (b) => this.table(g, b, ["suction", "discharge", "gate", "burn", "tank", "power"], "Summary"),
      (b) => this.valleyBoard(g, b),
      (b) => this.trends(g, b, ["power"], "Plant output"),
    ];
    pages.forEach((page, i) => page([(i % DESKS.across) * w, Math.floor(i / DESKS.across) * h, w, h]));
  }
  /** A pane with its title; answers the room left inside it. */
  private pane(g: Pen, [x, y, w, h]: Box, title: string, more = ""): Box {
    const u = h / 342;
    g.fillStyle = C.pane;
    g.fillRect(x + 6 * u, y + 6 * u, w - 12 * u, h - 12 * u);
    g.fillStyle = C.rule;
    g.fillRect(x + 6 * u, y + 46 * u, w - 12 * u, 1.5 * u);
    write(g, title, x + 22 * u, y + 34 * u, 22 * u, C.text, { bold: true });
    if (more) write(g, more, x + w - 22 * u, y + 34 * u, 18 * u, C.dim, { align: "right" });
    return [x + 22 * u, y + 58 * u, w - 44 * u, h - 78 * u];
  }
  private value(g: Pen, n: Name, x: number, y: number, size: number, align: CanvasTextAlign = "left") {
    const t: Tag = TAGS[n];
    const text = says(t.read(this.feed), t.digits);
    g.font = `600 ${size}px ${FACE}`;
    const wide = g.measureText(text).width;
    g.font = `400 ${size * 0.5}px ${FACE}`;
    const tail = g.measureText(` ${t.unit}`).width;
    const left = align === "right" ? x - wide - tail : x;
    write(g, text, left, y, size, t.colour, { bold: true });
    write(g, ` ${t.unit}`, left + wide, y, size * 0.5, C.dim);
  }
  private table(g: Pen, box: Box, names: Name[], title: string) {
    const [x, y, w, h] = this.pane(g, box, title);
    const row = Math.min(h / names.length, h / 3.2);
    names.forEach((n, i) => {
      const at = y + (i + 0.72) * row;
      write(g, TAGS[n].name, x, at, row * 0.36, C.dim);
      this.value(g, n, x + w, at, row * 0.56, "right");
      g.fillStyle = C.rule;
      g.fillRect(x, y + (i + 1) * row, w, 1);
    });
  }
  private trends(g: Pen, box: Box, names: Name[], title: string) {
    const held = this.past[names[0]!].length;
    const [wide, spoken] = SPANS.find(([n]) => n >= held) ?? SPANS[3];
    const [x, y, w, h] = this.pane(g, box, title, spoken);
    const u = box[3] / 342;
    const [x0, y0, x1, y1] = [x + 58 * u, y + 40 * u, x + w, y + h - 6 * u];
    const all = names.flatMap((n) => this.past[n]);
    let [lo, hi] = [Math.min(...all), Math.max(...all)];
    // Room above and below, and never so fine a scale that noise looks like news.
    const span = Math.max(hi - lo, Math.abs(hi) * 0.02, 1e-6);
    const middle = (lo + hi) / 2;
    [lo, hi] = [middle - span * 0.65, middle + span * 0.65];
    g.lineWidth = 1.2 * u;
    for (let i = 0; i <= 4; i++) {
      const at = y1 + ((y0 - y1) * i) / 4;
      g.strokeStyle = C.rule;
      g.beginPath();
      g.moveTo(x0, at);
      g.lineTo(x1, at);
      g.stroke();
      write(g, says(lo + ((hi - lo) * i) / 4, span < 5 ? 1 : 0), x0 - 8 * u, at + 5 * u, 15 * u, C.dim, { align: "right" });
    }
    names.forEach((n, k) => {
      const list = this.past[n];
      g.strokeStyle = TAGS[n].colour;
      g.lineWidth = 3 * u;
      g.lineJoin = "round";
      g.beginPath();
      list.forEach((v, i) => g.lineTo(x1 - ((list.length - 1 - i) / (wide - 1)) * (x1 - x0), y1 + ((v - lo) / (hi - lo)) * (y0 - y1)));
      g.stroke();
      this.value(g, n, x + (k * w) / 2, y + 26 * u, 28 * u);
    });
  }
  /** Pressure against volume at both ends of a compressor cylinder: the area inside is the work done on the gas. */
  private card(g: Pen, box: Box) {
    const [x, y, w, h] = this.pane(g, box, "Cylinder 1 indicator cards", "head and crank ends");
    const u = box[3] / 342;
    const [x0, y0, x1, y1] = [x + 58 * u, y + 8 * u, x + w, y + h - 22 * u];
    const all = this.cards.flatMap((c) => [...c.p.subarray(0, c.held)]);
    const vols = this.cards.flatMap((c) => [...c.v.subarray(0, c.held)]);
    const [lo, hi, big] = [Math.min(...all) * 0.96, Math.max(...all) * 1.03, Math.max(...vols) * 1.04];
    g.strokeStyle = C.rule;
    g.lineWidth = 1.2 * u;
    for (let i = 0; i <= 4; i++) {
      const at = y1 + ((y0 - y1) * i) / 4;
      g.beginPath();
      g.moveTo(x0, at);
      g.lineTo(x1, at);
      g.stroke();
      write(g, says((lo + ((hi - lo) * i) / 4 - ATM) / PSI, 0), x0 - 8 * u, at + 5 * u, 15 * u, C.dim, { align: "right" });
    }
    write(g, "psig against swept volume", x0, y1 + 20 * u, 15 * u, C.dim);
    this.cards.forEach((c, k) => {
      g.fillStyle = k ? C.warm : C.gas;
      for (let i = 0; i < c.held; i++) {
        const at = x0 + (c.v[i]! / big) * (x1 - x0);
        g.fillRect((k ? x0 + x1 - at : at) - 1.6 * u, y1 + ((c.p[i]! - lo) / (hi - lo)) * (y0 - y1) - 1.6 * u, 3.2 * u, 3.2 * u);
      }
    });
  }
  /** Gas pressure in each of the engine's eight cylinders at this instant. */
  private cylinders(g: Pen, box: Box) {
    const [x, y, w, h] = this.pane(g, box, "Engine cylinders", "psi, this instant");
    const u = box[3] / 342;
    const base = y + h - 24 * u;
    for (let i = 0; i < 8; i++) {
      const p = this.feed.unit.value(`e${i + 1}.pressure`) / PSI;
      const [at, wide] = [x + ((i + 0.16) * w) / 8, (w / 8) * 0.68];
      const tall = Math.min(1, p / 1800) * (h - 52 * u);
      g.fillStyle = C.rule;
      g.fillRect(at, y + 18 * u, wide, base - y - 18 * u);
      g.fillStyle = this.feed.unit.value(`e${i + 1}.glow`) > 0.05 ? C.warm : C.gas;
      g.fillRect(at, base - tall, wide, tall);
      write(g, String(i + 1), at + wide / 2, base + 20 * u, 16 * u, C.dim, { align: "center" });
      write(g, says(p, 0), at + wide / 2, y + 12 * u, 15 * u, C.text, { align: "center" });
    }
  }
  /** The station as its operators draw it: header, filter, unit, cooler, header. */
  private station(g: Pen, box: Box) {
    const [x, y, w, h] = this.pane(g, box, "Compressor station", "unit 2 running, 1 and 3 ready");
    const u = box[3] / 342;
    const s = w / 1172;
    const mid = y + h * 0.42;
    const pipe = (points: [number, number][], colour: string) => {
      g.strokeStyle = colour;
      g.lineWidth = 7 * u;
      g.lineJoin = "round";
      g.beginPath();
      for (const [a, b] of points) g.lineTo(x + a * s, mid + b * u);
      g.stroke();
    };
    pipe([[0, 0], [330, 0], [330, -78], [430, -78]], C.blue);
    pipe([[330, 0], [430, 0]], C.blue);
    pipe([[330, 0], [330, 78], [430, 78]], C.blue);
    pipe([[610, -78], [700, -78], [700, 0], [1172, 0]], C.warm);
    pipe([[610, 0], [700, 0]], C.warm);
    pipe([[610, 78], [700, 78], [700, 0]], C.warm);
    const body = (a: number, b: number, bw: number, bh: number, on: boolean, name: string) => {
      g.fillStyle = on ? "#2d4b45" : "#262e34";
      g.strokeStyle = on ? C.gas : C.dim;
      g.lineWidth = 2 * u;
      g.beginPath();
      g.roundRect(x + a * s, mid + (b - bh / 2) * u, bw * s, bh * u, 6 * u);
      g.fill();
      g.stroke();
      write(g, name, x + (a + bw / 2) * s, mid + (b + 7) * u, 20 * u, on ? C.bright : C.dim, { align: "center", bold: on });
    };
    body(130, 0, 120, 62, true, "Filter");
    [-78, 0, 78].forEach((b, i) => body(430, b, 180, 54, i === 1, `Unit ${i + 1}`));
    body(790, 0, 150, 62, true, "Cooler");
    const low = y + h - 6 * u;
    (["suction", "through", "speed", "brake", "discharge"] as const).forEach((n, i) => {
      write(g, TAGS[n].name, x + i * 240 * s, low - 34 * u, 17 * u, C.dim);
      this.value(g, n, x + i * 240 * s, low, 30 * u);
    });
  }
  private valleyBoard(g: Pen, [x, y, w, h]: Box) {
    g.drawImage(this.map, x, y, w, h);
    const s = w / this.map.width;
    const label = (site: keyof typeof SITES, name: string, tags: Name[], dx: number, dy: number) => {
      const [px, py] = where(SITES[site].at, this.map.width, this.map.height);
      const [ax, ay] = [x + px * s, y + py * s];
      const [bw, bh] = [232 * s, (34 + tags.length * 34) * s];
      // Every card stays whole within the map.
      const keep = (v: number, low: number, high: number) => Math.min(high - 10 * s, Math.max(low + 10 * s, v));
      const [bx, by] = [keep(ax + dx * s, x, x + this.map.width * s - bw), keep(ay + dy * s, y, y + this.map.height * s - bh)];
      g.strokeStyle = C.text;
      g.lineWidth = 1.5 * s;
      g.beginPath();
      g.moveTo(ax, ay);
      g.lineTo(bx + bw / 2, by + (dy > 0 ? 0 : bh));
      g.stroke();
      g.fillStyle = "rgba(18, 24, 28, 0.92)";
      g.fillRect(bx, by, bw, bh);
      g.strokeStyle = C.rule;
      g.strokeRect(bx, by, bw, bh);
      g.fillStyle = C.line;
      g.beginPath();
      g.arc(ax, ay, 8 * s, 0, 7);
      g.fill();
      write(g, name, bx + 12 * s, by + 24 * s, 18 * s, C.text, { bold: true });
      tags.forEach((n, i) => this.value(g, n, bx + 12 * s, by + (54 + i * 34) * s, 27 * s));
    };
    label("station", "Compressor station", ["discharge", "through"], 90, -130);
    label("gate", "City gate", ["gate"], -330, -120);
    label("power", "Power plant", ["burn", "power"], -110, 36);
    label("terminal", "Products terminal", ["tank"], 90, 44);
  }
}

/** The screen's map shows the valley from north of the line to the town. */
const VIEW = { middle: [300, -330], wide: 9216 } as const;
const where = (at: readonly [number, number], w: number, h: number): [number, number] => [w / 2 + ((at[0] - VIEW.middle[0]) / VIEW.wide) * w, h / 2 + ((at[1] - VIEW.middle[1]) / VIEW.wide) * w];

/** The valley drawn once: hills shaded from the survey's heights, then rivers, streets, rails and the company's lines. */
function valley(land: Land, w: number, h: number): OffscreenCanvas {
  const c = new OffscreenCanvas(w, h);
  const g = c.getContext("2d")!;
  const cell = 2;
  const [nx, ny] = [Math.ceil(w / cell), Math.ceil(h / cell)];
  const step = (VIEW.wide / w) * cell;
  const high = new Float32Array((nx + 1) * (ny + 1));
  for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) high[j * (nx + 1) + i] = land.height(VIEW.middle[0] + (i - nx / 2) * step, VIEW.middle[1] + (j - ny / 2) * step);
  const small = new OffscreenCanvas(nx, ny);
  const pen = small.getContext("2d")!;
  const picture = pen.createImageData(nx, ny);
  for (let j = 0; j < ny; j++)
    for (let i = 0; i < nx; i++) {
      const at = j * (nx + 1) + i;
      const [dx, dz] = [(high[at + 1]! - high[at]!) / step, (high[at + nx + 1]! - high[at]!) / step];
      // Lit from the northwest, as maps are.
      const light = (1 + 1.4 * dx + 1.4 * dz) / Math.hypot(1, 1.4, 1.4) / Math.hypot(1, dx, dz);
      const v = 0.42 + 0.95 * (light - 0.45) + high[at]! * 0.00035;
      const k = j * nx + i;
      picture.data.set([34 + 38 * v, 44 + 46 * v, 48 + 44 * v, 255], k * 4);
    }
  pen.putImageData(picture, 0, 0);
  g.imageSmoothingQuality = "high";
  g.drawImage(small, 0, 0, w, h);
  const run = (line: ArrayLike<number>) => {
    g.beginPath();
    for (let i = 0; i < line.length; i += 2) g.lineTo(...where([line[i]!, line[i + 1]!], w, h));
  };
  g.fillStyle = "#24506b";
  for (const line of land.water) (run(line), g.fill());
  g.lineCap = g.lineJoin = "round";
  const draw = (lines: Iterable<ArrayLike<number>>, colour: string, width: number) => {
    g.strokeStyle = colour;
    g.lineWidth = width;
    for (const line of lines) (run(line), g.stroke());
  };
  draw(land.creeks, "#2a5b78", 1.2);
  draw(land.roads.map((r) => r.line), "rgba(170, 184, 190, 0.42)", 1);
  draw(land.rails, "rgba(210, 200, 180, 0.6)", 1.4);
  const lines = [ROUTES.main, ROUTES.branch].map((r) => r.line.flat());
  draw(lines, "#12171a", 9);
  draw(lines, C.line, 5);
  draw([ROUTES.products.line.flat()], "#12171a", 7);
  draw([ROUTES.products.line.flat()], C.blue, 3.5);
  return c;
}

/** Flat screens as one mesh, each showing its own part of a sheet. `at` takes a screen's own metres to the room's. */
export function screens(list: { at: THREE.Matrix4; wide: number; high: number; part: readonly [u0: number, v0: number, u1: number, v1: number] }[], shows: THREE.Texture, bright: number): THREE.Mesh {
  const [place, facing, uv, index]: number[][] = [[], [], [], []];
  const p = new THREE.Vector3();
  list.forEach((s, i) => {
    const n = new THREE.Vector3(0, 0, 1).transformDirection(s.at);
    const [u0, v0, u1, v1] = s.part;
    for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) {
      p.set((a * s.wide) / 2, (b * s.high) / 2, 0).applyMatrix4(s.at);
      place!.push(p.x, p.y, p.z);
      facing!.push(n.x, n.y, n.z);
      // Pictures are drawn from the top down.
      uv!.push(a < 0 ? u0 : u1, 1 - (b < 0 ? v1 : v0));
    }
    index!.push(...[0, 1, 2, 0, 2, 3].map((k) => k + i * 4));
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(place!, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(facing!, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv!, 2));
  g.setIndex(index!);
  // A dark matt panel that gives its own light.
  return new THREE.Mesh(g, new THREE.MeshStandardMaterial({ color: 0x050607, roughness: 0.42, emissive: 0xffffff, emissiveMap: shows, emissiveIntensity: bright }));
}
export const SHEETS = { wall: { across: 5, down: 2 }, desks: { across: DESKS.across, down: DESKS.down } } as const;

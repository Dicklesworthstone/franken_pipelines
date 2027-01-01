/**
 * Every pipeline in Texas and under federal waters, for the map close up. The national map has the whole country's trunk lines. This
 * has all of the pipe there, on the routes its operators filed, in squares 100 km wide, each fetched when it comes into view (built by
 * scripts/national/finer.py). Where one of its lines is also on the national map, it takes the place of that map's drawing, and the
 * gas that the solver moves through the other runs along it.
 *
 * The other states' lines come in squares of their own, from OpenStreetMap (scripts/national/mapped.py). Its license asks that they stay
 * apart, so each square on the page may have two files: one of filed lines, and one of lines that volunteers have mapped.
 */
import { fetched, type Layer, LAYERS, type Packed } from "./data";
import { type Colour, hue, PRODUCT, ramp, sizeShare } from "./look";
import type { Shapes, View } from "./map";

/** What one kind of line is: who runs it, the pipeline's own name if it is a known one, what it carries (by its place in `CARRIED`),
 *  whether it moves that on, gathers it from wells or lies offshore, and the least and most inches across. The fourth kind is a stretch of
 *  the national map's own line, carried over because neither list has a line there. The last isn't open yet, and says when it will be if
 *  its owner has. */
export type Row = [operator: string, system: string, carries: number, kind: 0 | 1 | 2 | 3 | 4, least: number, most: number, opens?: string];
export const coming = (r: Row) => r[3] === 4;
export interface Square extends Shapes {
  rows: Row[];
  /** Each line's row. */
  row: Uint16Array;
  /** The national map's link that each line is, or −1. */
  link: Int32Array;
  /** The national map's links in this square that these lines stand in for. */
  hidden: number[];
  /** Whether OpenStreetMap's volunteers mapped them. If not, their operators filed them. */
  mapped: boolean;
}
/** In the order of finer.py's PRODUCTS. */
export const CARRIED: { name: string; what: string; colour: string; layer?: Layer }[] = [
  ...LAYERS.map((layer) => ({ ...PRODUCT[layer], what: { gas: "gas", crude: "oil", products: "fuels", hgl: "gas liquids" }[layer], layer })),
  ...[["Carbon dioxide", "carbon dioxide"], ["Other gas", "a gas other than natural gas"], ["Ammonia", "ammonia"], ["Hydrogen", "hydrogen"]].map(([name, what]) => ({ name: name!, what: what!, colour: "#a9bcc4" })),
];

/** A square numbers the national lines without Canada's, which were put in among them later: `north` is the first of those, and the one after the last. */
export function square({ head, arrays }: Packed, north: readonly [number, number] = [0, 0]): Square {
  const on = (v: number) => (v < north[0] ? v : v + north[1] - north[0]);
  const { unit, lines, rows, license } = head as { unit: number; lines: number; rows: Row[]; license?: string }, { row, link, count, x, y, hidden } = arrays;
  const starts = new Uint32Array(lines + 1), points = new Float32Array(x!.length * 2);
  for (let i = 0; i < lines; i++) starts[i + 1] = starts[i]! + count![i]!;
  for (let i = 0; i < x!.length; i++) {
    points[i * 2] = x![i]! * unit;
    points[i * 2 + 1] = y![i]! * unit;
  }
  return { links: lines, starts, points, rows, row: row as Uint16Array, link: Int32Array.from(link!, (v) => on(v - 1)), hidden: Array.from(hidden!, on), mapped: !!license };
}

/** Whether a line shows with these products switched on. What none of the buttons names always does. */
export const shows = (r: Row, shown: ReadonlySet<Layer>) => {
  const { layer } = CARRIED[r[2]]!;
  return !layer || shown.has(layer);
};
const rgb = (hex: string) => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16));
/** A number for a name, so that a company keeps its colour from one square to the next. */
const number = (name: string) => [...name].reduce((n, c) => (n * 31 + c.charCodeAt(0)) % 9973, 7);
/** The colour of each kind of line, and its width in sixteenths of a pixel. A line that is switched off has none. `quiet` is for when
 *  one company is picked out. */
export function tints(rows: Row[], by: Colour, shown: ReadonlySet<Layer>, quiet: boolean): Uint8Array {
  const out = new Uint8Array(rows.length * 4);
  rows.forEach((r, i) => {
    if (!shows(r, shown)) return;
    const size = (r[4] + r[5]) / 2;
    let c = by === "size" && size ? ramp(sizeShare(size)) : by === "company" && r[0] ? hue(number(r[0])) : by === "product" ? rgb(CARRIED[r[2]]!.colour) : [84, 112, 116];
    if (quiet) c = c.map((v) => v * 0.3 + 18);
    // The gathering lines step back a little, so that the lines they lead to stand out among them.
    else if (by === "product" && r[3] === 1) c = c.map((v) => v * 0.8);
    else if (coming(r)) c = c.map((v) => v * 0.6 + 12);
    // Volunteers know the size of fewer than half their lines. The rest are drawn as wide as a middling one.
    out.set([...c, Math.max(1, Math.round((0.5 + (Math.min(size || (r[3] === 1 ? 6 : 16), 48) / 42) * 1.6) * 16))], i * 4);
  });
  return out;
}

/** The colours in which a line that is also on the national map follows it: those that come from the solver or from its owner there. */
export const follows = (by: Colour, quiet: boolean) => quiet || by === "flow" || by === "pressure" || by === "company";
/** Bytes to a straight piece in `pieces`. */
export const PIECE = 28;
/** Metres to a dash, and to the gap after it, of a line that isn't open yet. */
export const DASH = 1500;
/** Metres along a line. */
const long = (s: Square, line: number) => {
  let sum = 0;
  for (let j = s.starts[line]!; j < s.starts[line + 1]! - 1; j++) sum += Math.hypot(s.points[j * 2 + 2]! - s.points[j * 2]!, s.points[j * 2 + 3]! - s.points[j * 2 + 1]!);
  return sum;
};
/** The straight pieces of a square's lines as the graphics chip takes them: x0 y0 x1 y1 in metres, the tint, the national map's link and
 *  the metres gone since the line began. The link is one more than its number, and 0 for none. Its top bit says that this line was drawn
 *  the other way about. */
export function pieces(s: Square, tint: Uint8Array, national: Shapes): Uint8Array<ArrayBuffer> {
  let n = s.points.length / 2 - s.links;
  const dashed = Array.from(s.row, (r) => coming(s.rows[r]!));
  // A dash more for each stretch of the line, and one for each piece it is in.
  dashed.forEach((is, i) => is && (n += Math.ceil(long(s, i) / DASH / 2) + 1));
  const f = new Float32Array((n * PIECE) / 4), whole = new Uint32Array(f.buffer), out = new Uint8Array(f.buffer);
  let k = 0;
  for (let i = 0; i < s.links; i++) {
    const at = s.row[i]! * 4;
    if (!tint[at + 3]) continue;
    const [from, to] = [s.starts[i]!, s.starts[i + 1]! - 1], link = s.link[i]!;
    let says = 0;
    if (link >= 0) {
      const p = national.points, [a, b] = [national.starts[link]!, national.starts[link + 1]! - 1];
      const same = (p[b * 2]! - p[a * 2]!) * (s.points[to * 2]! - s.points[from * 2]!) + (p[b * 2 + 1]! - p[a * 2 + 1]!) * (s.points[to * 2 + 1]! - s.points[from * 2 + 1]!);
      says = (link + 1 + (same < 0 ? 0x80000000 : 0)) >>> 0;
    }
    const put = (x0: number, y0: number, x1: number, y1: number, gone: number) => {
      f.set([x0, y0, x1, y1], k);
      out.set(tint.subarray(at, at + 4), k * 4 + 16);
      whole[k + 5] = says;
      f[k + 6] = gone;
      k += 7;
    };
    for (let j = from, gone = 0; j < to; j++) {
      const [x0, y0, x1, y1] = s.points.subarray(j * 2, j * 2 + 4) as unknown as [number, number, number, number], length = Math.hypot(x1 - x0, y1 - y0);
      if (!dashed[i]) put(x0, y0, x1, y1, gone);
      else
        for (let d = Math.floor(gone / DASH / 2); length && d * DASH * 2 < gone + length; d++) {
          const a = Math.max(0, d * DASH * 2 - gone) / length, b = Math.min(length, (d * 2 + 1) * DASH - gone) / length;
          if (b > a) put(x0 + (x1 - x0) * a, y0 + (y1 - y0) * a, x0 + (x1 - x0) * b, y0 + (y1 - y0) * b, gone + a * length);
        }
      gone += length;
    }
  }
  return out.subarray(0, k * 4);
}

/** What the name of a square from OpenStreetMap begins with. */
export const MAPPED = "o";
/** Metres to a pixel at which the squares come up. */
export const NEAR = 260;
/** The squares under a view, by name, the nearest to its middle first. */
export function under(view: View, width: number, height: number, side: number, has: (name: string) => boolean): string[] {
  const [w, h] = [width / 2 / view.scale, height / 2 / view.scale], out: [string, number][] = [];
  for (let gx = Math.floor((view.x - w) / side); gx <= Math.floor((view.x + w) / side); gx++)
    for (let gy = Math.floor((view.y - h) / side); gy <= Math.floor((view.y + h) / side); gy++)
      if (has(`${gx}.${gy}`)) out.push([`${gx}.${gy}`, Math.hypot((gx + 0.5) * side - view.x, (gy + 0.5) * side - view.y)]);
  return out.sort((a, b) => a[1] - b[1]).map(([name]) => name);
}

/** How many squares are kept once they are out of view. */
const KEPT = 40;
/** The squares that are here, and those on their way. */
export class Finer {
  readonly squares = new Map<string, Square>();
  private readonly asked = new Set<string>();
  /** `came` is told of each square that arrives, and `went` of each that is let go. */
  constructor(private readonly urls: Record<string, string>, private readonly side: number, private readonly came: () => void, private readonly went: (name: string, s: Square) => void, private readonly get: (url: string) => Promise<Packed> = fetched, private readonly north: readonly [number, number] = [0, 0]) {}

  /** The squares to draw for a view, of those that are here. The others it needs are sent for, unless the view is only passing over. */
  look(view: View, width: number, height: number, passing = false): string[] {
    if (1 / view.scale > NEAR) return [];
    const both = (name: string) => [name, MAPPED + name].filter((n) => n in this.urls);
    const need = under(view, width, height, this.side, (name) => both(name).length > 0).flatMap(both);
    if (!passing) for (const name of need) this.send(name);
    const here = need.filter((name) => this.squares.has(name));
    // Those in view go to the end of the list, and the ones at its start are let go.
    for (const name of here) {
      const s = this.squares.get(name)!;
      this.squares.delete(name);
      this.squares.set(name, s);
    }
    for (const [name, s] of this.squares) {
      if (this.squares.size <= Math.max(KEPT, here.length)) break;
      this.squares.delete(name);
      this.asked.delete(name);
      this.went(name, s);
    }
    return here;
  }
  private send(name: string) {
    if (this.asked.has(name)) return;
    this.asked.add(name);
    this.get(this.urls[name]!)
      .then((file) => {
        this.squares.set(name, square(file, this.north));
        this.came();
      })
      .catch((e) => {
        console.error("A square of the close map didn’t load.", e);
        // Asked for again when the map next moves, though not at once.
        setTimeout(() => this.asked.delete(name), 10_000);
      });
  }
}

/** What the panel says of a line. `mapped` is whether volunteers mapped it. */
export function told([operator, system, carries, kind, least, most, opens]: Row, mapped = false) {
  const { name, what, colour, layer } = CARRIED[carries]!;
  return {
    name,
    colour,
    layer,
    kind: ["", "Gathering line", "Offshore line", "", "Not open yet"][kind]!,
    operator: operator || "Operator not given",
    words:
      kind === 4 ? `The ${system} pipeline will carry ${what}${opens ? `. It’s due to open in ${opens}` : " once it opens"}.`
      : kind === 2 ? `A line under federal waters. It carries ${what} between platforms, or to shore.`
      : kind === 1 ? `It takes ${what} from the wells to a plant, to tanks or to a larger line.`
      : mapped ? `${system && system !== operator ? `Known as ${system}` : "A main line"}. It carries ${what}.`
      : system ? `Part of the ${system} pipeline, which carries ${what}.`
      : `It moves ${what} on across Texas.`,
    // The national map's own sizes are estimates.
    size: most && kind !== 3 ? `${least === most ? "" : `${least} to `}${most} inches across` : "",
    /** Whether a pipe that the solver has is as wide as this one, so that its gas goes as fast in it. */
    fits: (inches: number) => least === most && Math.abs(most - inches) < 0.05 * inches,
    /** What the size is tagged with. */
    says: mapped ? "Mapped" : "Listed",
    source: mapped ? "Mapped by OpenStreetMap’s volunteers" : kind === 2 ? "Listed by the federal Bureau of Safety and Environmental Enforcement" : "Listed by the Railroad Commission of Texas",
  };
}

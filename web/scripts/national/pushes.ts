/** Settles the push of each joint between the US gas network and Canada's, so that it carries what EIA measured there, over the year and in each
 *  month. join.py works the pushes out with both networks apart. The solver that the page runs knows more: how friction eases with speed, and
 *  which state borders are full in a cold month. So they are put right with that very solver.
 *
 *    bun web/scripts/national/pushes.ts FOLDER
 *
 *  Reads the files that join.py has just written there, and prints the pushes as JSON, a row for the year and one for each month. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { calendar } from "../../src/national/calendar";
import { type Facts, flowFile, unpack } from "../../src/national/data";
import { FlowNet } from "../../src/national/flow";

/** How near a joint comes to EIA's figure: a part of the most that any carries. And how often it is tried. */
const NEAR = 1e-4, TRIES = 25;

/** Solves a small dense system by elimination, the largest pivot first. */
function solved(a: number[][], b: number[]): number[] {
  const n = b.length, rows = a.map((r, i) => [...r, b[i]!]);
  for (let c = 0; c < n; c++) {
    let best = c;
    for (let r = c + 1; r < n; r++) if (Math.abs(rows[r]![c]!) > Math.abs(rows[best]![c]!)) best = r;
    [rows[c], rows[best]] = [rows[best]!, rows[c]!];
    for (let r = c + 1; r < n; r++) {
      const by = rows[r]![c]! / rows[c]![c]!;
      for (let k = c; k <= n; k++) rows[r]![k]! -= by * rows[c]![k]!;
    }
  }
  const x = Array<number>(n).fill(0);
  for (let r = n - 1; r >= 0; r--) x[r] = (rows[r]![n]! - rows[r]!.slice(r + 1, n).reduce((s, v, k) => s + v * x[r + 1 + k]!, 0)) / rows[r]![r]!;
  return x;
}

/** The smallest step that brings the flows by `need`. Raising every push alike moves nothing, and nor does one on a joint that is the only way to a
 *  line, so many steps would do. */
function least(a: number[][], need: number[]): number[] {
  const n = need.length, dot = (i: number, j: number) => a.reduce((s, r) => s + r[i]! * r[j]!, 0);
  const square = Array.from({ length: n }, (_, i) => Array.from({ length: n }, (_, j) => dot(i, j))), some = 1e-9 * Math.max(...square.map((r, i) => r[i]!));
  square.forEach((r, i) => (r[i]! += some));
  return solved(square, Array.from({ length: n }, (_, i) => a.reduce((s, r, k) => s + r[i]! * need[k]!, 0)));
}

const folder = process.argv[2]!, read = (name: string) => new Uint8Array(readFileSync(join(folder, name)));
const file = flowFile(unpack(Bun.gunzipSync(read("flow.bin.gz")))), year = calendar(unpack(Bun.gunzipSync(read("months.bin.gz"))), file.places);
const facts = JSON.parse(readFileSync(join(folder, "facts.json"), "utf8")) as Facts;
const first = (file.head.north as { joints: number }).joints, many = facts.north.crossings.length, DAY = 0.0864;
const net = await FlowNet.open(new Uint8Array(readFileSync(join(import.meta.dir, "../../flow/dist/flow.wasm"))), file);

/** How each joint's flow answers each joint's push, found by trying, and then kept up by what every further try shows (Broyden's way). */
let answers: number[][] | undefined;
const out: number[][] = [], misses: number[] = [];
for (let w = 0; w <= 12; w++) {
  const put = w ? year.put(w - 1) : file.arrays.put!, want = facts.north.crossings.map((c) => (w ? c.months[w - 1]! : c.into_us) / DAY);
  const carried = (push: number[]) => {
    net.load(put, Float32Array.from(push));
    return Array.from(net.flows().subarray(first, first + many));
  };
  let push = Array.from(w ? year.push(w - 1) : file.arrays.drive!.subarray(first, first + many), Number), got = carried(push);
  if (!answers) {
    answers = want.map(() => Array<number>(many).fill(0));
    for (let j = 0; j < many; j++) {
      const by = 1e12, tried = carried(push.map((v, k) => (k === j ? v + by : v)));
      tried.forEach((q, i) => (answers![i]![j] = (q - got[i]!) / by));
    }
  }
  const most = Math.max(...want.map(Math.abs)), off = (q: number[]) => Math.max(...q.map((v, i) => Math.abs(v - want[i]!))) / most;
  let best = { push, off: off(got) };
  for (let t = 0; t < TRIES && best.off > NEAR; t++) {
    let step = least(answers, want.map((v, i) => v - got[i]!)), now: number[] | undefined;
    for (let part = 0; !now && part < 8; part++) {
      try {
        now = carried(push.map((v, i) => v + step[i]!));
      } catch {
        step = step.map((v) => v / 4); // further than the solver follows in one go
      }
    }
    if (!now) break;
    const next = push.map((v, i) => v + step[i]!);
    const size = step.reduce((s, v) => s + v * v, 0);
    // What the try shows, past what was expected of it.
    now.forEach((q, i) => {
      const more = q - got[i]! - answers![i]!.reduce((s, v, k) => s + v * step[k]!, 0);
      for (let k = 0; k < many; k++) answers![i]![k]! += (more * step[k]!) / size;
    });
    [push, got] = [next, now];
    if (off(got) < best.off) best = { push, off: off(got) };
  }
  if (process.env.SAY) console.error(w, `${(best.off * 100).toFixed(4)}%`);
  out.push(best.push);
  misses.push(best.off);
}
console.error(`the joints carry EIA's figures to ${(Math.max(...misses) * 100).toFixed(3)}% of the largest, in the worst of the year and the twelve months`);
console.log(JSON.stringify(out));

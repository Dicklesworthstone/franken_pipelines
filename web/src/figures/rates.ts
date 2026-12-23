/** Chapter 02: one rate under two indexes, the freight bill and the refund reserve. */
import type { Engine, RefundInput, RefundRow } from "../client/engine";
import type { Answered, Asked } from "../client/engine-worker";
import { attempt, coalesce, crates, finding, fmt, onWidth, path, range, read, Refused, refusedCard, slot, toggle, usd } from "../client/lib";

declare const ENGINE_URL: string;
declare const REFUND_URL: string;

/* ---------- One rate, two indexes ---------- */

const rate = (units: number) => `$${(units / 10_000).toFixed(4)}`;
/** FERC's published multipliers in millionths: inflation minus 0.21%, and inflation plus 0.78% (minus 0.55% from 2026). */
const JULYS: [year: number, minus: number | null, plus: number][] = [
  [2021, 984_288, 994_188],
  [2022, 1_087_107, 1_097_007],
  [2023, 1_133_194, 1_143_094],
  [2024, 1_012_647, 1_022_547],
  [2025, null, 1_019_976],
  [2026, null, 1_014_290],
];

export async function indexes(fig: HTMLElement) {
  const engine = await crates();
  const plot = slot(fig, "plot");
  const [low, high, gap, year, last] = [read(fig, "low"), read(fig, "high"), read(fig, "gap"), read(fig, "year"), read(fig, "now")];
  let width = 0;
  /** Steps a ceiling through each July, rounding once a year. An exact tie has no single answer and ends the walk. */
  const walk = (start: number, by: (number | null)[]) => {
    const out = [start];
    for (const [i, m] of by.entries()) {
      if (m === null) break;
      const next = engine.ceiling(out.at(-1)!, m);
      if (next.single === null) return { out, tie: { july: JULYS[i]![0], from: out.at(-1)!, by: m, ...next } };
      out.push(next.single);
    }
    return { out, tie: null };
  };
  const draw = coalesce(() => {
    if (!width) return;
    const start = prior.value * 100;
    if (cad.on) {
      const answer = attempt(() => engine.ceiling(start, JULYS[0]![2], "CAD"));
      if (!(answer instanceof Refused)) throw Error("A Canadian rate was multiplied by a US index");
      finding(fig, "Canadian dollars times a US index is *refused*");
      plot.innerHTML = refusedCard(answer.code, "Currency mismatch", "The rate is in Canadian dollars and the index applies to US dollars. Give it a dated exchange rate and it will carry on.");
      for (const show of [low, high, gap, year, last]) show("Withheld", "until the currency is settled");
      return;
    }
    const [minus, plus] = [walk(start, JULYS.map((j) => j[1])), walk(start, JULYS.map((j) => j[2]))];
    const [a, b, tie] = [minus.out, plus.out, plus.tie ?? minus.tie];
    /** Both indexes reach June 2025, the last month they can be compared. */
    const compared = a.length === 5 && b.length >= 5;
    const phone = width < 640;
    const [h, l, r, t, foot] = [phone ? 330 : 400, 8, phone ? 8 : 16, 34, phone ? 62 : 70];
    const x = (y: number) => l + ((y - 2020.75) / (2027.25 - 2020.75)) * (width - l - r);
    const [bottom, top] = [Math.min(...a, ...b) * 0.94, Math.max(...a, ...b) * 1.03];
    const y = (v: number) => h - foot - ((v - bottom) / (top - bottom)) * (h - foot - t);
    const steps = (values: number[], until: number): [number, number][] => values.flatMap((v, i) => [[x(i ? 2020.5 + i : 2020.75), y(v)], [x(i === values.length - 1 ? until : 2021.5 + i), y(v)]] as [number, number][]);
    // A line runs until its next July, except the last one, which runs on to the edge.
    const [lowLine, highLine] = [steps(a, 2020.5 + a.length), steps(b, b.length > JULYS.length ? 2027.25 : 2020.5 + b.length)];
    const cut = x(2020.5 + Math.min(a.length, b.length));
    const upto = (line: [number, number][]): [number, number][] => {
      const kept = line.filter(([px]) => px < cut);
      return [...kept, [cut, kept.at(-1)![1]]];
    };
    // Short of a full-width page the multipliers are written as percentages, and their names shorten to fit beside them.
    const [tight, roomy] = [width < 720, width >= 1040];
    const by = (m: number) => (tight ? `${m < 1e6 ? "−" : "+"}${fmt(Math.abs(m / 1e4 - 100), 1)}%` : `× ${(m / 1e6).toFixed(6)}`);
    const plate = (px: number, py: number, text: string, cls: string, side: "l" | "r" | "under" | "below") => {
      const wide = text.length * 8.4 + 16;
      const left = side === "l" ? px - wide - 9 : side === "under" ? px - wide / 2 : px + 9;
      const top = side === "under" ? py + 12 : side === "below" ? py + 26 : py - 14;
      return `<g class="plate ${cls}"><rect x="${left}" y="${top}" width="${wide}" height="28" rx="7"/><text x="${left + wide / 2}" y="${top + 19}" text-anchor="middle">${text}</text><circle cx="${px}" cy="${py}" r="5"/></g>`;
    };
    const ends = { a: a.at(-1)!, b: b[4] ?? b.at(-1)! };
    const both = tie && `${rate(tie.lower)} or ${rate(tie.upper)}`;
    const mid = (y(ends.a) + y(ends.b)) / 2;
    plot.innerHTML = `<svg class="chart history" viewBox="0 0 ${width} ${h}" role="img" aria-label="From ${rate(start)} in 2021 ${compared ? `to ${rate(ends.a)} under one index and ${rate(ends.b)} under the other by June 2025` : `to July ${tie!.july}, where one index gives ${both}`}">
<defs><linearGradient id="between" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#ffb547" stop-opacity=".05"/><stop offset="1" stop-color="#ffb547" stop-opacity=".38"/></linearGradient></defs>
${JULYS.map(([j, m, p]) => `<path class="grid" d="M${x(j + 0.5)} ${t - 14}V${h - foot + 6}"/><text class="year" x="${x(j + 0.5)}" y="${t - 20}" text-anchor="middle">${phone ? `’${String(j).slice(2)}` : `July ${j}`}</text><text class="plus" x="${x(j + 0.5)}" y="${h - foot + 26}" text-anchor="middle">${by(p)}</text>${m === null ? "" : `<text class="minus" x="${x(j + 0.5)}" y="${h - foot + 46}" text-anchor="middle">${by(m)}</text>`}`).join("")}
<text class="plus" x="0" y="${h - foot + 26}">${phone ? "" : roomy ? "plus 0.78%" : "+0.78%"}</text><text class="minus" x="0" y="${h - foot + 46}">${phone ? "" : roomy ? "minus 0.21%" : "−0.21%"}</text>
<text class="begin" x="${l}" y="${y(start) - 12}">${rate(start)}</text>
<path class="between" d="${path(upto(highLine))}${path(upto(lowLine).reverse()).replace("M", "L")}Z"/>
<path class="low" d="${path(lowLine)}"/><path class="high" d="${path(highLine)}"/>
${a.length === 5 ? plate(x(2025.5), y(ends.a), rate(ends.a), "minus", phone ? "under" : "r") : ""}${b.length > JULYS.length ? plate(x(2027.25) - 5, y(b.at(-1)!), rate(b.at(-1)!), "plus", "l") : ""}${tie ? plate(x(tie.july + 0.5), y(tie.from), both!, plus.tie ? "plus" : "minus", tie.july < 2024 ? "below" : "l") : ""}
${compared ? `<path class="brace" d="M${x(2025.5) - 6} ${y(ends.b)}h6V${y(ends.a)}h-6"/>${phone ? "" : `<text class="apart" x="${x(2025.5) - 14}" y="${mid + 5}" text-anchor="end">${fmt((ends.b - ends.a) / 100, 2)}¢</text>`}` : ""}</svg>`;
    if (!compared) {
      finding(fig, `${rate(tie!.from)} × ${(tie!.by / 1e6).toFixed(6)} lands exactly halfway between *${rate(tie!.lower)}* and *${rate(tie!.upper)}*, so both are shown`);
      const held = `an exact tie in July ${tie!.july}`;
      low(a.length === 5 ? rate(ends.a) : "Withheld", a.length === 5 ? "inflation minus 0.21%" : held);
      high(b.length >= 5 ? rate(ends.b) : "Withheld", b.length >= 5 ? "inflation plus 0.78%" : held);
      gap("Withheld", "until the tie is settled");
      year("Withheld", "until the tie is settled");
      last("Withheld", "until the tie is settled");
      return;
    }
    const more = (ends.b - ends.a) / 10_000;
    finding(fig, `A *$${(start / 10_000).toFixed(2)}* rate from 2021 is *${rate(ends.a)}* under one index and *${rate(ends.b)}* under the other`);
    low(rate(ends.a), start === 50_000 ? "FERC’s order works this one out as $6.13941" : "inflation minus 0.21%");
    high(rate(ends.b), "inflation plus 0.78%");
    gap(`${fmt(more * 100, 2)}¢`, "a barrel, by June 30, 2025", "warn");
    const yearly = more * barrels.value * 1000 * 365;
    year(yearly >= 1e6 ? `$${fmt(yearly / 1e6, 2)} million` : usd(yearly * 100, 0), `on ${fmt(barrels.value)},000 barrels a day`, "warn");
    last(b.length === JULYS.length + 1 ? rate(b.at(-1)!) : "Withheld", "carried on to July 1, 2026");
  });
  const prior = range(fig, "prior", (v) => `$${(v / 100).toFixed(2)} a barrel`, draw);
  const barrels = range(fig, "barrels", (v) => `${v},000 a day`, draw);
  const cad = toggle(fig, "cad", draw);
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}

/* ---------- Invoices ---------- */

const BARRELS = 1_000_000;
const LIMIT = 14_184; // USD 0.0001 a barrel, the README's synthetic ceiling
const FILED = 125; // cents a barrel, the component this bill was made under

export function invoices(fig: HTMLElement) {
  const [ruler, tests] = [slot(fig, "ruler"), slot(fig, "tests")];
  let width = 0;
  const bar = (parts: [cents: number, tone: string][], of: number) => `<div class="split-bar">${parts.map(([c, tone]) => `<i class="${tone}" style="flex:${Math.max(0, c)}"></i>`).join("")}<i class="rest" style="flex:${Math.max(0, of - parts.reduce((n, p) => n + p[0], 0))}"></i></div>`;
  const test = (name: string, tone: string, number: string, says: string, graphic: string, key: string) =>
    `<section class="test ${tone}"><h4>${name}</h4><b>${number}</b><p>${says}</p>${graphic}<small>${key}</small></section>`;
  const draw = coalesce(() => {
    const cents = slider.value;
    const billed = cents * BARRELS;
    const allowed = LIMIT * (BARRELS / 100);
    const filed = FILED * BARRELS;
    const over = Math.max(0, billed - filed);
    const above = Math.max(0, billed - allowed);

    if (width) {
      const narrow = width < 560;
      const [lo, hi, l, r] = [118, 152, 6, width - 6];
      const x = (c: number) => l + ((c - lo) / (hi - lo)) * (r - l);
      const here = x(cents);
      const limit = LIMIT / 100;
      ruler.innerHTML = `<svg class="chart zones" viewBox="0 0 ${width} 128" role="img" aria-label="The billed rate of $${(cents / 100).toFixed(2)} against a filed rate of $1.25 and a ceiling of $1.4184">
<rect class="ok" x="${l}" y="46" width="${x(FILED) - l}" height="34"/><rect class="warn" x="${x(FILED)}" y="46" width="${x(limit) - x(FILED)}" height="34"/><rect class="bad" x="${x(limit)}" y="46" width="${r - x(limit)}" height="34"/>
<text class="zone" x="${(x(FILED) + x(limit)) / 2}" y="67" text-anchor="middle">${narrow ? "Over the filed rate" : "Under the ceiling, over the filed rate"}</text>
<path class="mark-line" d="M${x(FILED)} 40V90"/><text class="mark-text" x="${x(FILED)}" y="108" text-anchor="middle">Filed $1.25</text>
<path class="mark-line" d="M${x(limit)} 40V90"/><text class="mark-text" x="${x(limit)}" y="108" text-anchor="middle">Ceiling $1.4184</text>
<path class="needle" d="M${here} 34V84"/><g transform="translate(${Math.max(l + 46, Math.min(r - 46, here))} 0)"><rect class="tag" x="-46" y="4" width="92" height="28" rx="7"/><text class="tag-text" x="0" y="23" text-anchor="middle">$${(cents / 100).toFixed(2)}</text></g></svg>`;
    }

    // The README's settlement: $30,000 still open, a $20,000 credit, a $10,000 refund, the rest paid in cash.
    const [open, returned] = [3_000_000, 3_000_000];
    const back = Math.min(over, returned);
    const left = over - back;
    const held = Math.min(open, left);
    const paid = left - held;
    tests.innerHTML = [
      test("1. Ceiling", above ? "bad" : "ok", above ? usd(above, 0) : "Passes", above ? "over the most the index allows" : "below the most the index allows", bar([[Math.min(billed, allowed), "fill"], [above, "bad"]], 150 * BARRELS), "$1.4184 a barrel, a sample ceiling"),
      test("2. Component", over ? "bad" : billed < filed ? "warn" : "ok", over ? usd(over, 0) : billed < filed ? usd(filed - billed, 0) : "Matches", over ? "over the rate filed for this route and grade" : billed < filed ? "under the filed rate" : "the filed rate", bar([[Math.min(billed, filed), "fill"], [over, "bad"]], 150 * BARRELS), "$1.25 a barrel in the tariff"),
      test("3. Tickets", "warn", usd(400_000 * FILED, 0), "delivered and not billed yet", bar([[600_000, "fill"], [400_000, "warn"]], BARRELS), "600,000 of 1,000,000 barrels billed"),
      test("4. Payments", left ? "bad" : "ok", left ? usd(left, 0) : "Settled", left ? `still in question, ${usd(held, 0)} of it not paid yet` : "nothing left in question", bar([[back, "ok"], [held, "warn"], [paid, "bad"]], Math.max(over, 1)), over ? "Returned · held back · already paid" : "No amount was flagged"),
    ].join("");
    finding(
      fig,
      above ? `At $${(cents / 100).toFixed(2)} the bill is *${usd(above, 0)}* over the ceiling` : over ? `At $${(cents / 100).toFixed(2)} the bill is under the ceiling and *${usd(over, 0)}* over the filed rate` : billed < filed ? `At $${(cents / 100).toFixed(2)} the carrier has *underbilled by ${usd(filed - billed, 0)}*` : "At $1.25 the bill *matches the filed rate*",
    );
  });
  const slider = range(fig, "billed", (v) => `$${(v / 100).toFixed(2)} per barrel`, draw);
  onWidth(ruler, (w) => {
    width = w;
    draw();
  });
  draw();
}

/* ---------- Refund ---------- */

const START = "2027-01-01";
const DAYS = 500;
const DAILY = 100_000;
const CUTS = Array.from({ length: 24 }, (_, i) => new Date(Date.UTC(2027, i + 1, 0)).toISOString().slice(0, 10));
const day = (iso: string) => (Date.parse(iso) - Date.parse(START)) / 86_400_000;
const long = (iso: string) => new Date(iso + "T12:00Z").toLocaleDateString("en-US", { month: "long", day: "numeric", year: "numeric", timeZone: "UTC" });
const short = (iso: string) => new Date(iso + "T12:00Z").toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });

/**
 * Refund answers from web/engine, worked out in a thread of their own: one takes the engine about 60 ms on a fast
 * computer and several times that on a phone, and the slider and the page keep moving meanwhile. `told` hears each
 * answer with the settings it answers. An answer once given is kept, and only the latest question waits its turn.
 * Where no worker starts, the answers are worked out on the page's own thread instead.
 */
function refunds(told: (input: RefundInput, rows: RefundRow[]) => void, broke: (why: unknown) => void) {
  const kept = new Map<string, RefundRow[]>();
  let next: [key: string, input: RefundInput] | undefined;
  let flight: [key: string, input: RefundInput] | undefined;
  let worker: Worker | undefined;
  let here: Promise<Engine> | undefined;
  const answered = (data: Answered) => {
    const asked = flight!;
    flight = undefined;
    if ("rows" in data) {
      kept.set(data.id, data.rows);
      // Plenty for a reader's back and forth, without growing for as long as the page stays open.
      if (kept.size > 400) kept.delete(kept.keys().next().value!);
      told(asked[1], data.rows);
    } else broke("refused" in data ? data.refused : data.failed);
    send();
  };
  const alone = ([id, input]: [string, RefundInput]) =>
    (here ??= crates())
      .then((engine): Answered => {
        const got = attempt(() => engine.refund(input));
        return got instanceof Refused ? { id, refused: { code: got.code, why: got.message } } : { id, rows: got };
      })
      .catch((e): Answered => ({ id, failed: String(e) }))
      .then(answered);
  const send = () => {
    if (flight || !next) return;
    [flight, next] = [next, undefined];
    if (worker) worker.postMessage({ id: flight[0], wasm: ENGINE_URL, refund: flight[1] } satisfies Asked);
    else void alone(flight);
  };
  try {
    worker = new Worker(REFUND_URL, { type: "module" });
    worker.onmessage = ({ data }: MessageEvent<Answered>) => answered(data);
    worker.onerror = (e) => {
      console.warn("The refund reserve is worked out on the page's own thread", e.message);
      worker?.terminate();
      worker = undefined;
      if (flight) void alone(flight);
    };
  } catch (e) {
    console.warn("The refund reserve is worked out on the page's own thread", e);
  }
  return (input: RefundInput): RefundRow[] | undefined => {
    const key = JSON.stringify(input);
    const rows = kept.get(key);
    if (!rows && flight?.[0] !== key) {
      next = [key, input];
      send();
    }
    return rows;
  };
}

export async function refund(fig: HTMLElement) {
  const plot = slot(fig, "plot");
  const [showLow, showHigh, showDay] = [read(fig, "low"), read(fig, "high"), read(fig, "day")];
  let width = 0;
  /** The latest answer, with the settings it answers: the chart and its words always show one question. */
  let shown: { input: RefundInput; rows: RefundRow[] } | undefined;
  let drawn: [typeof shown, number] | undefined;
  const ask = refunds(
    (input, rows) => {
      shown = { input, rows };
      draw();
    },
    (why) => {
      console.error("The refund reserve did not work out", why);
      if (!shown) plot.innerHTML = `<p class="fallback">This figure didn’t load. Reloading the page usually fixes it.</p>`;
    },
  );
  const wanted = (): RefundInput => {
    const top = collected.value;
    if (final.value > top) final.set(top);
    // The high end of the settlement range sits halfway back to the collected rate.
    const [low, high] = [final.value, Math.round((final.value + top) / 2)];
    return { collected: top, low, high, daily: DAILY, bps: bps.value, reserve: Math.round(reserve.value * 1e6), from: START, days: DAYS, cuts: CUTS };
  };
  const draw = coalesce(() => {
    if (!width) return;
    const input = wanted();
    const answer = ask(input);
    if (answer) shown = { input, rows: answer };
    if (!shown || (drawn?.[0] === shown && drawn[1] === width)) return;
    drawn = [shown, width];
    const { input: { low, high, reserve: micro }, rows } = shown;
    const last = rows.at(-1)!;
    const cash = micro * 100;
    const max = Math.max(cash * 1.25, last.total_high * 1.12, 4e8);
    const narrow = width < 560;
    const [h, l, r, b, t] = [narrow ? 280 : 360, narrow ? 40 : 50, 12, 30, 20];
    const x = (d: number) => l + (d / day(CUTS.at(-1)!)) * (width - l - r);
    const y = (c: number) => h - b - (c / max) * (h - b - t);
    const line = (key: "total_low" | "total_high" | "principal_high"): [number, number][] => [[x(0), y(0)], ...rows.map((q): [number, number] => [x(day(q.cut)), y(q[key])])];
    const [lows, highs, principal] = [line("total_low"), line("total_high"), line("principal_high")];
    const step = max > 1.2e9 ? 4e8 : max > 6e8 ? 2e8 : 1e8;
    const ticks = Array.from({ length: Math.floor(max / step) + 1 }, (_, i) => i * step);
    const crossed = last.short_high;
    const end = x(DAYS);
    const area = (a: [number, number][], c: [number, number][]) => `${path(a)}${path([...c].reverse()).replace("M", "L")}Z`;
    plot.innerHTML = `<svg class="chart fan" viewBox="0 0 ${width} ${h}" role="img" aria-label="Range of refund owed over two years against a reserve of ${usd(cash, 0)}"><defs><linearGradient id="owed" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#ffb547" stop-opacity=".12"/><stop offset="1" stop-color="#ffb547" stop-opacity=".5"/></linearGradient><clipPath id="over"><rect x="0" y="0" width="${width}" height="${Math.max(0, y(cash))}"/></clipPath></defs>
<rect class="collecting" x="${l}" y="${t}" width="${end - l}" height="${h - b - t}"/>
${ticks.map((v) => `<path class="grid" d="M${l} ${y(v)}H${width - r}"/><text x="${l - 8}" y="${y(v) + 4}" text-anchor="end">$${v / 1e8}M</text>`).join("")}
${(narrow ? [0, 6, 12, 18] : [0, 3, 6, 9, 12, 15, 18, 21]).map((m) => `<text x="${x((m * 365.25) / 12)}" y="${h - 8}">${new Date(Date.UTC(2027, m, 15)).toLocaleDateString("en-US", { month: "short", timeZone: "UTC" })}${m % 12 ? "" : " " + (2027 + m / 12)}</text>`).join("")}
<path class="band" fill="url(#owed)" d="${area(highs, lows)}"/><path class="interest" d="${area(highs, principal)}"/><path class="excess" clip-path="url(#over)" d="${area(highs, lows)}"/>
<path class="edge" d="${path(highs)}"/><path class="edge low" d="${path(lows)}"/>
<path class="reserve" d="M${l} ${y(cash)}H${width - r}"/><text class="label reserve-text" x="${l + 8}" y="${y(cash) - 8}">Reserve, ${usd(cash, 0)}</text>
${narrow && y(cash) > h - b - 40 ? "" : `<text class="hint" x="${end - 8}" y="${h - b - 10}" text-anchor="end">${narrow ? "Collecting" : "Collecting the new rate"}</text>`}${narrow ? "" : `<text class="hint" x="${end + 8}" y="${h - b - 10}">Interest only</text>`}
${crossed ? `<g transform="translate(${x(day(crossed))} ${y(cash)})"><path class="post-line" d="M0 0V-46"/><g${x(day(crossed)) > width - 130 ? ' transform="translate(-118 0)"' : ""}><rect class="date" x="0" y="-70" width="118" height="26" rx="6"/><text class="date-text" x="59" y="-52" text-anchor="middle">${short(crossed)}</text></g><circle class="ping" r="5"/><circle r="5"/></g>` : ""}</svg>`;
    showLow(usd(last.total_low, 0), `${usd(last.interest_low, 0)} of it is interest, at ${high}¢ final`);
    showHigh(usd(last.total_high, 0), `${usd(last.interest_high, 0)} of it is interest, at ${low}¢ final`);
    if (crossed) showDay(short(crossed), last.short_low ? `Or ${short(last.short_low)} if the final rate lands high` : "Covered to the end of 2028 if the final rate lands high", "bad");
    else showDay("Covered", "At both ends of the range, to the end of 2028", "ok");
    finding(fig, crossed ? `At the ${low}¢ end of the range, the reserve falls short on *${long(crossed)}*` : `A ${usd(cash, 0)} reserve *covers the whole range* to the end of 2028`);
  });
  const collected = range(fig, "collected", (v) => `${v}¢ per Dth`, draw);
  const final = range(fig, "final", (v) => `${v}¢ per Dth`, draw);
  const bps = range(fig, "bps", (v) => `${(v / 100).toFixed(2)}% a year`, draw);
  const reserve = range(fig, "reserve", (v) => `$${v.toFixed(2)} million`, draw);
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}

/** Chapter 03: the index ceiling, the freight bill and the refund reserve. */
import { $, attempt, coalesce, crates, finding, fmt, onWidth, path, range, read, Refused, refusedCard, seg, signed, slot, usd } from "../client/lib";

/* ---------- Ceiling ---------- */

const rate = (units: number) => `$${(units / 10_000).toFixed(4)}`;

export async function ceiling(fig: HTMLElement) {
  const engine = await crates();
  const out = slot(fig, "out");
  let mode: "" | "tie" | "cad" = "";
  const draw = coalesce(() => {
    for (const b of fig.querySelectorAll<HTMLElement>("[data-do]")) b.setAttribute("aria-pressed", String(b.dataset.do === mode));
    const [units, by] = mode === "tie" ? [12_500, 1_014_040] : [prior.value, Number(year.value)];
    const answer = attempt(() => engine.ceiling(units, by, mode === "cad" ? "CAD" : "USD"));
    if (answer instanceof Refused) {
      finding(fig, "Canadian dollars times a US index is *refused*");
      out.innerHTML = refusedCard(answer.code, "Currency mismatch", "Last year’s ceiling is in Canadian dollars and the index applies to US dollars. The crate won’t convert it without a dated exchange rate that someone can check.");
      return;
    }
    // The page shows the exact product; the crate has already decided the answer.
    const product = BigInt(units) * BigInt(by);
    const whole = product / 1_000_000n;
    const part = product % 1_000_000n;
    const exact = (Number(whole) / 10_000).toFixed(4) + String(part).padStart(6, "0").replace(/0+$/, "");
    const at = Number(part) / 1_000_000;
    const [lo, hi] = [Number(whole), Number(whole) + 1];
    const picked = answer.single;
    const [w, l, r] = [600, 70, 530];
    const x = l + (r - l) * at;
    const to = picked === lo ? l : r;
    finding(fig, picked === null ? `${rate(lo)} or ${rate(hi)}: an exact tie has *no single answer*` : `A ${rate(units)} ceiling becomes *${rate(picked)}*`);
    out.innerHTML = `<div class="product"><div><small>Last year</small><b>${rate(units)}</b></div><i>×</i><div><small>Multiplier</small><b>${(by / 1e6).toFixed(6)}</b></div><i>=</i><div class="exact"><small>Exact product</small><b>$${exact}</b></div></div>
<svg class="chart zoom" viewBox="0 0 ${w} 176" role="img" aria-label="The exact product sits ${fmt(at * 100, 1)}% of the way from ${rate(lo)} to ${rate(hi)}">
<path class="cone" d="M${w / 2 - 3} 0h6L${r + 40} 58H${l - 40}z"/><path class="rule" d="M${l - 40} 96H${r + 40}"/>
${Array.from({ length: 11 }, (_, i) => `<path class="tick${i % 10 ? (i === 5 ? " half" : "") : " end"}" d="M${l + ((r - l) * i) / 10} ${i % 10 ? 90 : 78}V${i % 10 ? 102 : 114}"/>`).join("")}
<text class="tie" x="${(l + r) / 2}" y="122" text-anchor="middle">halfway</text>
<g class="end-label${picked === lo ? " on" : ""}"><text x="${l}" y="148" text-anchor="middle">${rate(lo)}</text></g><g class="end-label${picked === hi ? " on" : ""}"><text x="${r}" y="148" text-anchor="middle">${rate(hi)}</text></g>
${picked === null ? `<path class="hop" d="M${x} 84Q${(x + l) / 2} 44 ${l} 74"/><path class="hop" d="M${x} 84Q${(x + r) / 2} 44 ${r} 74"/>` : `<path class="hop" d="M${x} 84Q${(x + to) / 2} ${84 - Math.min(44, Math.abs(x - to) * 0.4 + 10)} ${to} 74"/>`}
<circle class="here" cx="${x}" cy="96" r="8"/></svg>
<div class="reads three"><div class="read" data-tone="${picked === null ? "warn" : ""}"><small>This year’s ceiling</small><b>${picked === null ? "Withheld" : rate(picked)}</b><span>${picked === null ? "The tariff has to say which way a tie goes" : "per barrel"}</span></div><div class="read"><small>Change</small><b>${picked === null ? "Withheld" : signed(picked - units, (v) => usd(v / 100, 4))}</b><span>${picked === null ? "Until the tie is settled" : `${usd((picked - units) * 10_000, 0)} on a million barrels`}</span></div><div class="read"><small>Distance from a tie</small><b>${fmt(Math.abs(at - 0.5) * 100, 1)}%</b><span>of a step. Fingerprint <code>${answer.fingerprint.slice(0, 10)}…</code></span></div></div>`;
  });
  const reset = () => {
    mode = "";
    draw();
  };
  const prior = range(fig, "prior", (v) => `${rate(v)} per barrel`, reset);
  const year = seg(fig, "year", reset);
  fig.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLElement>("[data-do]");
    if (!b) return;
    mode = mode === b.dataset.do ? "" : (b.dataset.do as typeof mode);
    draw();
  });
  draw();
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
<text class="zone" x="${(x(FILED) + x(limit)) / 2}" y="67" text-anchor="middle">${narrow ? "Passes, still wrong" : "Clears the ceiling, over the filed rate"}</text>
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
      test("1. Ceiling", above ? "bad" : "ok", above ? usd(above, 0) : "Passes", above ? "over the most the index allows" : "below the most the index allows", bar([[Math.min(billed, allowed), "fill"], [above, "bad"]], 150 * BARRELS), "$1.4184 a barrel, a synthetic ceiling"),
      test("2. Component", over ? "bad" : billed < filed ? "warn" : "ok", over ? usd(over, 0) : billed < filed ? usd(filed - billed, 0) : "Matches", over ? "over the rate filed for this route and grade" : billed < filed ? "under the filed rate" : "the filed rate", bar([[Math.min(billed, filed), "fill"], [over, "bad"]], 150 * BARRELS), "$1.25 a barrel in the tariff"),
      test("3. Tickets", "warn", usd(400_000 * FILED, 0), "delivered and not billed yet", bar([[600_000, "fill"], [400_000, "warn"]], BARRELS), "600,000 of 1,000,000 barrels billed"),
      test("4. Payments", left ? "bad" : "ok", left ? usd(left, 0) : "Settled", left ? `still in question, ${usd(held, 0)} of it before it’s paid` : "nothing left in question", bar([[back, "ok"], [held, "warn"], [paid, "bad"]], Math.max(over, 1)), over ? "Returned · held back · already paid" : "No amount was flagged"),
    ].join("");
    finding(
      fig,
      above ? `At $${(cents / 100).toFixed(2)} the bill is *${usd(above, 0)}* over the ceiling` : over ? `At $${(cents / 100).toFixed(2)} the bill passes the ceiling and is *${usd(over, 0)}* over the filed rate` : billed < filed ? `At $${(cents / 100).toFixed(2)} the carrier has *underbilled by ${usd(filed - billed, 0)}*` : "At $1.25 the bill *matches the filed rate*",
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

export async function refund(fig: HTMLElement) {
  const engine = await crates();
  const plot = slot(fig, "plot");
  const [showLow, showHigh, showDay] = [read(fig, "low"), read(fig, "high"), read(fig, "day")];
  let width = 0;
  const draw = coalesce(() => {
    if (!width) return;
    const top = collected.value;
    if (final.value > top) final.set(top);
    // The high end of the settlement range sits halfway back to the collected rate.
    const [low, high] = [final.value, Math.round((final.value + top) / 2)];
    const rows = engine.refund({ collected: top, low, high, daily: DAILY, bps: bps.value, reserve: Math.round(reserve.value * 1e6), from: START, days: DAYS, cuts: CUTS });
    const last = rows.at(-1)!;
    const cash = reserve.value * 1e8;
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
<text class="hint" x="${end - 8}" y="${h - b - 10}" text-anchor="end">${narrow ? "Collecting" : "Collecting the new rate"}</text>${narrow ? "" : `<text class="hint" x="${end + 8}" y="${h - b - 10}">Interest only</text>`}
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

/** Chapter 03: the index ceiling, the freight bill and the refund reserve. */
import { $, attempt, coalesce, crates, fmt, onWidth, path, range, read, Refused, refusedCard, seg, signed, slot, usd } from "../client/lib";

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
    out.innerHTML = `<div class="ceiling-out"><small>${picked === null ? "No single answer" : "This year’s ceiling"}</small><p class="figure-number">${picked === null ? `${rate(answer.lower)} or ${rate(answer.upper)}` : `${rate(picked)} <small>per barrel</small>`}</p>
<div class="between" style="--at:${at}"><span class="${picked === lo ? "on" : ""}">${rate(lo)}</span><i></i><span class="${picked === hi ? "on" : ""}">${rate(hi)}</span></div>
<dl class="lines"><div><dt>Exact product</dt><dd>$${exact}</dd></div><div><dt>Rounding</dt><dd>${picked === null ? "Exactly halfway. Both neighbors are kept and the rule for ties has to come from the tariff." : `Once, to the nearest hundredth of a cent. ${fmt(Math.abs(at - 0.5) * 100, 1)}% of a step from a tie.`}</dd></div><div><dt>Change</dt><dd>${picked === null ? "Withheld" : `${signed(picked - units, (v) => usd(v / 100, 4))} per barrel, or ${usd((picked - units) * 10_000, 0)} on a million barrels`}</dd></div><div><dt>Fingerprint</dt><dd><code>${answer.fingerprint.slice(0, 20)}…</code></dd></div></dl></div>`;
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
  const out = slot(fig, "out");
  const bar = (label: string, cents: number, of: number, tone: string, note = "") =>
    `<li class="${tone}"><span>${label}</span><i style="--w:${Math.max(0, Math.min(1, cents / of))}"></i><b>${usd(cents, 0)}</b>${note ? `<small>${note}</small>` : ""}</li>`;
  const draw = coalesce(() => {
    const billed = Math.round(slider.value * BARRELS);
    const allowed = LIMIT * (BARRELS / 100);
    const filed = FILED * BARRELS;
    const over = Math.max(0, billed - filed);
    const top = 150 * BARRELS;
    let bars = "";
    let verdict = "";
    if (check.value === "ceiling") {
      const above = Math.max(0, billed - allowed);
      bars = bar("Billed", billed, top, above ? "bad" : "") + bar("Most the ceiling allows", allowed, top, "ref", "at $1.4184 a barrel");
      verdict = above ? `<strong>${usd(above, 0)} above the ceiling.</strong> Worth a question to the carrier.` : `<strong>Under the ceiling.</strong> On this test alone the bill would pass.`;
    } else if (check.value === "component") {
      bars = bar("Billed", billed, top, over ? "bad" : "") + bar("At the filed component", filed, top, "ref", "$1.25 a barrel for this route and grade");
      verdict = over
        ? `<strong>${usd(over, 0)} above the filed rate</strong>${billed <= allowed ? ", on a bill that passes the ceiling" : ""}.`
        : billed < filed
          ? `<strong>${usd(filed - billed, 0)} below the filed rate.</strong> The carrier may want to know.`
          : `<strong>Matches the filed rate.</strong>`;
    } else if (check.value === "tickets") {
      const partial = Math.round(slider.value * 600_000);
      const gap = filed - Math.min(partial, FILED * 600_000);
      bars = bar("Billed so far", partial, top, "", "for 600,000 of the barrels") + bar("Delivered, by ticket", filed, top, "ref", "1,000,000 barrels at $1.25") + bar("Not yet billed", gap, top, "warn");
      verdict = `<strong>${usd(gap, 0)} of delivered freight has no matching bill.</strong> This check is for the carrier’s own billing desk.`;
    } else {
      // The README's settlement: $30,000 still open, a $20,000 credit, a $10,000 refund, the rest paid in cash.
      const [open, credit, refund] = [3_000_000, 2_000_000, 1_000_000];
      const left = Math.max(0, over - credit - refund);
      const inOpen = Math.min(open, left);
      bars = bar("Flagged on the bill", over, 25 * BARRELS, over ? "bad" : "") + bar("Already credited or refunded", Math.min(over, credit + refund), 25 * BARRELS, "") + bar("In cash already paid", left - inOpen, 25 * BARRELS, left - inOpen ? "bad" : "") + bar("In the part still unpaid", inOpen, 25 * BARRELS, inOpen ? "warn" : "");
      verdict = left ? `<strong>${usd(left, 0)} is still in question</strong>, and ${usd(inOpen, 0)} of it can be held before it’s paid.` : `<strong>Nothing is left in question.</strong>`;
    }
    out.innerHTML = `<ul class="bars">${bars}</ul><p class="says">${verdict}</p>`;
  });
  const slider = range(fig, "billed", (v) => `$${(v / 100).toFixed(2)} per barrel`, draw);
  const check = seg(fig, "check", draw);
  draw();
}

/* ---------- Refund ---------- */

const START = "2027-01-01";
const DAYS = 500;
const DAILY = 100_000;
const CUTS = Array.from({ length: 24 }, (_, i) => new Date(Date.UTC(2027, i + 1, 0)).toISOString().slice(0, 10));
const day = (iso: string) => (Date.parse(iso) - Date.parse(START)) / 86_400_000;
const long = (iso: string) => new Date(iso + "T12:00Z").toLocaleDateString("en-US", { month: "long", day: "numeric", year: "numeric", timeZone: "UTC" });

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
    const max = Math.max(cash * 1.2, last.total_high * 1.12, 4e8);
    const [h, l, r, b, t] = [width < 560 ? 260 : 340, 46, 14, 28, 18];
    const x = (d: number) => l + (d / day(CUTS.at(-1)!)) * (width - l - r);
    const y = (c: number) => h - b - (c / max) * (h - b - t);
    const lows: [number, number][] = [[x(0), y(0)], ...rows.map((q): [number, number] => [x(day(q.cut)), y(q.total_low)])];
    const highs: [number, number][] = [[x(0), y(0)], ...rows.map((q): [number, number] => [x(day(q.cut)), y(q.total_high)])];
    const step = max > 1.2e9 ? 4e8 : max > 6e8 ? 2e8 : 1e8;
    const ticks = Array.from({ length: Math.floor(max / step) + 1 }, (_, i) => i * step);
    const crossed = last.short_high;
    const end = x(DAYS);
    plot.innerHTML = `<svg class="chart" viewBox="0 0 ${width} ${h}" role="img" aria-label="Range of refund owed over two years against a reserve of ${usd(cash, 0)}">
${ticks.map((v) => `<path class="grid" d="M${l} ${y(v)}H${width - r}"/><text x="${l - 8}" y="${y(v) + 4}" text-anchor="end">$${v / 1e8}M</text>`).join("")}
${(width < 560 ? [0, 6, 12, 18] : [0, 3, 6, 9, 12, 15, 18, 21]).map((m) => `<text x="${x((m * 365.25) / 12)}" y="${h - 6}">${new Date(Date.UTC(2027, m, 15)).toLocaleDateString("en-US", { month: "short", timeZone: "UTC" })}${m % 12 ? "" : " " + (2027 + m / 12)}</text>`).join("")}
<path class="stop" d="M${end} ${t}V${h - b}"/><text class="hint" x="${end - 6}" y="${t + 10}" text-anchor="end">Collections end</text>
<path class="band" d="${path(highs)}${path([...lows].reverse()).replace("M", "L")}Z"/><path class="edge" d="${path(highs)}"/><path class="edge low" d="${path(lows)}"/>
<path class="reserve" d="M${l} ${y(cash)}H${width - r}"/><text class="label" x="${l + 8}" y="${y(cash) - 8}">Reserve</text>
${crossed ? `<g transform="translate(${x(day(crossed))} ${y(cash)})"><path class="post-line" d="M0 0V-44"/><path class="pennant" d="M0-44h${width < 560 ? 86 : 96}l-6 9 6 9H0z"/><text class="pennant-text" x="8" y="-30">${new Date(crossed + "T12:00Z").toLocaleDateString("en-US", { month: "short", day: "numeric", year: "2-digit", timeZone: "UTC" }).replace(", ", " ’")}</text><circle r="5"/></g>` : ""}</svg>`;
    showLow(usd(last.total_low, 0), `${usd(last.interest_low, 0)} of it is interest, at ${high}¢ final`);
    showHigh(usd(last.total_high, 0), `${usd(last.interest_high, 0)} of it is interest, at ${low}¢ final`);
    if (crossed) showDay(long(crossed), last.short_low ? `Or ${long(last.short_low)} if the final rate lands high` : "Covered to the end of 2028 if the final rate lands high", "bad");
    else showDay("Not by the end of 2028", "The reserve covers both ends of the range", "ok");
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

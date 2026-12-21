/** Chapter 08: a week on the gas desk. The game is the page's own; the fingerprint is the project's. */
import { $, crates, finding, fmt, slot, usd } from "../client/lib";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const FULL = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const SHORT = 300; // cents per Dth bought at the last minute
const LONG = 100; // cents per Dth left over
const TOP = 70_000; // the top of the chart, Dth
const burn = (temp: number) => Math.max(8_000, Math.round((20_000 + Math.max(0, 55 - temp) * 900) / 100) * 100);
const cost = (nominated: number, used: number) => (nominated < used ? (used - nominated) * SHORT : (nominated - used) * LONG);

interface Day {
  forecast: number;
  actual?: number;
  used?: number;
  yours?: number;
  print?: string;
}
type Player = "you" | "forecast" | "yesterday";
const NAMES: Record<Player, string> = { you: "You", forecast: "Nominate the forecast", yesterday: "Repeat yesterday’s burn" };
const RULES = { forecast: "Nominating the forecast", yesterday: "Repeating yesterday’s burn" };

/** A normal draw from the browser's own random source, made only when the day is settled. */
function bell() {
  const [a, b] = crypto.getRandomValues(new Uint32Array(2));
  return Math.sqrt(-2 * Math.log((a! + 1) / 4294967297)) * Math.cos((2 * Math.PI * b!) / 4294967296);
}

export async function desk(fig: HTMLElement) {
  const engine = await crates();
  const game = slot(fig, "game");
  let days: Day[] = [];
  let last = burn(38);
  let totals: Record<Player, number>;
  const start = () => {
    let t = 38;
    days = DAYS.map(() => {
      t = Math.max(12, Math.min(56, t + bell() * 6 - (t - 36) * 0.25));
      return { forecast: Math.round(t) };
    });
    last = burn(38);
    totals = { you: 0, forecast: 0, yesterday: 0 };
    draw(true);
  };

  const chart = (now: number, nominated: number) =>
    `<div class="week">${days
      .map((d, i) => {
        const settled = d.used !== undefined;
        const yours = settled ? d.yours! : i === now ? nominated : 0;
        const tone = settled ? (d.yours! < d.used! ? "short" : "long") : "";
        const low = burn(d.forecast + 5) / TOP;
        const high = burn(d.forecast - 5) / TOP;
        return `<div class="day ${i === now ? "now" : ""} ${tone}"><span class="deg">${settled ? d.actual : d.forecast}°<small>${settled ? "actual" : "forecast"}</small></span><div class="column"><i class="burn" style="--v:${settled ? d.used! / TOP : burn(d.forecast) / TOP}" data-kind="${settled ? "used" : "expected"}"></i>${settled ? `<i class="miss" style="--a:${Math.min(d.yours!, d.used!) / TOP};--b:${Math.abs(d.yours! - d.used!) / TOP}"></i>` : `<i class="spread" style="--a:${low};--b:${high - low}"></i>`}${yours ? `<i class="nom" style="--v:${yours / TOP}"></i>` : ""}</div><b>${DAYS[i]}</b><small class="cost">${settled ? usd(cost(d.yours!, d.used!), 0) : "&nbsp;"}</small></div>`;
      })
      .join("")}</div>`;
  const board = () => {
    const rows = (Object.keys(NAMES) as Player[]).sort((a, b) => totals[a] - totals[b]);
    const most = Math.max(1, ...Object.values(totals));
    return `<ol class="board" aria-label="Cost so far">${rows.map((p) => `<li class="${p}" style="--w:${totals[p] / most}"><span>${NAMES[p]}</span><b>${usd(totals[p], 0)}</b></li>`).join("")}</ol>`;
  };
  const verdict = () => {
    const rows = (Object.keys(NAMES) as Player[]).sort((a, b) => totals[a] - totals[b]);
    const place = rows.indexOf("you");
    const lead = totals[rows[place === 0 ? 1 : 0]!] - totals.you;
    const rival = RULES[rows[place === 0 ? 1 : 0] === "yesterday" ? "yesterday" : "forecast"];
    finding(fig, lead === 0 ? `${rival} would have *cost the same*` : lead > 0 ? `You beat both rules by *${usd(lead, 0)}*` : `${rival} beat you by *${usd(-lead, 0)}*`);
    return `<p class="says">${lead > 0 ? "One week is luck as easily as skill. The planned gym runs many worlds before it reports a score." : "Being short costs three times what being long does. Try leaning a little above the forecast."}</p>`;
  };

  let nominated = 0;
  function draw(fresh = false) {
    const now = days.findIndex((d) => d.used === undefined);
    const done = now < 0;
    if (fresh || !done) nominated = done ? 0 : burn(days[now]!.forecast);
    const prior = done ? days.at(-1)! : days[now - 1];
    if (!done) finding(fig, `Day ${now + 1} of 7: *nominate ${FULL[now]}’s gas*`);
    game.innerHTML = `<div class="desk"><div class="desk-main">${chart(now, nominated)}<ul class="legend"><li class="k-burn">Gas the plant burned</li><li class="k-expect">Expected, with a 5° miss either way</li><li class="k-nom">Your nomination</li></ul></div><div class="desk-side">${
      done
        ? `${verdict()}<button type="button" class="btn go sm" data-do="again">Play another week</button>`
        : `<p class="ask-day"><small>${FULL[now]}</small><b>${days[now]!.forecast}°F</b> forecast. The plant would burn about <b>${fmt(burn(days[now]!.forecast))} Dth</b>.</p><label class="range" data-range="nom"><span><b>Your nomination</b><output></output></span><input type="range" min="10000" max="66000" step="500" value="${Math.round(nominated / 500) * 500}" aria-label="Your nomination"></label><button type="button" class="btn go sm" data-do="lock">Lock it in</button>`
    }<p class="locked" aria-live="polite">${
      prior?.print
        ? `${DAYS[days.indexOf(prior)]}: you locked <b>${fmt(prior.yours!)}</b> as <code>${prior.print.slice(0, 10)}…</code>. It was ${prior.actual}° and the plant burned <b>${fmt(prior.used!)}</b>.`
        : "The weather is drawn after you lock."
    }</p>${board()}</div></div>`;
    if (done) return;
    const input = $<HTMLInputElement>(game, "input");
    const out = $<HTMLOutputElement>(game, "output");
    const paint = () => {
      nominated = Number(input.value);
      const text = `${fmt(nominated)} Dth`;
      out.textContent = text;
      input.setAttribute("aria-valuetext", text);
      input.style.setProperty("--p", `${((nominated - 10_000) / 56_000) * 100}%`);
      $(game, ".day.now .nom").style.setProperty("--v", String(nominated / TOP));
    };
    input.addEventListener("input", paint);
    paint();
  }
  game.addEventListener("click", (e) => {
    const what = (e.target as Element).closest<HTMLElement>("[data-do]")?.dataset.do;
    if (what === "again") {
      start();
      $(game, "input").focus({ preventScroll: true });
    }
    if (what !== "lock") return;
    const i = days.findIndex((d) => d.used === undefined);
    const day = days[i]!;
    // The nomination is fingerprinted first; the weather is drawn after it.
    day.yours = nominated;
    day.print = engine.digest(`${DAYS[i]} ${nominated} Dth`);
    day.actual = Math.round(day.forecast + bell() * 4);
    day.used = burn(day.actual);
    totals.you += cost(nominated, day.used);
    totals.forecast += cost(burn(day.forecast), day.used);
    totals.yesterday += cost(last, day.used);
    last = day.used;
    draw();
    $(game, "[data-do]").focus({ preventScroll: true });
  });
  start();
}

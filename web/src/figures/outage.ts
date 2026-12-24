/** Chapter 04: a compressor station stops, and the gas already in the pipe feeds the city until the pressure gives out. */
import type { HydroDay } from "../client/engine";
import { $, attempt, clamp, coalesce, crates, esc, finding, fmt, loop, mix, onWidth, path, range, read, reduced, Refused, refusedCard, slot } from "../client/lib";

/* The line: 124 miles of 36-inch pipe, a station halfway, and a place to read the pressure every 12.4 miles. */
const PSI = 6_894.757293168;
const pascals = (psi: number) => (psi + 14.696) * PSI;
const gauge = (pa: number) => pa / PSI - 14.696;
const MILES = 200 / 1.609344;
const [SUPPLY, CONTRACT, STOP] = [1000, 700, 2];
/** Kilograms in a million cubic feet of this gas, at 60 °F and 14.73 psi. */
const MMCF = ((1e6 * 0.0283168466 * 101_559.8) / (8.314462618 * 288.7056)) * 0.0174;
const HALF = [0, 1, 2, 3, 4, 5];

export function line(hours: number, take: number) {
  const pipe = (half: string, k: number) => `pipe ${half}${k}-${k + 1} ${half}${k} ${half}${k + 1} length_m=20000 bore_m=0.8763 roughness_m=1.5e-5 cells=2`;
  const lengths = HALF.slice(1).map((k) => k - 1);
  return [
    "system SAMPLE-LINE",
    "gas molar_mass_kg_mol=0.0174 temperature_k=288.15 viscosity_pa_s=1.1e-5 z=0.88",
    `place a0 pressure_pa=${pascals(SUPPLY)}`,
    ...HALF.slice(1).map((k) => `place a${k}`),
    ...HALF.slice(0, 5).map((k) => `place b${k}`),
    `place b5 take_kg_s=${(take * MMCF) / 86_400} floor_pa=${pascals(CONTRACT)}`,
    ...lengths.map((k) => pipe("a", k)),
    `station halfway a5 b0 outlet_pa=${pascals(SUPPLY)} power_w=8.0e6`,
    ...lengths.map((k) => pipe("b", k)),
    "run hours=24",
    ...(hours ? [`at ${STOP} stop halfway`, `at ${STOP + hours} start halfway`] : []),
  ].join("\n");
}

/** The time of day, `h` hours into a gas day that starts at 9 a.m. */
function clock(h: number) {
  const minutes = Math.round((9 + h) * 60) % 1440;
  const [hour, minute] = [Math.floor(minutes / 60), minutes % 60];
  return `${hour % 12 || 12}${minute ? ":" + String(minute).padStart(2, "0") : ""} ${hour < 12 ? "a.m." : "p.m."}`;
}
export const spell = (hours: number) => {
  const minutes = Math.round(hours * 60);
  const [h, m] = [Math.floor(minutes / 60), minutes % 60];
  return [h ? `${h} ${h === 1 ? "hour" : "hours"}` : "", m ? `${m} ${m === 1 ? "minute" : "minutes"}` : ""].filter(Boolean).join(" ") || "0 hours";
};

interface Day {
  hours: number[];
  /** Gauge pressure at each place, by step. */
  places: number[][];
  miles: number[];
  low: { psi: number; at: number };
  /** When the city first falls below its contract pressure. */
  below: number | null;
  drawn: number;
}

export function shaped(d: HydroDay): Day {
  const hours = d.linepack_kg.map(([hour]) => hour);
  const places = d.pressures_pa.map(([, all]) => all.map(gauge));
  const city = places.at(-1)!;
  const low = city.reduce((best, psi, i) => (psi < city[best]! ? i : best), 0);
  const first = city.findIndex((psi) => psi < CONTRACT);
  const packs = d.linepack_kg.map(([, kg]) => kg);
  return {
    hours,
    places,
    miles: [...HALF, ...HALF.map((k) => k + 5)].map((k) => (k / 10) * MILES),
    low: { psi: city[low]!, at: hours[low]! },
    below: first < 0 ? null : first === 0 ? 0 : mix(hours[first - 1]!, hours[first]!, (city[first - 1]! - CONTRACT) / (city[first - 1]! - city[first]!)),
    drawn: (packs[0]! - Math.min(...packs)) / MMCF,
  };
}

export async function outage(fig: HTMLElement) {
  const engine = await crates();
  const plot = slot(fig, "plot");
  const reads = { below: read(fig, "below"), low: read(fig, "low"), drawn: read(fig, "drawn") };
  const button = $<HTMLButtonElement>(fig, '[data-do="play"]');
  let day: Day | undefined;
  let width = 0;
  let paint = () => {};
  let rest = 0; // seconds to hold at the end of the day before it plays again
  let shown = 0; // hours into the day; the slider only shows it, rounded to its own steps

  /** Pressures along the line at the time shown. */
  const now = (d: Day, t: number) => {
    const next = d.hours.findIndex((h) => h >= t);
    const after = next < 0 ? d.hours.length - 1 : Math.max(1, next);
    const [h0, h1] = [d.hours[after - 1]!, d.hours[after]!];
    const share = h1 > h0 ? clamp((t - h0) / (h1 - h0), 0, 1) : 1;
    return d.places.map((all) => mix(all[after - 1]!, all[after]!, share));
  };

  const draw = () => {
    const d = day;
    if (!width || !d) return;
    const narrow = width < 620;
    const [l, r] = [narrow ? 6 : 14, narrow ? 6 : 14];
    const [top, tall, pipe] = [34, narrow ? 170 : 220, narrow ? 18 : 24];
    const [lowest, highest] = [Math.min(450, d.low.psi - 30), SUPPLY + 40];
    const x = (mile: number) => l + (mile / MILES) * (width - l - r);
    const y = (psi: number) => top + ((highest - psi) / (highest - lowest)) * tall;
    const base = top + tall;
    const [chart, deep] = [base + pipe + 78, narrow ? 116 : 130];
    const [cityLow, cityHigh] = [Math.min(d.low.psi, CONTRACT) - 40, Math.max(...d.places.at(-1)!, CONTRACT) + 40];
    const u = (h: number) => l + (h / 24) * (width - l - r);
    const v = (psi: number) => chart + ((cityHigh - psi) / (cityHigh - cityLow)) * deep;
    const profile = (all: number[]) => all.map((psi, i): [number, number] => [x(d.miles[i]!), y(psi)]);
    const city = d.places.at(-1)!;
    const curve = path(d.hours.map((h, i): [number, number] => [u(h), v(city[i]!)]));
    const stopped = hours.value;
    const foot = chart + deep;
    plot.innerHTML = `<svg class="chart outage" viewBox="0 0 ${width} ${foot + 26}" role="img" aria-label="Pressure along the line at the time shown, above the city’s pressure through the day">
<defs><linearGradient id="outage-fill" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3fd9c7" stop-opacity=".42"/><stop offset="1" stop-color="#3fd9c7" stop-opacity=".04"/></linearGradient>
<linearGradient id="outage-pipe" gradientUnits="userSpaceOnUse" x1="${x(0)}" x2="${x(MILES)}" y1="0" y2="0">${d.miles.map((m) => `<stop offset="${m / MILES}"/>`).join("")}</linearGradient>
<clipPath id="outage-short"><rect x="0" y="${v(CONTRACT)}" width="${width}" height="${foot - v(CONTRACT)}"/></clipPath></defs>
<text class="label" x="${l}" y="16">Pressure along the line</text><text class="time" x="${width - r}" y="18" text-anchor="end" data-part="time"></text>
<path class="under-line" data-part="fill" fill="url(#outage-fill)"/>
${stopped ? `<path class="usual" d="${path(profile(d.places.map((all) => all[0]!)))}"/><text class="hint" x="${x(MILES / 2) + 8}" y="${y(SUPPLY) - 7}">Before the stop</text>` : ""}
<path class="contract" d="M${x(0)} ${y(CONTRACT)}H${x(MILES)}"/><text class="contract-text" x="${x(0) + 10}" y="${y(CONTRACT) - 8}">City’s contract, ${CONTRACT} psi</text>
<path class="press" data-part="line"/>
<rect class="pipe" x="${x(0)}" y="${base + 8}" width="${x(MILES) - x(0)}" height="${pipe}" rx="${pipe / 2}" fill="url(#outage-pipe)"/>
<g class="unit" data-part="unit"><circle cx="${x(MILES / 2)}" cy="${base + 8 + pipe / 2}" r="${pipe * 0.86}"/><path d="M${x(MILES / 2) - pipe * 0.3} ${base + 8 + pipe * 0.1}L${x(MILES / 2) + pipe * 0.42} ${base + 8 + pipe / 2}L${x(MILES / 2) - pipe * 0.3} ${base + 8 + pipe * 0.9}Z"/></g>
<text class="hint" x="${x(0)}" y="${base + pipe + 34}">Supply, ${fmt(SUPPLY)} psi</text><text class="state" x="${x(MILES / 2)}" y="${base + pipe + 40}" text-anchor="middle" data-part="state"></text><text class="hint" x="${x(MILES)}" y="${base + pipe + 34}" text-anchor="end">City, mile ${fmt(MILES)}</text>
<text class="label" x="${l}" y="${chart - 12}">At the city, 9 a.m. to 9 a.m.</text>
${stopped ? `<rect class="off" x="${u(STOP)}" y="${chart}" width="${u(STOP + stopped) - u(STOP)}" height="${deep}" rx="4"/>` : ""}
<path class="short" clip-path="url(#outage-short)" d="${curve}V${v(CONTRACT)}H${u(0)}Z"/><path class="contract" d="M${u(0)} ${v(CONTRACT)}H${u(24)}"/><path class="press thin" d="${curve}"/>
<path class="cursor" data-part="cursor"/><circle class="dot" r="6" data-part="dot"/><text class="dot-text" data-part="dot-text"></text>
${[0, 6, 12, 18, 24].map((h) => `<text class="hint" x="${u(h)}" y="${foot + 20}" text-anchor="${h === 0 ? "start" : h === 24 ? "end" : "middle"}">${clock(h)}</text>`).join("")}
<rect class="touch" x="${u(0)}" y="${chart}" width="${u(24) - u(0)}" height="${deep}" data-part="touch"/></svg>`;

    const part = (name: string) => $<SVGElement>(plot, `[data-part="${name}"]`);
    const [time, fill, press, unit, state, cursor, dot, says] = ["time", "fill", "line", "unit", "state", "cursor", "dot", "dot-text"].map(part) as SVGElement[];
    const stops = [...plot.querySelectorAll<SVGStopElement>("#outage-pipe stop")];
    paint = () => {
      const t = shown;
      const all = now(d, t);
      const drawn = path(profile(all));
      press!.setAttribute("d", drawn);
      fill!.setAttribute("d", `${drawn}V${base}H${x(0)}Z`);
      // The pipe is brightest where the most gas is packed.
      stops.forEach((s, i) => s.setAttribute("stop-color", `rgb(63 217 199 / ${clamp(0.12 + ((all[i]! - 400) / 620) * 0.88, 0.12, 1).toFixed(3)})`));
      const off = stopped > 0 && t >= STOP && t < STOP + stopped;
      unit!.classList.toggle("is-off", off);
      state!.classList.toggle("is-off", off);
      state!.textContent = off ? "Stopped" : "Running";
      time!.textContent = clock(t);
      const psi = all.at(-1)!;
      const [cx, cy] = [u(t), v(psi)];
      cursor!.setAttribute("d", `M${cx} ${chart}V${foot}`);
      dot!.setAttribute("cx", String(cx));
      dot!.setAttribute("cy", String(cy));
      dot!.classList.toggle("is-short", psi < CONTRACT);
      const left = cx > width * 0.72;
      says!.setAttribute("x", String(cx + (left ? -12 : 12)));
      says!.setAttribute("y", String(Math.max(chart + 14, cy - 12)));
      says!.setAttribute("text-anchor", left ? "end" : "start");
      says!.textContent = `${fmt(psi)} psi`;
    };
    const touch = part("touch");
    const scrub = (e: PointerEvent) => {
      const box = touch.getBoundingClientRect();
      stop();
      show(clamp(((e.clientX - box.left) / box.width) * 24, 0, 24));
      paint();
    };
    touch.addEventListener("pointerdown", (e) => {
      touch.setPointerCapture(e.pointerId);
      scrub(e);
    });
    touch.addEventListener("pointermove", (e) => {
      if (touch.hasPointerCapture(e.pointerId)) scrub(e);
    });
    paint();
  };

  const solve = coalesce(() => {
    const got = attempt(() => engine.hydroDay(line(hours.value, take.value)));
    if (got instanceof Refused) {
      day = undefined;
      paint = () => {};
      plot.innerHTML = refusedCard(got.code, "This day can’t be run", esc(got.message));
      finding(fig, "This day is *refused*");
      return;
    }
    const d = (day = shaped(got));
    const wait = d.below === null ? null : d.below - STOP;
    if (!hours.value) finding(fig, `With the station running, the city gets *${fmt(d.low.psi)} psi* all day`);
    else if (wait === null) finding(fig, `Stop the station for ${spell(hours.value)} and *the city never notices*: the pipe holds enough gas`);
    else if (d.below === 0) finding(fig, `The city is below its contract pressure *before the station stops*`);
    else finding(fig, `Stop the station and the city drops below its contract pressure *${spell(wait)}* later`);
    reads.below(d.below === null ? "Never" : clock(d.below), wait === null ? "It gets what it was promised" : d.below === 0 ? "from the start" : `${spell(wait)} after the stop`, d.below === null ? "ok" : "bad");
    reads.low(`${fmt(d.low.psi)} psi`, hours.value ? `at ${clock(d.low.at)}` : "all day");
    if (hours.value) reads.drawn(`${fmt(d.drawn)} million ft³`, "that was already in the line");
    else reads.drawn("None", "Supply keeps up with the city");
    // A still picture shows the moment that matters most.
    if (!film.running) show(d.low.at);
    draw();
  });

  const hours = range(fig, "hours", (v) => (v ? spell(v) : "Not at all"), solve);
  const take = range(fig, "take", (v) => `${fmt(v)} million ft³ a day`, solve);
  const at = range(fig, "at", (v) => clock(v), () => {
    stop();
    shown = at.value;
    paint();
  });
  const show = (hour: number) => {
    shown = hour;
    at.set(hour);
  };
  const film = loop(plot, (dt) => {
    if (!day) return;
    if (rest > 0) {
      rest -= dt;
      if (rest <= 0) show(0);
    } else {
      show(Math.min(24, shown + dt * 1.8));
      if (shown >= 24) rest = 1.6;
    }
    paint();
  });
  const label = () => {
    button.setAttribute("aria-pressed", String(film.running));
    slot(button, "word").textContent = film.running ? "Pause" : "Play the day";
  };
  const stop = () => {
    if (!film.running) return;
    film.running = false;
    label();
  };
  button.addEventListener("click", () => {
    film.running = !film.running;
    if (film.running && shown >= 24) show(0);
    label();
  });
  if (reduced) film.running = false;
  label();
  solve();
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}

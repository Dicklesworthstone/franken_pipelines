/** The national map as a reader uses it: look, find, pick a line, shut it, and watch what the gas does. */
import { $, $$, esc, fmt, reduced } from "../client/lib";
import { type Calendar, calendar, columns, drawn, full, MONTHS, rock } from "./calendar";
import { type Abroad, abroad, type Canada, ceiling, type Facts, fetched, filingAt, flowFile, type Layer, LAYERS, lines, mostOver, pipesOf, roomAt, type Station, unzipped } from "./data";
import { coming, Finer, follows, pieces, shows, type Square, tints, told } from "./finer";
import { downstream, painted, type Painted, type Totals } from "./flow";
import type { Asked, Told } from "./flow-worker";
import { albers, basis, bore, capital, type Colour, drag, gasFlow, HP, LEGEND, lonlat, long, MMCFD, MOST, nearestOn, oilFlow, pace, past, onList, PRODUCT, PSI, RAMP, sized, sizeTag, speed, stroll, style, wide, within } from "./look";
import { crudeFile, type Crude, flowing, here as carried, rubs } from "./crude";
import { liquids, moving } from "./oil";
import { patch } from "./patch";
import type { Visit } from "./stand";
import { atValve, type Slam, TAKE, type Valve, valve, wash } from "./surge";
import { type Box, fit, NationalMap, ruler } from "./map";
import { packed } from "./signs";
import { about, barrels, brief, type Kind, KINDS, ORDER, QUIET, Shown, type Site, siteAt, sites, type SitesFile, tint, volume, whereabouts } from "./sites";
import { holds, spread, Tanks } from "./tanks";

declare const LINES_URL: string, FLOW_URL: string, MONTHS_URL: string, CRUDE_URL: string, FACTS_URL: string, STATES_URL: string, ABROAD_URL: string, CANADA_URL: string, SITES_URL: string, TANKS_URL: string, FLOW_WASM_URL: string, FLOW_WORKER_URL: string;
declare const FINER: { side: number; urls: Record<string, string> };

/** Seconds of the network's own time that pass at once on the page. The solver gets there in shorter steps. */
const STEP = 1800;
/** Seconds of a wave's own time that pass in each second on the screen. */
const HURRY = 12;
/** Milliseconds each month stays when the year is played. */
const LINGER = 1300;
/** A gas store giving gas back, taking it in, and neither. */
const GIVES: [number, number, number] = [1, 0.42, 0.66], TAKES: [number, number, number] = [0.38, 0.68, 1], RESTS: [number, number, number] = [0.8, 0.84, 0.86];
const el = $(document, "[data-national]");
const slot = (name: string) => $(el, `[data-slot="${name}"]`);
const canvas = $<HTMLCanvasElement>(el, ".nat-map");
const side = slot("side"), word = slot("word"), tip = slot("tip");
const say = (text: string) => {
  word.textContent = text;
  word.hidden = !text;
};
const tag = (kind: string, text: string) => `<span class="flag ${kind}">${text}</span>`;
const PAUSE = "M9 5v14M15 5v14", PLAY = "M8 5.5v13l10.5-6.5z";
const mark = (d: string) => `<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg>`;

interface Chosen {
  link: number;
  /** Where on the map it was picked, metres. */
  x: number;
  y: number;
  /** The line of the close map that was picked, where that stands in for the link. */
  fine?: Fine;
}
/** A line of the close map. */
interface Fine {
  s: Square;
  line: number;
}

async function got<T>(url: string): Promise<T> {
  const r = await fetch(url);
  if (!r.ok) throw Error(`${url.split("?")[0]} answered ${r.status}`);
  return r.json() as Promise<T>;
}

async function start() {
  const [net, flow, facts, outlines] = await Promise.all([fetched(LINES_URL).then(lines), fetched(FLOW_URL).then(flowFile), got<Facts>(FACTS_URL), got<Record<string, number[][]>>(STATES_URL)]);
  let map: NationalMap;
  try {
    map = new NationalMap(canvas, net);
  } catch {
    el.classList.add("nat-flat");
    return say("This browser can’t draw the map: it needs WebGL 2. The flows between states are in the table below.");
  }

  /* ---------- What is drawn ---------- */
  const shown = new Set<Layer>(LAYERS);
  let colour: Colour = "product", chosen: Chosen | null = null, company = -1;
  let now: Painted = painted(flow, flow.flow);
  const layerOf = (link: number) => LAYERS[net.layer[link]!]!;
  const ownerOf = (link: number) => facts.companies[net.company[link]!]!;
  const visible = (link: number) => shown.has(layerOf(link));
  const every = (keep: (link: number) => boolean) => Array.from({ length: net.links }, (_, i) => i).filter(keep);
  const lengths = Float32Array.from(net.miles.subarray(0, net.gas), (m) => m * 1.609344e-3);
  const oil = moving(net, facts).of;
  const moves = (c: number, layer: Layer) => oil.get(c * LAYERS.length + LAYERS.indexOf(layer));
  /** What friction takes in each line past the gas ones, Pa a metre, once the solver has said. */
  let loss: Float64Array | undefined;
  /** The crude oil in each line, once it has come, and what the map shows of it in the month that is picked. */
  let crude: Crude | undefined, ran: ReturnType<typeof flowing> | undefined;
  /** What a crude line carries where it is picked. */
  const oilAt = (link: number, x: number, y: number) => (crude && layerOf(link) === "crude" ? carried(crude, net, link, x, y, month) : undefined);
  const lost = (link: number, load?: ReturnType<typeof oilAt>) =>
    (load ? loss?.[net.links - net.gas + (month + 1) * crude!.parts + load.part] : moves(net.company[link]!, layerOf(link)) && loss?.[link - net.gas]) || undefined;
  /** Barrels a day for the map's colours: a crude line's own, and for the rest their company's average. */
  const daily = (link: number) => (crude && layerOf(link) === "crude" ? Math.abs(ran!.barrels[link - crude.first]!) || undefined : moves(net.company[link]!, layerOf(link))?.barrels);
  /** Every pipeline in Texas and under federal waters, and those that volunteers have mapped elsewhere, once the map is near. Its lines
   *  take the place of the federal map's drawings of the same pipe, `given`, and each square is painted again when what it was painted for, `worn`, has changed. */
  const finer = new Finer(FINER.urls, FINER.side, () => looked(), (name, s) => {
    map.setClose(name, null);
    map.forget(s);
    worn.delete(name);
  }, undefined, net.north);
  const given = new Set<number>(), worn = new Map<string, string>();
  let fineOn: (Fine & { x: number; y: number }) | undefined;
  const listing = ({ s, line }: Fine) => told(s.rows[s.row[line]!]!, s.mapped);
  const tracing = ({ s, line }: Fine, out: number[], c = [1, 1, 1], width = 4.5) => {
    for (let k = s.starts[line]!; k < s.starts[line + 1]! - 1; k++) out.push(...s.points.subarray(k * 2, k * 2 + 4), ...c, width);
  };
  const dress = () => {
    const as = [colour, company >= 0, ...LAYERS.filter((l) => shown.has(l))].join();
    map.follow = follows(colour, company >= 0);
    for (const name of map.near) {
      if (worn.get(name) === as) continue;
      const s = finer.squares.get(name)!;
      map.setClose(name, pieces(s, tints(s.rows, colour, shown, company >= 0), net));
      worn.set(name, as);
    }
  };
  map.onRestored = () => {
    worn.clear();
    dress();
  };
  /** Brings the squares in view to the map, and takes them off it when it draws back. */
  const nearer = () => {
    const names = finer.look(map.view, map.width, map.height, gliding > 0);
    if (names.join() === map.near.join()) return;
    map.near = names;
    given.clear();
    for (const name of names) for (const link of finer.squares.get(name)!.hidden) given.add(link);
    el.dataset.near = String(names.reduce((n, name) => n + finer.squares.get(name)!.links, 0));
    paint();
    legend();
    strokes();
  };
  const paint = () => {
    const out = style(net, colour, shown, now, daily, company);
    for (const link of given) out[link * 4 + 3] = 0;
    map.setStyle(out);
    dress();
  };
  let latest: ArrayLike<number> = flow.flow;
  const move = (flows: ArrayLike<number>) => {
    latest = flows;
    const at = downstream(flow, flows, lengths), v = new Float32Array(net.links * 2);
    for (let i = 0; i < net.gas; i++) {
      v[i * 2] = at[i]!;
      v[i * 2 + 1] = pace(now.flow[i]!);
    }
    if (crude) v.set(ran!.motion, crude.first * 2);
    map.setMotion(v);
  };
  let away: Abroad | undefined, awayOn = -1;
  /** The lines of Canada and Mexico, in the colour of their product and a shade quieter. */
  const beyond = () => {
    if (!away) return;
    const out: number[] = [];
    for (let i = 0; i < away.links; i++) {
      const { layer } = away.about[i]!;
      if (!shown.has(layer)) continue;
      const c = [1, 3, 5].map((k) => (parseInt(PRODUCT[layer].colour.slice(k, k + 2), 16) / 255) * 0.72);
      for (let k = away.starts[i]!; k < away.starts[i + 1]! - 1; k++) out.push(...away.points.subarray(k * 2, k * 2 + 4), c[0]!, c[1]!, c[2]!, 1.5);
    }
    map.setBeneath(new Float32Array(out));
  };
  unzipped(ABROAD_URL)
    .then((r) => r.json())
    .then((file) => {
      // Canada's big gas lines are on the map already, with their gas in them.
      away = abroad({ features: file.features.filter((f: { properties: Abroad["about"][number] }) => !f.properties.twin) });
      beyond();
    })
    .catch((e) => console.error("Canada and Mexico didn’t load.", e));
  let canada: (Canada["points"][number] & { x: number; y: number })[] = [], reported: Canada | undefined, pointOn = -1;
  const crossing = got<Canada>(CANADA_URL)
    .then((file) => {
      reported = file;
      canada = file.points.map((p) => {
        const [x, y] = albers(p.lon, p.lat);
        return { ...p, x, y };
      });
      strokes();
    })
    .catch((e) => console.error("Canada’s reported flows didn’t load.", e));
  /** The plants, which kinds of them are on the map, and the one picked. */
  let plants: Site[] = [], said: string[] = [], kinds = new Shown([]), plantOn = -1, pressed = "";
  /** A button is down while its kind is on the map, whether the reader asked for it or came near enough. */
  const buttons = () => {
    const now = ORDER.map((k) => kinds.state(k, map.view.scale)), as = now.join();
    if (as === pressed) return;
    pressed = as;
    for (const b of $$(el, "[data-kind]")) b.setAttribute("aria-pressed", now[ORDER.indexOf(b.dataset.kind as Kind)]!);
  };
  const planted = (file: SitesFile) => {
    plants = sites(file, facts.stations);
    said = plants.map((s) => `${s.name} ${s.company} ${KINDS[s.kind].many} ${about(s).kind} ${whereabouts(s, facts.states)}`);
    kinds = new Shown(plants);
    map.setSigns(packed(plants, kinds));
    el.dataset.plants = String(plants.length);
    buttons();
    strokes();
  };
  const planting = unzipped(SITES_URL)
    .then((r) => r.json() as Promise<SitesFile>)
    .then(planted)
    .catch((e) => {
      console.error("The plants didn’t load.", e);
      planted({ unit: 1, kinds: {}, companies: [] });
    });
  /** The tanks beside the plants. They are fetched when a plant is picked or the 3D view opens, and asked for again if they don't come. */
  let yards: Tanks | undefined, asking: Promise<Tanks | undefined> | undefined;
  const tanked = () =>
    (asking ??= Promise.all([fetched(TANKS_URL), planting]).then(
      ([file]) => (yards = new Tanks(file, plants)),
      (e) => {
        console.error("The tanks didn’t load.", e);
        asking = undefined;
        return undefined;
      },
    ));
  /** The gas of each month, the one shown, from 0, or −1 for the year, and the store picked. */
  let year: Calendar | undefined, month = -1, storeOn = -1;
  const shutRuns = new Set<number>(), stopped = new Set<number>();
  const along = (link: number, c: [number, number, number], width: number, out: number[]) => {
    const p = map.shape(link);
    for (let i = 0; i + 3 < p.length; i += 2) out.push(p[i]!, p[i + 1]!, p[i + 2]!, p[i + 3]!, ...c, width);
  };
  /** A valve slammed shut on an oil line: what was sent to the solver, what it said, and the seconds since. */
  let slammed: { valve: Valve; call: number; slam?: Slam; seconds: number } | undefined, calls = 0;
  /** The panel is read out when a line is picked, and not again with every step of the gas or of a wave. */
  const quiet = () => side.setAttribute("aria-live", playing || slammed?.slam ? "off" : "polite");
  let still = new Float32Array();
  const over = () => {
    const wave = slammed?.slam ? wash(slammed.valve, slammed.slam, slammed.seconds) : [];
    const all = new Float32Array(still.length + wave.length);
    all.set(still);
    all.set(wave, still.length);
    map.setStrokes(all);
  };
  const strokes = () => {
    const out: number[] = [], scale = map.view.scale;
    for (const ring of Object.values(outlines).flat()) for (let i = 0; i + 3 < ring.length; i += 2) out.push(ring[i]! * 100, ring[i + 1]! * 100, ring[i + 2]! * 100, ring[i + 3]! * 100, 0.2, 0.31, 0.31, 0.8);
    if (shutRuns.size) {
      const isShut = (link: number) => link >= 0 && link < net.gas && shutRuns.has(flow.run[link]! - 1), red: [number, number, number] = [1, 0.45, 0.45];
      for (let i = 0; i < net.gas; i++) if (isShut(i) && !given.has(i)) along(i, red, 5, out);
      // Close up, on the routes that are drawn there.
      for (const name of map.near) {
        const s = finer.squares.get(name)!;
        for (let line = 0; line < s.links; line++) if (isShut(s.link[line]!)) tracing({ s, line }, out, red, 5);
      }
    }
    // The picked line steps back while a wave runs on it.
    if (chosen?.fine && !slammed?.slam) tracing(chosen.fine, out);
    else if (chosen) along(chosen.link, slammed?.slam ? [0.42, 0.48, 0.5] : [1, 1, 1], slammed?.slam ? 3 : 4.5, out);
    if (fineOn) tracing(fineOn, out);
    if (away && awayOn >= 0) for (let k = away.starts[awayOn]!; k < away.starts[awayOn + 1]! - 1; k++) out.push(...away.points.subarray(k * 2, k * 2 + 4), 1, 1, 1, 4.5);
    // The gas stores: by what they hold over a year, and in a month by what they give or take. A stroke with no length is drawn
    // as a square dot.
    if (year && kinds.has("stores", scale))
      year.stores.forEach((s, i) => {
        const net = month < 0 ? 0 : s.net[month]!, much = month < 0 ? s.holds / 60_000 : Math.abs(net) / 700;
        const w = (scale > 1 / 700 ? 9 : scale > 1 / 2200 ? 6 : 4) * (0.6 + 1.6 * Math.sqrt(Math.min(1, much))) + (i === storeOn ? 4 : 0);
        out.push(s.x, s.y, s.x, s.y, ...(i === storeOn ? [1, 1, 1] : [0.03, 0.08, 0.1]), w + 2.5, s.x, s.y, s.x, s.y, ...(Math.abs(net) < 0.5 ? RESTS : net > 0 ? GIVES : TAKES), w);
      });
    // Canada's reported points: a square in the product's colour, edged in white.
    canada.forEach(({ x, y, layer }, i) => {
      if (!shown.has(layer)) return;
      const w = (scale > 1 / 700 ? 11 : scale > 1 / 2200 ? 9 : 6) + (i === pointOn ? 4 : 0);
      const c = [1, 3, 5].map((k) => parseInt(PRODUCT[layer].colour.slice(k, k + 2), 16) / 255) as [number, number, number];
      out.push(x, y, x, y, 1, 1, 1, w + 3, x, y, x, y, ...c, w);
    });
    still = new Float32Array(out);
    over();
    key();
  };
  /** Says what the squares are that `strokes` has just drawn: which there are depends on the zoom, the month and what is shown. */
  let keyed = "";
  const key = () => {
    const css = (c: readonly number[]) => `rgb(${c.map((v) => Math.round(v * 255)).join(" ")})`, dark = "#08141a", spots: [name: string, fill: string, edge: string][] = [];
    if (kinds.has("stores", map.view.scale)) {
      const kept = month < 0 ? [] : year?.stores.map((s) => s.net[month]!) ?? [];
      if (year && month < 0) spots.push(["Underground store", css(RESTS), dark]);
      if (kept.some((v) => v >= 0.5)) spots.push(["Store giving back", css(GIVES), dark]);
      if (kept.some((v) => v <= -0.5)) spots.push(["Store taking in", css(TAKES), dark]);
      if (kept.some((v) => Math.abs(v) < 0.5)) spots.push(["Store at rest", css(RESTS), dark]);
      if (plants.some((s) => s.kind === "stores")) spots.push(["Canadian store", QUIET, dark]);
    }
    const abroad = LAYERS.find((l) => shown.has(l) && canada.some((p) => p.layer === l));
    if (abroad) spots.push(["Canadian flow point", PRODUCT[abroad].colour, "#fff"]);
    if (map.near.some((name) => finer.squares.get(name)!.rows.some((r) => r[2] >= LAYERS.length))) spots.push(["Carbon dioxide and others", "#a9bcc4", dark]);
    if (map.near.some((name) => finer.squares.get(name)!.rows.some((r) => coming(r) && shows(r, shown)))) spots.push(["Dashed: not open yet", "#7f959b", dark]);
    const now = spots.map(([name, fill, edge]) => `<li style="--c:${fill};--e:${edge}">${name}</li>`).join("");
    if (now !== keyed) slot("spots").innerHTML = keyed = now;
  };
  const legend = () => {
    const at = slot("legend");
    // The buttons for the products carry their colours.
    if (colour === "product") at.innerHTML = "";
    else if (colour === "company") at.innerHTML = "<b>By company</b><p>Each owner has a colour of its own. Pick a line for its name.</p>";
    else {
      const { name, marks, also } = LEGEND[colour];
      const note = { flow: `Gas, crude ${tag("modelled", "Simulated")} Others ${tag("reported", "Company average")}`, pressure: tag("modelled", "Simulated"), size: `Texas and the sea ${tag("reported", "Listed")} Elsewhere ${tag("assumed", "Estimated")}` }[colour];
      at.innerHTML = `<b>${name}</b><div class="nat-ramp" style="background:linear-gradient(90deg,${RAMP.map((c) => `rgb(${c})`).join()})"></div>${[marks, also].map((row) => (row ? `<div class="nat-marks">${row.map(([x, text]) => `<span style="--x:${x}">${text}</span>`).join("")}</div>` : "")).join("")}<p>${note}</p>`;
    }
  };

  for (const [name, card] of [["--key", ".nat-legend"], ["--foot", ".nat-low"]] as const)
    new ResizeObserver(([seen]) => el.style.setProperty(name, `${seen!.target.getBoundingClientRect().height}px`)).observe($(el, card));

  /* ---------- The solver ---------- */
  const worker = new Worker(FLOW_WORKER_URL, { type: "module" });
  const ask = (a: Asked) => worker.postMessage(a);
  const clock = slot("clock"), play = $<HTMLButtonElement>(clock, '[data-do="play"]');
  let ready = false, playing = false, busy = false, hours = 0, need = 100, totals: Totals | undefined, base: Totals | undefined;
  // The state the solver opened with, and how many calls to put it back it has yet to answer.
  let opening: (Told & { said: "state" }) | undefined, returning = 0;
  const changed = () => shutRuns.size + stopped.size > 0 || need !== 100;
  const next = () => {
    if (!playing || busy || !ready || document.hidden) return;
    busy = true;
    ask({ do: "step", seconds: STEP });
  };
  document.addEventListener("visibilitychange", next);
  const run = (on: boolean) => {
    playing = on;
    play.innerHTML = mark(on ? PAUSE : PLAY);
    play.setAttribute("aria-label", on ? "Pause" : "Carry on");
    quiet();
    next();
  };
  const tell = () => {
    clock.hidden = !changed() && !hours;
    if (!totals || !base) return;
    const days = Math.floor(hours / 24), change = (totals.pack / base.pack - 1) * 100;
    slot("hours").textContent = `${days ? `${days} d ` : ""}${fmt(hours % 24, hours % 1 ? 1 : 0)} h`;
    slot("served").textContent = `${fmt(totals.delivered * 100, 1)}%`;
    slot("pack").textContent = `${change < -0.005 ? "−" : change > 0.005 ? "+" : ""}${fmt(Math.abs(change), 2)}%`;
  };
  const unsolved = () => {
    el.classList.add("nat-still");
    say("The live solver didn’t start, so the map shows the flows it was built with.");
  };
  worker.onerror = unsolved;
  // Power at each place's stations, W: now, and when the network opened. And the pressure there, after them, Pa. And what each company sends over
  // each border that has only so much room, m³/s.
  let power: Float64Array = new Float64Array(0), rested = power, sent = power, borders = power;
  const adopt = (state: Told & { said: "state" }) => {
    now = { flow: state.flow, pressure: state.pressure };
    power = state.working;
    sent = state.pressures;
    borders = state.over;
    totals = state.totals;
    move(state.flows);
    paint();
  };
  worker.onmessage = ({ data }: MessageEvent<Told>) => {
    if (data.said === "refused") {
      if (data.asked === "open") return unsolved();
      // It was asked for along with the opening, which has already said what is wrong.
      if (data.asked === "friction") return;
      if (data.asked === "wave") {
        slammed = undefined;
        facing();
        return say(`The wave can’t be followed here: ${data.why}`);
      }
      if (data.asked === "reset" || data.asked === "month") returning--;
      if (data.asked === "month") {
        const missed = month;
        tour(false);
        if (returning || missed < 0) return;
        to(-1);
        return say(`The solver couldn’t balance ${MONTHS[missed]}: ${data.why}`);
      }
      busy = false;
      if (data.asked === "step" && returning) return next();
      run(false);
      return say(`The solver stopped here: ${data.why}`);
    }
    if (data.said === "stopped") {
      if (!data.count) stopped.delete(data.place);
      return;
    }
    if (data.said === "wave") {
      // The reader may have picked another line, or opened the valve, before the answer came.
      if (slammed?.call === data.call) roll(data.slam);
      return;
    }
    if (data.said === "friction") {
      loss = data.loss;
      if (chosen) facing();
      return;
    }
    if (data.because === "step" && returning) {
      // This step was asked for before the network was put back.
      busy = false;
      return next();
    }
    if ((data.because === "reset" || data.because === "month") && --returning) return;
    adopt(data);
    if (data.because !== "step") {
      opening = data;
      base = data.totals;
      rested = power;
    }
    if (data.because === "month") {
      el.dataset.dated = String(month);
      if (touring) touring = window.setTimeout(() => (month < 11 ? to(month + 1) : tour(false)), LINGER);
    }
    if (data.because === "open") {
      ready = true;
      el.dataset.solved = data.ms.toFixed(0);
      say("");
      dated();
    } else if (data.because === "step") {
      busy = false;
      if (changed() || hours) hours += STEP / 3600;
      setTimeout(next, reduced ? 700 : 120);
    }
    tell();
    if (chosen) facing();
  };
  /** Everything open and running, with the clock at nothing. */
  const undo = () => {
    shutRuns.clear();
    stopped.clear();
    hours = 0;
    need = 100;
    $<HTMLInputElement>(el, "#nat-need").value = "100";
    slot("need").textContent = "average";
    run(false);
    returning++;
    say("");
    clock.hidden = true;
  };
  const reset = () => {
    undo();
    ask({ do: "reset" });
    if (opening) adopt(opening);
    strokes();
    if (chosen) facing();
  };

  /* ---------- The year ---------- */
  let touring = 0;
  const billion = (v: number) => `${fmt(Math.abs(v) / 1000)} billion cubic feet`;
  /** Says which day the map shows. */
  const dated = () => {
    if (!year || !ready) return;
    slot("year").hidden = false;
    for (const b of $$(slot("months"), "button")) b.setAttribute("aria-pressed", String(Number(b.dataset.month) === month));
    const n = year.nation[month], sum = year.days.reduce((a, d) => a + d, 0);
    slot("when").textContent = n ? `${MONTHS[month]} ${year.year}` : `An average day of ${year.year}`;
    const used = n?.used ?? year.nation.reduce((a, v, m) => a + v.used * year!.days[m]!, 0) / sum;
    slot("weather").innerHTML = `${billion(used)} used a day${n ? `, <span class="${drawn(n) > 0 ? "gives" : "takes"}">${fmt(Math.abs(drawn(n)) / 1000)} ${drawn(n) > 0 ? "from" : "into"} storage</span>` : ". Pick a month"}`;
  };
  /** Shows the average day of a month, from 0, or with −1 of the year. */
  const to = (m: number) => {
    if (!year || !ready || m === month) return;
    month = m;
    if (crude) ran = flowing(crude, net, month);
    undo();
    ask(m < 0 ? { do: "month" } : { do: "month", put: year.put(m), push: year.push(m) });
    dated();
    strokes();
    if (storeOn >= 0) keeping();
  };
  const tour = (on: boolean) => {
    clearTimeout(touring);
    touring = Number(on);
    $(el, '[data-do="tour"]').textContent = on ? "Stop" : "Play the year";
    if (on) to(month ? 0 : 1);
  };
  const storing = fetched(MONTHS_URL)
    .then((file) => {
      year = calendar(file, flow.places);
      slot("months").innerHTML = columns(year.nation)
        .map(({ used, from, into, floor }, m) => {
          const n = year!.nation[m]!;
          return `<button type="button" data-month="${m}" aria-pressed="false" aria-label="${MONTHS[m]}: ${billion(n.used)} used a day, ${fmt(Math.abs(drawn(n)) / 1000)} ${drawn(n) > 0 ? "from" : "into"} storage" style="--used:${used.toFixed(4)};--from:${(from / used).toFixed(4)};--into:${into.toFixed(4)};--floor:${floor.toFixed(4)}"><i></i><span>${MONTHS[m]![0]}</span></button>`;
        })
        .join("");
      dated();
      strokes();
    })
    .catch((e) => console.error("The calendar didn’t load.", e));

  // The oil comes after the map has opened, because the map can be read without it.
  storing
    .then(() => fetched(CRUDE_URL))
    .then((file) => {
      crude = crudeFile(file);
      ran = flowing(crude, net, month);
      ask({ do: "friction", lines: Float64Array.from([...liquids(net, oil), ...rubs(crude, net)]) });
      move(latest);
      paint();
      legend();
      if (chosen) facing();
      el.dataset.oiled = "";
    })
    .catch((e) => console.error("The oil didn’t load.", e));

  /** Runs the film of a slammed valve. With less motion asked for, it shows how the line stands at the end. */
  const roll = (slam: Slam) => {
    const mine = slammed!;
    mine.slam = slam;
    mine.seconds = reduced ? TAKE.length : 0;
    let last = performance.now(), wrote = 0;
    const turn = (now: number) => {
      if (slammed !== mine) return;
      // A page in the background gets no turns, and the film waits for it.
      mine.seconds = Math.min(TAKE.length, mine.seconds + (Math.min(now - last, 100) / 1000) * HURRY);
      last = now;
      over();
      if (now - wrote > 250 || mine.seconds === TAKE.length) {
        wrote = now;
        facing();
      }
      if (mine.seconds < TAKE.length) requestAnimationFrame(turn);
    };
    quiet();
    strokes();
    requestAnimationFrame(turn);
    el.dataset.slammed = slam.jump.toFixed(0);
  };

  /* ---------- The picked line ---------- */
  const runOf = (link: number) => (link < net.gas ? flow.run[link]! - 1 : -1);
  /** The stations at each place of the solver's network that has any, the largest first. */
  const pumps = new Map<number, Station[]>();
  for (const s of facts.stations) if (s.place !== undefined) pumps.set(s.place, [...(pumps.get(s.place) ?? []), s].sort((a, b) => (b.hp ?? 0) - (a.hp ?? 0)));
  /** Whether a station stands on a line of the company that has this one. Where two companies' lines meet, it may be the other's. */
  const own = (s: Station, link: number) => s.link === undefined || net.company[s.link] === net.company[link];
  /** The largest station at an end of a link's run, and its own company's before any other. */
  const station = (link: number) => {
    const r = runOf(link), all = r < 0 ? [] : [flow.a[r]!, flow.b[r]!].flatMap((p) => pumps.get(p) ?? []), its = all.filter((s) => own(s, link));
    return (its.length ? its : all).reduce<Station | undefined>((best, s) => (best && (best.hp ?? 0) >= (s.hp ?? 0) ? best : s), undefined);
  };
  /** Where the station that the panel is about pumps: the one picked, or else the one on the line. −1 without one. */
  const pumped = (link: number) => (facts.stations[plantOn] ?? station(link))?.place ?? -1;
  let standing = false;
  /** What a plant is, and where what is known of it is from. */
  const headed = (s: Site) => {
    const { kind, what } = about(s), where = whereabouts(s, facts.states);
    const place = [where && `In ${esc(where)}`, s.company && `${where ? "run" : "Run"} by ${esc(s.company)}`].filter(Boolean).join(", ");
    return `<p class="nat-kind" style="--c:${tint(s)}"><i class="nat-sign ${KINDS[s.kind].shape}"></i>${kind}</p>
<h2>${esc(s.name)}</h2><p>${what}${place ? ` ${place}.` : ""}</p>`;
  };
  const sourced = (s: Site) => `<p class="nat-from">${esc(s.source)}, ${s.year}.${s.known === 2 ? " They give only its ZIP code or town, so its mark is at the middle of that." : s.known === 1 ? " It stands within about a mile of its mark." : ""}</p>`;
  /** Whether two names begin with the same word, and so are one business's. */
  const known = (a: string, b: string) => a.split(" ")[0]!.toLowerCase() === b.split(" ")[0]!.toLowerCase();
  /** How fast the oil or fuel in a line moves where it is picked, m/s, above zero the way it is drawn. Only for crude is the way known. */
  const paced = (link: number) => {
    const load = oilAt(link, chosen!.x, chosen!.y);
    return load ? (load.runs ? load.quickest : 0) : (moves(net.company[link]!, layerOf(link))?.speed ?? 0);
  };
  const facing = () => {
    if (!chosen) return;
    // A compressor station is shown with the line it stands on.
    const works = plantOn < 0 ? undefined : plants[plantOn]!;
    const i = chosen.link, layer = layerOf(i), owner = ownerOf(i), r = runOf(i), shut = shutRuns.has(r), place = pumped(i);
    const rows: [name: string, value: string, tag: string][] = [], listed = chosen.fine && listing(chosen.fine), load = oilAt(i, chosen.x, chosen.y);
    if (i < net.gas) {
      const q = now.flow[i]!, p = now.pressure[i] ?? 0;
      const beside = net.strands[i]!;
      rows.push([onList(net.known[i]!) && beside > 1 ? `Gas moving in ${beside === 2 ? "both" : `all ${beside}`} pipes` : "Gas moving", shut ? "None: shut" : gasFlow(q), tag("modelled", "Simulated")]);
      if (p) rows.push(["Pressure", `${fmt(p / PSI)} psi`, tag("modelled", "Simulated")]);
      const most = ceiling(net, facts, i);
      rows.push([MOST, `${fmt(most.psi)} psi`, tag(most.kind, most.says)]);
      if (p && !shut && (!listed?.size || onList(net.known[i]!) || listed.fits(net.inches[i]!))) rows.push(["Gas speed", `${fmt(speed(q, p, pipesOf(net, i), flow.gas) * 2.23694, 1)} mph`, tag("modelled", "Simulated")]);
    } else {
      const m = moves(net.company[i]!, layer), l = lost(i, load), year = facts.companies[net.company[i]!]!.barrels_year?.[layer];
      if (load) {
        const moved = load.runs, beside = load.sizes.length;
        rows.push([moved && beside > 1 ? `Oil moving in ${beside === 2 ? "both" : `all ${beside}`} pipes` : "Oil moving", moved ? oilFlow(load.barrels) : load.why ? "None" : "Next to none. Cheaper ways pass it by", load.why ? tag("reported", "Reported") : tag("modelled", "Simulated")]);
        if (load.why) rows.push([capital(load.why[0]), capital(load.why[1]), tag("reported", "Reported")]);
        if (moved) rows.push(["Oil speed", stroll(Math.abs(load.speed)), tag("modelled", "Simulated")]);
        if (moved && load.canada >= 0.005) rows.push(["From Canada", load.canada > 0.995 ? "All of it" : `${fmt(load.canada * 100)}% of it`, tag("modelled", "Simulated")]);
        if (load.most) rows.push([load.by ? `It can carry, says ${esc(load.by)}` : "It can carry", oilFlow(load.most), load.by ? tag("reported", "Published") : tag("assumed", "Estimated")]);
      }
      if (m) rows.push(["In the company’s average pipe", `${fmt(m.barrels)} barrels a day`, tag("reported", `Reported${year ? ` for ${year}` : ""}`)]);
      if (m && !load) rows.push(["Average speed", stroll(m.speed), tag("modelled", "Worked out")]);
      if (l) rows.push(["Lost to friction", drag(l), tag("modelled", "Simulated")]);
      if (slammed?.slam) {
        const { valve: v, slam, seconds } = slammed, rise = atValve(v, slam, seconds) / PSI, time = `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
        // First, where they can be seen on a phone while the wave runs.
        rows.unshift([`Rise at the valve after ${time}`, `${fmt(rise)} psi`, tag("modelled", "Simulated")], ["The wave runs both ways at", `${fmt(slam.sound * 2.23694)} mph`, tag("modelled", "Worked out")]);
        if (slam.half) rows.splice(2, 0, ["Its front is down to half in", `${fmt(slam.half / 1609.344)} miles`, tag("modelled", "Simulated")]);
      }
    }
    if (listed?.size) rows.push(["Pipe", listed.size, tag("reported", listed.says)]);
    else rows.push([basis(net.known[i]!), sized(load?.sizes ?? pipesOf(net, i)), tag(...sizeTag(net.known[i]!))]);
    const file = i < net.gas && !works ? filingAt(facts.filed, net, i, chosen.x, chosen.y) : undefined;
    if (file) {
      // Named the way the company's gas went. On the map it can go the other way.
      const back = file.filed < 0, [s, t] = (back ? [file.to, file.from] : [file.from, file.to]).map((c) => esc(facts.states[c]!)), little = (v: number) => Math.abs(v) < 0.5;
      const said = (v: number) => (little(v) ? "Next to nothing" : gasFlow((v / 0.365) * MMCFD));
      rows.push([`Sent from ${s} to ${t}, ${facts.year}`, said(file.filed), tag("reported", "Reported")]);
      rows.push(["On this map, fitted to that", `${said(file.solved)}${file.filed * file.solved < 0 && !little(file.solved) && !little(file.filed) ? ", the other way" : ""}`, tag("modelled", "Simulated")]);
    }
    // Without a filing beside it, it names the border itself.
    const room = i < net.gas && !works ? (file ? facts.rooms.find((r) => r.border !== undefined && r.who === file.who && r.from === file.from && r.to === file.to) : roomAt(facts.rooms, net, i, chosen.x, chosen.y)) : undefined;
    if (room) {
      const { most, own, full } = mostOver(flow, room, borders), there = file ? "there" : `between ${esc(facts.states[room.from]!)} and ${esc(facts.states[room.to]!)}`;
      rows.push([`Its lines ${there} can carry`, `${gasFlow(most)}${full ? ", all in use now" : ""}`, tag("reported", own ? "By its own report" : "Listed by EIA")]);
    }
    const st = works ? undefined : station(i), above = rows.length;
    if (st) rows.push(["Compressor station", `${esc(st.name)}${st.hp ? `, ${fmt(st.hp)} hp` : ""}${own(st, i) ? "" : `, on ${esc(ownerOf(st.link!).name)}`}`, tag("reported", "Listed")]);
    if (place >= 0 && ready) {
      // One that gives all it is listed with can't bring the pressure back any further.
      const spent = (at: number) => (flow.arrays.pumping![at]! > 1 && power[at]! > 0.999 * (flow.arrays.pumping![at]! - 1) * HP ? ", all it has" : "");
      if (stopped.has(place)) {
        // The listed station that works the most harder for it. Under 1%, nobody has noticed yet.
        const next = facts.stations.reduce<{ name: string; more: number; at: number }>((best, s) => {
          const at = s.place ?? -1, more = at < 0 || stopped.has(at) ? 0 : power[at]! - rested[at]!;
          return more > Math.max(best.more, 0.01 * rested[at]!) ? { name: s.name, more, at } : best;
        }, { name: "", more: 0, at: 0 });
        if (next.more) rows.push(["Taking up its load", `${esc(next.name)}, ${fmt(next.more / HP)} hp more${spent(next.at)}`, tag("modelled", "Simulated")]);
      } else {
        rows.push(["Power it takes now", `${fmt(power[place]! / HP)} hp${spent(place)}`, tag("modelled", "Simulated")]);
        // The line's own figure above is the pressure that the gas comes in at.
        if (power[place]! > HP) rows.push(["Sends the gas on at", `${fmt(sent[place]! / PSI)} psi`, tag("modelled", "Simulated")]);
      }
    }
    // Its own figures come before the line's.
    if (works) rows.unshift(...about(works).rows.map(([k, v]): [string, string, string] => [k, esc(v), tag("reported", "Reported")]), ...rows.splice(above));
    const kind = ["", "Interstate line", "Line within one state", "Gathering line"][net.kind[i]!], home = net.states[net.state[i]!]!;
    // A long line crosses many states, and Canada, so the place named is where the reader picked it.
    const here = Object.keys(outlines).find((c) => outlines[c]!.some((ring) => within(ring, chosen!.x / 100, chosen!.y / 100))) ?? (home === "AK" || (i >= net.north[0] && i < net.north[1]) ? home : undefined);
    const where = here ? ` in ${esc(facts.states[here]!)}` : home ? "" : " offshore";
    const [lon, lat] = lonlat(chosen.x, chosen.y);
    // One that EIA never drew, unless its company has others that it did.
    const extra = facts.added.find((a) => a.layer === layer && a.company === owner.name), filed = !!extra && Math.abs((owner.miles[layer] ?? 0) - extra.miles) < 1;
    const act = (name: string, text: string, on?: boolean) => `<button type="button" class="btn sm" data-do="${name}"${on === undefined ? "" : ` aria-pressed="${on}"`}>${text}</button>`;
    // First at a station of its own, where it can be seen in a low window.
    const stop = place >= 0 && ready ? act("stop", stopped.has(place) ? "Start the station" : "Stop the station", stopped.has(place)) : "";
    patch(side, `<button type="button" class="nat-x" data-do="close" aria-label="Close">×</button>
${works ? headed({ ...works, state: here }) : `<p class="nat-kind" style="--c:${PRODUCT[layer].colour}"><i></i>${PRODUCT[layer].name}${kind ? ` · ${kind}` : ""}</p>
${listed ? `<h2>${esc(listed.operator)}</h2><p>${esc(listed.words)}${extra || known(listed.operator, owner.name) ? "" : ` The federal map has it under ${esc(owner.name)}.`}</p>` : `<h2>${esc(owner.name)}</h2><p>${long(net.miles[i]! / 1000)} drawn here${where}, of ${long(owner.miles[layer] ?? 0)} on the map${filed ? `. EIA hasn’t drawn it, so this is the route ${esc(extra.route)}` : ""}</p>`}`}
<dl>${rows.map(([k, v, t]) => `<div><dt>${k}</dt><dd>${v}</dd>${t}</div>`).join("")}</dl>${works ? sourced(works) : listed ? `<p class="nat-from">${listed.source}, December 2026.</p>` : ""}
<div class="nat-acts"><button type="button" class="btn go sm" data-do="stand"${standing ? ' aria-busy="true"' : ""}>${standing ? "Loading the ground…" : "Stand here in 3D"}</button>${works ? stop : ""}${i >= net.gas && ready && paced(i) ? act("slam", slammed ? "Open the valve" : "Slam a valve shut", !!slammed) : ""}${r >= 0 && ready ? act("shut", shut ? "Open it again" : "Shut this line", shut) : ""}${works ? "" : stop}${works ? act("closer", "See it from the air") : ""}${act("whole", "Whole company")}</div>
<p class="nat-at">${lat.toFixed(3)}° N, ${Math.abs(lon).toFixed(3)}° W</p>`);
    side.hidden = false;
  };
  const choose = (link: number, x: number, y: number, plant = -1, fine?: Fine) => {
    chosen = link < 0 ? null : { link, x, y, fine };
    slammed = undefined;
    quiet();
    awayOn = pointOn = storeOn = -1;
    fineOn = undefined;
    plantOn = map.picked = plant;
    if (company >= 0) {
      company = -1;
      paint();
    }
    side.hidden = !chosen;
    facing();
    strokes();
  };

  const chooseAway = (i: number) => {
    choose(-1, 0, 0);
    awayOn = i;
    const { layer, country, operator, name, diameter, way, meets } = away!.about[i]!;
    const rows = [["Name", name === operator ? undefined : name], ["Pipe", diameter && wide(diameter)]].filter((r) => r[1]).map(([k, v]) => `<div><dt>${k}</dt><dd>${esc(v!)}</dd></div>`).join("") + [...new Set(meets?.map((m) => m.company))].map((c) => `<div><dt>Meets at the US border</dt><dd>${esc(c)}</dd>${tag("assumed", "Matched on the map")}</div>`).join("");
    patch(side, `<button type="button" class="nat-x" data-do="close" aria-label="Close">×</button>
<p class="nat-kind" style="--c:${PRODUCT[layer].colour}"><i></i>${PRODUCT[layer].name}</p>
<h2>${esc(operator ?? "Operator not given")}</h2><p>A line in ${country === "CA" ? "Canada" : "Mexico"}, drawn by OpenStreetMap’s volunteers. <a class="txt" href="https://www.openstreetmap.org/way/${way}">See it there</a></p>${rows ? `<dl>${rows}</dl>` : ""}`);
    side.hidden = false;
    strokes();
  };
  /** A line of the close map. Where it is also on the federal map, that map's panel has its gas and what can be done with it. */
  const chooseFine = (fine: Fine, x: number, y: number) => {
    const link = fine.s.link[fine.line]!;
    // A stretch of the federal map's own line, carried over, has nothing of its own to say.
    if (link >= 0) return choose(link, x, y, -1, fine.s.rows[fine.s.row[fine.line]!]![3] === 3 ? undefined : fine);
    choose(-1, 0, 0);
    fineOn = { ...fine, x, y };
    const t = listing(fine), [lon, lat] = lonlat(x, y);
    patch(side, `<button type="button" class="nat-x" data-do="close" aria-label="Close">×</button>
<p class="nat-kind" style="--c:${t.colour}"><i></i>${t.name}${t.kind ? ` · ${t.kind}` : ""}</p>
<h2>${esc(t.operator)}</h2><p>${esc(t.words)}</p>
${t.size ? `<dl><div><dt>Pipe</dt><dd>${t.size}</dd>${tag("reported", t.says)}</div></dl>` : ""}
<p class="nat-from">${t.source}, December 2026.</p>
<p class="nat-at">${lat.toFixed(3)}° N, ${Math.abs(lon).toFixed(3)}° W</p>`);
    side.hidden = false;
    strokes();
  };
  const choosePoint = (i: number) => {
    choose(-1, 0, 0);
    pointOn = i;
    const { name, system, company, layer, lon, lat, flows } = canada[i]!, ours = facts.north.points.find((p) => p.name === name)?.solved;
    patch(side, `<button type="button" class="nat-x" data-do="close" aria-label="Close">×</button>
<p class="nat-kind" style="--c:${PRODUCT[layer].colour}"><i></i>${PRODUCT[layer].name} · Flow point</p>
<h2>${esc(name)}</h2><p>${esc(system)}, run by ${esc(company)}</p>
<dl>${flows.map(past).map(([k, v]) => `<div><dt>${esc(k)}</dt><dd>${v}</dd>${tag("reported", "Reported")}</div>`).join("")}${ours === undefined ? "" : `<div><dt>Gas here on this map, all told</dt><dd>${gasFlow((ours * 1e6) / 86400)}</dd>${tag("modelled", "Simulated")}</div>`}</dl>
<p>Average for ${reported!.year}, from what the pipeline reports to the <a class="txt" href="${reported!.source}">Canada Energy Regulator</a>.</p>
<p class="nat-at">${lat.toFixed(3)}° N, ${Math.abs(lon).toFixed(3)}° W</p>`);
    side.hidden = false;
    strokes();
  };
  /** How many tanks are drawn at a plant, and the widest of them. */
  const tally = (i: number) => {
    const all = yards!.of(i);
    return `${fmt(all.length)}, ${all.length > 1 ? "up to " : ""}${fmt(all[0]!.wide * 3.28084)} feet wide`;
  };
  /** What is known of a plant, and where that is from. */
  const choosePlant = (i: number) => {
    const s = plants[i]!, { rows } = about(s), [lon, lat] = lonlat(s.x, s.y);
    choose(s.link ?? -1, s.x, s.y, i);
    if (chosen) return;
    const n = yards?.count(i) ?? 0, all = rows.map(([k, v]) => `<div><dt>${k}</dt><dd>${esc(v)}</dd>${tag("reported", "Reported")}</div>`);
    if (n) all.push(`<div><dt>Tanks nearest its mark</dt><dd>${tally(i)}</dd>${tag("reported", "Mapped")}</div>`);
    if (!yards) void tanked().then((came) => came?.count(i) && plantOn === i && choosePlant(i));
    patch(side, `<button type="button" class="nat-x" data-do="close" aria-label="Close">×</button>
${headed(s)}
${all.length ? `<dl>${all.join("")}</dl>` : ""}
${sourced(s)}${s.known < 2 ? `
<div class="nat-acts">${n ? `<button type="button" class="btn go sm" data-do="yard"${standing ? ' aria-busy="true"' : ""}>${standing ? "Loading the ground…" : "See its tanks in 3D"}</button>` : ""}<button type="button" class="btn${n ? "" : " go"} sm" data-do="closer">See it from the air</button></div>
<p class="nat-at">${lat.toFixed(3)}° N, ${Math.abs(lon).toFixed(3)}° W</p>` : ""}`);
    side.hidden = false;
    strokes();
  };
  /** The panel for the store that is picked, in the month that is shown. */
  const keeping = () => {
    const s = year!.stores[storeOn]!, net = month < 0 ? 0 : s.net[month]!, state = esc(facts.states[s.state]!), share = month < 0 ? undefined : full(year!, s.state, month);
    const [lon, lat] = lonlat(s.x, s.y);
    const rows: [string, string, string][] = [["Holds when full", volume(s.holds), tag("reported", "Reported")]];
    if (month >= 0) rows.push([`${net < 0 ? "Takes in during" : "Gives back in"} ${MONTHS[month]}`, Math.abs(net) < 0.5 ? "Next to nothing" : gasFlow(net * MMCFD), tag("modelled", "Worked out")]);
    if (share !== undefined) rows.push([`${state}’s stores at the end of ${MONTHS[month]}`, `${fmt(share * 100)}% full`, tag("reported", "Reported")]);
    if (s.feet) rows.push(["How deep", `${s.feet[0] === s.feet[1] ? "" : `${fmt(s.feet[0])} to `}${fmt(s.feet[1])} feet`, tag("reported", "Reported")]);
    if (s.since) rows.push(["In use since", String(s.since), tag("reported", "Reported")]);
    patch(side, `<button type="button" class="nat-x" data-do="close" aria-label="Close">×</button>
<p class="nat-kind" style="--c:${PRODUCT.gas.colour}"><i></i>${PRODUCT.gas.name} · Underground store</p>
<h2>${esc(s.name)}</h2><p>Gas kept for the winter in ${rock(s)} under ${state}, run by ${esc(s.company)}.${month < 0 ? " Pick a month to see it fill or empty." : ""}</p>
<dl>${rows.map(([k, v, t]) => `<div><dt>${k}</dt><dd>${v}</dd>${t}</div>`).join("")}</dl>
<p class="nat-at">${lat.toFixed(3)}° N, ${Math.abs(lon).toFixed(3)}° W</p>`);
    side.hidden = false;
  };
  const chooseStore = (i: number) => {
    choose(-1, 0, 0);
    storeOn = i;
    keeping();
    strokes();
  };
  /** The nearest store in reach of a place on the screen, or −1. */
  const storeAt = (sx: number, sy: number, reach: number) => {
    let best = -1, near = reach;
    if (kinds.has("stores", map.view.scale))
      year?.stores.forEach(({ x, y }, i) => {
        const [px, py] = map.toScreen(x, y), d = Math.hypot(px - sx, py - sy);
        if (d <= near) [best, near] = [i, d];
      });
    return best;
  };
  /** The plant or the store at a place on the screen, whichever stands nearer to it. The other is −1. */
  const standingAt = (sx: number, sy: number, reach: number, about: number): [plant: number, kept: number] => {
    const plant = siteAt(plants, kinds, map.view.scale, sx, sy, reach, (x, y) => map.toScreen(x, y)), kept = storeAt(sx, sy, about);
    if (plant < 0 || kept < 0) return [plant, kept];
    const [near, far] = [plants[plant]!, year!.stores[kept]!].map(({ x, y }) => {
      const [px, py] = map.toScreen(x, y);
      return Math.hypot(px - sx, py - sy);
    });
    return near! <= far! ? [plant, -1] : [-1, kept];
  };
  /** The nearest of Canada's points in reach of a place on the screen, or −1. */
  const pointAt = (sx: number, sy: number, reach: number) => {
    let best = -1, near = reach;
    canada.forEach(({ x, y, layer }, i) => {
      const [px, py] = map.toScreen(x, y), d = Math.hypot(px - sx, py - sy);
      if (d <= near && shown.has(layer)) [best, near] = [i, d];
    });
    return best;
  };
  /** The nearest line of the close map in reach, and how many pixels off it is. */
  const fineAt = (sx: number, sy: number, reach: number) => {
    let best: Fine | undefined, near = Infinity;
    for (const name of map.near) {
      const s = finer.squares.get(name)!, [line, off] = map.nearest(sx, sy, reach, (i) => shows(s.rows[s.row[i]!]!, shown), s);
      if (off < near) [best, near] = [{ s, line }, off];
    }
    return { best, near };
  };
  /** Lines of the federal map that are drawn: those with a line of the close map in their place aren't. */
  const there = (link: number) => visible(link) && !given.has(link);
  /** Picks whatever is at a point on the screen: a flow point first, then a plant or a store, the nearest line, and the lines abroad. */
  const touch = (sx: number, sy: number, reach: number) => {
    const point = pointAt(sx, sy, Math.min(reach, 18));
    if (point >= 0) return choosePoint(point);
    // What lies under the point comes first. A finger or the keyboard's cross may also mean a plant beside it, if no line is there.
    let [plant, kept] = standingAt(sx, sy, 2, Math.min(reach, 14));
    if (plant < 0 && kept < 0 && reach > 9 && map.pick(sx, sy, 5, there) < 0) [plant] = standingAt(sx, sy, 10, 0);
    if (plant >= 0) return choosePlant(plant);
    if (kept >= 0) return chooseStore(kept);
    const [link, off] = map.nearest(sx, sy, reach, there), { best, near } = fineAt(sx, sy, reach);
    if (best && near <= off) return chooseFine(best, ...map.toMap(sx, sy));
    const far = link < 0 && away ? map.pick(sx, sy, reach, (i) => shown.has(away!.about[i]!.layer), away) : -1;
    if (far >= 0) chooseAway(far);
    else choose(link, ...map.toMap(sx, sy));
  };

  /* ---------- Moving about ---------- */
  /** The part of the canvas that no panel covers. */
  const clear = (): Box => {
    const r = canvas.getBoundingClientRect(), top = $(el, ".nat-top").getBoundingClientRect(), foot = $(el, ".nat-foot").getBoundingClientRect();
    if (r.width <= 760) return [6, top.bottom - r.top, r.width - 6, (side.hidden ? foot.top : side.getBoundingClientRect().top) - r.top];
    return [top.right - r.left + 8, 12, side.hidden ? r.width - 12 : side.getBoundingClientRect().left - r.left, r.height - 12];
  };
  /** The next picture of a flight, or 0 when the map isn't flying. */
  let gliding = 0;
  let size = 0, wrote = 0;
  const halt = () => {
    cancelAnimationFrame(gliding);
    gliding = 0;
  };
  const looked = () => {
    map.redraw();
    buttons();
    nearer();
    const b = map.view.scale > 1 / 700 ? 2 : map.view.scale > 1 / 2200 ? 1 : 0;
    if (b !== size) {
      size = b;
      strokes();
    }
    const { miles, width } = ruler(map.view.scale, 120);
    slot("scale").innerHTML = `<i style="width:${width.toFixed(0)}px"></i>${miles >= 1 ? fmt(miles) : miles} mi`;
    clearTimeout(wrote);
    wrote = window.setTimeout(() => {
      const [lon, lat] = lonlat(map.view.x, map.view.y);
      history.replaceState(null, "", `#at=${lon.toFixed(3)},${lat.toFixed(3)},${(1 / map.view.scale).toFixed(0)}`);
    }, 400);
  };
  const go = (box: Box, atOnce = false) => {
    const to = fit(box, map.width, map.height, clear()), from = { ...map.view };
    halt();
    if (atOnce || reduced) {
      Object.assign(map.view, to);
      return looked();
    }
    // The close map's squares where it will land are on their way before it does.
    finer.look(to, map.width, map.height);
    const began = performance.now();
    const glide = () => {
      const t = Math.min(1, (performance.now() - began) / 700), e = 1 - (1 - t) ** 3;
      map.view.scale = from.scale * (to.scale / from.scale) ** e;
      // The centre follows the zoom, so that a long flight in doesn't swing past its target.
      const wide = 1 / to.scale - 1 / from.scale, s = Math.abs(wide) < 1 ? e : (1 / map.view.scale - 1 / from.scale) / wide;
      map.view.x = from.x + (to.x - from.x) * s;
      map.view.y = from.y + (to.y - from.y) * s;
      gliding = t < 1 ? requestAnimationFrame(glide) : 0;
      looked();
    };
    glide();
  };
  const [x0, y0, x1, y1] = net.lower48;
  const country: Box = [Math.max(x0, -2_400_000), Math.max(y0, 250_000), Math.min(x1, 2_300_000), Math.min(y1, 3_200_000)];
  const zoom = (by: number, sx = map.width / 2, sy = map.height / 2) => {
    halt();
    const [mx, my] = map.toMap(sx, sy);
    map.view.scale = Math.min(1 / 4, Math.max(1 / 9000, map.view.scale * by));
    const [nx, ny] = map.toMap(sx, sy);
    map.view.x += mx - nx;
    map.view.y += my - ny;
    looked();
  };
  const boxed = (links: number[]): Box => {
    const b: Box = [Infinity, Infinity, -Infinity, -Infinity], pad = 8000;
    for (const i of links) {
      const p = map.shape(i);
      for (let k = 0; k < p.length; k += 2) {
        b[0] = Math.min(b[0], p[k]!);
        b[1] = Math.min(b[1], p[k + 1]!);
        b[2] = Math.max(b[2], p[k]!);
        b[3] = Math.max(b[3], p[k + 1]!);
      }
    }
    return [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad];
  };
  const show = (links: number[]) => {
    if (links.length) go(boxed(links));
  };
  const whole = (id: number) => {
    company = id;
    paint();
    show(every((i) => net.company[i] === id && net.states[net.state[i]!] !== "AK"));
  };

  const touches = new Map<number, { x: number; y: number }>();
  let moved = 0;
  const local = (e: { clientX: number; clientY: number }) => {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    touches.set(e.pointerId, local(e));
    if (touches.size === 1) moved = 0;
    if (gliding) {
      halt();
      looked();
    }
    tip.hidden = true;
  });
  const hover = (at: { x: number; y: number }) => {
    const point = pointAt(at.x, at.y, 9), [plant, kept] = point < 0 ? standingAt(at.x, at.y, 2, 8) : [-1, -1], spot = Math.max(point, plant, kept), [link, off] = spot < 0 ? map.nearest(at.x, at.y, 7, there) : [-1, Infinity];
    const { best, near } = spot < 0 ? fineAt(at.x, at.y, 7) : { best: undefined, near: Infinity };
    canvas.style.cursor = link < 0 && spot < 0 && !best ? "" : "pointer";
    tip.hidden = link < 0 && spot < 0 && !best;
    if (tip.hidden) return;
    tip.style.translate = `${Math.max(8, Math.min(at.x + 14, map.width - 260))}px ${Math.max(8, at.y - 58)}px`;
    if (point >= 0) {
      const { name, flows } = canada[point]!;
      tip.innerHTML = `<b>${esc(name)}</b>${past(flows[0]!)[1]}`;
      return;
    }
    if (plant >= 0) {
      tip.innerHTML = `<b>${esc(plants[plant]!.name)}</b>${esc(brief(plants[plant]!))}`;
      return;
    }
    if (kept >= 0) {
      const s = year!.stores[kept]!, net = month < 0 ? 0 : s.net[month]!;
      tip.innerHTML = `<b>${esc(s.name)}</b>${Math.abs(net) < 0.5 ? `Gas store · ${fmt(s.holds / 1000, 1)} billion ft³` : `${net > 0 ? "Gives" : "Takes in"} ${gasFlow(net * MMCFD)}`}`;
      return;
    }
    if (best && near <= off) {
      const t = listing(best);
      tip.innerHTML = `<b>${esc(t.operator)}</b>${t.name}${t.size ? ` · ${t.size}` : ""}`;
      return;
    }
    const q = link < net.gas ? now.flow[link]! : 0;
    tip.innerHTML = `<b>${esc(ownerOf(link).name)}</b>${PRODUCT[layerOf(link)].name}${q ? ` · ${gasFlow(q)}` : ""}`;
  };
  canvas.addEventListener("pointermove", (e) => {
    const was = touches.get(e.pointerId), at = local(e);
    if (!was) {
      if (e.pointerType === "mouse") hover(at);
      return;
    }
    const other = [...touches].find(([id]) => id !== e.pointerId)?.[1];
    touches.set(e.pointerId, at);
    moved += Math.hypot(at.x - was.x, at.y - was.y);
    // With two fingers each moves the map half as far, and the change in the gap between them zooms it.
    const share = other ? 0.5 : 1;
    map.view.x -= ((at.x - was.x) * share) / map.view.scale;
    map.view.y += ((at.y - was.y) * share) / map.view.scale;
    const gap = other ? Math.hypot(was.x - other.x, was.y - other.y) : 0;
    if (other && gap > 4) zoom(Math.hypot(at.x - other.x, at.y - other.y) / gap, (at.x + other.x) / 2, (at.y + other.y) / 2);
    else looked();
  });
  const lift = (e: PointerEvent) => {
    const at = touches.get(e.pointerId);
    touches.delete(e.pointerId);
    if (!at || e.type !== "pointerup" || moved > 6 || touches.size) return;
    touch(at.x, at.y, e.pointerType === "touch" ? 18 : 9);
  };
  canvas.addEventListener("pointerup", lift);
  canvas.addEventListener("pointercancel", lift);
  canvas.addEventListener("pointerleave", () => {
    tip.hidden = true;
  });
  canvas.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      const at = local(e);
      zoom(Math.exp(-e.deltaY * (e.deltaMode ? 0.05 : e.ctrlKey ? 0.01 : 0.0016)), at.x, at.y);
    },
    { passive: false },
  );
  canvas.addEventListener("keydown", (e) => {
    const far = 70 / map.view.scale;
    if (e.key === "ArrowLeft") map.view.x -= far;
    else if (e.key === "ArrowRight") map.view.x += far;
    else if (e.key === "ArrowUp") map.view.y += far;
    else if (e.key === "ArrowDown") map.view.y -= far;
    else if (e.key === "+" || e.key === "=") zoom(1.5);
    else if (e.key === "-") zoom(1 / 1.5);
    else if (e.key === "Enter" || e.key === " ") touch(map.width / 2, map.height / 2, 40);
    else if (e.key === "Escape") choose(-1, 0, 0);
    else return;
    e.preventDefault();
    looked();
  });

  /* ---------- Controls ---------- */
  const flip = (set: Set<number>, id: number) => {
    const on = !set.delete(id);
    if (on) set.add(id);
    return on;
  };
  const act = (what: string | undefined) => {
    if (what === "in") zoom(1.7);
    else if (what === "out") zoom(1 / 1.7);
    else if (what === "all") go(country);
    else if (what === "continent") go([-2_900_000, -900_000, 2_600_000, 4_900_000]);
    else if (what === "close") {
      choose(-1, 0, 0);
      canvas.focus();
    } else if (what === "tour") tour(!touring);
    else if (what === "play") run(!playing);
    else if (what === "reset") reset();
    else if (what === "closer") {
      // Near enough to tell one tank from the next in the photograph.
      const { x, y } = plants[plantOn]!;
      go([x - 1500, y - 1000, x + 1500, y + 1000]);
    } else if (what === "yard") void visit(plantOn);
    else if (what === "texas") {
      // Midland, in the middle of the country's busiest oil field.
      const [x, y] = albers(-102.08, 31.9);
      choose(-1, 0, 0);
      go([x - 45_000, y - 45_000, x + 45_000, y + 45_000]);
    }
    else if (!chosen) return;
    else if (what === "whole") whole(net.company[chosen.link]!);
    else if (what === "stand") void stand(chosen);
    else if (what === "slam") {
      if (slammed) slammed = undefined;
      else {
        const { link, x, y } = chosen, v = valve(net, link, x, y, paced(link), flow.head.rough);
        slammed = { valve: v, call: ++calls, seconds: 0 };
        ask({ do: "wave", room: v.room, places: v.places, pieces: v.pieces, marks: v.marks, call: calls });
        // Wide enough to see it fade, and near enough to see it move, clear of the panel.
        go([x - 130_000, y - 130_000, x + 130_000, y + 130_000]);
      }
      quiet();
      strokes();
      facing();
    } else if (what === "shut" || what === "stop") {
      const at = what === "shut" ? runOf(chosen.link) : pumped(chosen.link);
      if (at < 0) return;
      tour(false);
      if (what === "shut") ask({ do: "shut", run: at, shut: flip(shutRuns, at) });
      else ask({ do: "stop", place: at, off: flip(stopped, at) });
      strokes();
      facing();
      tell();
      run(true);
    }
  };
  el.addEventListener("click", (e) => {
    const b = (e.target as Element).closest<HTMLElement>("button");
    if (!b) return;
    if (b.dataset.month) {
      tour(false);
      return to(Number(b.dataset.month) === month ? -1 : Number(b.dataset.month));
    }
    if (b.dataset.kind) {
      kinds.press(b.dataset.kind as Kind, map.view.scale);
      map.setSigns(packed(plants, kinds));
      buttons();
      if ((plantOn >= 0 && kinds.off.has(plants[plantOn]!.kind)) || (storeOn >= 0 && kinds.off.has("stores"))) choose(-1, 0, 0);
      return strokes();
    }
    if (!b.dataset.layer && !b.dataset.colour) return act(b.dataset.do);
    if (b.dataset.layer) {
      const l = b.dataset.layer as Layer;
      if (!shown.delete(l)) shown.add(l);
      b.setAttribute("aria-pressed", String(shown.has(l)));
      if ((chosen && !visible(chosen.link)) || (fineOn && !shows(fineOn.s.rows[fineOn.s.row[fineOn.line]!]!, shown)) || (pointOn >= 0 && !shown.has(canada[pointOn]!.layer))) choose(-1, 0, 0);
    } else {
      colour = b.dataset.colour as Colour;
      for (const o of $$(el, "[data-colour]")) o.setAttribute("aria-pressed", String(o === b));
    }
    legend();
    paint();
    beyond();
    strokes();
  });
  $<HTMLInputElement>(el, "#nat-need").addEventListener("input", (e) => {
    need = Number((e.target as HTMLInputElement).value);
    slot("need").textContent = need === 100 ? "average" : `${need > 100 ? "+" : "−"}${Math.abs(need - 100)}%`;
    if (!ready) return;
    tour(false);
    ask({ do: "need", scale: need / 100 });
    run(true);
    tell();
  });

  /* ---------- Finding ---------- */
  const input = $<HTMLInputElement>(el, ".nat-find input"), list = $(el, "#nat-found");
  interface Hit {
    text: string;
    under: string;
    go: () => void;
  }
  /** What the search still waits for: the plants, the gas stores and Canada's flow points. */
  const awaited = new Set<Promise<unknown>>([planting, storing, crossing]);
  let hits: Hit[] = [], on = 0;
  const found = (q: string): Hit[] => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean), has = (s: string) => words.every((w) => s.toLowerCase().includes(w));
    if (!words.length) return [];
    const states = Object.entries(facts.states)
      .filter(([c, n]) => has(n) && net.states.includes(c) && !["AK", "HI", "PR"].includes(c))
      .slice(0, 3)
      .map(([c, n]) => ({ text: n, under: c in facts.north.sent ? "Province" : "State", go: () => show(every((i) => net.states[net.state[i]!] === c)) }));
    const companies = facts.companies
      .map((c, id) => ({ c, id, miles: LAYERS.reduce((s, l) => s + (c.miles[l] ?? 0), 0) }))
      .filter(({ c }) => has(c.name))
      .sort((a, b) => b.miles - a.miles)
      .slice(0, 6)
      .map(({ c, id, miles }) => ({ text: c.name, under: `${long(miles)}, ${LAYERS.filter((l) => c.miles[l]).map((l) => PRODUCT[l].name.toLowerCase()).join(" and ")}`, go: () => whole(id) }));
    // They are the first of the plants, in this order.
    const stations = facts.stations
      .map((s, i) => ({ s, i }))
      .filter(({ s }) => has(`${s.name} ${s.company}`))
      .sort((a, b) => (b.s.hp ?? 0) - (a.s.hp ?? 0))
      .slice(0, 5)
      .map(({ s, i }) => ({
        text: `${s.name} station`,
        under: `${s.company}${s.hp ? `, ${fmt(s.hp)} hp` : ""}`,
        go: () => {
          const x = s.x * 10, y = s.y * 10;
          if (kinds.off.delete("compressors")) map.setSigns(packed(plants, kinds));
          if (plants[i]) choosePlant(i);
          else if (s.link !== undefined) choose(s.link, x, y);
          go([x - 9000, y - 9000, x + 9000, y + 9000]);
        },
      }));
    const points = canada
      .map((p, i) => ({ p, i }))
      .filter(({ p }) => has(`${p.name} ${p.system} ${p.company} Canada`))
      .slice(0, 5)
      .map(({ p, i }) => ({
        text: p.name,
        under: `Flow point in Canada, ${p.system}`,
        go: () => {
          choosePoint(i);
          go([p.x - 60_000, p.y - 60_000, p.x + 60_000, p.y + 60_000]);
        },
      }));
    const works = plants
      .map((s, i) => ({ s, i }))
      .filter(({ s, i }) => s.kind !== "compressors" && has(said[i]!))
      .sort((a, b) => (b.s.size ?? 0) / KINDS[b.s.kind].full - (a.s.size ?? 0) / KINDS[a.s.kind].full)
      .slice(0, 8)
      .map(({ s, i }) => ({
        text: s.name,
        under: [about(s).kind, whereabouts(s, facts.states)].filter(Boolean).join(", "),
        go: () => {
          if (kinds.off.delete(s.kind)) map.setSigns(packed(plants, kinds));
          choosePlant(i);
          go([s.x - 9000, s.y - 9000, s.x + 9000, s.y + 9000]);
        },
      }));
    // The American gas stores, which come with the months.
    const kept = (year?.stores ?? [])
      .map((s, i) => ({ s, i, where: facts.states[s.state]! }))
      .filter(({ s, where }) => has(`${s.name} ${s.company} ${KINDS.stores.many} ${KINDS.stores.one} ${where}`))
      .sort((a, b) => b.s.holds - a.s.holds)
      .slice(0, 5)
      .map(({ s, i, where }) => ({
        text: s.name,
        under: `${KINDS.stores.one}, ${where}`,
        go: () => {
          if (kinds.off.delete("stores")) map.setSigns(packed(plants, kinds));
          chooseStore(i);
          go([s.x - 9000, s.y - 9000, s.x + 9000, s.y + 9000]);
        },
      }));
    return [...states, ...companies, ...stations, ...works, ...kept, ...points];
  };
  const listed = () => {
    list.hidden = !input.value.trim();
    input.setAttribute("aria-expanded", String(!list.hidden));
    list.innerHTML = hits.length ? hits.map((h, i) => `<li role="option" id="nat-hit-${i}" aria-selected="${i === on}" data-hit="${i}"><b>${esc(h.text)}</b><small>${esc(h.under)}</small></li>`).join("") : `<li class="none">${awaited.size ? "Still loading the plants" : "Nothing by that name"}</li>`;
    if (hits.length) input.setAttribute("aria-activedescendant", `nat-hit-${on}`);
    else input.removeAttribute("aria-activedescendant");
  };
  const take = (i: number) => {
    const hit = hits[i];
    if (!hit) return;
    input.value = "";
    listed();
    input.blur();
    hit.go();
  };
  const seek = () => {
    hits = found(input.value);
    on = 0;
    listed();
  };
  input.addEventListener("input", seek);
  // What was typed before they had come is looked for again when they do, and the entry picked out stays so.
  const reseek = () => {
    if (!input.value.trim()) return;
    const had = hits[on];
    hits = found(input.value);
    on = Math.max(0, hits.findIndex((h) => h.text === had?.text && h.under === had.under));
    listed();
  };
  reseek();
  for (const come of awaited)
    void come.finally(() => {
      awaited.delete(come);
      reseek();
    });
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      on = (on + (e.key === "ArrowDown" ? 1 : hits.length - 1)) % Math.max(1, hits.length);
      listed();
    } else if (e.key === "Enter") take(on);
    else if (e.key === "Escape") {
      input.value = "";
      listed();
    } else return;
    e.preventDefault();
  });
  list.addEventListener("pointerdown", (e) => {
    const li = (e.target as Element).closest<HTMLElement>("[data-hit]");
    e.preventDefault();
    if (li) take(Number(li.dataset.hit));
  });

  /* ---------- Standing beside it ---------- */
  /** Among a plant's tanks. The line that is told apart is the nearest. */
  async function visit(plant: number) {
    const own = (await tanked())?.of(plant);
    if (!own?.length) return;
    const { x, y, reach } = spread(own), s = plants[plant]!, away = (i: number) => {
      const q = nearestOn(map.shape(i), x, y);
      return Math.hypot(q.x - x, q.y - y);
    };
    const near = [6000, 50_000, 500_000, 5_000_000].map((r) => map.within(x, y, r)).find((r) => r.length)!;
    const link = near.reduce((a, b) => (away(b) < away(a) ? b : a)), { kind, rows } = about(s), wet = own.filter((t) => t.roof !== "dome");
    await stand({ link, x, y }, {
      name: s.name,
      kind,
      colour: tint(s),
      reach,
      rows: [
        ...rows.map(([k, v]): [string, string, string, string] => [k, esc(v), "reported", "Reported"]),
        ["Tanks nearest its mark", tally(plant), "reported", "Mapped"],
        // At an LNG terminal these are the few that hold water and fuel.
        ...(wet.length === own.length ? [["Full to the top, those hold", barrels(wet.reduce((a, t) => a + holds(t), 0)), "modelled", "Worked out"] as [string, string, string, string]] : []),
      ],
    });
  }
  async function stand({ link, x, y }: Chosen, visit?: Visit) {
    if (standing) return;
    // The button in the panel says that the ground is loading.
    const panel = () => (chosen ? facing() : plantOn >= 0 && choosePlant(plantOn));
    standing = true;
    panel();
    try {
      const [{ open }, round] = await Promise.all([import("./stand"), tanked()]);
      // The station that was picked, or else the largest on this run of the line. The plants begin with the stations, in this order.
      const at = visit ? { x, y, along: 0 } : nearestOn(map.shape(link), x, y), st = facts.stations[plantOn] ?? station(link), reach = 6000;
      const near = map.within(at.x, at.y, reach).filter((i) => {
        const q = nearestOn(map.shape(i), at.x, at.y);
        return Math.hypot(q.x - at.x, q.y - at.y) < reach;
      });
      const load = oilAt(link, at.x, at.y);
      map.moving = false;
      await open({
        at,
        lines: near.map((i) => ({ link: i, layer: layerOf(i), points: map.shape(i) })),
        link,
        layer: layerOf(link),
        owner: ownerOf(link).name,
        pipes: pipesOf(net, link),
        known: net.known[link]!,
        bore: bore(net.inches[link]!),
        flow: link < net.gas ? now.flow[link]! : 0,
        pressure: link < net.gas ? (now.pressure[link] ?? 0) : 0,
        most: link < net.gas ? ceiling(net, facts, link) : undefined,
        oil: moves(net.company[link]!, layerOf(link)),
        crude: load?.runs ? { barrels: load.barrels, speed: load.speed } : undefined,
        loss: lost(link, load),
        running: !stopped.has(pumped(link)),
        gas: flow.gas,
        tanks: round?.near(at.x, at.y, reach) ?? [],
        visit,
        station: st && !visit && Math.hypot(st.x * 10 - at.x, st.y * 10 - at.y) < 1500 ? st : undefined,
      });
    } catch (e) {
      say(`The 3D view didn’t open: ${e instanceof Error ? e.message : e}`);
    }
    standing = false;
    map.moving = !reduced;
    map.redraw();
    panel();
  }

  /* ---------- Begin ---------- */
  new ResizeObserver(() => {
    if (map.resize()) looked();
  }).observe(canvas);
  // On a small screen the plants' buttons would hide the map, so there they wait behind their heading.
  if (innerWidth > 760 && innerHeight > 780) $<HTMLDetailsElement>(el, ".nat-plants").open = true;
  legend();
  paint();
  move(flow.flow);
  /** Goes to the place that an address names, if it names one. */
  const turnTo = (hash: string) => {
    const asked = hash.match(/^#at=(-?[\d.]+),(-?[\d.]+),([\d.]+)$/);
    if (!asked) return false;
    halt();
    const [x, y] = albers(Number(asked[1]), Number(asked[2]));
    Object.assign(map.view, { x, y, scale: 1 / Math.min(9000, Math.max(4, Number(asked[3]))) });
    looked();
    return true;
  };
  if (!turnTo(location.hash)) go(country, true);
  // A link to another place, put into the address bar of an open map. By now the map may have written its own place over it.
  window.addEventListener("hashchange", (e) => {
    if (turnTo(new URL(e.newURL).hash)) history.replaceState(null, "", e.newURL);
  });
  strokes();
  new IntersectionObserver((seen) => {
    map.moving = !reduced && seen.at(-1)!.isIntersecting;
    map.redraw();
  }).observe(canvas);
  say("Solving the gas network on your device…");
  el.dataset.ready = "";
  ask({ do: "open", wasm: new URL(FLOW_WASM_URL, location.href).href, data: new URL(FLOW_URL, location.href).href });
  ask({ do: "friction", lines: liquids(net, oil) });
}

start().catch((e) => say(`The map didn’t load: ${e instanceof Error ? e.message : e}`));

/** Chapter 03: apportionment, batches in a line, and the quality bank. */
import type { Settled, Shipper } from "../client/engine";
import { $, attempt, coalesce, crates, finding, fmt, loop, onWidth, range, read, reduced, Refused, refusedCard, slot, toggle, usd } from "../client/lib";

/* ---------- Apportionment ---------- */

const FLEET = ["#ff9466", "#ffc07a", "#ffe04a", "#a5e36b", "#3fd9c7", "#6bbcff", "#b8a1ff"];

export async function apportion(fig: HTMLElement) {
  const engine = await crates();
  const flow = slot(fig, "flow");
  const [cut, swap, digest] = [read(fig, "cut"), read(fig, "swap"), read(fig, "digest")];
  const names = ["A", "B", "C", "D", "E", "F", "G"];
  let width = 0;
  const draw = coalesce(() => {
    if (!width) return;
    const shippers: Shipper[] = names.map((id, i) =>
      i === 0
        ? { id, regular: true, history: 60_000, nominated: ask.value * 1000 }
        : i === 1
          ? { id, regular: true, history: 30_000, nominated: 50_000 }
          : { id, regular: false, history: 0, nominated: 5000 - (i - 2) * 700 },
    );
    const a = attempt(() => engine.apportion(capacity.value * 1000, pool.value, cap.value, shippers));
    if (a instanceof Refused) {
      flow.innerHTML = refusedCard(a.code, "Refused", a.message);
      finding(fig, "This request is *refused*");
      return;
    }
    const want = shippers.map((s) => s.nominated);
    const got = a.rows.map((r) => Number(r.awarded));
    const [asked, carried] = [want.reduce((n, v) => n + v, 0), got.reduce((n, v) => n + v, 0)];
    const narrow = width < 620;
    const [h, top] = [narrow ? 420 : 400, 34];
    const gap = narrow ? 17 : 19; // room for a label beside the smallest band
    const scale = (h - top - 16 - gap * 6) / Math.max(asked, 160_000);
    const [l, r] = narrow ? [96, width - 104] : [190, width - 210];
    const span = r - l;
    // The pipe sits in the middle, exactly as tall as the line's capacity.
    const room = capacity.value * 1000 * scale;
    const middle = top + (h - top) / 2;
    const [px, pw] = [l + span * 0.5, narrow ? 34 : 76];
    let [yl, yr, yp] = [top, top, middle - room / 2];
    const awardGap = Math.max(gap, (h - top - 16 - carried * scale) / 6);
    const bands = names.map((n, i) => {
      const [hw, hg] = [want[i]! * scale, got[i]! * scale];
      const band = (x0: number, y0: number, h0: number, x1: number, y1: number, h1: number) => {
        const m = (x0 + x1) / 2;
        return `M${x0} ${y0}C${m} ${y0} ${m} ${y1} ${x1} ${y1}V${y1 + h1}C${m} ${y1 + h1} ${m} ${y0 + h0} ${x0} ${y0 + h0}Z`;
      };
      const short = want[i]! - got[i]!;
      const stub = narrow ? 20 : 46;
      const mark = `<rect x="${l - 5}" y="${yl}" width="5" height="${hw}" fill="${FLEET[i]}"/><path d="${band(l, yl, hg, px - pw / 2, yp, hg)}V${yp}Z" fill="${FLEET[i]}" class="band"/><path d="M${px - pw / 2} ${yp}h${pw}v${hg}h${-pw}z" fill="${FLEET[i]}"/><path d="${band(px + pw / 2, yp, hg, r, yr, hg)}" fill="${FLEET[i]}" class="band"/><rect x="${r}" y="${yr}" width="5" height="${Math.max(1.5, hg)}" fill="${FLEET[i]}"/>${short > 0 ? `<rect class="cut" x="${l}" y="${yl + hg}" width="${stub}" height="${hw - hg}" style="stroke:${FLEET[i]}"/>` : ""}<text class="who" x="${l - 14}" y="${yl + Math.max(hw / 2, 5) + 4}" text-anchor="end">${narrow ? n : `Shipper ${n}`} <tspan>${narrow ? fmt(want[i]! / 1000, 1) + "k" : fmt(want[i]!)}</tspan></text><text class="who" x="${r + 14}" y="${yr + Math.max(hg / 2, 5) + 4}"><tspan class="got">${narrow ? fmt(got[i]! / 1000, 1) + "k" : fmt(Math.round(got[i]!))}</tspan>${got[i]! >= want[i]! ? " all" : ` ${fmt((got[i]! / want[i]!) * 100)}%`}</text>`;
      yl += hw + gap;
      yr += hg + awardGap;
      yp += hg;
      return mark;
    });
    flow.innerHTML = `<svg class="chart share" viewBox="0 0 ${width} ${h}" role="img" aria-label="Seven shippers ask for ${fmt(asked)} barrels a day and the line carries ${fmt(Math.round(carried))}">
<text class="label" x="${l - 14}" y="16" text-anchor="end">Asked for</text><text class="label" x="${r + 14}" y="16">Awarded</text>
<rect class="throat" x="${px - pw / 2 - 4}" y="${middle - room / 2 - 4}" width="${pw + 8}" height="${room + 8}" rx="8"/>${bands.join("")}
<rect class="gloss" x="${px - pw / 2}" y="${middle - room / 2}" width="${pw}" height="${room}"/><text class="label" x="${px}" y="${middle - room / 2 - 14}" text-anchor="middle">${narrow ? `${capacity.value}k` : `Holds ${capacity.value},000`}</text></svg>`;
    const over = asked - carried;
    cut(over > 0 ? `${fmt(Math.round(over))} barrels` : "Nothing", over > 0 ? `a day, ${Number(a.pct).toFixed(1)}% of what was asked for` : "Everyone gets what they asked for", over > 0 ? "warn" : "ok");
    swap(a.swap_passed ? "Passed" : "Failed", "Awards are the same with every name swapped", a.swap_passed ? "ok" : "bad");
    digest(`<code>${a.digest.slice(0, 12)}…</code>`, "The same inputs always give the same receipt");
    finding(fig, over > 0 ? `*${fmt(Math.round(over))} barrels a day* are turned away, ${Number(a.pct).toFixed(1)}% of what was asked` : `The line holds everything, with *${fmt(Math.round(capacity.value * 1000 - carried))} barrels a day* to spare`);
  });
  const capacity = range(fig, "capacity", (v) => `${v},000 barrels a day`, draw);
  const pool = range(fig, "pool", (v) => `${v / 10}% of capacity`, draw);
  const cap = range(fig, "cap", (v) => `${v / 10}% of capacity`, draw);
  const ask = range(fig, "ask", (v) => `${v},000 barrels a day`, draw);
  onWidth(flow, (w) => {
    width = w;
    draw();
  });
}

/* ---------- Batches ---------- */

const TRAIN = [
  { id: "Light sweet", barrels: 26_000, colour: "#ffe04a" },
  { id: "Light sour", barrels: 20_000, colour: "#ffb547" },
  { id: "Heavy sour", barrels: 34_000, colour: "#d9603b" },
  { id: "Condensate", barrels: 16_000, colour: "#8fe9ff" },
];
const MILES = 96;
const HOURS = 48;

export async function batches(fig: HTMLElement) {
  const engine = await crates();
  const view = slot(fig, "pipe");
  let width = 0;
  const hm = (min: number) => `${Math.floor(min / 60)} h ${String(Math.floor(min % 60)).padStart(2, "0")} min`;
  const paint = () => {
    if (!width) return;
    const rows = engine.train(MILES, 1000, flow.value, clock.value, TRAIN);
    const narrow = width < 620;
    const [l, r, y] = [narrow ? 34 : 64, 12, 62];
    const [t0, th] = [150, narrow ? 190 : 230]; // the distance and time chart under the pipe
    const h = t0 + th + 34;
    const x = (mile: number) => l + (mile / MILES) * (width - l - r);
    const slugs = rows.map((row, i) => {
      const [head, tail] = [Number(row.head), Number(row.tail)];
      const batch = TRAIN[i]!;
      const w = x(head) - x(tail);
      const label = w > 86 ? `<text class="slug-name" x="${(x(head) + x(tail)) / 2}" y="${y + 5}" text-anchor="middle">${batch.id}</text>` : "";
      return w > 0.4 ? `<rect x="${x(tail)}" y="${y - 19}" width="${w}" height="38" fill="${batch.colour}"/>${label}` : "";
    });
    const next = rows.findIndex((row) => Number(row.head) < MILES);
    const eta = next >= 0 ? rows[next]!.eta / 60 : 0;

    // Position is linear in time at a constant flow, so each batch is a slanted band.
    const speed = flow.value / 1000; // miles an hour at 1,000 barrels a mile
    const ty = (hour: number) => t0 + (hour / HOURS) * th;
    let entered = 0;
    const bands = TRAIN.map((b) => {
      const [start, stop] = [entered / flow.value, (entered + b.barrels) / flow.value];
      entered += b.barrels;
      return `<path d="M${x(0)} ${ty(start)}L${x(MILES)} ${ty(start + MILES / speed)}V${ty(stop + MILES / speed)}L${x(0)} ${ty(stop)}Z" fill="${b.colour}"/>`;
    });
    const now = ty(clock.value / 60);
    const legend = TRAIN.map((b, i) => {
      const row = rows[i];
      const where = !row ? "Waiting to enter" : Number(row.tail) >= MILES ? "Delivered" : Number(row.head) >= MILES ? "Arriving now" : `Mile ${Number(row.head).toFixed(1)}, due ${hm(row.eta / 60)}`;
      return `<li style="--k:${b.colour}"><b>${b.id}</b><span>${fmt(b.barrels)} barrels</span><small>${where}</small></li>`;
    }).join("");
    view.innerHTML = `<svg class="chart" viewBox="0 0 ${width} ${h}" role="img" aria-label="Batches in a 96-mile line, ${hm(clock.value)} after the first one entered"><defs><clipPath id="bore"><rect x="${l}" y="${y - 19}" width="${width - l - r}" height="38" rx="19"/></clipPath><clipPath id="trip"><rect x="${l}" y="${t0}" width="${width - l - r}" height="${th}"/></clipPath><linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".36"/><stop offset=".38" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".45"/></linearGradient></defs><rect class="bore" x="${l - 4}" y="${y - 23}" width="${width - l - r + 8}" height="46" rx="23"/><g clip-path="url(#bore)">${slugs.join("")}<rect x="${l}" y="${y - 19}" width="${width - l - r}" height="38" fill="url(#gloss)"/></g>
${rows.map((row, i) => (Number(row.head) < MILES && Number(row.head) > 1 ? `<path class="post-line" d="M${x(Number(row.head))} ${y - 22}V${y - 46}" style="stroke:${TRAIN[i]!.colour}"/><path d="M${x(Number(row.head))} ${y - 46}h-15l4 5-4 5h15z" fill="${TRAIN[i]!.colour}"/><path class="drop" d="M${x(Number(row.head))} ${y + 24}V${now}" style="stroke:${TRAIN[i]!.colour}"/>` : "")).join("")}
${[0, 24, 48, 72, 96].map((m) => `<text x="${x(m)}" y="${t0 - 34}" text-anchor="${m === 0 ? "start" : m === MILES ? "end" : "middle"}">${m === 0 ? "Mile 0" : m}</text><path class="grid" d="M${x(m)} ${t0}v${th}"/>`).join("")}
<g clip-path="url(#trip)" class="bands">${bands.join("")}</g>
${[0, 12, 24, 36, 48].map((v) => `<path class="grid" d="M${l} ${ty(v)}H${width - r}"/><text x="${l - 8}" y="${ty(v) + 4}" text-anchor="end">${v}${narrow ? "" : " h"}</text>`).join("")}
<path class="now" d="M${l - 4} ${now}H${width - r}"/><rect class="now-tag" x="${width - r - 92}" y="${now - (now > t0 + 30 ? 24 : -4)}" width="92" height="20" rx="5"/><text class="now-text" x="${width - r - 46}" y="${now - (now > t0 + 30 ? 10 : -18)}" text-anchor="middle">${hm(clock.value)}</text>
<text class="hint" x="${l}" y="${h - 6}">${narrow ? "Time runs down, distance across" : "Distance across, time down. The line you drag is now."}</text></svg><ul class="train-key">${legend}</ul>`;
    finding(fig, next >= 0 ? `${TRAIN[next]!.id} reaches mile 96 at *${hm(eta)}*` : "All four batches have *reached mile 96*");
  };
  const draw = coalesce(paint);
  const clock = range(fig, "clock", hm, draw);
  const flow = range(fig, "flow", (v) => `${fmt(v)} barrels an hour`, draw);
  const button = $<HTMLButtonElement>(fig, '[data-do="play"]');
  let at = clock.value;
  const run = loop(fig, (dt) => {
    at += dt * 150;
    if (at > 2880) at = 0;
    clock.set(Math.round(at / 10) * 10);
    paint();
  }, false);
  const label = () => {
    $(button, "span").textContent = run.running ? "Pause" : "Run";
    $(button, "path").setAttribute("d", run.running ? "M9 5v14M15 5v14" : "M8 5.5v13l10.5-6.5z");
  };
  button.addEventListener("click", () => {
    at = clock.value;
    run.running = !run.running;
    label();
  });
  for (const touched of ["pointerdown", "input"])
    $(fig, '[data-range="clock"] input').addEventListener(touched, () => {
      run.running = false;
      label();
    });
  onWidth(view, (w) => {
    width = w;
    draw();
  });
  if (!reduced) {
    run.running = true;
    label();
  }
}

/* ---------- Quality bank ---------- */

/** Straw to near black, by density. */
const crude = (density: number) => {
  const t = Math.max(0, Math.min(1, (density - 800) / 200));
  const c = (a: number, b: number) => Math.round(a + (b - a) * t);
  return `rgb(${c(255, 74)} ${c(214, 34)} ${c(92, 20)})`;
};

export async function quality(fig: HTMLElement) {
  const engine = await crates();
  const out = slot(fig, "out");
  const draw = coalesce(() => {
    const q = engine.quality(50, cited.on, [
      { id: "Light", barrels: 1000, density: 800, sulfur: 0 },
      { id: "Heavy", barrels: 1000, density: density.value, sulfur: sulfur.value },
    ]);
    const settled = q.settled;
    const refused = "code" in settled;
    const of = (id: string) => (refused ? 0 : (settled as Settled).entries.find((e) => e.id === id)!.cents);
    const heavy = sulfur.value / 100;
    const [mass, volume] = [Number(q.sulfur), Number(q.volume_sulfur)];
    const tank = (name: string, what: string, d: number, s: string, extra = "") =>
      `<div class="tank${extra}" style="--crude:${crude(d)}"><i></i><div><small>${name}</small><b>${s}</b><span>${what}</span></div></div>`;
    const pay = (cents: number) => (refused ? "Not posted" : cents === 0 ? "$0.00" : `${cents < 0 ? "Pays" : "Receives"} ${usd(Math.abs(cents))}`);
    const max = 4.2;
    out.innerHTML = `<div class="tanks">${tank("Light sweet", "800 kg/m³", 800, "0.00%")}<span>+</span>${tank("Heavy sour", `${fmt(density.value)} kg/m³`, density.value, `${heavy.toFixed(2)}%`)}<span>=</span>${tank("The blend", `${fmt(Number(q.density))} kg/m³, ${q.api}° API`, Number(q.density), `${mass.toFixed(2)}%`, " blend")}</div>
<div class="scale" role="img" aria-label="Blend sulfur is ${mass.toFixed(2)}% by mass and ${volume.toFixed(2)}% by volume"><i class="axis"></i>${[0, 1, 2, 3, 4].map((v) => `<small style="--x:${v / max}">${v}%</small>`).join("")}<b class="crude-at${heavy / max < 0.2 ? " aside" : ""}" style="--x:0"><span>Light</span></b><b class="crude-at" style="--x:${heavy / max}"><span>Heavy</span></b><b class="wrong" style="--x:${volume / max}"><span>By volume ${volume.toFixed(2)}%</span></b><b class="right" style="--x:${mass / max}"><span>By mass ${mass.toFixed(2)}%</span></b></div>
${refused ? refusedCard((settled as { code: number }).code, "The bank doesn’t net to zero", "The light shipper is due more than the heavy shipper pays, and the tariff doesn’t say who covers the rest. Nothing is posted.") : `<div class="reads three"><div class="read"><small>Heavy crude shipper</small><b class="${of("Heavy") < 0 ? "pays" : "gets"}">${pay(of("Heavy"))}</b><span>${(heavy - mass).toFixed(2)} points above the blend</span></div><div class="read"><small>Light sweet shipper</small><b class="${of("Light") < 0 ? "pays" : "gets"}">${pay(of("Light"))}</b><span>${mass.toFixed(2)} points below the blend</span></div><div class="read"><small>Difference</small><b>${usd((settled as Settled).residual)}</b><span>${of("Heavy") + of("Light") === (settled as Settled).residual ? "Covered as the tariff says" : "Rounded once from exact amounts, so a cent off the two payments"}</span></div></div>`}`;
    finding(fig, refused ? "Nothing is posted, because the bank *doesn’t net to zero*" : `The heavy shipper pays *${usd(Math.abs(of("Heavy")))}* and the light shipper receives *${usd(Math.abs(of("Light")))}*`);
  });
  const density = range(fig, "density", (v) => `${fmt(v)} kg per cubic meter`, draw);
  const sulfur = range(fig, "sulfur", (v) => `${(v / 100).toFixed(2)}% by mass`, draw);
  const cited = toggle(fig, "cited", draw);
  draw();
}

/** Chapter 04: apportionment, batches in a line, and the quality bank. */
import type { Settled, Shipper } from "../client/engine";
import { $, attempt, coalesce, crates, fmt, loop, onWidth, range, read, reduced, Refused, refusedCard, slot, toggle, usd } from "../client/lib";

/* ---------- Apportionment ---------- */

export async function apportion(fig: HTMLElement) {
  const engine = await crates();
  const bars = slot(fig, "bars");
  const [cut, swap, digest] = [read(fig, "cut"), read(fig, "swap"), read(fig, "digest")];
  const names = ["A", "B", "C", "D", "E", "F", "G"];
  bars.innerHTML = names
    .map((n, i) => `<div class="award" data-row="${n}"><span>Shipper ${n}<small>${i < 2 ? "Regular" : "New"}</small></span><div class="track"><i class="want"></i><i class="got"></i></div><b></b></div>`)
    .join("");
  const draw = coalesce(() => {
    const shippers: Shipper[] = names.map((id, i) =>
      i === 0
        ? { id, regular: true, history: 60_000, nominated: ask.value * 1000 }
        : i === 1
          ? { id, regular: true, history: 30_000, nominated: 50_000 }
          : { id, regular: false, history: 0, nominated: 5000 - (i - 2) * 700 },
    );
    const a = attempt(() => engine.apportion(capacity.value * 1000, pool.value, cap.value, shippers));
    if (a instanceof Refused) {
      cut("Refused", a.message, "bad");
      return;
    }
    const top = Math.max(140_000, ...shippers.map((s) => s.nominated));
    for (const row of a.rows) {
      const el = $(bars, `[data-row="${row.id}"]`);
      const [want, got] = [Number(row.nominated), Number(row.awarded)];
      // Square-root widths, so that a 3,000-barrel shipper stays visible beside a 70,000-barrel one.
      el.style.setProperty("--want", String(Math.sqrt(want / top)));
      el.style.setProperty("--got", String(Math.sqrt(got / top)));
      el.dataset.full = String(got >= want);
      $(el, "b").innerHTML = `${fmt(Math.round(got))} <small>of ${fmt(want)}</small>`;
    }
    const over = Number(a.nominated) - Number(a.awarded);
    cut(over > 0 ? `${fmt(Math.round(over))} barrels a day` : "Nothing", over > 0 ? `${Number(a.pct).toFixed(1)}% of what was asked for` : "Everyone gets what they asked for", over > 0 ? "warn" : "ok");
    swap(a.swap_passed ? "Passed" : "Failed", "Awards are the same with every name swapped", a.swap_passed ? "ok" : "bad");
    digest(`<code>${a.digest.slice(0, 12)}…</code>`, "The same inputs always give the same receipt");
  });
  const capacity = range(fig, "capacity", (v) => `${v},000 barrels a day`, draw);
  const pool = range(fig, "pool", (v) => `${v / 10}% of capacity`, draw);
  const cap = range(fig, "cap", (v) => `${v / 10}% of capacity`, draw);
  const ask = range(fig, "ask", (v) => `${v},000 barrels a day`, draw);
  draw();
}

/* ---------- Batches ---------- */

const TRAIN = [
  { id: "Light sweet", barrels: 26_000, colour: "#ffe04a" },
  { id: "Light sour", barrels: 20_000, colour: "#ffb547" },
  { id: "Heavy sour", barrels: 34_000, colour: "#d9603b" },
  { id: "Condensate", barrels: 16_000, colour: "#8fe9ff" },
];
const MILES = 96;

export async function batches(fig: HTMLElement) {
  const engine = await crates();
  const view = slot(fig, "pipe");
  let width = 0;
  const hm = (min: number) => `${Math.floor(min / 60)} h ${String(Math.floor(min % 60)).padStart(2, "0")} min`;
  const draw = coalesce(() => {
    if (!width) return;
    const rows = engine.train(MILES, 1000, flow.value, clock.value, TRAIN);
    const [h, l, r, y] = [190, 14, 14, 78];
    const x = (mile: number) => l + (mile / MILES) * (width - l - r);
    const slugs = rows.map((row, i) => {
      const [head, tail] = [Number(row.head), Number(row.tail)];
      const batch = TRAIN[i]!;
      const w = x(head) - x(tail);
      const label = w > 86 ? `<text class="slug-name" x="${(x(head) + x(tail)) / 2}" y="${y + 5}" text-anchor="middle">${batch.id}</text>` : "";
      return w > 0.4 ? `<rect x="${x(tail)}" y="${y - 17}" width="${w}" height="34" fill="${batch.colour}"/>${label}` : "";
    });
    const next = rows.find((row) => Number(row.head) < MILES);
    const eta = next ? next.eta / 60 : 0;
    const legend = TRAIN.map((b, i) => {
      const row = rows[i];
      const where = !row ? "Waiting to enter" : Number(row.tail) >= MILES ? "Past the far end" : Number(row.head) >= MILES ? "Arriving" : `Head at mile ${Number(row.head).toFixed(1)}`;
      return `<li style="--k:${b.colour}"><b>${b.id}</b><span>${fmt(b.barrels)} barrels</span><small>${where}</small></li>`;
    }).join("");
    view.innerHTML = `<svg class="chart" viewBox="0 0 ${width} ${h}" role="img" aria-label="Batches in a 96-mile line, ${hm(clock.value)} after the first one entered"><defs><clipPath id="bore"><rect x="${l}" y="${y - 17}" width="${width - l - r}" height="34" rx="17"/></clipPath><linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".34"/><stop offset=".38" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".42"/></linearGradient></defs><rect class="bore" x="${l - 3}" y="${y - 20}" width="${width - l - r + 6}" height="40" rx="20"/><g clip-path="url(#bore)">${slugs.join("")}<rect x="${l}" y="${y - 17}" width="${width - l - r}" height="34" fill="url(#gloss)"/></g>
${[0, 24, 48, 72, 96].map((m) => `<path class="axis" d="M${x(m)} ${y + 28}v7"/><text x="${x(m)}" y="${y + 51}" text-anchor="${m === 0 ? "start" : m === MILES ? "end" : "middle"}">${m === 0 ? "Mile 0" : m}</text>`).join("")}
${rows.map((row, i) => (Number(row.head) < MILES && Number(row.head) > 1 ? `<path class="post-line" d="M${x(Number(row.head))} ${y - 20}V${y - 46}" style="stroke:${TRAIN[i]!.colour}"/><path d="M${x(Number(row.head))} ${y - 46}h-15l4 5-4 5h15z" fill="${TRAIN[i]!.colour}"/>` : "")).join("")}
<text class="label" x="${l}" y="${h - 8}">${next ? `Next head reaches mile 96 at ${hm(eta)}` : "All four heads have arrived"}</text>${width > 520 && rows[0]?.evidence === "ModelledUncalibrated" ? `<text class="hint" x="${width - r}" y="${h - 8}" text-anchor="end">Modeled, unchecked</text>` : ""}</svg><ul class="train-key">${legend}</ul>`;
  });
  const clock = range(fig, "clock", hm, draw);
  const flow = range(fig, "flow", (v) => `${fmt(v)} barrels an hour`, draw);
  const button = $<HTMLButtonElement>(fig, '[data-do="play"]');
  let at = clock.value;
  const run = loop(fig, (dt) => {
    at += dt * 150;
    if (at > 2880) at = 0;
    clock.set(Math.round(at / 10) * 10);
    draw();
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
  $(fig, '[data-range="clock"] input').addEventListener("pointerdown", () => {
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

export async function quality(fig: HTMLElement) {
  const engine = await crates();
  const out = slot(fig, "out");
  const draw = coalesce(() => {
    const q = engine.quality(50, cited.on, [
      { id: "Light", barrels: 1000, density: 800, sulfur: 0 },
      { id: "Heavy", barrels: 1000, density: density.value, sulfur: sulfur.value },
    ]);
    const settled = q.settled;
    const money = "code" in settled
      ? refusedCard(settled.code, "The bank doesn’t net to zero", "The settlement leaves money over and the tariff doesn’t say who holds it. Nothing is posted.")
      : settle(settled);
    out.innerHTML = `<table class="compare"><thead><tr><th scope="col">The blend</th><th scope="col">By volume</th><th scope="col">By mass</th></tr></thead><tbody><tr><th scope="row">Sulfur</th><td class="off">${q.volume_sulfur}%</td><td>${q.sulfur}%</td></tr><tr><th scope="row">API gravity</th><td class="off">${q.mean_api}°${q.mean_api_refusal ? ` <small>refused, ${q.mean_api_refusal}</small>` : ""}</td><td>${q.api}°</td></tr></tbody></table>${money}`;
  });
  const settle = (s: Settled) => {
    const of = (id: string) => s.entries.find((e) => e.id === id)!.cents;
    const line = (name: string, cents: number) => `<li><span>${name}</span><b class="${cents < 0 ? "pays" : "gets"}">${cents === 0 ? "$0.00" : `${cents < 0 ? "pays" : "receives"} ${usd(Math.abs(cents))}`}</b></li>`;
    return `<ul class="settle">${line("Light sweet shipper", of("Light"))}${line("Heavy crude shipper", of("Heavy"))}<li><span>Difference, held as the tariff says</span><b>${usd(s.residual)}</b></li></ul>`;
  };
  const density = range(fig, "density", (v) => `${fmt(v)} kg per cubic meter`, draw);
  const sulfur = range(fig, "sulfur", (v) => `${(v / 100).toFixed(2)}% by mass`, draw);
  const cited = toggle(fig, "cited", draw);
  draw();
}

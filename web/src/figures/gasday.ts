/** Chapter 05: the gas-day clock, splitting a meter reading, and lost gas. */
import type { At, GasDay, Refusal, Settlement } from "../client/engine";
import { $, $$, attempt, coalesce, crates, finding, fmt, onWidth, range, Refused, refusedCard, seg, signed, slot, toggle } from "../client/lib";

/* ---------- Clock ---------- */

const local = (at: At) => new Date((at.unix + at.offset) * 1000);
const hour = (at: At) => local(at).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit", timeZone: "UTC" }).replace(":00", "").replace(" AM", " a.m.").replace(" PM", " p.m.");
const dated = (at: At, month: "short" | "long" = "short") => local(at).toLocaleDateString("en-US", { month, day: "numeric", timeZone: "UTC" });

export async function clock(fig: HTMLElement) {
  const engine = await crates();
  const plot = slot(fig, "plot");
  const picker = $<HTMLInputElement>(fig, '[data-slot="date"]');
  const PRESETS: Record<string, string> = { spring: "2027-03-13", plain: "2027-01-15", fall: "2027-11-06" };
  let width = 0;
  let day: GasDay;
  const draw = () => {
    if (!width || !day) return;
    const narrow = width < 620;
    const [l, r, row, top] = [narrow ? 0 : 112, 6, narrow ? 50 : 38, 104];
    const h = top + day.cycles.length * row + 34;
    const from = day.cycles[0]!.nominations.unix - 3600;
    const to = day.end.unix + 1800;
    const x = (unix: number) => l + ((unix - from) / (to - from)) * (width - l - r);
    const [open, shut] = [x(day.start.unix), x(day.end.unix)];
    // The hour the clocks change, found from the two offsets the crate reports.
    const shift = day.end.offset - day.start.offset;
    const change = shift ? day.start.unix + 17 * 3600 : 0; // 2 a.m. is seventeen hours after a 9 a.m. start
    const wide = (shut - open) / day.hours;
    const right = 240_000 / day.hours;
    const blocks = Array.from({ length: day.hours }, (_, i) => {
      const u = day.start.unix + i * 3600;
      const odd = shift < 0 && u === change; // the hour that happens twice
      return `<rect class="hour${odd ? " odd" : ""}" x="${x(u) + 1}" y="36" width="${wide - 2}" height="34" rx="3"/>${narrow ? "" : `<text class="hour-text" x="${x(u) + wide / 2}" y="58" text-anchor="middle">${i + 1}</text>`}`;
    }).join("");
    plot.innerHTML = `<svg class="chart gasday" viewBox="0 0 ${width} ${h}" role="img" aria-label="A gas day of ${day.hours} hours with five nomination cycles">
<rect class="day" x="${open}" y="80" width="${shut - open}" height="${h - 110}" rx="8"/>${blocks}
${change ? `<path class="jump" d="M${x(change)} 30V${h - 28}"/><text class="jump-text" x="${x(change)}" y="${h - 10}" text-anchor="${narrow ? "end" : "middle"}">Clocks go ${shift > 0 ? "forward" : "back"} at 2 a.m.</text>` : ""}
<text class="label" x="${open + 2}" y="22">${hour(day.start)}${narrow ? "" : `, ${dated(day.start)}`}</text><text class="label" x="${shut}" y="22" text-anchor="end">${hour(day.end)}${narrow ? "" : `, ${dated(day.end)}`}</text>
<text class="big" x="${narrow ? 0 : (open + shut) / 2}" y="24" text-anchor="${narrow ? "start" : "middle"}">${day.hours} hours</text>
${day.cycles
  .map((c, i) => {
    const y = top + i * row + (narrow ? 12 : 4);
    const [a, b, d] = [x(c.nominations.unix), x(c.scheduled.unix), x(c.flow_start.unix)];
    return `<g class="cycle">${narrow ? `<text x="0" y="${y - 14}">${c.name}, by ${hour(c.nominations)}</text>` : `<text x="0" y="${y + 4}">${c.name}</text>`}<path class="run" d="M${a} ${y}H${b}"/><path class="wait" d="M${b} ${y}H${d}"/><path class="flowing" d="M${d} ${y}H${shut}"/><path class="due" d="M${a} ${y + 7}V${y - 9}h10l-3 4 3 4H${a}"/><circle cx="${d}" cy="${y}" r="4.5"/>${narrow ? "" : `<text class="flow-text" x="${shut - 10}" y="${y - 7}" text-anchor="end">flows ${hour(c.flow_start)}</text>`}<title>${c.name}: nominate by ${hour(c.nominations)} ${dated(c.nominations)}, scheduled by ${hour(c.scheduled)}, gas flows at ${hour(c.flow_start)}</title></g>`;
  })
  .join("")}</svg><ul class="legend"><li class="k-due">Nominations due</li><li class="k-run">Confirmed and scheduled</li><li class="k-flow">Gas flowing</li></ul>`;
    const date = dated(day.start, "long");
    finding(
      fig,
      day.hours === 24
        ? `${date} is an ordinary day: 240,000 Dth is *10,000 Dth an hour*`
        : `On ${date}, 240,000 Dth is *${fmt(right)} Dth an hour*. Dividing by 24 is off by ${fmt(Math.abs(right - 10_000))}.`,
    );
  };
  const pick = (date: string) => {
    const answer = attempt(() => engine.gasDay(date));
    if (answer instanceof Refused) return;
    day = answer;
    picker.value = date;
    draw();
  };
  const preset = seg(fig, "preset", (v) => pick(PRESETS[v]!));
  picker.addEventListener("change", () => {
    if (!picker.value || !picker.validity.valid) return;
    preset.set(Object.entries(PRESETS).find(([, d]) => d === picker.value)?.[0] ?? "");
    pick(picker.value);
  });
  pick(PRESETS.spring!);
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}

/* ---------- Allocation ---------- */

const SCHEDULED = [42_000, 31_000, 19_000, 12_000];
const COLOURS = ["#3fd9c7", "#6bbcff", "#b8a1ff", "#ffb547", "#ff86b8"];
const EXPLAIN: Record<string, string> = {
  prorata: "Everyone shares the difference in proportion",
  ranked: "Filled in rank order, and the last absorbs it",
  swing: "Shipper 1 agreed to absorb the difference",
  oba: "The two operators carry it between them",
};

export async function allocate(fig: HTMLElement) {
  const engine = await crates();
  const plot = slot(fig, "plot");
  let width = 0;
  const draw = coalesce(() => {
    if (!width) return;
    slot(fig, "says").textContent = EXPLAIN[method.value]!;
    const a = attempt(() => engine.allocate({ method: method.value, measured: measured.value, corrected: corrected.value, late: late.on, scheduled: SCHEDULED }));
    if (a instanceof Refused) {
      plot.innerHTML = refusedCard(a.code, a.message, "This method can’t split that reading without giving someone a negative share.");
      finding(fig, "This split is *refused*");
      return;
    }
    const second = a.second as Settlement | Refusal;
    const ok = "rows" in second;
    const names = [...SCHEDULED.map((_, i) => `Shipper ${i + 1}`), ...(method.value === "oba" ? ["Operators"] : [])];
    const now = ok ? second : a.first;
    const narrow = width < 620;
    const rows: [label: string, note: string, values: number[], total: number][] = [
      ["Scheduled", "", SCHEDULED, SCHEDULED.reduce((x, y) => x + y, 0)],
      ["First statement", `meter ${fmt(a.first.measured)}`, a.first.rows, a.first.measured],
      ["Corrected", ok ? `meter ${fmt(second.measured)}` : "too late", ok ? second.rows : [], ok ? second.measured : 0],
    ];
    const [l, r, bar, step] = [narrow ? 0 : 150, narrow ? 4 : 96, 42, narrow ? 84 : 74];
    const max = Math.max(...rows.map(([, , v]) => v.filter((n) => n > 0).reduce((x, y) => x + y, 0)), measured.value, corrected.value) * 1.01;
    const x = (v: number) => l + (v / max) * (width - l - r);
    const h = rows.length * step + (narrow ? 20 : 8);
    const drawn = rows
      .map(([label, note, values, total], i) => {
        const y = i * step + (narrow ? 26 : 10);
        let from = 0;
        const boxes = values
          .map((v, k) => {
            const w = x(Math.max(0, v)) - x(0);
            const at = x(from);
            from += Math.max(0, v);
            return w > 0.5 ? `<rect x="${at}" y="${y}" width="${Math.max(0, w - 2)}" height="${bar}" rx="4" fill="${COLOURS[k]}"/>${w > (narrow ? 46 : 62) ? `<text class="in" x="${at + w / 2}" y="${y + 26}" text-anchor="middle">${narrow ? fmt(v / 1000, 1) + "k" : fmt(v)}</text>` : ""}` : "";
          })
          .join("");
        const missing = !values.length ? `<rect class="void" x="${l}" y="${y}" width="${x(a.first.measured) - l}" height="${bar}" rx="4"/><text class="hint" x="${l + 14}" y="${y + 26}">The first statement stands</text>` : "";
        const line = i && total ? `<path class="meter-line" d="M${x(total)} ${y - 7}v${bar + 14}"/>` : "";
        return `<text class="label" x="0" y="${narrow ? y - 9 : y + 18}">${label}</text>${note ? `<text class="hint" x="${narrow ? width - 4 : 0}" y="${narrow ? y - 9 : y + 35}"${narrow ? ' text-anchor="end"' : ""}>${note}</text>` : ""}${boxes}${missing}${line}${narrow || !total ? "" : `<text class="total" x="${x(total) + 10}" y="${y + 26}">${fmt(total)}</text>`}`;
      })
      .join("");
    plot.innerHTML = `<svg class="chart alloc" viewBox="0 0 ${width} ${h}" role="img" aria-label="Shippers’ shares stacked against the meter reading">${drawn}</svg><ul class="shares">${names
      .map((n, i) => {
        const delta = ok ? second.deltas[i]! : 0;
        return `<li style="--c:${COLOURS[i]}"><small>${n}</small><b>${fmt(now.rows[i]!)}</b><span>${ok && delta ? signed(delta, (v) => fmt(v)) + " from the correction" : ok ? "Unchanged" : "As first stated"}</span></li>`;
      })
      .join("")}</ul>${ok ? "" : refusedCard(second.code, "Correction outside the window", "The deadline for changing this gas day has passed. The first statement stands, and any difference has to be settled another way.")}`;
    finding(fig, ok ? `The shares add up to *${fmt(second.measured)} Dth*, the corrected reading` : `The correction came too late, so *${fmt(a.first.measured)} Dth* stands`);
  });
  const measured = range(fig, "measured", (v) => `${fmt(v)} Dth`, draw);
  const corrected = range(fig, "corrected", (v) => `${fmt(v)} Dth`, draw);
  const method = seg(fig, "method", draw);
  const late = toggle(fig, "late", draw);
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}

/* ---------- Lost gas ---------- */

export async function lost(fig: HTMLElement) {
  const engine = await crates();
  const [out, plot] = [slot(fig, "out"), slot(fig, "plot")];
  const asks = $$<HTMLButtonElement>(fig, "[data-ask]");
  let ask: "screen" | "cause" | "balance" = "screen";
  let width = 0;
  // A synthetic year, in thousands of Dth. The leftover is whatever deliveries and fuel don't explain.
  const [RECEIPTS, FUEL] = [3650, 58];
  const chart = () => {
    if (!width) return;
    const left = slider.value;
    const delivered = RECEIPTS - FUEL - left;
    const [h, t, b] = [width < 520 ? 300 : 360, 26, 44];
    const floor = 3440; // the axis starts here so that a leftover of a few thousand shows
    const y = (v: number) => h - b - ((v - floor) / (3720 - floor)) * (h - t - b);
    const w = width / 4;
    const box = (i: number, from: number, to: number, tone: string, name: string, value: string) => {
      const [hi, lo] = [Math.min(y(from), y(to)), Math.max(y(from), y(to))];
      return `<rect class="${tone}" x="${i * w + 8}" y="${hi}" width="${w - 16}" height="${Math.max(2, lo - hi)}" rx="4"/><text class="value${tone === "fuel" ? " dark" : ""}" x="${(i + 0.5) * w}" y="${tone === "fuel" ? (hi + lo) / 2 + 5 : hi - 9}" text-anchor="middle">${value}</text><text x="${(i + 0.5) * w}" y="${h - 22}" text-anchor="middle">${name}</text>`;
    };
    const after = RECEIPTS - delivered;
    plot.innerHTML = `<svg class="chart fall" viewBox="0 0 ${width} ${h}" role="img" aria-label="Receipts of 3,650,000 Dth less deliveries and fuel leave ${fmt(left * 1000)} Dth"><path class="grid" d="M0 ${h - b}H${width}"/>
${box(0, floor, RECEIPTS, "in", "Receipts", "3,650k")}<path class="step" d="M${w - 8} ${y(RECEIPTS)}H${w + 8}"/>${box(1, floor, delivered, "out", "Deliveries", `${fmt(delivered)}k`)}<path class="step" d="M${2 * w - 8} ${y(delivered)}H${2 * w + 8}"/>${box(2, delivered, delivered + FUEL, "fuel", "Fuel", `${FUEL}k`)}<path class="step" d="M${3 * w - 8} ${y(delivered + FUEL)}H${3 * w + 8}"/><path class="step" d="M${w} ${y(RECEIPTS)}H${width - 8}"/>${box(3, delivered + FUEL, delivered + after, left < 0 ? "minus" : "left", "Left over", `${left < 0 ? "−" : ""}${Math.abs(left)}k`)}
<text class="hint" x="0" y="${h - 4}">Thousands of Dth. The axis starts at 3,440k.</text></svg>`;
  };
  const draw = coalesce(() => {
    chart();
    for (const b of asks) b.setAttribute("aria-pressed", String(b.dataset.ask === ask));
    const amount = slider.value * 1000;
    const answer = attempt(() => engine.lauf(amount, ask));
    if (answer instanceof Refused) {
      out.innerHTML =
        ask === "cause"
          ? refusedCard(answer.code, "Can’t be told apart", "Meter error, line pack and a real loss all give this same total. Naming one needs more evidence, such as a meter test.")
          : refusedCard(answer.code, "That would hide it", "Changing a ticket or an allocation so the year balances would erase the only sign that something is off.");
      finding(fig, ask === "cause" ? "Naming a cause is *refused*: three explanations fit" : "Making the books match is *refused*");
      return;
    }
    out.innerHTML =
      answer === "MeasurementDominated"
        ? `<div class="answer warn"><strong>Measurement error dominates</strong><p>More gas came out than went in, which can’t happen. The minus sign is kept and the year is marked as a meter problem.</p></div>`
        : `<div class="answer"><strong>${amount === 0 ? "Zero, reported as zero" : "An unexplained difference"}</strong><p>It goes on the record with its sign and its source, and with no cause attached.</p></div>`;
    finding(fig, amount < 0 ? `*${fmt(-amount)} Dth* more came out than went in` : amount === 0 ? "The year *balances to zero*" : `*${fmt(amount)} Dth* are left over, with no cause attached`);
  });
  const slider = range(fig, "lost", (v) => (v ? `${fmt(v * 1000)} Dth` : "0 Dth"), draw);
  for (const b of asks)
    b.addEventListener("click", () => {
      ask = b.dataset.ask as typeof ask;
      draw();
    });
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}

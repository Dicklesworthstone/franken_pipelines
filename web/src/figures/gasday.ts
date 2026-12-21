/** Chapter 05: the gas-day clock, splitting a meter reading, and lost gas. */
import type { At, GasDay, Refusal, Settlement } from "../client/engine";
import { $, $$, attempt, coalesce, crates, fmt, onWidth, range, Refused, refusedCard, seg, signed, slot, toggle } from "../client/lib";

/* ---------- Clock ---------- */

const local = (at: At) => new Date((at.unix + at.offset) * 1000);
const hour = (at: At) => local(at).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit", timeZone: "UTC" }).replace(":00", "").replace(" AM", " a.m.").replace(" PM", " p.m.");
const dated = (at: At) => local(at).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric", timeZone: "UTC" });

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
    const [l, r, row, top] = [narrow ? 0 : 104, 6, narrow ? 54 : 36, 74];
    const h = top + day.cycles.length * row + 40;
    const from = day.cycles[0]!.nominations.unix - 3600;
    const to = day.end.unix + 1800;
    const x = (unix: number) => l + ((unix - from) / (to - from)) * (width - l - r);
    const [open, shut] = [x(day.start.unix), x(day.end.unix)];
    // The hour the clocks change, found from the two offsets the crate reports.
    const shift = day.end.offset - day.start.offset;
    const change = shift ? day.end.unix - 7 * 3600 : 0; // 2 a.m. local is seven hours before the 9 a.m. end
    const hours = Array.from({ length: day.hours }, (_, i) => day.start.unix + i * 3600);
    plot.innerHTML = `<svg class="chart gasday" viewBox="0 0 ${width} ${h}" role="img" aria-label="A gas day of ${day.hours} hours with five nomination cycles">
<rect class="day" x="${open}" y="30" width="${shut - open}" height="${h - 66}" rx="8"/>
${hours.map((u, i) => `<path class="tick${i ? "" : " first"}" d="M${x(u)} 30v${i % 6 ? 8 : 16}"/>`).join("")}
${change ? `<rect class="jump" x="${x(change) - 7}" y="30" width="14" height="${h - 66}" rx="4"/><text class="jump-text" x="${x(change)}" y="${h - 12}" text-anchor="${narrow ? "end" : "middle"}">Clocks go ${shift > 0 ? "forward" : "back"}, 2 a.m.</text>` : ""}
<text class="label" x="${open + 2}" y="20">${hour(day.start)}</text><text class="label" x="${shut}" y="20" text-anchor="end">${hour(day.end)}</text>
<text class="big" x="${narrow ? 0 : (open + shut) / 2}" y="22" text-anchor="${narrow ? "start" : "middle"}">${day.hours} hours</text>
${day.cycles
  .map((c, i) => {
    const y = top + i * row + (narrow ? 12 : 0);
    const [a, b, d] = [x(c.nominations.unix), x(c.scheduled.unix), x(c.flow_start.unix)];
    return `<g class="cycle">${narrow ? `<text x="0" y="${y - 17}">${c.name}, by ${hour(c.nominations)}</text>` : `<text x="0" y="${y + 4}">${c.name}</text>`}<path class="run" d="M${a} ${y}H${b}"/><path class="wait" d="M${b} ${y}H${d}"/><path class="flowing" d="M${d} ${y}H${shut}"/><path class="due" d="M${a} ${y + 7}V${y - 9}h10l-3 4 3 4H${a}"/><circle cx="${d}" cy="${y}" r="4.5"/><title>${c.name}: nominate by ${hour(c.nominations)} ${dated(c.nominations)}, scheduled by ${hour(c.scheduled)}, gas flows at ${hour(c.flow_start)}</title></g>`;
  })
  .join("")}</svg><ul class="legend"><li class="k-due">Nominations due</li><li class="k-run">Confirmed and scheduled</li><li class="k-flow">Gas flowing</li></ul>`;
    const wrong = 240_000 / 24;
    const right = 240_000 / day.hours;
    const last = day.cycles.at(-1)!;
    slot(fig, "says").innerHTML =
      day.hours === 24
        ? `<strong>${dated(day.start)} is an ordinary 24 hours.</strong> A 240,000 Dth nomination flows at 10,000 Dth an hour, and by the last cycle ${last.elapsed} of those hours have gone.`
        : `<strong>${dated(day.start)} is ${day.hours} hours long.</strong> A 240,000 Dth nomination flows at ${fmt(right)} Dth an hour. Dividing by 24 gives ${fmt(wrong)}, which is ${fmt(Math.abs(right - wrong))} off in every hour.`;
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
const EXPLAIN: Record<string, string> = {
  prorata: "Everyone shares the difference in proportion to what they scheduled. Leftover whole units go to the largest fractions first, so the shares always add up.",
  ranked: "Shippers are filled in rank order and the last one absorbs the difference.",
  swing: "Shipper 1 agreed to absorb the difference. Everyone else gets exactly what they scheduled.",
  oba: "Shippers get what they scheduled. The two pipeline operators carry the difference in an account between them.",
};

export async function allocate(fig: HTMLElement) {
  const engine = await crates();
  const table = slot(fig, "table");
  const draw = coalesce(() => {
    const a = attempt(() => engine.allocate({ method: method.value, measured: measured.value, corrected: corrected.value, late: late.on, scheduled: SCHEDULED }));
    if (a instanceof Refused) {
      table.innerHTML = refusedCard(a.code, a.message, "This method can’t split that reading without giving someone a negative share.");
      slot(fig, "says").textContent = EXPLAIN[method.value]!;
      return;
    }
    const second = a.second as Settlement | Refusal;
    const ok = "rows" in second;
    const names = [...SCHEDULED.map((_, i) => `Shipper ${i + 1}`), ...(method.value === "oba" ? ["Operator account"] : [])];
    const sum = (n: number[]) => n.reduce((x, y) => x + y, 0);
    const cell = (v: number) => signed(v, (n) => fmt(n));
    table.innerHTML = `<div class="scroll" tabindex="0" role="region" aria-label="Shares of the meter reading"><table class="ledger"><thead><tr><th scope="col">Shipper</th><th scope="col">Scheduled</th><th scope="col">First statement</th><th scope="col">Correction</th><th scope="col">Now</th></tr></thead><tbody>${names
      .map((n, i) => `<tr><th scope="row">${n}</th><td>${SCHEDULED[i] ? fmt(SCHEDULED[i]!) : ""}</td><td>${fmt(a.first.rows[i]!)}</td><td class="delta">${ok ? cell(second.deltas[i]!) : ""}</td><td>${ok ? fmt(second.rows[i]!) : fmt(a.first.rows[i]!)}</td></tr>`)
      .join("")}</tbody><tfoot><tr><th scope="row">Total</th><td>${fmt(sum(SCHEDULED))}</td><td>${fmt(sum(a.first.rows))}</td><td class="delta">${ok ? cell(sum(second.deltas)) : ""}</td><td>${fmt(ok ? sum(second.rows) : sum(a.first.rows))}</td></tr><tr class="meter"><th scope="row">The meter</th><td></td><td>${fmt(a.first.measured)}</td><td class="delta">${ok ? cell(second.measured - a.first.measured) : ""}</td><td>${fmt(ok ? second.measured : a.first.measured)}</td></tr></tfoot></table></div>${ok ? "" : refusedCard(second.code, "Correction outside the window", "The deadline for changing this gas day has passed. The first statement stands, and any difference has to be settled another way.")}`;
    slot(fig, "says").textContent = EXPLAIN[method.value]!;
  });
  const measured = range(fig, "measured", (v) => `${fmt(v)} Dth`, draw);
  const corrected = range(fig, "corrected", (v) => `${fmt(v)} Dth`, draw);
  const method = seg(fig, "method", draw);
  const late = toggle(fig, "late", draw);
  draw();
}

/* ---------- Lost gas ---------- */

export async function lost(fig: HTMLElement) {
  const engine = await crates();
  const out = slot(fig, "out");
  const asks = $$<HTMLButtonElement>(fig, "[data-ask]");
  let ask: "screen" | "cause" | "balance" = "screen";
  const draw = coalesce(() => {
    for (const b of asks) b.setAttribute("aria-pressed", String(b.dataset.ask === ask));
    const answer = attempt(() => engine.lauf(slider.value * 1000, ask));
    if (answer instanceof Refused) {
      out.innerHTML =
        ask === "cause"
          ? refusedCard(answer.code, "Can’t be told apart", "Meter error, line pack and a real loss all produce this same total. Naming one needs more evidence, such as a meter test.")
          : refusedCard(answer.code, "That would hide it", "Changing a ticket or an allocation so the year balances would erase the only sign that something is off.");
      return;
    }
    out.innerHTML =
      answer === "MeasurementDominated"
        ? `<div class="answer warn"><strong>Measurement error dominates.</strong><p>More gas came out than went in, which can’t happen. The minus sign is kept, and the year is marked as a meter problem.</p></div>`
        : `<div class="answer"><strong>${slider.value === 0 ? "Zero, and reported as zero." : "A leftover of ordinary sign."}</strong><p>It goes on the record as an unexplained difference, with its sign and its source, and with no cause attached.</p></div>`;
  });
  const slider = range(fig, "lost", (v) => (v ? `${fmt(v * 1000)} Dth` : "0 Dth"), draw);
  for (const b of asks)
    b.addEventListener("click", () => {
      ask = b.dataset.ask as typeof ask;
      draw();
    });
  draw();
}

/** Chapter 08: a forecast sealed today, opened after the answer is published, and scored. */
import { $, attempt, coalesce, crates, finding, fmt, onWidth, path, range, Refused, slot } from "../client/lib";
import type { Forecast, Seal } from "../client/engine";

/** FERC's multiplier for July 2026, which is what "same as last year" would forecast. */
const LAST = 1.01429;
const [FROM, TO] = [0.97, 1.08];
const pct = (v: number, digits = 2) => `${v >= 1 ? "+" : "−"}${fmt(Math.abs(v - 1) * 100, digits)}%`;
const bell = (x: number, m: number, s: number) => Math.exp(-((x - m) ** 2) / (2 * s * s)) / s;

export async function seal(fig: HTMLElement) {
  const engine = await crates();
  const [plot, public_, verdict] = [slot(fig, "plot"), slot(fig, "public"), slot(fig, "verdict")];
  const words = $<HTMLInputElement>(fig, '[data-slot="words"]');
  const [close, open, cheat, guess] = ["seal", "open", "cheat", "guess"].map((d) => $<HTMLButtonElement>(fig, `[data-do="${d}"]`)) as [HTMLButtonElement, HTMLButtonElement, HTMLButtonElement, HTMLButtonElement];
  let sealed: { by: Forecast; seal: Seal } | null = null;
  let tried: "open" | "cheat" | "guess" | null = null;
  let width = 0;
  const now = (): Forecast => ({ mean: mean.value / 1e4, sd: spread.value / 1e4, words: words.value.trim() });

  const draw = coalesce(() => {
    const f = sealed?.by ?? now();
    const y = outcome.value / 1e4;
    let state = sealed ? "sealed" : "draft";
    for (const b of [open, cheat, guess]) b.disabled = !sealed;
    close.textContent = sealed ? "Write a new one" : "Seal it";
    close.disabled = !sealed && !f.words;
    for (const input of [words, ...["mean", "spread"].map((n) => $<HTMLInputElement>(fig, `[data-range="${n}"] input`))]) input.disabled = !!sealed;
    public_.innerHTML = sealed ? [...sealed.seal.digest].map((c) => `<i style="--v:${parseInt(c, 16) / 15}"></i>`).join("") : "<i></i>".repeat(64);
    slot(fig, "digest").textContent = sealed ? sealed.seal.digest : "Nothing published yet";

    let score: number | null = null;
    if (!sealed) {
      finding(fig, `Your forecast for July 2027 is *${pct(f.mean)}*`);
      verdict.innerHTML = f.words ? "<p>Set your forecast and pick a few words only you know. Sealing publishes a fingerprint of all three.</p>" : "<p>Type a few words only you know. Without them, anyone could try every forecast until one matched.</p>";
    } else if (!tried) {
      finding(fig, "Sealed. The fingerprint is public and *the forecast isn’t*");
      verdict.innerHTML = "<p>Now move to July 2027. Choose where the index lands, then open the seal.</p>";
    } else {
      const claim = tried === "open" ? sealed.by : tried === "cheat" ? { ...sealed.by, mean: y } : { ...sealed.by, words: `${sealed.by.words}!` };
      const answer = attempt(() => engine.unseal(sealed!.seal, claim, y));
      state = answer instanceof Refused ? "refused" : "open";
      if (answer instanceof Refused) {
        finding(fig, tried === "cheat" ? "Claiming the right answer afterward is *refused*" : "One extra character in the words, and it’s *refused*");
        verdict.innerHTML = `<div class="refusal"><span class="flag refused">Refused · 608</span><strong>${tried === "cheat" ? `You sealed ${pct(sealed.by.mean)}, not ${pct(y)}` : "These aren’t the words you sealed"}</strong><p>The forecast shown doesn’t produce the published fingerprint.</p></div>`;
      } else {
        score = answer;
        const naive = { mean: LAST, sd: sealed.by.sd, words: "last year" };
        const rival = engine.unseal(engine.seal(naive), naive, y)!;
        const most = Math.max(score!, rival, 1e-6);
        const row = (name: string, v: number, mine: boolean) => `<li${mine ? ' class="mine"' : ""} style="--w:${v / most}"><span>${name}</span><b>${fmt(v * 100, 2)} points</b></li>`;
        const [mine, naively] = [row("Your forecast", score!, true), row("Same as last year", rival, false)];
        const by = fmt(Math.abs(rival - score!) * 100, 2);
        finding(fig, by === "0.00" ? "Opened and scored: *level* with “same as last year”" : score! < rival ? `Opened and scored: you beat “same as last year” by *${by} points*` : `Opened and scored: “same as last year” did better by *${by} points*`);
        verdict.innerHTML = `<p>The seal matches. Lower is better, and a forecast that was sure and wrong loses more.</p><ol class="board">${(score! <= rival ? [mine, naively] : [naively, mine]).join("")}</ol>`;
      }
    }
    fig.dataset.state = state;

    if (!width) return;
    const [h, b, t] = [width < 560 ? 190 : 230, 28, 26];
    const x = (v: number) => 8 + ((v - FROM) / (TO - FROM)) * (width - 16);
    const high = Math.max(bell(0, 0, f.sd), bell(0, 0, 0.011));
    const line = Array.from({ length: 161 }, (_, i): [number, number] => {
      const v = FROM + ((TO - FROM) * i) / 160;
      return [x(v), h - b - (bell(v, f.mean, f.sd) / high) * (h - b - t - 14)];
    });
    const tag = (v: number, text: string, cls: string, up: number) => {
      const half = text.length * 3.7 + 10;
      const cx = Math.max(half + 2, Math.min(width - half - 2, x(v)));
      return `<g class="${cls}"><path d="M${x(v)} ${up + 11}V${h - b}"/><rect x="${cx - half}" y="${up - 11}" width="${2 * half}" height="22" rx="6"/><text x="${cx}" y="${up + 4.5}" text-anchor="middle">${text}</text></g>`;
    };
    plot.innerHTML = `<svg class="chart bell" viewBox="0 0 ${width} ${h}" role="img" aria-label="Your forecast centered on ${pct(f.mean)}, with last year’s index at ${pct(LAST)}${sealed ? ` and the outcome at ${pct(y)}` : ""}">
${[0.98, 1, 1.02, 1.04, 1.06].map((v) => `<path class="grid" d="M${x(v)} ${t}V${h - b}"/><text x="${x(v)}" y="${h - 8}" text-anchor="middle">${v === 1 ? "no change" : pct(v, 0)}</text>`).join("")}
<path class="hill" d="${path(line)}L${x(TO)} ${h - b}L${x(FROM)} ${h - b}Z"/><path class="ridge" d="${path(line)}"/>${tag(LAST, width < 560 ? "2026" : "Last year, +1.43%", "last", 12)}${sealed ? tag(y, width < 560 ? pct(y) : `FERC’s index, ${pct(y)}`, "came", 40) : ""}</svg>`;
  });

  const changed = () => {
    tried = sealed ? tried : null;
    draw();
  };
  const mean = range(fig, "mean", (v) => pct(v / 1e4), changed);
  const spread = range(fig, "spread", (v) => `± ${fmt(v / 100, 1)} points`, changed);
  const outcome = range(fig, "outcome", (v) => pct(v / 1e4), changed);
  words.addEventListener("input", changed);
  close.addEventListener("click", () => {
    const by = now();
    sealed = sealed ? null : { by, seal: engine.seal(by) };
    tried = null;
    draw();
  });
  for (const [button, what] of [[open, "open"], [cheat, "cheat"], [guess, "guess"]] as const)
    button.addEventListener("click", () => {
      tried = what;
      draw();
    });
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
  draw();
}

/** Chapter 06: one corrected invoice, followed through the accounts. Amounts are the synthetic March 2027 example in crates/fpline-books/CONTRACT.md. */
import { finding, fmt, seg, slot, usd } from "../client/lib";

type Side = "debit" | "credit";
interface Posting {
  stage: number;
  name: string;
  side: Side;
  amount: number;
}
/** Each account's postings in order. The first stage is the original entry, then its reversal, then the replacement. */
const ACCOUNTS: { no: string; name: string; normal: Side; postings: Posting[] }[] = [
  {
    no: "864",
    name: "Compressor maintenance",
    normal: "debit",
    postings: [
      { stage: 0, name: "Repairs, March", side: "debit", amount: 120 },
      { stage: 1, name: "Reversal", side: "credit", amount: 120 },
      { stage: 2, name: "Replacement", side: "debit", amount: 115 },
    ],
  },
  {
    no: "232",
    name: "Accounts payable",
    normal: "credit",
    postings: [
      { stage: 0, name: "Repairs, March", side: "credit", amount: 120 },
      { stage: 1, name: "Reversal", side: "debit", amount: 120 },
      { stage: 2, name: "Replacement", side: "credit", amount: 115 },
    ],
  },
];
/** Figures for the whole company, before and after the correction, in cents. */
const FIGURES: [what: string, before: number, after: number][] = [
  ["Owed to vendors", 20000, 19500],
  ["Operating expense, March", 33003, 32503],
];
const STAGES = ["first", "undo", "new"];
const SAYS = ["Two work orders post as one *$120* entry", "The reversal cancels the first entry *in full*, and both stay on file", "The replacement carries *$115*, and EBITDA rises by $5"];
const DUE: [day: string, who: string, cents: number, moved?: boolean][] = [
  ["Apr 1", "Two employees", 3002],
  ["Apr 15", "Parts vendor and auditor", 10000],
  ["Apr 22", "Parts vendor, corrected", 9500, true],
  ["Apr 30", "County property tax", 10001],
];

export function correction(fig: HTMLElement) {
  const out = slot(fig, "out");
  const show = (id: string) => {
    const stage = STAGES.indexOf(id);
    const done = stage === 2;
    const accounts = ACCOUNTS.map((a) => {
      const posted = a.postings.filter((p) => p.stage <= stage);
      const sum = (side: Side) => posted.filter((p) => p.side === side).reduce((n, p) => n + p.amount, 0);
      const balance = a.normal === "debit" ? sum("debit") - sum("credit") : sum("credit") - sum("debit");
      const line = (side: Side) => posted.map((p) => `<li class="${p.side === side ? `s${p.stage}${p.stage === stage ? " fresh" : ""}` : "blank"}">${p.side === side ? `<span>${p.name}</span><b>${fmt(p.amount, 2)}</b>` : ""}</li>`).join("");
      return `<section class="t-account"><h4><b>${a.no}</b> ${a.name}</h4><div><div><small>Debit</small><ul>${line("debit")}</ul></div><div><small>Credit</small><ul>${line("credit")}</ul></div></div><p>Balance from these entries <b>${usd(balance * 100)}</b></p></section>`;
    }).join("");
    const bars = FIGURES.map(([what, before, after]) => {
      const now = done ? after : before;
      return `<li><span>${what}</span><b>${usd(now)}</b>${done ? `<em>${usd(after - before)}</em>` : ""}</li>`;
    }).join("");
    out.innerHTML = `<div class="ledger-view"><ol class="papers"><li class="${stage >= 0 ? "on" : ""}"><small>Work orders</small><b>$100 + $20</b></li><li class="${stage >= 1 ? "on" : ""}"><small>Corrected bill</small><b>$95</b></li></ol><div class="t-accounts">${accounts}</div><div class="effects"><ul>${bars}<li><span>EBITDA</span><b>${done ? "+$5.00" : "No change yet"}</b></li><li><span>After-tax income</span><b>${done ? "+$5.00" : "No change yet"}</b></li></ul><div class="due"><small>Still to pay in April</small><ol>${DUE.map(([day, who, cents, moved]) => {
      const amount = moved && !done ? 10000 : cents;
      return `<li class="${moved && done ? "moved" : ""}" style="--w:${amount / 10001}"><small>${day}</small><i></i><b>${usd(amount)}</b><span>${moved && !done ? "Parts vendor" : who}</span></li>`;
    }).join("")}</ol></div></div></div>`;
    finding(fig, SAYS[stage]!);
  };
  seg(fig, "stage", show);
  show("first");
}

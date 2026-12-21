/** Chapter 06: one corrected invoice, followed through the books. Amounts are the synthetic March 2027 example in crates/fpline-books/CONTRACT.md. */
import { fmt, seg, slot, usd } from "../client/lib";

type Line = [account: string, name: string, debit: number, credit: number];
const entry = (head: string, note: string, tone: string, lines: Line[]) =>
  `<article class="entry ${tone}"><header><strong>${head}</strong><span>${note}</span></header><table><thead><tr><th scope="col">Account</th><th scope="col">Debit</th><th scope="col">Credit</th></tr></thead><tbody>${lines
    .map(([no, name, d, c]) => `<tr class="${c ? "cr" : ""}"><th scope="row"><b>${no}</b> ${name}</th><td>${d ? fmt(d, 2) : ""}</td><td>${c ? fmt(c, 2) : ""}</td></tr>`)
    .join("")}</tbody></table></article>`;

const FIRST = entry("Repairs, March", "Two work orders, $100 and $20", "", [
  ["864", "Compressor maintenance", 120, 0],
  ["232", "Accounts payable", 0, 120],
]);
const REVERSAL = entry("Reversal", "Undoes the first entry in full", "undo", [
  ["232", "Accounts payable", 120, 0],
  ["864", "Compressor maintenance", 0, 120],
]);
const SECOND = entry("Replacement", "Work orders of $95 and $20", "new", [
  ["864", "Compressor maintenance", 115, 0],
  ["232", "Accounts payable", 0, 115],
]);

const CHANGES: [what: string, before: number, after: number, why: string][] = [
  ["Owed to vendors, account 232", 20000, 19500, "$115 for repairs and $80 to the auditor"],
  ["Operating expense for March", 33003, 32503, "Wages, the audit and property tax stay as they were"],
  ["EBITDA", 0, 500, "Rises by the whole $5"],
  ["After-tax income", 0, 500, "The approved tax provision is a fixed input here"],
];
const DUE: [day: string, who: string, cents: number, moved?: boolean][] = [
  ["Apr 1", "Two employees", 3002],
  ["Apr 15", "Parts vendor and auditor", 10000],
  ["Apr 22", "Parts vendor, corrected invoice", 9500, true],
  ["Apr 30", "County property tax", 10001],
];

const VIEWS: Record<string, () => string> = {
  first: () =>
    `<div class="entries">${FIRST}<dl class="held"><div><dt>Owed to vendors, account 232<small>Repairs, and $80 to the auditor</small></dt><dd>$200.00</dd></div><div><dt>Operating expense for March<small>With wages and property tax</small></dt><dd>$330.03</dd></div></dl></div><p class="says"><strong>Two work orders become one posting.</strong> The entry carries both work order IDs and a fingerprint of the workpaper they came from.</p>`,
  posted: () =>
    `<div class="entries">${FIRST.replace('class="entry ', 'class="entry kept ')}${REVERSAL}${SECOND}</div><p class="says"><strong>Nothing is edited in place.</strong> The first entry stays, the reversal cancels it and names the correction that caused it, and the replacement carries the new workpaper.</p>`,
  changed: () =>
    `<div class="changed"><table class="ledger"><thead><tr><th scope="col">What changed</th><th scope="col">Before</th><th scope="col">After</th><th scope="col">Change</th></tr></thead><tbody>${CHANGES.map(
      ([what, before, after, why]) =>
        `<tr><th scope="row">${what}<small>${why}</small></th><td>${before ? usd(before) : ""}</td><td>${before ? usd(after) : ""}</td><td class="delta">${after > before ? "+" : ""}${usd(after - before)}</td></tr>`,
    ).join("")}</tbody></table><div class="due"><h4>Still to pay, by due date</h4><ol>${DUE.map(
      ([day, who, cents, moved]) => `<li class="${moved ? "moved" : ""}" style="--w:${cents / 10001}"><small>${day}</small><span>${who}</span><b>${usd(cents)}</b></li>`,
    ).join("")}</ol><p>Total <b>${usd(DUE.reduce((n, d) => n + d[2], 0))}</b></p></div></div>`,
};

export function correction(fig: HTMLElement) {
  const out = slot(fig, "out");
  const show = (stage: string) => {
    out.innerHTML = VIEWS[stage]!();
  };
  seg(fig, "stage", show);
  show("first");
}

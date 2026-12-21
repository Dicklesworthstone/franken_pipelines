/** What the site says: the opening, nine chapters and the close. */
import { commandCount, crates, envelopes, flags, plannedCrates, questions, refusals, sources, totals } from "./data";
import { issuesUrl, planUrl, repo } from "./layout";
import { askBooks, calendar, cohort, commandPanel, delays, families, FAMILIES, filings, layers, LAYERS, overflow, ripple, sealed, staircase } from "./panels";
import { type Chapter, chapter, copy, embed, escape, eyebrow, figure, flag, grouped, type Icon, icon, indexed, range, read, section, seg, spell, title, toggle } from "./parts";

const spaced = (name: string) => name.replace(/([a-z])([A-Z])/g, "$1 $2");

/* ---------- 01 The gap ---------- */

const gap: Chapter = {
  id: "gap",
  label: "The gap",
  short: "Gap",
  colour: "#ffe04a",
  title: "A pipeline number loses its *evidence* at every handoff.",
  thesis:
    "The control room, billing, accounting and the annual filing each pass on a single figure. Which meter it came from and how far off it could be stay behind.",
  blurb: "Each system at a pipeline company passes on a number and drops how it was known. See what goes missing between the meter and the filing.",
  panel: filings,
  tiles: [
    { label: "Handoffs", value: "6 → 0", says: "facts about a delivery, from the meter to the annual filing", to: "handoffs" },
    { label: "Two zeros", value: "0 ≠ 0", says: "a clean mile and a mile nobody inspected", to: "zeros" },
    { label: "Public data", value: "1 h to 1 yr", says: "how old a public number is when you first see it", to: "sources" },
  ],
  sections: [
    section({
      id: "handoffs",
      eyebrow: "Meter to filing",
      title: "Follow one delivery *from the meter to the filing*.",
      kicker: "Each ribbon is something the meter technician knew about the same day’s gas. Pick a system to see what its reader still has.",
      body: figure({
        name: "handoffs",
        finding: "At the billing desk, *3 of 6 facts* are left",
        hint: "Pick a system, or switch to the same delivery carried as a claim",
        source: ["page"],
        room: [1328, 642],
        body: `<div class="row between">${seg("lane", "How the number travels", [["usual", "The usual way"], ["claim", "As a FrankenPipelines claim"]], "usual")}<p class="constant"><b>512,340</b> Dth, the same at every stop</p></div><div data-slot="stage"></div><div class="reader" data-slot="reader" aria-live="polite"></div>`,
        foot: "What each system drops is typical of the industry and varies by company.",
        chips: ["synthetic delivery", "6 systems", "6 facts"],
      }),
    }),
    section({
      id: "zeros",
      eyebrow: "Two kinds of zero",
      title: "“Nobody looked” and “nothing found” *both print as 0*.",
      kicker: "In a spreadsheet an uninspected mile looks as good as a clean one. FrankenPipelines gives each its own answer and refuses to add them up.",
      body: figure({
        name: "zeros",
        finding: "*41 miles* read 0, and the zeros all look the same",
        hint: "Switch views, then point at a mile",
        source: ["page"],
        room: [663, 317],
        body: `<div class="row between">${seg("view", "How the line is shown", [["sheet", "In a spreadsheet"], ["claims", "With its evidence"]], "sheet")}<p class="constant" data-slot="mile">48 miles of pipe</p></div><div class="line-map" data-slot="map"></div><div class="tally" data-slot="tally"></div>`,
        foot: "Adding an unasked question to a real zero is refusal 250, `UnaskedAsZero`.",
        chips: ["synthetic line", "48 miles"],
      }),
    }),
  ],
};

/* ---------- 02 Evidence ---------- */

const LEVELS = ["Assumed", "Modeled, never checked", "Modeled and checked", "Reported in a filing", "Measured"];
const input = (name: string, detail: string, i: number, level: number) =>
  `<fieldset class="given" data-given="${i}"><legend>${name}</legend><p>${detail}</p>${range(`level${i}`, "Known by", 0, 4, 1, level, LEVELS[level]!)}<div class="seg mini" role="group" aria-label="Whether the ${name.toLowerCase()} is current" data-seg="state${i}">${[["current", "Current"], ["stale", "Out of date"], ["withheld", "Never read"]].map(([v, t], k) => `<button type="button" data-v="${v}" aria-pressed="${!k}">${t}</button>`).join("")}</div></fieldset>`;

const evidence: Chapter = {
  id: "evidence",
  label: "Evidence",
  short: "Evidence",
  colour: "#52e0a4",
  title: "Every answer says *how it is known*.",
  thesis:
    "Each number is a claim with a source, a date, an uncertainty and a limit on its use. Combine several and the weakest one sets the limit for the result.",
  blurb: "Each number is a claim with a source, a time, an uncertainty and a limit on its use. The weakest input sets the limit for the result.",
  panel: families,
  tiles: [
    { label: "Weakest input", value: "5 levels", says: "from assumed to measured, checked by the claim crate", to: "claims" },
    { label: "Refusals", value: String(refusals.length), says: "reasons to stop, each with a number and an exit code", to: "refusals" },
    { label: "Sources", value: String(sources.length), says: "public datasets with their delay, format and terms on record", to: "sources" },
  ],
  sections: [
    section({
      id: "claims",
      eyebrow: "The weakest input decides",
      title: "Weaken one input and *watch the result drop*.",
      kicker: "Delivered energy is volume times heating value, over a gas day. Change how any of the three is known, or what you want the answer for.",
      body: figure({
        name: "claims",
        finding: "The weakest input sets the limit: this result is good for *deciding what to check next*",
        hint: "Drag an input down, or mark it out of date",
        source: ["claim"],
        room: [1132, 622],
        body: `<div class="row between"><span class="label">I want to know</span>${seg("purpose", "What the answer is for", [["physical", "What flowed"], ["filed", "What was filed"], ["prediction", "What will flow"]], "physical")}</div><div class="claims"><div class="givens">${input("Metered volume", "497,417 Mcf", 0, 4)}${input("Heating value", "1,030 Btu per cubic foot", 1, 1)}${input("Gas-day hours", "23, from the calendar", 2, 4)}</div><svg class="wires" data-slot="wires" viewBox="0 0 100 300" preserveAspectRatio="none" aria-hidden="true"></svg><div data-slot="card" aria-live="polite"></div></div>`,
        foot: "The amounts are synthetic. The limits, states and refusal codes come from the crate.",
        chips: ["3 inputs", "5 levels", "3 uses"],
        how: "Each input is turned into a claim and the claims are combined by the project’s own rule, in which the result can be no stronger than its weakest input. The limit also depends on the question: a filing is good evidence of what was filed and weaker evidence of what physically flowed.",
      }),
    }),
    section({
      id: "refusals",
      eyebrow: "Refusals",
      title: "When it can’t answer, it *names the rule that stopped it*.",
      kicker: "Each square is one registered reason to refuse, with a number, a plain meaning and an exit code that a script can branch on.",
      body: figure({
        name: "refusals",
        finding: `*${refusals.length} refusals*, from missing heat content to sealed answers`,
        hint: "Point at a square, use the arrow keys, or search",
        source: ["registry"],
        room: [1675, 671],
        body: `<div class="finder"><label class="field">${icon("search")}<span class="sr">Search refusals</span><input type="search" placeholder="Try “heating value”" autocomplete="off" spellcheck="false" data-slot="query"></label><div class="chips" data-slot="chips">${["meter", "refund", "stale", "leak", "tariff", "sealed"].map((w) => `<button type="button" class="chip" data-word="${w}">${w}</button>`).join("")}</div><p class="count" data-slot="count" aria-live="polite"></p></div><div class="matrix"><div data-slot="grid"></div><aside data-slot="detail" aria-live="polite"></aside></div>${embed("refusals", refusals.map((r) => [r.code, spaced(r.name), r.meaning, r.exit]))}${embed("families", FAMILIES)}`,
        foot: "The wording is the registry’s own, without its pointers into the plan.",
        chips: [`${Object.keys(FAMILIES).length} subjects`, "exit codes 3 to 9"],
      }),
    }),
    section({
      id: "sources",
      eyebrow: "Public data",
      title: "Know *how old* a public number is before you rely on it.",
      kicker: "Every source the project reads has its delay, format and terms on record, so a screen can’t use a filing that hadn’t been published yet.",
      body: figure({
        name: "sources",
        finding: "The fastest source runs *an hour* behind. The slowest runs *a year* behind.",
        hint: "Point at a dot to see the dataset",
        source: ["registry"],
        still: true,
        body: delays,
        foot: "Daily flows from pipeline bulletin boards are described but not collected until their terms are cleared.",
        chips: [`${sources.length} sources`, `${sources.filter((s) => s.access === "public_keyless").length} need no key`],
      }),
    }),
  ],
};

/* ---------- 03 Rates ---------- */

const rates: Chapter = {
  id: "rates",
  label: "Rates and refunds",
  short: "Rates",
  colour: "#ffb547",
  title: "Check a rate before you *pay it or file it*.",
  thesis:
    "Ceilings on most oil pipeline rates move each July 1 with a federal index. A gas pipeline can collect a new rate for months before FERC settles it. This is the part of the project being built first.",
  blurb: "Work out a July 1 oil rate ceiling, audit a freight bill four ways, and find the day a refund would outgrow its reserve.",
  panel: staircase,
  tiles: [
    { label: "Ceilings", value: "$0.0001", says: "the step a ceiling is rounded to, once", to: "ceiling" },
    { label: "FERC’s index", value: "10⁻⁹", says: "points of error allowed when repeating FERC’s own review", to: "cohort" },
    { label: "Freight bills", value: "4 checks", says: "ceiling, component, tickets and payments", to: "invoices" },
    { label: "Refunds", value: "1 date", says: "the first day the reserve falls short", to: "refund" },
  ],
  sections: [
    section({
      id: "ceiling",
      eyebrow: "The July 1 ceiling",
      title: "Last year’s ceiling times the index, *rounded once*.",
      kicker: "Spreadsheets go wrong by rounding twice, picking up the wrong year’s multiplier or starting from the filed rate instead of the ceiling.",
      body: figure({
        name: "ceiling",
        finding: "A $1.3906 ceiling becomes *$1.4105*",
        hint: "Move last year’s ceiling, or try the two cases that can’t be answered",
        source: ["tariff"],
        room: [869, 504],
        body: `<div class="split"><div class="stackit">${range("prior", "Last year’s ceiling", 5000, 30000, 1, 13906, "$1.3906 per barrel")}<span class="label">Index year starting</span>${seg("year", "Index year", [["1014290", "July 2026"], ["1019976", "July 2025"], ["1022547", "July 2024"]], "1014290")}<span class="label">Or try to trip it up</span><div class="chips"><button type="button" class="chip" data-do="tie">An exact tie</button><button type="button" class="chip" data-do="cad">Canadian dollars</button></div></div><div data-slot="out" aria-live="polite"></div></div>`,
        foot: "The calculation says nothing about whether a tariff is in effect.",
        chips: ["exact integers", "one rounding", "18 CFR 342.3"],
        how: "Rates are held as whole hundredths of a cent and the multiplier as whole millionths, so the product is exact. It’s rounded once, to the nearest hundredth of a cent. An exact tie returns both neighbors, because the tariff has to say which way a tie goes. The multipliers are FERC’s published values.",
      }),
    }),
    section({
      id: "cohort",
      eyebrow: "FERC’s index review",
      title: "A close answer can come from *the wrong pipelines*.",
      kicker: "FERC resets the oil index every five years from a list of pipelines it trims at both ends. Repeating that review exactly is the project’s first test of itself.",
      body: figure({
        name: "cohort",
        finding: "The headline agreed to *0.05 points*. The list of pipelines was *four short*.",
        source: ["plan"],
        still: true,
        body: cohort,
        foot: "The pass mark is now the same list, the same weights and an error under a billionth of a point. That gate is still open.",
        chips: ["final order: −0.547985307557", "195 eligible, 155 kept"],
        how: "FERC published the workbooks behind its November 2025 proposal and its April 2026 final order. The project’s ratebase crate replays both from the original cells. An early approximation landed within 0.05 points of the proposal with 192 eligible pipelines and 154 kept, against FERC’s 196 and 156. Both failures stay on the record.",
      }),
    }),
    section({
      id: "invoices",
      eyebrow: "Freight bills",
      title: "A bill can clear the ceiling and *still be wrong*.",
      kicker: "FrankenPipelines runs four tests on each line and returns a list for a person to review, largest amount first.",
      body: figure({
        name: "invoices",
        finding: "At $1.40 the bill passes the ceiling and is *$150,000* over the filed rate",
        hint: "Drag the billed rate through the three zones",
        source: ["example"],
        room: [1109, 466],
        body: `${range("billed", "Billed rate on one million barrels", 120, 150, 1, 140, "$1.40 per barrel")}<div data-slot="ruler"></div><div class="tests" data-slot="tests" aria-live="polite"></div>`,
        foot: "A flag is a question to ask the carrier. The software does not decide what was owed.",
        chips: ["synthetic amounts", "1,000,000 barrels"],
        how: "The bill is compared with the July ceiling, with the tariff component for that route and grade, with the delivery tickets, and with what has already been paid, credited or refunded. In this example 600,000 of the barrels have been billed, $30,000 of the bill is unpaid, $20,000 was credited and $10,000 refunded.",
      }),
    }),
    section({
      id: "refund",
      eyebrow: "Refund exposure",
      title: "Find the day a refund would *outgrow the reserve*.",
      kicker: "While a rate case is open, a gas pipeline may have to return part of what it collects, with interest.",
      body: figure({
        name: "refund",
        finding: "At the 78¢ end of the range, the reserve falls short on *February 15, 2028*",
        hint: "Move the reserve, or the rate you think FERC will settle on",
        source: ["tariff"],
        room: [933, 611],
        body: `<div class="controls four">${range("collected", "Rate being collected", 80, 110, 1, 92, "92¢ per Dth")}${range("final", "Lowest final rate", 60, 91, 1, 78, "78¢ per Dth")}${range("bps", "Interest", 300, 1000, 25, 750, "7.50% a year")}${range("reserve", "Reserve", 1, 14, 0.25, 6, "$6.00 million")}</div><div class="plot" data-slot="plot"></div><div class="reads three">${read("low", "If the final rate lands high")}${read("high", "If it lands at your lowest")}${read("day", "First day the reserve falls short")}</div>`,
        foot: "A scenario on synthetic volumes. Nothing here predicts what FERC will order.",
        chips: ["500 days of collections", "100,000 Dth a day"],
        how: "Collections run for 500 days from January 1, 2027. Interest accrues daily and compounds at the end of each quarter. The upper edge uses your lowest final rate and the lower edge uses a rate halfway back to the one being collected. The date is found by day, in whole cents.",
      }),
    }),
  ],
};

/* ---------- 04 Liquids ---------- */

const liquids: Chapter = {
  id: "liquids",
  label: "Liquids",
  short: "Liquids",
  colour: "#ff9466",
  title: "Share a full oil line *by the filed rule*.",
  thesis:
    "When shippers ask for more space than an oil line has, the tariff decides who gets how much. When their crudes mix, the quality bank decides who pays whom. Every shipper should be able to repeat both.",
  blurb: "Share out a full oil line by the tariff’s own rule, follow batches down the pipe, and settle a quality bank when crudes mix.",
  panel: overflow,
  tiles: [
    { label: "Apportionment", value: "7 shippers", says: "one full line, and the same awards with the names swapped", to: "apportion" },
    { label: "Batches", value: "96 miles", says: "of four crudes, with every arrival time", to: "batches" },
    { label: "Quality bank", value: "1.11%", says: "sulfur by mass, where averaging by volume says 1.00%", to: "quality" },
  ],
  sections: [
    section({
      id: "apportion",
      eyebrow: "Apportionment",
      title: "Seven shippers want more than *the line can carry*.",
      kicker: "Most of the space goes by past volumes and a slice is held for new shippers. The crate then swaps the names and runs it again, to show that who you are doesn’t matter.",
      body: figure({
        name: "apportion",
        finding: "*38,000 barrels a day* are turned away, 27.5% of what was asked",
        hint: "Change the capacity, the rule or what Shipper A asks for",
        source: ["batch"],
        room: [1052, 651],
        body: `<div class="controls four">${range("capacity", "Line capacity", 60, 150, 1, 100, "100,000 barrels a day")}${range("pool", "Held for new shippers", 0, 250, 5, 100, "10% of capacity")}${range("cap", "Cap per new shipper", 5, 50, 1, 25, "2.5% of capacity")}${range("ask", "Shipper A asks for", 20, 140, 1, 70, "70,000 barrels a day")}</div><div class="plot" data-slot="flow"></div><div class="reads three">${read("cut", "Turned away")}${read("swap", "Name-swap check")}${read("digest", "Receipt")}</div>`,
        foot: "Band height is barrels a day. The dashed ends are what each shipper asked for and didn’t get.",
        chips: ["2 regular shippers", "5 new shippers"],
        how: "The rule has a pool for new shippers, a cap on each new shipper’s award, and a return of unused space to the regular shippers, who share it by their history. The receipt is a fingerprint of the inputs and the awards, so the same inputs always give the same receipt.",
      }),
    }),
    section({
      id: "batches",
      eyebrow: "Batch tracking",
      title: "Follow four crudes *down one pipe*.",
      kicker: "Batches travel end to end with nothing between them. The lower chart is the same trip drawn as distance against time, so a steeper band is a faster line.",
      body: figure({
        name: "batches",
        finding: "Light sweet reaches mile 96 at *24 h 00 min*",
        hint: "Drag through the two days, or let it run",
        source: ["batch"],
        room: [872, 639],
        body: `<div class="pipe-view" data-slot="pipe"></div><div class="controls three"><button type="button" class="btn sm" data-do="play">${icon("play")}<span>Run</span></button>${range("clock", "Since the first batch entered", 0, 2880, 10, 900, "15 h 00 min")}${range("flow", "Flow", 2000, 6000, 100, 4000, "4,000 barrels an hour")}</div>`,
        foot: "Each position is a modeled claim. A delivery ticket is what proves a batch arrived.",
        chips: ["synthetic line", "1,000 barrels a mile"],
      }),
    }),
    section({
      id: "quality",
      eyebrow: "Quality bank",
      title: "Who pays when *crudes mix*?",
      kicker: "A barrel of heavy crude weighs more, so averaging by volume understates the sulfur. FrankenPipelines blends by mass and then settles the money.",
      body: figure({
        name: "quality",
        finding: "The heavy shipper pays *$444.44* and the light shipper receives *$555.56*",
        hint: "Change the heavy crude, or remove the tariff clause",
        source: ["batch"],
        room: [965, 543],
        body: `<div class="controls three">${range("density", "Heavy crude’s density", 850, 1000, 5, 1000, "1,000 kg per cubic meter")}${range("sulfur", "Heavy crude’s sulfur", 50, 400, 5, 200, "2.00% by mass")}${toggle("cited", "The tariff says who holds the difference", true)}</div><div data-slot="out" aria-live="polite"></div>`,
        foot: "If the amounts don’t net to zero and the tariff doesn’t say who holds the difference, nothing is posted. That is refusal 155.",
        chips: ["1,000 barrels each", "50¢ per 1% of sulfur"],
        how: "Each shipper pays or receives the difference between their crude’s sulfur and the blend’s, at 50¢ a barrel for each 1%. The leftover is rounded once from the exact sum, so it can differ by a cent from the two rounded payments. The volume average is shown for comparison. The crate refuses to average API gravity directly, which is refusal 765.",
      }),
    }),
  ],
};

/* ---------- 05 The gas day ---------- */

const gasday: Chapter = {
  id: "gas-day",
  label: "The gas day",
  short: "Gas day",
  colour: "#3fd9c7",
  title: "Close the gas day *to the meter*.",
  thesis:
    "A gas day starts at 9 a.m. Central, and twice a year it’s an hour short or an hour long. Nominations, schedules and every shipper’s share hang on that clock.",
  blurb: "Gas days of 23, 24 and 25 hours, five nomination cycles, and shippers’ shares that add up exactly to the meter reading.",
  panel: calendar,
  tiles: [
    { label: "The clock", value: "23 h", says: "in the gas day that starts March 13, 2027", to: "clock" },
    { label: "Allocation", value: "±0 Dth", says: "between the shippers’ shares and the meter", to: "allocate" },
    { label: "Lost gas", value: "3 causes", says: "that one leftover number can’t tell apart", to: "lost-gas" },
  ],
  sections: [
    section({
      id: "clock",
      eyebrow: "Gas-day clock",
      title: "Divide by 24 and *two days a year are wrong*.",
      kicker: "The clocks change inside the gas day that starts on the Saturday. The time crate carries its own copy of the official time zone file, so a date resolves the same way on every machine.",
      body: figure({
        name: "clock",
        finding: "On March 13, 240,000 Dth is *10,435 Dth an hour*. Dividing by 24 is off by 435.",
        hint: "Compare an ordinary day with the two clock changes, or pick a date",
        source: ["time"],
        room: [631, 480],
        body: `<div class="row between">${seg("preset", "Gas day", [["spring", "Spring change"], ["plain", "Ordinary day"], ["fall", "Fall change"]], "spring")}<label class="field date"><span class="sr">Gas day</span><input type="date" min="2026-01-01" max="2030-12-30" value="2027-03-13" data-slot="date"></label></div><div class="plot" data-slot="plot"></div>`,
        foot: "The industry’s standard five nomination cycles, in Central clock time. A tariff can differ.",
        chips: ["9 a.m. to 9 a.m.", "5 cycles"],
      }),
    }),
    section({
      id: "allocate",
      eyebrow: "Allocation",
      title: "Split the meter reading *so it adds up*.",
      kicker: "Four shippers scheduled 104,000 Dth and the meter read something else. The agreement at that point says how the difference is shared.",
      body: figure({
        name: "allocate",
        finding: "The shares add up to *97,003 Dth*, the corrected reading",
        hint: "Move the meter reading, correct it, or change the method",
        source: ["prover"],
        room: [1058, 530],
        body: `<div class="controls three">${range("measured", "The meter read", 90000, 116000, 1, 100001, "100,001 Dth")}${range("corrected", "Later corrected to", 90000, 116000, 1, 97003, "97,003 Dth")}${toggle("late", "The correction misses the deadline")}</div><div class="row between">${seg("method", "Allocation method", [["prorata", "Pro rata"], ["ranked", "Ranked"], ["swing", "Swing"], ["oba", "Operator account"]], "prorata")}<p class="constant" data-slot="says"></p></div><div class="plot" data-slot="plot" aria-live="polite"></div>`,
        foot: "The first statement stays on file and each shipper gets the change. A correction after the window closes is refusal 142.",
        chips: ["synthetic shippers", "whole Dth"],
        how: "Shares are split in whole units. Leftover units go to the largest fractions first, so the total always equals the meter. Shares that don’t add up to the meter are refusal 101.",
      }),
    }),
    section({
      id: "lost-gas",
      eyebrow: "Lost gas",
      title: "Lost gas doesn’t say *where it went*.",
      kicker: "Take deliveries and fuel from receipts and something is left. Meter error, gas still packed in the line and a real loss all look the same in that total.",
      body: figure({
        name: "lost",
        finding: "*18,000 Dth* are left over, with no cause attached",
        hint: "Move the leftover, then ask three things of it",
        source: ["prover", "page"],
        room: [789, 456],
        body: `<div class="split wide-left"><div class="plot" data-slot="plot"></div><div class="stackit">${range("lost", "Left over for the year", -40, 60, 1, 18, "18,000 Dth")}<div class="asks">${[["screen", "Screen it"], ["cause", "Name the cause"], ["balance", "Adjust the books to match"]].map(([v, t], i) => `<button type="button" class="ask" data-ask="${v}" aria-pressed="${i === 0}">${t}</button>`).join("")}</div><div data-slot="out" aria-live="polite"></div></div></div>`,
        foot: "The crate declines to name a cause, or to change a ticket until the difference disappears.",
        chips: ["synthetic year", "refusals 104 and 107"],
      }),
    }),
  ],
};

/* ---------- 06 The books ---------- */

const books: Chapter = {
  id: "books",
  label: "The books",
  short: "Books",
  colour: "#86b6ff",
  title: "Trace a correction *through every account it touched*.",
  thesis:
    "FrankenPipelines prepares each entry from its workpaper, reverses the old one in full and keeps both. It posts today into isolated books of synthetic data.",
  blurb: "Correct one invoice and follow the change through payables, expense, EBITDA and the payment calendar, with the first posting kept.",
  panel: ripple,
  tiles: [
    { label: "A correction", value: "3 entries", says: "the first, its reversal and its replacement", to: "correction" },
    { label: "Questions", value: "2.4×", says: "coverage, with the definition and the fraction behind it", to: "ask-books" },
    { label: "Accounts", value: "FERC", says: "Uniform System of Accounts, with tax and GAAP beside it", to: "ask-books" },
  ],
  sections: [
    section({
      id: "correction",
      eyebrow: "Correcting a closed month",
      title: "A $100 invoice was *really $95*.",
      kicker: "March had a compressor repair billed at $100, beside a $20 one. The vendor sends a corrected bill. Step through what the accounts hold.",
      body: figure({
        name: "correction",
        finding: "Two work orders post as one *$120* entry",
        hint: "Step through the correction",
        source: ["example"],
        room: [1304, 731],
        body: `${seg("stage", "Stage", [["first", "1. First posting"], ["undo", "2. Reversal"], ["new", "3. Replacement"]], "first")}<div data-slot="out" aria-live="polite"></div>`,
        foot: "Nothing is edited in place. Each entry names the correction that caused it and the workpaper it came from.",
        chips: ["864 is compressor maintenance", "232 is accounts payable"],
      }),
    }),
    section({
      id: "ask-books",
      eyebrow: "Questions with a recipe",
      title: "Ask the books a question, *get the postings behind it*.",
      kicker: "Each question is a saved recipe. The answer lists the commands it ran and what they returned.",
      body: figure({
        name: "ask-books",
        finding: "Three questions an auditor asks, and *what the books answer*",
        source: ["example"],
        still: true,
        body: askBooks,
        foot: "Synthetic August example from the project’s documentation, run against its local service.",
        chips: ["fpline-books", "operator read access"],
      }),
    }),
  ],
};

/* ---------- 07 Agents ---------- */

const real = "C001060"; // The golden fixture's company ID belongs to a real filer; the page shows a synthetic one.
const clean = (v: unknown) => JSON.parse(JSON.stringify(v).replaceAll(real, "C900001"));

const CLAIMS: Record<string, [claim: string, holder: string]> = {
  execution_authorized: ["Operate the line on this answer", "Controller and management"],
  integrity_signoff: ["This defect is no longer a threat", "Integrity expert"],
  maop_of_record_claim: ["This is the official maximum pressure", "Pressure records owner"],
  regulatory_compliance_claim: ["The operator meets this regulation", "Compliance owner"],
  custody_transfer_certified: ["This volume is certified for sale", "Tariff’s measurement authority"],
  filing_claim: ["This has been filed", "Filing officer"],
  return_to_service: ["This segment can go back into service", "Operator’s management"],
  tariff_effectiveness_claim: ["This rate is legally in force", "Tariff officer, reporting FERC’s act,"],
  hca_designation: ["This is a high-consequence area", "Integrity program"],
  no_leak_claim: ["There is no leak", "Controller and leak-detection owner"],
};
const never = `<ul class="never">${flags
  .map((f) => {
    const row = CLAIMS[f.flag];
    if (!row) throw Error(`The registry has a flag this page does not describe: ${f.flag}`);
    return `<li>${icon("lock")}<strong>${row[0]}</strong><code>${f.flag.replaceAll("_", "_<wbr>")}: <b>false</b></code><small>Only the ${row[1][0]!.toLowerCase()}${row[1].slice(1)} can say so</small></li>`;
  })
  .join("")}</ul>`;

const READERS: Record<string, string> = {
  AGENT: "AI agents",
  RATES: "Rate analysts",
  INTEG: "Data stewards",
  CTRL: "Controllers",
  OWNER: "Project owners",
  REGR: "Regulatory staff",
  EXEC: "Executives",
  FIN: "Finance",
};
/** The registry's questions in plain words. */
const PLAIN: Record<string, string> = {
  "Q-AGENT-01": "Where am I, who am I acting as, and what may I do next?",
  "Q-AGENT-03": "What changed since I was last here?",
  "Q-AGENT-06": "What is left for this milestone, and which gate fails?",
  "Q-CTRL-02": "Can any output of this system reach my console?",
  "Q-DATA-01": "Which sources feed this result, and what blocks publishing it?",
  "Q-DATA-02": "Where did this filed number come from, and which version was it?",
  "Q-DATA-03": "What changed in this company’s filings since a date?",
  "Q-DATA-04": "Does this system’s boundary close, and on what heat basis?",
  "Q-DATA-05": "How far back does this bulletin board go?",
  "Q-DATA-06": "Are these two company IDs the same company, and what links them?",
  "Q-OWNER-01": "Which of my decisions block this milestone, and by when?",
  "Q-RATES-01": "Do FERC’s workpaper cells agree with our independent calculation?",
  "Q-RATES-02": "What is the July 1 ceiling for this movement, and does it pass FERC’s cost comparison?",
  "Q-RATES-05": "Has this company filed for the year, and is the filing complete?",
  "Q-RATES-06": "Is this gate’s record verified as of the snapshot?",
  "Q-RATES-07": "Was this screen registered, and which packet comes next?",
  "Q-RATES-08": "Was this forecast locked before its period started?",
  "Q-REGR-01": "Which rate increases cross FERC’s threshold, and which bytes support each?",
  "Q-DEC-01": "Which alternatives are lawful, and how does each compare with doing nothing?",
  "Q-DEC-02": "What is this decision worth, and what would change it?",
  "Q-DEC-03": "Which tariff clause lets the owner keep each gain?",
  "Q-DEC-04": "Was this decision made on what was known then?",
  "Q-DEC-05": "Why did this practice run score as it did?",
  "Q-FA-01": "What hit this account, and which workpaper supports it?",
  "Q-FA-03": "What still blocks the month’s close?",
  "Q-FA-04": "What are EBITDA, cash flow, coverage and leverage, and why did revenue change?",
};
const asked = questions.map((q) => {
  const [says, reader] = [PLAIN[q.id], READERS[q.reader]];
  if (!says || !reader) throw Error(`The registry has a question this page does not describe: ${q.id}`);
  return { id: q.id, reader, says, runs: q.runs, milestone: q.milestone, steps: q.steps.map((s) => s.replaceAll(".", " ").replaceAll("_", "-")), refuses: q.refuses.map((c) => [c, spaced(refusals.find((r) => r.code === c)?.name ?? "")]) };
});
const running = asked.filter((q) => q.runs).length;
const analysts = asked.filter((q) => q.reader === READERS.RATES);

const agents: Chapter = {
  id: "agents",
  label: "For agents",
  short: "Agents",
  colour: "#b8a1ff",
  title: "Built for AI agents, with *people signing off*.",
  thesis:
    "An agent can read, calculate and prepare. A named person has to release anything that would be sent, filed or acted on.",
  blurb: "One JSON shape for every command, ten claims that are always false, and a release step that belongs to a person.",
  panel: commandPanel,
  tiles: [
    { label: "Responses", value: "1 shape", says: "for answers, plans and refusals", to: "envelope" },
    { label: "Questions", value: String(asked.length), says: `with a saved recipe, ${running} of them switched on`, to: "questions" },
    { label: "Never claimed", value: String(flags.length), says: "statements that are false in every response", to: "never" },
    { label: "Approval", value: "64 digits", says: "of fingerprint, tied to the exact words approved", to: "release" },
  ],
  sections: [
    section({
      id: "envelope",
      eyebrow: "The response",
      title: "Every command answers in *the same shape*.",
      kicker: "An agent never has to scrape a table or guess what an error message means.",
      body: figure({
        name: "envelope",
        finding: "An answer carries its *data*, its *snapshot* and *what to run next*",
        hint: "Choose a response and point at a field",
        source: ["golden"],
        room: [1282, 728],
        body: `${seg("kind", "Response", [["result", "An answer"], ["plan", "With a next step"], ["refusal", "A refusal"]], "result")}<div class="envelope"><div class="term"><header><i></i><i></i><i></i><span>stdout, one line, indented here</span></header><pre data-slot="json" tabindex="0" aria-label="JSON response"></pre></div><ul data-slot="keys"></ul></div>${embed("envelopes", clean(envelopes))}`,
        foot: "These are the responses the project’s own tests compare against, with a synthetic company ID.",
        chips: ["schema fp.v1", `${commandCount} commands`],
      }),
    }),
    section({
      id: "questions",
      eyebrow: "Questions",
      title: "Ask by *question*, and the recipe picks the commands.",
      kicker: "Each saved question names its reader, the commands that answer it and the refusals that can stop it.",
      body: figure({
        name: "questions",
        finding: `Rate analysts: *${analysts.filter((q) => q.runs).length} of ${analysts.length}* questions are switched on`,
        hint: "Pick a reader, then a question",
        source: ["registry"],
        room: [1267, 590],
        body: `<div class="chips readers" data-slot="readers"></div><div class="asked"><ul data-slot="list"></ul><div data-slot="recipe" aria-live="polite"></div></div>${embed("questions", asked)}`,
        foot: "The questions are paraphrased from the registry. The ones marked as planned have a recipe and no working answer yet.",
        chips: [`${Object.keys(READERS).length} kinds of reader`],
      }),
    }),
    section({
      id: "never",
      eyebrow: "Never claimed",
      title: `${spell(flags.length)} statements it *can never make*.`,
      kicker: "These fields are in every response and are always false. No command, role or setting turns one on.",
      body: figure({
        name: "never",
        finding: `*${flags.length} of ${flags.length}* are false, in every response`,
        source: ["registry"],
        still: true,
        body: never,
        foot: "Each names who does hold that authority, so an agent knows whom to ask.",
        chips: ["registries/flags.toml"],
      }),
    }),
    section({
      id: "release",
      eyebrow: "Approval",
      title: "Approval covers *these exact words*.",
      kicker: "A draft gets a fingerprint and the person who signs off approves that fingerprint. Edit the text afterwards and the approval no longer matches.",
      body: figure({
        name: "release",
        finding: "The draft is *waiting for approval*",
        hint: "Approve the draft, then change one digit",
        source: ["core"],
        room: [600, 436],
        body: `<div class="split even"><div class="stackit"><label class="draft"><span class="label">Draft nomination</span><textarea rows="5" spellcheck="false" data-slot="draft">Nominate 25,000 Dth from PT-100 to PT-240
Gas day 2027-03-13, Timely cycle
Contract CTR-7, firm primary</textarea></label><button type="button" class="btn go sm" data-do="approve">Approve this draft</button></div><div class="prints"><div><small>Approved</small><div class="print" data-slot="approved"></div></div><div><small>Draft now</small><div class="print" data-slot="now"></div></div><p data-slot="state" aria-live="polite"></p><code data-slot="digest"></code></div></div>`,
        foot: "Each square is one hex digit of the draft’s BLAKE3 fingerprint. Signed release tokens are planned for later milestones.",
        chips: ["256 bits", "64 hex digits"],
      }),
    }),
  ],
};

/* ---------- 08 The gym ---------- */

const RULES: [name: Icon, head: string, says: string, code: string][] = [
  ["lock", "The truth is sealed", "The agent sees what an operator would see. Asking for a meter’s hidden error is refused.", "601, 650"],
  ["book", "Simple rules play too", "Doing nothing, a rule of thumb, a scripted operator and a linear planner run the same worlds.", "4 rivals"],
  ["clock", "Forecasts are locked first", "Each is registered with an outside timestamp before its period starts. Late ones are marked as not counted.", "RFC 3161"],
  ["gauge", "Harm is kept apart from profit", "Money, hazards, conduct and reviewers’ time are reported side by side and never netted.", "4 columns"],
];
const gym: Chapter = {
  id: "gym",
  label: "The gym",
  short: "Gym",
  colour: "#ff86b8",
  title: "Let an agent practice on a pipeline that *exists only in software*.",
  thesis:
    "We know of no public test of whether an AI agent can manage a pipeline company. Hydrotest, the project’s gym, is meant to be one. The first version is planned for spring 2027.",
  blurb: "Hydrotest is a planned gym where agents run a synthetic pipeline company and are scored against simple rules. Try a small version.",
  panel: sealed,
  tiles: [
    { label: "Try it", value: "7 days", says: "on the gas desk, against two simple rules", to: "desk" },
    { label: "Scoring", value: "4 columns", says: "reported side by side, so a gain can’t hide harm", to: "scoring" },
    { label: "The goal", value: "30 years", says: "of a synthetic company run by agents, planned for 2029", to: "ladder" },
  ],
  sections: [
    section({
      id: "desk",
      eyebrow: "A week on the gas desk",
      title: "Nominate gas for *seven cold days*.",
      kicker: "A power plant burns more gas when it’s cold. Being short costs three times what being long does. Two simple rules play the same week.",
      body: figure({
        name: "desk",
        finding: "Day 1 of 7: *nominate Monday’s gas*",
        hint: "Set your nomination and lock it in",
        source: ["page", "core"],
        room: [872, 451],
        body: `<div data-slot="game"></div>`,
        foot: "Your number is fingerprinted before the weather is drawn. The planned gym will use the project’s own physics, contracts and accounting.",
        chips: ["short: $3 per Dth", "long: $1 per Dth"],
      }),
    }),
    section({
      id: "scoring",
      eyebrow: "Scoring",
      title: "What a score *has to survive*.",
      kicker: "The plan’s rule for its own gym: a test shows how an agent did in the worlds it was tested in, and says nothing about any other.",
      more: ["Read the gym’s design", planUrl],
      body: figure({
        name: "scoring",
        finding: "Four rules an agent’s result *has to pass before it’s ranked*",
        source: ["plan"],
        still: true,
        body: `<ul class="rules">${RULES.map(([pic, head, says, code]) => `<li><span class="pic">${icon(pic)}</span><strong>${head}</strong><p>${says}</p><code>${code}</code></li>`).join("")}</ul>`,
        foot: "No ranking will be published until the statistics behind it are settled.",
        chips: ["design, not built"],
      }),
    }),
  ],
};

/* ---------- 09 Status ---------- */

const STAGES: [code: string, from: string, to: string, what: string, detail: string][] = [
  ["M0", "2026-12", "2027-02", "Reproduce FERC’s own numbers", "Match the oil index workpapers to a billionth of a point, from the original files."],
  ["M1", "2027-03", "2027-05", "Evidence a reader can use", "Cited packets for rate reviewers, a fuel ledger and the first synthetic company."],
  ["M2", "2027-06", "2027-11", "A public forecast record", "Forecasts registered before the filings that settle them. Work stops here if nobody finds it useful."],
  ["M3", "2027-12", "2028-05", "Physics", "Gas flow and liquid batches, checked against benchmark networks first."],
  ["M4", "2028-06", "2028-11", "Contracts and capital", "Contract value, rate recovery and expansion decisions."],
  ["M5", "2028-12", "2029-05", "Integrity evidence", "What public records can and can’t show about pipe condition."],
  ["M6", "2029-06", "2029-11", "The whole company", "Agents run a synthetic pipeline company, scored against simple baselines."],
];
const month = (iso: string) => (Number(iso.slice(0, 4)) - 2026) * 12 + Number(iso.slice(5)) - 12; // months since December 2026
const span = month(STAGES.at(-1)![2]) + 1;
const named = (iso: string) => new Date(iso + "-15T12:00Z").toLocaleDateString("en-US", { month: "short", year: "numeric", timeZone: "UTC" });
const roadmap = `<div class="roadmap" style="--span:${span}"><div class="years" aria-hidden="true">${[2027, 2028, 2029].map((y) => `<span style="--at:${month(`${y}-01`)}">${y}</span>`).join("")}</div><ol>${STAGES.map(
  ([code, from, to, what, detail], i) =>
    `<li${i ? "" : ' class="now"'} style="--at:${month(from)};--for:${month(to) - month(from) + 1}"><i><b>${code}</b></i><div><strong>${what}</strong><p>${detail}</p><small>${named(from)} to ${named(to)}</small></div></li>`,
).join("")}</ol></div>`;

const BETS: [bet: string, loses: string, when: string][] = [
  ["Matching FERC’s workbooks exactly is the cheapest way to earn trust.", "We can’t reproduce the list and weights to a billionth of a point, or our checks miss a planted mistake.", "M0"],
  ["Someone will want to cite a screen like this.", "By month twelve, no reviewer in the reader trials would cite one in a dated decision.", "M2"],
  ["Forecasts locked in advance earn more reliance.", "They fail to beat “same as last year”, or readers ignore the record.", "M2"],
  ["AI agents can beat strong simple rules.", "No agent beats the best simple rule in at least 80% of the test cells.", "Gym"],
  ["Physics is worth its cost.", "The physical fuel model fails to beat models with no physics on held-out years.", "M3"],
  ["Drafting by agents saves people time.", "Reviewing and fixing the drafts takes more than half the time of doing the work by hand.", "Trials"],
];

const DOES: Record<string, string> = {
  core: "Identifiers, fingerprints and deterministic math",
  formats: "Record formats that stay readable as they change",
  units: "Units, heat bases and quantities that refuse to mix",
  money: "Money in whole cents, with its currency",
  time: "Gas days, nomination cycles and filing calendars",
  registry: "Loads the refusals, commands and gates this page reads",
  envelope: "The one response shape every command uses",
  runtime: "Structured tasks that finish or are cancelled together",
  object: "Stores each file under the hash of its contents",
  ledger: "An append-only log of every record",
  projection: "Query tables rebuilt from the log",
  claim: "Evidence, freshness, conflict and permitted use",
  authz: "Who may prepare, review and release",
  automata: "State tables for nominations, postings and reviews",
  forecast: "Registers and scores forecasts",
  verbs: "The command list, with the class of each",
  service: "The local service that answers commands",
  cli: "The fpline command, with one JSON answer per call",
  xbrl: "FERC filings since 2021, with exact values and locations",
  harvest: "Rate-limited collection, with a receipt for each file",
  filing: "Older FERC filings, tariffs and regulations",
  cos: "Cost of service from Page 700",
  tariff: "Index ceilings, freight checks, refund exposure and interest",
  batch: "Apportionment, quality banks, batch positions and linefill",
  books: "Regulatory, tax and GAAP entries for a synthetic pipeline",
  prover: "Point allocation, fuel retention and lost gas",
  regscreen: "Screens rates against FERC’s own comparisons",
  ratebase: "FERC’s five-year index review, from its workbooks",
  crosswalk: "Matches company IDs between agencies",
  stamp: "Prepares filings for a person to submit",
  "fa-bridge": "Passes entries to FrankenAccounting",
  lab: "Replays faults on a fixed schedule",
  coupon: "Small end-to-end trials of the whole system",
  "gym-contract": "What a gym task may show, ask and score",
};
const IN_PAGE = new Set(["tariff", "batch", "time", "prover", "claim", "core"]);
const drawn = crates.map((c) => {
  const name = c.name.replace("fpline-", "");
  if (!DOES[name]) throw Error(`The workspace has a crate this page does not describe: ${c.name}`);
  return { name, layer: LAYERS.findIndex(([, , m]) => m.includes(c.layer)), lines: c.lines, tests: c.tests, uses: c.uses.map((u) => u.replace("fpline-", "")), does: DOES[name], here: IN_PAGE.has(name) };
});

const status: Chapter = {
  id: "status",
  label: "What runs today",
  short: "Status",
  colour: "#ffe04a",
  title: "What runs today, and *what is still ahead*.",
  thesis:
    "FrankenPipelines is an early implementation. The calculators on this page run. No release gate has closed yet, so treat every result as something to check and nothing here as cleared for a live decision.",
  blurb: "An early implementation with seven milestones to 2029, the crates that run now, and the bets the project could lose.",
  panel: layers,
  tiles: [
    { label: "Milestones", value: "7", says: "from FERC’s arithmetic to a whole synthetic company", to: "ladder" },
    { label: "Written so far", value: grouped(Math.round(totals.lines / 1000)) + "k lines", says: `of Rust, with ${grouped(totals.tests)} tests`, to: "crates" },
    { label: "Bets", value: "14", says: "and what would prove each one wrong", to: "bets" },
  ],
  sections: [
    section({
      id: "ladder",
      eyebrow: "The plan to 2029",
      title: "Seven milestones, *starting with the arithmetic*.",
      kicker: "Rates come first because the answers can be checked: FERC publishes its own workpapers. Physics waits, because no US interstate pipeline publishes the daily flows and pressures a real calibration needs.",
      more: ["Milestones in the plan", planUrl],
      body: figure({
        name: "roadmap",
        finding: "Milestone 0 is *in progress*, and the last one is due in late 2029",
        source: ["plan"],
        still: true,
        body: roadmap,
        foot: "Dates are targets. A milestone closes when its gates pass.",
        chips: ["0 gates closed"],
      }),
    }),
    section({
      id: "crates",
      eyebrow: "The code",
      title: "Written in Rust, *in pieces you can use alone*.",
      kicker: "Lower layers never depend on higher ones, and the domain rules do no input or output. That is why six of these crates can run in this page.",
      more: ["Browse the repository", repo],
      body: figure({
        name: "crates",
        finding: `*${crates.length} crates*, ${grouped(totals.lines)} lines and ${grouped(totals.tests)} tests`,
        hint: "Pick a crate to see what it uses and what uses it",
        source: ["repo"],
        room: [1220, 617],
        body: `<div class="graph" data-slot="graph"></div><div class="about" data-slot="about" aria-live="polite"></div>${embed("crates", drawn)}${embed("layers", LAYERS.map(([, name, , colour]) => [name, colour]))}`,
        foot: "No crate allows unsafe code. Line counts include tests.",
        chips: [`${plannedCrates} planned`, "dot size is lines of code"],
      }),
    }),
    section({
      id: "bets",
      eyebrow: "Bets",
      title: "Beliefs the project *could lose on*.",
      kicker: "The plan names fourteen beliefs it rests on and what would prove each one wrong. A bet that fails is marked dead and stays in the record.",
      more: ["Read all fourteen", planUrl],
      body: figure({
        name: "bets",
        finding: "Six of the fourteen, and *what would sink each one*",
        source: ["plan"],
        still: true,
        body: `<ol class="bets">${BETS.map(([bet, loses, when]) => `<li><div><small>The bet</small><p>${bet}</p></div><div class="lose"><small>Lost if</small><p>${loses}</p></div><b>${when}</b></li>`).join("")}</ol>`,
        foot: "None has been settled yet.",
        chips: ["all are hypotheses"],
      }),
    }),
  ],
};

export const chapters: Chapter[] = [gap, evidence, rates, liquids, gasday, books, agents, gym, status];

/* ---------- The whole page ---------- */

export const nav = chapters
  .map((c) => `<a href="/#${c.id}" data-spy="${c.id}" style="--chapter:${c.colour}"><i></i>${escape(c.short)}</a>`)
  .join("");

const hero = `
<section class="hero" aria-labelledby="hero-title" data-hero>
<div class="scene" data-slot="scene" aria-hidden="true"><picture><source media="(max-width: 699px)" srcset="/media/line-phone.webp"><img class="poster" src="/media/line.webp" alt="" width="1600" height="1000" decoding="async"></picture></div>
<div class="wrap hero-copy"><p class="pill"><i></i>Rates to refunds · built in the open</p>
<h1 class="d1" id="hero-title">${title("Pipeline numbers that *show their work*.")}</h1>
<p class="lede">FrankenPipelines works out oil and gas pipeline rates, volumes, refunds and accounts. Every answer says how it is known and what it can support. If the evidence is missing, you get the reason.</p>
<div class="cta"><a class="btn go" href="#rates">Check a rate${icon("down")}</a><a class="btn" href="#uses">What it’s for${icon("down")}</a><a class="btn" href="${repo}">Source${icon("out")}</a></div></div>
<div class="wrap console-wrap"><div class="console" data-slot="console">
<div class="console-role"><p class="label">Read the line as</p>${seg("role", "Whose desk to read the line from", [["operator", "Operator"], ["shipper", "Shipper"], ["scheduler", "Scheduler"], ["rates", "Rate analyst"], ["accountant", "Accountant"], ["agent", "AI agent"]], "operator")}</div>
<div class="console-set">${range("demand", "Gas taken at the far end", 500, 1150, 10, 900, "900 MMcf a day")}<div class="toggles">${toggle("trip", "Shut down station 3")}${toggle("offline", "Lose the delivery meter")}</div></div>
<div class="reads three">${read("pressure", "Pressure at delivery")}${read("pack", "Gas in the line")}${read("known", "How delivery pressure is known")}</div></div>
<p class="fine">A simulated 300-mile gas line with synthetic records, made for this page. <span data-slot="time">Steady</span>. Figures below that name a green crate run the project’s Rust in your browser.</p></div>
</section>`;

const FACTS: [pic: Icon, n: string, what: string, detail: string, to: string, colour: string][] = [
  ["stop", String(refusals.length), "Reasons to refuse", "numbered, with an exit code", "refusals", "#ff7474"],
  ["ask", String(questions.length), "Saved questions", "each with its recipe", "questions", "#b8a1ff"],
  ["source", String(sources.length), "Public sources", "with delay and terms on record", "sources", "#3fd9c7"],
  ["crate", String(crates.length), "Rust crates", `${grouped(totals.lines)} lines`, "crates", "#ffe04a"],
  ["test", grouped(totals.tests), "Tests", "in the crates, at the last count", "crates", "#52e0a4"],
];
const facts = `<section class="facts" aria-label="What the project has written down"><div class="wrap"><ul>${FACTS.map(
  ([pic, n, what, detail, to, colour]) => `<li style="--c:${colour}"><a href="#${to}"><span>${icon(pic)}${what}</span><b>${n}</b><small>${detail}</small></a></li>`,
).join("")}</ul></div></section>`;

/** What each kind of reader gets: how the job goes now, how it goes here, and the figure that shows it. */
const jobs: { pic: Icon; who: string; job: string; today: string; here: string; n: string; unit: string; action: string; to: string; chapter: Chapter }[] = [
  { pic: "bill", who: "Shippers", job: "Check a freight bill", today: "The billed rate is under the ceiling, so the invoice gets paid.", here: "The bill clears the ceiling and is still 15¢ a barrel over the rate filed for that route and grade.", n: "$150,000", unit: "to question on a million barrels", action: "Audit a bill", to: "invoices", chapter: rates },
  { pic: "gauge", who: "Rate analysts", job: "Test a refund reserve", today: "The refund range and the reserve sit in different workbooks, and nobody has the date they cross.", here: "The crossing is found to the day, with the interest behind it in whole cents.", n: "Feb 15, 2028", unit: "when a $6 million reserve falls short", action: "Test a reserve", to: "refund", chapter: rates },
  { pic: "drop", who: "Oil schedulers", job: "Explain a cut in space", today: "Shippers get a percentage in an email and argue about it.", here: "Every shipper can repeat the calculation and get the same barrels, with the names swapped or not.", n: "27.5%", unit: "cut, with a receipt anyone can check", action: "Share out a line", to: "apportion", chapter: liquids },
  { pic: "clock", who: "Gas schedulers", job: "Close a 23-hour day", today: "The daily quantity is divided by 24, as on any other day.", here: "The clock knows the day is an hour short, and the shares still add up to the meter.", n: "435 Dth", unit: "an hour, the error from dividing by 24", action: "Open the clock", to: "clock", chapter: gasday },
  { pic: "book", who: "Accountants", job: "Answer an auditor", today: "The ledger shows the corrected figure. What it replaced is in someone’s inbox.", here: "The first entry, its reversal and the replacement are all on file, each tied to its workpaper.", n: "3 entries", unit: "behind one $5 correction", action: "Trace a correction", to: "correction", chapter: books },
  { pic: "bot", who: "Teams building agents", job: "Stop an agent guessing", today: "The agent reads an error string and tries again with something else.", here: "It gets a numbered refusal with the missing evidence and the next command to run.", n: String(refusals.length), unit: "numbered refusals it can branch on", action: "Read a response", to: "envelope", chapter: agents },
];
const uses = `<section class="uses" id="uses" aria-labelledby="uses-title"><div class="wrap"><div class="sec-head reveal"><div>${eyebrow("Six jobs")}<h2 class="d2" id="uses-title">${title("What you would *use it for*.")}</h2><p class="kicker">Pipelines run on calculations that other people have to accept: shippers, auditors, FERC staff. Pick a job to see how it goes now and how it goes here.</p></div></div><div class="jobs reveal" data-fig="jobs"><ul class="job-list" role="tablist" aria-label="Jobs">${jobs
  .map((j, i) => `<li role="presentation"><button type="button" role="tab" id="job-tab-${i}" aria-controls="job-${i}" aria-selected="${!i}" style="--chapter:${j.chapter.colour}">${icon(j.pic)}<span><strong>${j.job}</strong><small>${j.who}</small></span></button></li>`)
  .join("")}</ul><div class="job-panes">${jobs
  .map(
    (j, i) =>
      `<div class="job" role="tabpanel" id="job-${i}" aria-labelledby="job-tab-${i}" style="--chapter:${j.chapter.colour}"${i ? " data-off" : ""}><p class="job-number"><b>${j.n}</b><span>${j.unit}</span></p><div class="versus-cards"><div><small>Today</small><p>${j.today}</p></div><div class="with"><small>With FrankenPipelines</small><p>${j.here}</p></div></div><a class="btn sm" href="#${j.to}">${j.action}${icon("down")}</a></div>`,
  )
  .join("")}</div></div></div></section>`;

const NEXT: [pic: Icon, who: string, says: string, chips: string[], action: string, to: string][] = [
  ["bill", "You pay or set rates", "Put a ceiling or an invoice you have already worked out by hand through it, and see whether the two agree.", ["fpline tariff ceiling run", "fpline ratebase screen run"], "Check a rate", "#rates"],
  ["bot", "You build agents", "Point an agent at the command line. It can find its own way with three calls.", ["fpline", "fpline robot-docs", "fpline question run"], "See the response", "#agents"],
  ["crate", "You write Rust", "Use one crate on its own. The domain crates do no input or output.", ["fpline-tariff", "fpline-time", "fpline-batch"], "See the crates", "#crates"],
];
const close = `<section class="close" aria-labelledby="close-title"><div class="topo" aria-hidden="true"></div><div class="wrap"><div class="reveal close-copy">${eyebrow("Start here")}<h2 class="d2" id="close-title">${title("Start with an answer *you already know*.")}</h2><p class="lede">If FrankenPipelines disagrees with you, open an issue with the numbers. That is the most useful thing anyone can send right now.</p><div class="cta"><a class="btn go" href="${repo}">Get the code${icon("out")}</a><a class="btn" href="${issuesUrl}">Report a wrong number${icon("out")}</a><a class="btn" href="${planUrl}">Read the plan${icon("out")}</a></div></div><ul class="next reveal">${NEXT.map(
  ([pic, who, says, chips, action, to]) => `<li><span class="pic">${icon(pic)}</span><h3>${who}</h3><p>${says}</p><div>${chips.map((c) => `<code>${c}</code>`).join("")}</div><a class="more" href="${to}">${action}${icon("down")}</a></li>`,
).join("")}</ul></div></section>`;

export const page = () => hero + facts + uses + chapters.map(chapter).join("") + close;
export const missing = `<section class="missing"><div class="topo" aria-hidden="true"></div><div class="wrap">${flag("unseen", "Not observed")}<h1 class="d2">${title("There is *no page* at this address.")}</h1><p class="lede">It may have moved, or the link may have a typo in it.</p><div class="cta"><a class="btn go" href="/">Go to the overview${icon("right")}</a></div></div></section>`;

/** What the search box looks through: what to show, where it leads, and more words that find it. */
export const search = (): [kind: string, name: string, detail: string, to: string, also?: string][] => [
  ...chapters.map((c): [string, string, string, string, string] => ["Chapter", c.label, c.title.replaceAll("*", ""), `#${c.id}`, c.thesis]),
  ...indexed.map((s): [string, string, string, string, string] => ["Section", s.text, s.under, `#${s.id}`, s.also]),
  ...asked.map((q): [string, string, string, string] => ["Question", q.says, `${q.id}, for ${q.reader}`, `#questions=${q.id}`]),
  ...drawn.map((c): [string, string, string, string] => ["Crate", `fpline-${c.name}`, c.does, `#crates=${c.name}`]),
  ...refusals.map((r): [string, string, string, string] => ["Refusal", `${r.code} ${spaced(r.name)}`, r.meaning.replaceAll("`", ""), `#refusals=${r.code}`]),
];

/** What the site says: the opening, nine chapters and the close. */
import { crates, envelopes, plannedCrates, questions, refusals, totals } from "./data";
import { issuesUrl, planUrl, readmeUrl, repo } from "./layout";
import { askBooks, calendar, cli, commandPanel, FAMILIES, LAYERS, ripple, sealed, shown } from "./panels";
import { type Chapter, chapter, embed, escape, eyebrow, figure, flag, grouped, type Icon, icon, indexed, range, read, scenery, section, seg, spell, spot, title, toggle } from "./parts";

const spaced = (name: string) => name.replace(/([a-z])([A-Z])/g, "$1 $2");

/* ---------- 01 Real filings ---------- */

const field = '<div class="swarm" data-slot="swarm"><div class="tip" data-slot="tip" hidden></div></div>';
const filings: Chapter = {
  id: "filings",
  label: "Real filings",
  short: "Filings",
  colour: "#ffe04a",
  title: "Rerun FERC’s numbers *from the public record*.",
  thesis:
    "Public records go in, the project’s Rust does the arithmetic on your device, and the answer lands on the figure FERC published.",
  blurb: "Rerun FERC’s review of the oil pipeline index, read a real Form 6 page byte by byte, and see the lost gas that 101 gas pipeline systems reported.",
  place: {
    name: "meter",
    alt: "A turbine meter on a gas line at a town’s regulator yard, its case cut open to show the rotor and the gears.",
    pins: [{ mark: "transmitter", label: "Gas received, 2025", value: `${shown.gas.received} billion Dth`, known: "reported", tag: "Filed" }],
  },
  tiles: [
    { label: "FERC’s oil index", value: "15 of 15", says: "digits match the figure in FERC’s own workbook", to: "oil-index" },
    { label: "One whole filing", value: `${shown.facts} facts`, says: "each one traced to the bytes it came from", to: "page-700" },
    { label: "Gas accounts", value: `${shown.gas.adds[0]} of ${shown.gas.adds[1]}`, says: "lost-gas totals on file, worked out again and matched", to: "gas-accounts" },
  ],
  sections: [
    section({
      id: "oil-index",
      eyebrow: "FERC’s oil index",
      title: `FERC’s review of ${shown.index.eligible} oil pipelines, *rerun in milliseconds*.`,
      kicker: "Every five years FERC decides how fast indexed oil rates may rise. Each dot is a real pipeline: how its cost per barrel-mile changed from 2019 to 2024.",
      body: figure({
        name: "review",
        finding: "FERC’s proposal: inflation minus *1.42%* a year",
        hint: "Drag any pipeline sideways to change its 2024 cost, or click one to leave it out",
        source: ["ratebase", "ferc"],
        room: [1132, 856],
        body: `<div class="row between">${seg("step", "Which version of the review", [["proposal", "Proposal, Nov 2025"], ["restated", "+ new 2019 costs"], ["final", "Final rule, Apr 2026"]], "proposal")}<div class="chips"><button type="button" class="chip" data-do="rerun">Run it again</button><button type="button" class="chip" data-do="heaviest">Find the pipeline that matters most</button><button type="button" class="chip" data-slot="reset" hidden>Undo my changes</button></div></div>
<div class="score"><div><small>The index against inflation, worked out here</small><b class="digits" data-slot="ours" role="img"></b></div><div><small data-slot="cell">FERC’s workbook</small><b class="digits filed" data-slot="theirs"></b></div><p class="match" data-slot="match" aria-live="polite"></p></div>
${field}<div class="reads four">${read("kept", "Kept after trimming")}${read("pipes", "Pipeline costs rose")}${read("ppi", "Inflation rose")}${read("time", "Time taken")}</div>${embed("worth", { revenue: 33_500_000_000 })}`,
        foot: "From the public workbooks behind FERC’s index review. Dot size is barrel-miles in 2019. Owners are the companies each pipeline’s latest Form 6 says control it.",
        chips: ["eLibrary 20251120-3018", "eLibrary 20260424-4000"],
        how: "For each pipeline the crate divides cost of service by barrel-miles in 2019 and again in 2024. It ranks the changes, keeps the middle 80%, and averages three figures: the median, the plain mean and the mean weighted by barrel-miles. That average, as a yearly rate less producer-price inflation, is the index. Between the proposal and the final rule the 2019 costs of 173 pipelines changed in FERC’s workbook, and the middle button applies that change by itself. Yearly dollars use the $33.5 billion of interstate revenue on 2025’s Form 6 filings.",
      }),
    }),
    section({
      id: "page-700",
      eyebrow: "One filing, to the byte",
      title: "Click a number and *see the bytes it came from*.",
      kicker: "This is the complete cost-of-service page that KPL Northern States filed for 2025. Edit it and the reader notices.",
      body: figure({
        name: "filing",
        finding: `${shown.facts} facts, each one *traced to its bytes*`,
        hint: "Pick any figure on the form, or tamper with the file",
        source: ["xbrl", "ferc"],
        room: [1686, 765],
        body: `<div class="row between"><div class="chips" data-slot="tricks"><button type="button" class="chip" data-trick="digit">Change one digit</button><button type="button" class="chip" data-trick="name">Rename a line</button><button type="button" class="chip" data-trick="tag">Break a tag</button><button type="button" class="chip" data-trick="back">Original filing</button></div><label class="field edit"><span>Edit the value</span><input data-slot="token" autocomplete="off" spellcheck="false" inputmode="decimal"></label></div>
<div class="reading"><div class="paper" data-slot="form"></div><svg class="wire" data-slot="wire" aria-hidden="true"></svg><div class="bytes"><header><span>page-700.xml</span><span data-slot="size">${grouped(shown.bytes)} bytes</span></header><pre data-slot="code" tabindex="0" aria-label="The filing’s source"></pre><div class="where" data-slot="where"></div></div></div>
<div class="under"><div class="sum" data-slot="sum" aria-live="polite"></div><div class="finger"><small>SHA-256 of the file</small><div class="strip" data-slot="print" aria-hidden="true"></div><code data-slot="sha"></code></div></div>`,
        foot: "A real Form 6, page 700, with every number as filed. The contact names and addresses are removed.",
        chips: ["FERC’s 2025 taxonomy", "exact decimals"],
        how: "The crate reads the XBRL, checks every line against FERC’s own list of concepts for that year, and keeps where each value sits in the file. Lines 1 to 4, 7c and 8 are added in exact decimals and compared with line 9. A broken tag, an unknown line or a letter in a number stops the read at that byte.",
      }),
    }),
    section({
      id: "gas-accounts",
      eyebrow: "The gas account",
      title: "Lost gas, *pipeline by pipeline*.",
      kicker: `Large gas pipelines tell FERC what they received, what they delivered and what went missing. Here are ${shown.gas.systems} systems at once.`,
      body: figure({
        name: "accounts",
        finding: `*${shown.gas.gains} of ${shown.gas.systems}* gas systems delivered more than they took in, on paper`,
        hint: "Point at a pipeline, or replay the filings in the order they arrived",
        source: ["ratebase", "ferc"],
        room: [886, 780],
        body: `<div class="row between">${seg("year", "Year", [["2025", "2025"], ["2024", "2024"]], "2025")}<button type="button" class="btn sm" data-do="play">${icon("play")}<span>Replay the filing season</span></button></div>${field}${range("cut", "What was on file by", 20_000, 20_700, 1, 20_700, "today")}<div class="reads four">${read("count", "Gas systems")}${read("gas", "Gas received")}${read("net", "Lost, on balance")}${read("gain", "Gained gas")}</div>`,
        foot: "Form 2, page 520, for 2024 and 2025. Dot size is gas received. Owners are the companies each pipeline’s latest Form 2 says control it.",
        chips: ["223 filings", "108 companies"],
        how: `The crate reads each company’s receipts, deliveries and unaccounted-for gas, uses only filings that were public on the date you choose, and takes the latest one. It then repeats the filed subtraction, and all ${shown.gas.adds[1]} match. A pipeline that seems to gain gas is usually showing the error in its meters, so the crate keeps the minus sign.`,
      }),
    }),
  ],
};

/* ---------- 02 Rates ---------- */

const rates: Chapter = {
  id: "rates",
  label: "Rates and refunds",
  short: "Rates",
  colour: "#ffb547",
  title: "Check a rate before you *pay it or file it*.",
  thesis:
    "Oil rate ceilings move every July 1, and a gas pipeline can collect a new rate for months before FERC settles it. Work out both here, to the cent.",
  blurb: "Carry an oil rate ceiling through six Julys, audit a freight bill four ways, and find the day a refund would outgrow its reserve.",
  place: {
    name: "rack",
    alt: "A tank truck filling from below at an oil terminal’s loading rack on an October afternoon.",
    pins: [{ mark: "truck", label: "Billed", value: "$1.40 a barrel", known: "reported", tag: "Reported" }, { mark: "canopy", label: "Filed rate", value: "$1.25 a barrel", known: "measured", tag: "Tariff" }],
  },
  tiles: [
    { label: "Rate ceilings", value: "$6.1394", says: "the worked example in FERC’s own order, reproduced", to: "ceiling" },
    { label: "Freight bills", value: "4 checks", says: "ceiling, component, tickets and payments", to: "invoices" },
    { label: "Refunds", value: "1 date", says: "the first day the reserve falls short", to: "refund" },
  ],
  sections: [
    section({
      id: "ceiling",
      eyebrow: "The oil rate ceiling",
      title: "One $5.00 rate, *two of FERC’s indexes*.",
      kicker: "In 2024 a court threw out inflation minus 0.21%, and FERC brought back inflation plus 0.78%. Walk your own rate through both.",
      body: figure({
        name: "indexes",
        finding: "A *$5.00* rate from 2021 is *$6.1394* under one index and *$6.3739* under the other",
        hint: "Set your own rate and volume",
        source: ["tariff", "ferc"],
        room: [987, 671],
        body: `<div class="controls three">${range("prior", "Ceiling on June 30, 2021", 50, 1500, 1, 500, "$5.00 a barrel")}${range("barrels", "Volume", 5, 400, 5, 50, "50,000 a day")}${toggle("cad", "Put it in Canadian dollars")}</div><div class="plot" data-slot="plot"></div><div class="reads five">${read("low", "Minus 0.21%")}${read("high", "Plus 0.78%")}${read("gap", "Apart")}${read("year", "Worth, per year")}${read("now", "Today’s ceiling")}</div>`,
        foot: "FERC works the $5.00 example in its October 2024 order, footnote 73, and prints $6.13941.",
        chips: ["whole $0.0001 units", "18 CFR 342.3"],
        how: "Rates are held as whole hundredths of a cent and FERC’s published multipliers as whole millionths, so every product is exact. Each July is rounded once, to the nearest hundredth of a cent. If a product lands exactly halfway, the crate returns both neighbors and leaves the choice to the tariff. From July 2026 the index is inflation minus 0.55%, the figure the review above arrives at.",
      }),
    }),
    section({
      id: "invoices",
      eyebrow: "Freight bills",
      title: "A bill can clear the ceiling and *still be wrong*.",
      kicker: "Four tests on each line, and a list for a person to review, largest amount first.",
      body: figure({
        name: "invoices",
        finding: "At $1.40 the bill is under the ceiling and *$150,000* over the filed rate",
        hint: "Drag the billed rate through the three zones",
        source: ["example"],
        room: [1109, 466],
        body: `${range("billed", "Billed rate on one million barrels", 120, 150, 1, 140, "$1.40 per barrel")}<div data-slot="ruler"></div><div class="tests" data-slot="tests" aria-live="polite"></div>`,
        foot: "Each flag names the amount and the record to check it against.",
        chips: ["sample bill", "1,000,000 barrels"],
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
        foot: "Interest accrues daily and compounds each quarter.",
        chips: ["sample volumes", "100,000 Dth a day"],
        how: "Collections run for 500 days from January 1, 2027. Interest accrues daily and compounds at the end of each quarter. The upper edge uses your lowest final rate and the lower edge uses a rate halfway back to the one being collected. The date is found by day, in whole cents.",
      }),
    }),
  ],
};

/* ---------- 03 Liquids ---------- */

const liquids: Chapter = {
  id: "liquids",
  label: "Liquids",
  short: "Liquids",
  colour: "#ff9466",
  title: "Share a full oil line *by the filed rule*.",
  thesis:
    "The tariff decides who gets space on a full line, and the quality bank decides who pays when crudes mix. Here every shipper can repeat both.",
  blurb: "Share out a full oil line by the tariff’s own rule, follow batches down the pipe, and settle a quality bank when crudes mix.",
  place: {
    name: "tanks",
    alt: "Two floating-roof tanks and two smaller ones inside their dikes at an oil terminal, with wooded hills behind.",
    pins: [{ mark: "light", label: "Light sweet", value: "0.00% sulfur", known: "measured", tag: "Tested" }, { mark: "heavy", label: "Heavy sour", value: "2.00%", known: "measured", tag: "Tested" }, { mark: "blend", label: "The blend", value: "1.11% by mass", known: "modelled", tag: "Calculated" }],
  },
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
      kicker: "Most space goes by past volumes, with a slice held for new shippers.",
      body: figure({
        name: "apportion",
        finding: "*38,000 barrels a day* are turned away, 27.5% of what was asked",
        hint: "Change the capacity, the rule or what Shipper A asks for",
        source: ["batch"],
        room: [1052, 651],
        body: `<div class="controls four">${range("capacity", "Line capacity", 60, 150, 1, 100, "100,000 barrels a day")}${range("pool", "Held for new shippers", 0, 250, 5, 100, "10% of capacity")}${range("cap", "Cap per new shipper", 5, 50, 1, 25, "2.5% of capacity")}${range("ask", "Shipper A asks for", 20, 140, 1, 70, "70,000 barrels a day")}</div><div class="plot" data-slot="flow"></div><div class="reads three">${read("cut", "Turned away")}${read("swap", "Name-swap check")}${read("digest", "Receipt")}</div>`,
        foot: "Band height is barrels a day. Dashed ends were asked for and turned away.",
        chips: ["2 regular shippers", "5 new shippers"],
        how: "The rule has a pool for new shippers, a cap on each new shipper’s award, and a return of unused space to the regular shippers, who share it by their history. The receipt is a fingerprint of the inputs and the awards, so the same inputs always give the same receipt.",
      }),
    }),
    section({
      id: "batches",
      eyebrow: "Batch tracking",
      title: "Follow four crudes *down one pipe*.",
      kicker: "The lower chart is the same trip as distance against time. A flatter band is a faster line.",
      body: figure({
        name: "batches",
        finding: "Light sweet reaches mile 96 at *24 h 00 min*",
        hint: "Drag through the two days, or let it run",
        source: ["batch"],
        room: [872, 639],
        body: `<div class="pipe-view" data-slot="pipe"></div><div class="controls three"><button type="button" class="btn sm" data-do="play">${icon("play")}<span>Run</span></button>${range("clock", "Since the first batch entered", 0, 2880, 10, 900, "15 h 00 min")}${range("flow", "Flow", 2000, 6000, 100, 4000, "4,000 barrels an hour")}</div>`,
        foot: "The delivery ticket replaces the estimate when a batch arrives.",
        chips: ["sample line", "1,000 barrels a mile"],
      }),
    }),
    section({
      id: "quality",
      eyebrow: "Quality bank",
      title: "Who pays when *crudes mix*?",
      kicker: "Heavy crude weighs more, so averaging by volume understates the sulfur. The crate blends by mass.",
      body: figure({
        name: "quality",
        finding: "The heavy shipper pays *$444.44* and the light shipper receives *$555.56*",
        hint: "Change the heavy crude, or remove the tariff clause",
        source: ["batch"],
        room: [965, 543],
        body: `<div class="controls three">${range("density", "Heavy crude’s density", 850, 1000, 5, 1000, "1,000 kg per cubic meter")}${range("sulfur", "Heavy crude’s sulfur", 50, 400, 5, 200, "2.00% by mass")}${toggle("cited", "The tariff says who covers the difference", true)}</div><div data-slot="out" aria-live="polite"></div>`,
        foot: "If the amounts don’t net to zero and the tariff names nobody to cover the difference, refusal 155 stops the posting.",
        chips: ["1,000 barrels each", "50¢ per 1% of sulfur"],
        how: "Each shipper pays or receives the difference between their crude’s sulfur and the blend’s, at 50¢ a barrel for each 1%. The leftover is rounded once from the exact sum, so it can differ by a cent from the two rounded payments. The volume average is shown for comparison. The crate refuses to average API gravity directly, which is refusal 765.",
      }),
    }),
  ],
};

/* ---------- 04 The gas day ---------- */

const gasday: Chapter = {
  id: "gas-day",
  label: "The gas day",
  short: "Gas day",
  colour: "#3fd9c7",
  title: "Close the gas day *to the meter*.",
  thesis:
    "A gas day starts at 9 a.m. Central, and twice a year it’s an hour short or an hour long. The shares below follow the clock and add up to the meter exactly.",
  blurb: "Gas days of 23, 24 and 25 hours, shippers’ shares that add up exactly to the meter, and a compressor station you can shut down.",
  place: {
    name: "power",
    alt: "A gas-fired power plant in a river valley, with its turbine hall opened to show the gas turbine turning.",
    pins: [{ mark: "turbine", label: "March 13", value: "10,435 Dth an hour", known: "modelled", tag: "Calculated" }, { mark: "stack", label: "The day", value: "23 hours", known: "measured", tag: "Calendar" }],
  },
  panel: calendar,
  tiles: [
    { label: "The clock", value: "23 h", says: "in the gas day that starts March 13, 2027", to: "clock" },
    { label: "Allocation", value: "±0 Dth", says: "between the shippers’ shares and the meter", to: "allocate" },
    { label: "Line pack", value: "89 min", says: "from a station’s stop to the city’s contract limit", to: "outage" },
  ],
  sections: [
    section({
      id: "clock",
      eyebrow: "Gas-day clock",
      title: "Two gas days a year *don’t have 24 hours*.",
      kicker: "The clocks change inside the gas day that starts on the Saturday.",
      body: figure({
        name: "clock",
        finding: "On March 13, 240,000 Dth is *10,435 Dth an hour*. Dividing by 24 is off by 435.",
        hint: "Compare an ordinary day with the two clock changes, or pick a date",
        source: ["time"],
        room: [631, 480],
        body: `<div class="row between">${seg("preset", "Gas day", [["spring", "Spring change"], ["plain", "Ordinary day"], ["fall", "Fall change"]], "spring")}<label class="field date"><span class="sr">Gas day</span><input type="date" min="2026-01-01" max="2030-12-30" value="2027-03-13" data-slot="date"></label></div><div class="plot" data-slot="plot"></div>`,
        foot: "The industry’s five standard nomination cycles, in Central time. A tariff can differ.",
        chips: ["9 a.m. to 9 a.m.", "5 cycles"],
      }),
    }),
    section({
      id: "allocate",
      eyebrow: "Allocation",
      title: "Split the meter reading *so it adds up*.",
      kicker: "Four shippers scheduled 104,000 Dth and the meter read something else. Their agreement says how to share the difference.",
      body: figure({
        name: "allocate",
        finding: "The shares add up to *97,003 Dth*, the corrected reading",
        hint: "Move the meter reading, correct it, or change the method",
        source: ["prover"],
        room: [1058, 530],
        body: `<div class="controls three">${range("measured", "The meter read", 90000, 116000, 1, 100001, "100,001 Dth")}${range("corrected", "Later corrected to", 90000, 116000, 1, 97003, "97,003 Dth")}${toggle("late", "The correction misses the deadline")}</div><div class="row between">${seg("method", "Allocation method", [["prorata", "Pro rata"], ["ranked", "Ranked"], ["swing", "Swing"], ["oba", "Operator account"]], "prorata")}<p class="constant" data-slot="says"></p></div><div class="plot" data-slot="plot" aria-live="polite"></div>`,
        foot: "The first statement stays on file. A correction after the window closes is refusal 142.",
        chips: ["sample shippers", "whole Dth"],
        how: "Shares are split in whole units. Leftover units go to the largest fractions first, so the total always equals the meter. Shares that don’t add up to the meter are refusal 101.",
      }),
    }),
    section({
      id: "outage",
      eyebrow: "Line pack",
      title: "Stop a compressor and *the pipe itself feeds the city*.",
      kicker: "A gas line holds hours of supply under pressure. Shut its compressor station down and find out how long that lasts.",
      body: figure({
        name: "outage",
        finding: "Stop the station and the city drops below its contract pressure *1 hour 29 minutes* later",
        hint: "Change how long the station is down, or drag along the city’s day",
        source: ["hydro"],
        room: [900, 760],
        body: `<div class="controls four">${range("hours", "The station stops at 11 a.m. for", 0, 12, 0.5, 2, "2 hours")}${range("take", "The city takes", 700, 1000, 10, 910, "910 million ft³ a day")}<button type="button" class="btn sm" data-do="play" aria-pressed="false">${icon("play")}<span data-slot="word">Play the day</span></button>${range("at", "Time shown", 0, 24, 0.05, 0, "9 a.m.")}</div><div class="plot" data-slot="plot"></div><div class="reads three">${read("below", "City falls below 700 psi")}${read("low", "Lowest pressure at the city")}${read("drawn", "Gas the pipe gave up")}</div>`,
        foot: "A sample line: 124 miles of 36-inch pipe with one 10,700-horsepower station halfway.",
        chips: ["sample line", "a day in milliseconds"],
        how: "The crate cuts the line into six-mile cells and solves the pressure and flow in all of them together. It moves in steps of 5 minutes, and of 30 seconds right after the station changes. That step was chosen by running 240 made-up days against a finer grid with one-minute steps. In every step, the gas that came in, went out and stayed balances to one part in a trillion. On the repository’s station-trip case its lowest pressure is within 1 psi of a separate solver written in Python. The city keeps taking its full amount below 700 psi.",
      }),
    }),
  ],
};

/* ---------- 05 The books ---------- */

const books: Chapter = {
  id: "books",
  label: "The books",
  short: "Books",
  colour: "#86b6ff",
  title: "Trace a correction *through every account it touched*.",
  thesis:
    "Every entry comes from its workpaper. A correction reverses the old entry, keeps it on file and carries through to earnings and cash.",
  blurb: "Correct one invoice and follow the change through payables, expense, EBITDA and the payment calendar, with the first posting kept.",
  place: {
    name: "office",
    alt: "The company’s brick office on a town street in October, with maples turning along the sidewalk.",
    pins: [{ mark: "roof", label: "Invoice", value: "$100 → $95", known: "reported", tag: "Corrected" }, { mark: "door", label: "First entry", value: "kept", known: "unseen", tag: "Reversed" }],
  },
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
      kicker: "The vendor’s corrected bill arrives after March has closed.",
      body: figure({
        name: "correction",
        finding: "Two work orders post as one *$120* entry",
        hint: "Step through the correction",
        source: ["example"],
        room: [1304, 731],
        body: `${seg("stage", "Stage", [["first", "1. First posting"], ["undo", "2. Reversal"], ["new", "3. Replacement"]], "first")}<div data-slot="out" aria-live="polite"></div>`,
        foot: "Nothing is edited in place. Each entry names its correction and its workpaper.",
        chips: ["864 is compressor maintenance", "232 is accounts payable"],
      }),
    }),
    section({
      id: "ask-books",
      eyebrow: "Questions with a recipe",
      title: "Ask the books a question, *get the postings behind it*.",
      kicker: "Each answer lists the commands it ran and what they returned.",
      body: figure({
        name: "ask-books",
        finding: "Three questions an auditor asks, and *what the books answer*",
        source: ["example"],
        still: true,
        body: askBooks,
        foot: "A sample August close from the project’s documentation.",
        chips: ["fpline-books", "operator read access"],
      }),
    }),
  ],
};

/* ---------- 06 Evidence ---------- */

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
    "Every number carries its source, its date and what it’s good for. Put several together and the weakest one sets the limit for the result.",
  blurb: "Each number is a claim with a source, a time, an uncertainty and a limit on its use. The weakest input sets the limit for the result.",
  place: {
    name: "trench",
    alt: "Two workers in an open dig, inspecting a weld on a buried gas line while an excavator trenches beside them.",
    pins: [{ mark: "pipe", label: "This stretch", value: "dug up and read", known: "measured", tag: "Measured" }, { mark: "beyond", label: "The next mile", value: "nobody has looked", known: "unseen", tag: "Not observed" }],
  },
  tiles: [
    { label: "Weakest input", value: "5 levels", says: "from assumed to measured, checked by the claim crate", to: "claims" },
    { label: "Refusals", value: String(refusals.length), says: "reasons to stop, each with a number and an exit code", to: "refusals" },
    { label: "Two zeros", value: "0 ≠ 0", says: "“nothing found” and “nobody looked” are different answers", to: "refusals" },
  ],
  sections: [
    section({
      id: "claims",
      eyebrow: "The weakest input decides",
      title: "Weaken one input and *watch the result drop*.",
      kicker: "Energy is volume times heating value over a gas day. Change how well any of the three is known.",
      body: figure({
        name: "claims",
        finding: "The weakest input sets the limit: this result is good for *deciding what to check next*",
        hint: "Drag an input down, or mark it out of date",
        source: ["claim"],
        room: [1132, 622],
        body: `<div class="row between"><span class="label">I want to know</span>${seg("purpose", "What the answer is for", [["physical", "What flowed"], ["filed", "What was filed"], ["prediction", "What will flow"]], "physical")}</div><div class="claims"><div class="givens">${input("Metered volume", "497,417 Mcf", 0, 4)}${input("Heating value", "1,030 Btu per cubic foot", 1, 1)}${input("Gas-day hours", "23, from the calendar", 2, 4)}</div><svg class="wires" data-slot="wires" viewBox="0 0 100 300" preserveAspectRatio="none" aria-hidden="true"></svg><div data-slot="card" aria-live="polite"></div></div>`,
        foot: "Sample amounts. The limits and refusal codes come from the crate.",
        chips: ["3 inputs", "5 levels", "3 uses"],
        how: "Each input is turned into a claim and the claims are combined by the project’s own rule, in which the result can be no stronger than its weakest input. The limit also depends on the question: a filing is good evidence of what was filed and weaker evidence of what physically flowed.",
      }),
    }),
    section({
      id: "refusals",
      eyebrow: "Refusals",
      title: "A refusal *names the rule that stopped it*.",
      kicker: "Each square is one of them, with an exit code a script can branch on.",
      body: figure({
        name: "refusals",
        finding: `*${refusals.length} refusals*, from missing heat content to sealed answers`,
        hint: "Point at a square, use the arrow keys, or search",
        source: ["registry"],
        room: [1675, 665],
        body: `<div class="finder"><label class="field">${icon("search")}<span class="sr">Search refusals</span><input type="search" placeholder="Try “heating value”" autocomplete="off" spellcheck="false" data-slot="query"></label><div class="chips" data-slot="chips">${["meter", "refund", "stale", "leak", "tariff", "sealed"].map((w) => `<button type="button" class="chip" data-word="${w}">${w}</button>`).join("")}</div><p class="count" data-slot="count" aria-live="polite"></p></div><div class="matrix"><div data-slot="grid"></div><aside data-slot="detail" aria-live="polite"></aside></div>${embed("refusals", refusals.map((r) => [r.code, spaced(r.name), r.meaning, r.exit]))}${embed("families", FAMILIES)}`,
        foot: "The wording is the registry’s own, without its pointers into the plan.",
        chips: [`${Object.keys(FAMILIES).length} subjects`, "exit codes 3 to 9"],
      }),
    }),
  ],
};

/* ---------- 07 Agents ---------- */

const real = "C001060"; // The golden fixture's company ID belongs to a real filer; the page shows a synthetic one.
const clean = (v: unknown) => JSON.parse(JSON.stringify(v).replaceAll(real, "C900001"));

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
  return { id: q.id, reader, says };
});

const agents: Chapter = {
  id: "agents",
  label: "For agents",
  short: "Agents",
  colour: "#b8a1ff",
  title: "Built for AI agents, with *people signing off*.",
  thesis:
    `${spell(cli.total)} commands with one JSON shape. An agent reads, calculates and prepares on its own, and a named person releases whatever gets sent or filed.`,
  blurb: `Run the real fpline command line in your browser: ${cli.total} commands, one JSON shape, numbered refusals, and approvals tied to exact words.`,
  place: {
    name: "control",
    alt: "A control room with two people at a curved console, facing a wall of screens that show the company’s own lines.",
    pins: [{ mark: "screens", label: "execution_authorized", value: "false", known: "refused", tag: "Always" }, { mark: "desk", label: "Release", value: "a named person", known: "reported", tag: "Required" }],
  },
  panel: commandPanel,
  tiles: [
    { label: "Command line", value: String(cli.total), says: "commands, with the real parser running below", to: "terminal" },
    { label: "Responses", value: "1 shape", says: "for answers, plans and refusals", to: "envelope" },
    { label: "Approval", value: "64 digits", says: "of fingerprint, tied to the exact words approved", to: "release" },
  ],
  sections: [
    section({
      id: "terminal",
      eyebrow: "The command line",
      title: "The real fpline parser, *live in this page*.",
      kicker: "Type a command. The program’s own catalog and parser answer it, help and refusals included.",
      body: figure({
        name: "terminal",
        finding: "The real command line, *answering in your browser*",
        hint: "Pick a command, type your own, or watch an agent find its way",
        source: ["verbs", "time"],
        room: [658, 756],
        body: `<div class="term live"><header><i></i><i></i><i></i><span>fpline</span><button type="button" class="chip" data-do="agent"><span>Watch an agent use it</span></button></header><div class="screen" data-slot="screen" tabindex="0" role="log" aria-label="Output"></div><form data-slot="form"><label><i>$</i><span class="sr">Command</span><input type="text" placeholder="fpline question list" autocomplete="off" autocapitalize="off" spellcheck="false"></label><button type="submit" class="btn go sm">Run</button></form></div><div class="chips tries" data-slot="tries">${[
          "fpline time gasday show --date 2027-03-13",
          "fpline question show Q-RATES-02",
          "fpline tariff ceiling run --help",
          "fpline explain FPLINE-REF-765",
          "fpline stack show",
          "fpline ratebase screen run --recipe pct_discovery --yaer 2026",
        ]
          .map((c) => `<button type="button" class="chip" data-run="${c}"><code>${c}</code></button>`)
          .join("")}</div>`,
        foot: "Help, questions, refusals, gas days and the dependency list are answered here. Commands that need your own data are parsed and checked.",
        chips: [`${cli.total} commands`, "exit codes a script can branch on"],
      }),
    }),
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
        room: [1015, 620],
        body: `${seg("kind", "Response", [["result", "An answer"], ["plan", "With a next step"], ["refusal", "A refusal"]], "result")}<div class="envelope"><div class="term"><header><i></i><i></i><i></i><span>stdout, one line, indented here</span></header><pre data-slot="json" tabindex="0" aria-label="JSON response"></pre></div><ul data-slot="keys"></ul></div>${embed("envelopes", clean(envelopes))}`,
        foot: "These are the responses the project’s own tests compare against.",
        chips: ["schema fp.v1", "newline-delimited JSON"],
      }),
    }),
    section({
      id: "release",
      eyebrow: "Approval",
      title: "Approval covers *these exact words*.",
      kicker: "The person signing off approves a fingerprint of the draft. Edit the text and it no longer matches.",
      body: figure({
        name: "release",
        finding: "The draft is *waiting for approval*",
        hint: "Approve the draft, then change one digit",
        source: ["core"],
        room: [600, 452],
        body: `<div class="split even"><div class="stackit"><label class="draft"><span class="label">Draft nomination</span><textarea rows="5" spellcheck="false" data-slot="draft">Nominate 25,000 Dth from PT-100 to PT-240
Gas day 2027-03-13, Timely cycle
Contract CTR-7, firm primary</textarea></label><button type="button" class="btn go sm" data-do="approve">Approve this draft</button></div><div class="prints"><div><small>Approved</small><div class="print" data-slot="approved"></div></div><div><small>Draft now</small><div class="print" data-slot="now"></div></div><p data-slot="state" aria-live="polite"></p><code data-slot="digest"></code></div></div>`,
        foot: "Each square is one hex digit of a BLAKE3 fingerprint.",
        chips: ["256 bits", "64 hex digits"],
      }),
    }),
  ],
};

/* ---------- 08 The gym ---------- */

const gym: Chapter = {
  id: "gym",
  label: "The gym",
  short: "Gym",
  colour: "#ff86b8",
  title: "A pipeline company that *exists only in software*.",
  thesis:
    "Hydrotest will give an AI agent a synthetic pipeline company to run, with sealed weather, real rules and rivals to beat. It’s due in spring 2027. Try a week on the gas desk now.",
  blurb: "Hydrotest is a gym where AI agents run a synthetic pipeline company, due in spring 2027. Play a week on the gas desk and seal a forecast.",
  place: {
    name: "model",
    alt: "The same valley and pipeline company drawn as pink contour lines and wireframe.",
    pins: [{ mark: "stack", label: "Rivals’ plans", value: "hidden", known: "refused", tag: "Sealed" }, { mark: "truck", label: "The agent sees", value: "what an operator would", known: "measured", tag: "Observed" }],
  },
  panel: sealed,
  tiles: [
    { label: "Play it", value: "7 days", says: "on the gas desk, against two simple rules", to: "desk" },
    { label: "Forecasts", value: "1 seal", says: "that proves you called it before the answer was out", to: "seal" },
    { label: "Scoring", value: "4 columns", says: "money, hazards, conduct and people’s time, side by side", to: "roadmap" },
  ],
  sections: [
    section({
      id: "desk",
      eyebrow: "A week on the gas desk",
      title: "Nominate gas for *seven cold days*.",
      kicker: "Being short costs three times what being long does. Two simple rules play the same week.",
      body: figure({
        name: "desk",
        finding: "Day 1 of 7: *nominate Monday’s gas*",
        hint: "Set your nomination and lock it in",
        source: ["page", "core"],
        room: [872, 451],
        body: `<div data-slot="game"></div>`,
        foot: "Your number is fingerprinted before the weather is drawn. Hydrotest adds physics, contracts and accounting.",
        chips: ["short: $3 per Dth", "long: $1 per Dth"],
      }),
    }),
    section({
      id: "seal",
      eyebrow: "Sealed forecasts",
      title: "Call the next index, and *prove you called it*.",
      kicker: "Publish a fingerprint today. When FERC posts its July 2027 index, only the forecast you sealed will open it.",
      body: figure({
        name: "seal",
        finding: "Your forecast for July 2027 is *+2.10%*",
        hint: "Seal a forecast, then try to cheat",
        source: ["forecast"],
        room: [1287, 613],
        body: `<div class="plot" data-slot="plot"></div><div class="sealing"><section><h4><b>1</b>Your forecast</h4>${range("mean", "Next index", 9850, 10650, 5, 10210, "+2.10%")}${range("spread", "Give or take", 30, 250, 5, 120, "± 1.2 points")}<label class="field"><span>Secret words</span><input data-slot="words" value="purple otter" maxlength="60" autocomplete="off" spellcheck="false"></label><button type="button" class="btn go sm" data-do="seal">Seal it</button></section><section><h4><b>2</b>What the public sees</h4><div class="strip" data-slot="public" aria-hidden="true"></div><code data-slot="digest"></code></section><section><h4><b>3</b>July 2027</h4>${range("outcome", "FERC’s index comes in at", 9850, 10650, 5, 10265, "+2.65%")}<div class="chips"><button type="button" class="chip" data-do="open">Open the seal</button><button type="button" class="chip" data-do="cheat">Claim the right answer</button><button type="button" class="chip" data-do="guess">Change the words</button></div><div data-slot="verdict" aria-live="polite"></div></section></div>`,
        foot: "The seal, the check and the score all come from the forecast crate.",
        chips: ["256-bit seal", "scored by CRPS"],
        how: "The forecast is a bell curve with a center and a spread. The crate registers it, mixes in a secret made from your words and publishes one fingerprint. Opening it repeats the calculation, so a changed digit or word gives a different fingerprint and refusal 608. The score is the continuous ranked probability score, which rewards a forecast for being close and for being honest about its spread.",
      }),
    }),
  ],
};

/* ---------- 09 The engine ---------- */

const STAGES: [code: string, from: string, to: string, what: string, detail: string][] = [
  ["M0", "2026-12", "2027-02", "Reproduce FERC’s own numbers", "The oil index, to a billionth of a point"],
  ["M1", "2027-03", "2027-05", "Evidence a reader can use", "Cited packets and a first synthetic company"],
  ["M2", "2027-06", "2027-11", "A public forecast record", "Registered before the filings that settle them"],
  ["M3", "2027-12", "2028-05", "Physics", "Gas flow and liquid batches, on benchmark networks"],
  ["M4", "2028-06", "2028-11", "Contracts and capital", "Contract value, rate recovery and expansion"],
  ["M5", "2028-12", "2029-05", "Integrity evidence", "What public records can show about pipe"],
  ["M6", "2029-06", "2029-11", "The whole company", "Run by agents, scored against simple rules"],
];
const month = (iso: string) => (Number(iso.slice(0, 4)) - 2026) * 12 + Number(iso.slice(5)) - 12; // months since December 2026
const span = month(STAGES.at(-1)![2]) + 1;
const named = (iso: string) => new Date(iso + "-15T12:00Z").toLocaleDateString("en-US", { month: "short", year: "numeric", timeZone: "UTC" });
const roadmap = `<div class="roadmap" style="--span:${span}"><div class="years" aria-hidden="true">${[2027, 2028, 2029].map((y) => `<span style="--at:${month(`${y}-01`)}">${y}</span>`).join("")}</div><ol>${STAGES.map(
  ([code, from, to, what, detail], i) =>
    `<li${i ? "" : ' class="now"'} style="--at:${month(from)};--for:${month(to) - month(from) + 1}"><i><b>${code}</b></i><div><strong>${what}</strong><p>${detail}</p><small class="sr">${named(from)} to ${named(to)}</small></div></li>`,
).join("")}</ol></div>`;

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
  hydro: "Pressure and flow through a gas network, hour by hour",
  firm: "Who holds capacity rights, as filed on each date",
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
  "gym-world": "Runs a gym episode on its own clock, and replays it exactly",
  "gym-scored": "Keeps the gym’s sealed decisions and values them",
};
const IN_PAGE = new Set(["tariff", "batch", "time", "prover", "claim", "core", "ratebase", "xbrl", "forecast", "verbs", "units", "money", "formats", "hydro"]);
const drawn = crates.map((c) => {
  const name = c.name.replace("fpline-", "");
  if (!DOES[name]) throw Error(`The workspace has a crate this page does not describe: ${c.name}`);
  return { name, layer: LAYERS.findIndex(([, , m]) => m.includes(c.layer)), lines: c.lines, tests: c.tests, uses: c.uses.map((u) => u.replace("fpline-", "")), does: DOES[name], here: IN_PAGE.has(name) };
});

const here = drawn.filter((c) => c.here).length;
const needs = (name: string) => drawn.find((c) => c.name === name)!.uses.length;
const engine: Chapter = {
  id: "engine",
  label: "Under the hood",
  short: "Engine",
  colour: "#ffe04a",
  title: "Built in Rust, *in pieces you can use alone*.",
  thesis: `The rules do no input or output, so the same code runs in a terminal, in a service and in this page. ${spell(here)} of the ${crates.length} crates are running here right now.`,
  blurb: `${crates.length} Rust crates, ${grouped(totals.lines)} lines and ${grouped(totals.tests)} tests, with exact arithmetic and no unsafe code. See how they fit together and what comes next.`,
  place: {
    name: "spread",
    alt: "A pipeline under construction: a row of sidebooms lowering welded pipe into its trench, with the rest of the string waiting on timber skids ahead.",
    pins: [{ mark: "strung", label: "Coming next", value: "a first company", known: "unseen", tag: "On the route" }, { mark: "laid", label: "In the ground", value: `${crates.length} crates`, known: "measured", tag: "Running" }],
  },
  tiles: [
    { label: "Written so far", value: `${grouped(Math.round(totals.lines / 1000))}k lines`, says: "of Rust, with no unsafe code", to: "crates" },
    { label: "Tests", value: grouped(totals.tests), says: "including FERC’s own published answers", to: "crates" },
    { label: "In this page", value: `${here} crates`, says: "compiled to WebAssembly and running on your device", to: "crates" },
  ],
  sections: [
    section({
      id: "crates",
      eyebrow: "The code",
      title: `${spell(crates.length)} crates, *foundations on the left*.`,
      kicker: `Take the one you need. The gas-day crate builds on ${spell(needs("time")).toLowerCase()} other, and the tariff crate on ${spell(needs("tariff")).toLowerCase()}.`,
      more: ["Browse the repository", repo],
      body: figure({
        name: "crates",
        finding: `*${crates.length} crates*, ${grouped(totals.lines)} lines and ${grouped(totals.tests)} tests`,
        hint: "Pick a crate to see what it uses and what uses it",
        source: ["repo"],
        room: [1220, 617],
        body: `<div class="graph" data-slot="graph"></div><div class="about" data-slot="about" aria-live="polite"></div>${embed("crates", drawn)}${embed("layers", LAYERS.map(([, name, , colour]) => [name, colour]))}`,
        foot: "Dot size is lines of code. Counts are read from the repository when this page is built.",
        chips: ["no unsafe code", "exact integers for money"],
      }),
    }),
    section({
      id: "roadmap",
      eyebrow: "Where it’s going",
      title: "From FERC’s arithmetic to *a whole company run by agents*.",
      kicker: "Rates come first because FERC publishes the answers to check against. Each stage builds on the one before.",
      more: ["Read the plan", planUrl],
      body: figure({
        name: "roadmap",
        finding: `${spell(STAGES.length)} stages, *one engine*, through 2029`,
        source: ["plan"],
        still: true,
        body: roadmap,
        foot: "Dates are from the project’s plan.",
        chips: [`${plannedCrates} crates when it’s done`],
      }),
    }),
  ],
};

export const chapters: Chapter[] = [filings, rates, liquids, gasday, books, evidence, agents, gym, engine];

/* ---------- The whole page ---------- */

export const nav = `<a href="/map/" style="--chapter:#3fd9c7"><i></i>Map</a>` + chapters
  .map((c) => `<a href="/#${c.id}" data-spy="${c.id}" style="--chapter:${c.colour}"><i></i>${escape(c.short)}</a>`)
  .join("");

const hero = `
<section class="hero" aria-labelledby="hero-title" data-hero>
<div class="scene" data-slot="scene" aria-hidden="true"><picture><source media="(max-width: 699px)" srcset="/media/line-phone.webp"><img class="poster" src="/media/line.webp" alt="" width="1600" height="1000" decoding="async"></picture></div>
<div class="wrap hero-copy"><p class="pill"><i></i>Open source, in Rust, running in this page</p>
<h1 class="d1" id="hero-title">${title("Pipeline numbers that *show their work*.")}</h1>
<p class="lede">FrankenPipelines works out oil and gas pipeline rates, volumes, refunds and accounts from the public record. It reran FERC’s review of ${shown.index.eligible} oil pipelines and matched the published answer to all 15 digits. Run it yourself below.</p>
<div class="cta"><a class="btn go" href="#oil-index">Rerun FERC’s review${icon("down")}</a><a class="btn" href="/map/">Open the national map${icon("right")}</a><a class="btn" href="#page-700">Open a real filing${icon("down")}</a><a class="btn" href="${repo}">Source${icon("out")}</a></div></div>
<div class="wrap console-wrap"><div class="console" data-slot="console">
<div class="console-role"><p class="label">Read the line as</p>${seg("role", "Whose desk to read the line from", [["operator", "Operator"], ["shipper", "Shipper"], ["scheduler", "Scheduler"], ["rates", "Rate analyst"], ["accountant", "Accountant"], ["agent", "AI agent"]], "operator")}</div>
<div class="console-set">${range("demand", "Gas taken at the far end", 500, 1150, 10, 900, "900 MMcf a day")}<div class="toggles">${toggle("trip", "Shut down station 3")}${toggle("offline", "Lose the delivery meter")}</div></div>
<div class="reads three">${read("pressure", "Pressure at delivery")}${read("pack", "Gas in the line")}${read("known", "How delivery pressure is known")}</div></div>
<p class="fine">A simulated 300-mile gas line, drawn over the real Appalachians to New York Harbor. <span data-slot="time">Steady</span>.</p></div>
</section>`;

const FACTS: [pic: Icon, n: string, what: string, detail: string, to: string, colour: string][] = [
  ["test", "15 of 15", "Digits matched", "against FERC’s own index workbook", "oil-index", "#ffe04a"],
  ["bill", "$6.1394", "FERC’s example", "reproduced from its 2024 order", "ceiling", "#ffb547"],
  ["gauge", `${shown.gas.adds[0]} of ${shown.gas.adds[1]}`, "Gas accounts", "worked out again and matched", "gas-accounts", "#3fd9c7"],
  ["bot", String(cli.total), "Commands", "for people and AI agents", "terminal", "#b8a1ff"],
  ["crate", grouped(totals.tests), "Tests", `across ${crates.length} Rust crates`, "crates", "#52e0a4"],
];
const facts = `<section class="facts" aria-label="What it has matched so far"><div class="wrap"><ul>${FACTS.map(
  ([pic, n, what, detail, to, colour]) => `<li style="--c:${colour}"><a href="#${to}"><span>${icon(pic)}${what}</span><b>${n}</b><small>${detail}</small></a></li>`,
).join("")}</ul></div></section>`;

/** What each kind of reader gets: how the job goes now, how it goes here, and the figure that shows it. */
const jobs: { pic: Icon; who: string; job: string; today: string; here: string; n: string; unit: string; action: string; to: string; chapter: Chapter; place: string; mark: string }[] = [
  { pic: "bill", who: "Shippers", job: "Check a freight bill", today: "It’s under the ceiling, so it gets paid.", here: "The filed rate is checked too, and the bill is 15¢ a barrel over it.", n: "$150,000", unit: "to question on a million barrels", action: "Audit a bill", to: "invoices", chapter: rates, place: "rack", mark: "truck" },
  { pic: "gauge", who: "Rate analysts", job: "Test a refund reserve", today: "The refund range and the reserve sit in different workbooks.", here: "You get the day they cross, with the interest to the cent.", n: "Feb 15, 2028", unit: "when a $6 million reserve falls short", action: "Test a reserve", to: "refund", chapter: rates, place: "station", mark: "station" },
  { pic: "drop", who: "Oil schedulers", job: "Explain a cut in space", today: "Shippers get a percentage by email.", here: "Shippers get a receipt they can recompute.", n: "27.5%", unit: "cut on a full line", action: "Share out a line", to: "apportion", chapter: liquids, place: "tanks", mark: "light" },
  { pic: "clock", who: "Gas schedulers", job: "Close a 23-hour day", today: "The quantity is divided by 24, as on any other day.", here: "It’s divided by 23, and the shares add up to the meter.", n: "435 Dth", unit: "an hour, the error from using 24", action: "Open the clock", to: "clock", chapter: gasday, place: "power", mark: "stack" },
  { pic: "book", who: "Accountants", job: "Answer an auditor", today: "The ledger has the corrected figure. The old one is in someone’s inbox.", here: "The first entry, its reversal and the replacement are all on file.", n: "3 entries", unit: "behind one $5 correction", action: "Trace a correction", to: "correction", chapter: books, place: "office", mark: "roof" },
  { pic: "bot", who: "Teams building agents", job: "Stop an agent guessing", today: "It reads an error string and tries something else.", here: "It gets a numbered reason and the next command to run.", n: `${refusals.length} refusals`, unit: "an agent can branch on", action: "Read a response", to: "envelope", chapter: agents, place: "control", mark: "screens" },
];
const pinned = (j: (typeof jobs)[number]) => {
  const [left, top] = spot("all", j.mark);
  return `<button type="button" tabindex="-1" data-mark="${j.mark}" style="--chapter:${j.chapter.colour};left:${left.toFixed(1)}%;top:${top.toFixed(1)}%"${left > 80 ? " data-left" : ""}${["roof", "light"].includes(j.mark) ? " data-tall" : ""}><i></i><span><small>${j.job}</small><b>${j.n}</b></span></button>`;
};
const uses = `<section class="uses" id="uses" aria-labelledby="uses-title"><div class="wrap"><div class="sec-head reveal"><div>${eyebrow("Six jobs")}<h2 class="d2" id="uses-title">${title("Put it to work on *your side of the line*.")}</h2></div><div class="aside"><p class="kicker">Pick a place in the company to see the job it does there.</p></div></div></div>
<div class="company" data-fig="jobs"><div class="stage"><div class="frame"><img class="still" src="/media/places/all.webp" alt="A model pipeline company in a real Pennsylvania river valley in October: a power plant and an oil terminal by the river, a compressor station in the woods, and the town of Jersey Shore beyond." width="1920" height="860" loading="lazy" decoding="async"></div><div class="view" data-slot="scene" aria-hidden="true"></div><div class="spots frame" data-slot="spots" aria-hidden="true">${jobs.map(pinned).join("")}</div></div>
<div class="wrap company-over"><div class="job-panes">${jobs
  .map(
    (j, i) =>
      `<div class="job" role="tabpanel" id="job-${i}" aria-labelledby="job-tab-${i}" style="--chapter:${j.chapter.colour}"${i ? " data-off" : ""}><p class="job-number"><b>${j.n}</b><span>${j.unit}</span></p><div class="versus-cards"><div><small>Today</small><p>${j.today}</p></div><div class="with"><small>With FrankenPipelines</small><p>${j.here}</p></div></div><a class="btn sm" href="#${j.to}">${j.action}${icon("down")}</a></div>`,
  )
  .join("")}</div><div class="company-bar"><button type="button" class="btn sm whole" data-slot="whole">Whole company</button><ul class="job-list" role="tablist" aria-label="Jobs">${jobs
  .map((j, i) => `<li role="presentation"><button type="button" role="tab" id="job-tab-${i}" aria-controls="job-${i}" aria-selected="false" data-place="${j.place}" style="--chapter:${j.chapter.colour}">${icon(j.pic)}<span><strong>${j.job}</strong><small>${j.who}</small></span></button></li>`)
  .join("")}</ul></div></div></div>
<div class="wrap stand"><p>The valley is real: the West Branch of the Susquehanna at Jersey Shore, Pennsylvania, with its hills, crops, streets and rooftops as federal surveys recorded them. The company is ours. Its engines, compressors, gas meters and diggers run on the physics of <a href="https://github.com/Dicklesworthstone/frankensim">FrankenSim</a>, compiled to WebAssembly.</p><p class="fine">Country: USGS 3D Elevation Program, laser survey, land cover and hydrography; USDA Cropland Data Layer, 2025; Census TIGER roads and railroads; ORNL and FEMA USA Structures. Opening scene: USGS elevation and Natural Earth rivers, with heights drawn 42 times as tall.</p></div></section>`;

const NEXT: [pic: Icon, who: string, says: string, chips: string[], action: string, to: string][] = [
  ["bill", "You pay or set rates", "Run a ceiling, a freight bill or a refund on your own numbers.", ["fpline tariff ceiling run", "fpline ratebase screen run"], "Check a rate", "#rates"],
  ["bot", "You build agents", "An agent finds its own way with three calls.", ["fpline", "fpline robot-docs", "fpline question run Q-AGENT-01"], "Open the terminal", "#terminal"],
  ["crate", "You write Rust", "Take one crate and leave the rest.", ["fpline-tariff", "fpline-time", "fpline-batch"], "See the crates", "#crates"],
];
const close = `<section class="close" aria-labelledby="close-title">${scenery({ name: "town", alt: "The gas line reaching a small Pennsylvania town in October, with a regulator yard between the houses.", pins: [] })}<div class="wrap"><div class="reveal close-copy">${eyebrow("Start here")}<h2 class="d2" id="close-title">${title("Run it on *a number you know*.")}</h2><p class="lede">Clone the repository, give it a rate or a bill you’ve already worked out, and compare the cents. It’s free and open source.</p><div class="cta"><a class="btn go" href="${repo}">Get the code${icon("out")}</a><a class="btn" href="${readmeUrl}">Read the README${icon("out")}</a><a class="btn" href="${issuesUrl}">Open an issue${icon("out")}</a></div></div><ul class="next reveal">${NEXT.map(
  ([pic, who, says, chips, action, to]) => `<li><span class="pic">${icon(pic)}</span><h3>${who}</h3><p>${says}</p><div>${chips.map((c) => `<code>${c}</code>`).join("")}</div><a class="more" href="${to}">${action}${icon("down")}</a></li>`,
).join("")}</ul></div></section>`;

export const page = () => hero + facts + chapter(filings, 0) + uses + chapters.slice(1).map((c, i) => chapter(c, i + 1)).join("") + close;
export const missing = `<section class="missing"><div class="topo" aria-hidden="true"></div><div class="wrap">${flag("unseen", "Not observed")}<h1 class="d2">${title("There is *no page* at this address.")}</h1><p class="lede">It may have moved, or the link may have a typo in it.</p><div class="cta"><a class="btn go" href="/">Go to the overview${icon("right")}</a></div></div></section>`;

/** What the search box looks through: what to show, where it leads, and more words that find it. */
export const search = (): [kind: string, name: string, detail: string, to: string, also?: string][] => [
  ["Map", "The country’s pipelines, running", "Oil and gas lines from federal and Texas maps, gas flow solved in your browser, and a 3D view beside any of them", "/map/", "national network natural gas crude oil fuels liquids compressor station pressure Canada Mexico"],
  ...chapters.map((c): [string, string, string, string, string] => ["Chapter", c.label, c.title.replaceAll("*", ""), `#${c.id}`, c.thesis]),
  ...indexed.map((s): [string, string, string, string, string] => ["Section", s.text, s.under, `#${s.id}`, s.also]),
  ...asked.map((q): [string, string, string, string] => ["Question", q.says, `${q.id}, for ${q.reader}`, `#terminal=${q.id}`]),
  ...drawn.map((c): [string, string, string, string] => ["Crate", `fpline-${c.name}`, c.does, `#crates=${c.name}`]),
  ...refusals.map((r): [string, string, string, string] => ["Refusal", `${r.code} ${spaced(r.name)}`, r.meaning.replaceAll("`", ""), `#refusals=${r.code}`]),
];

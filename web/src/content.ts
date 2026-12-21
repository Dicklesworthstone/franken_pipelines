/** What the site says: the opening, nine chapters and the close. */
import { crates, envelopes, flags, questions, refusals, sources } from "./data";
import { issuesUrl, planUrl, repo } from "./layout";
import { type Chapter, chapter, copy, embed, escape, figure, flag, icon, range, read, section, seg, spell, title, toggle } from "./parts";

/* ---------- 01 The gap ---------- */

const gap: Chapter = {
  id: "gap",
  label: "The gap",
  colour: "#ffe04a",
  title: "A pipeline number loses its *evidence* at every handoff.",
  thesis:
    "The control room, measurement, billing, accounting and the annual filing each pass the next team a single number. Which meter it came from, whether the reading was estimated and how far off it could be all stay behind. A shipper reading the filing has nothing left to check.",
  blurb: "Each system at a pipeline company passes on a number and drops how it was known. See what goes missing between the meter and the filing.",
  shot: { figure: "handoffs", steps: [["click", "[data-step='4']"], ["wait", "900"]] },
  sections: [
    section({
      id: "handoffs",
      title: "Follow one delivery from the *meter to the filing*.",
      kicker: "Step through the systems a day’s gas passes through. The first record travels the way it usually does. The second travels as a FrankenPipelines claim.",
      body: figure({
        name: "handoffs",
        todo: "Pick a system to see what its reader still knows",
        source: ["page"],
        note: "A synthetic delivery. The list of what each system drops is typical of the industry and will differ by company.",
        room: [1274, 560],
        body: `<div data-slot="stage"></div>`,
      }),
    }),
    section({
      id: "zeros",
      layout: "split",
      title: "“Nobody looked” and “nothing found” *both print as 0*.",
      kicker:
        "Count anomalies by segment and an uninspected mile looks as good as a clean one. FrankenPipelines has a separate answer for each case and refuses to add them up. The refusal is number 250, `UnaskedAsZero`.",
      body: figure({
        name: "zeros",
        todo: "Switch between the two ways of showing the same line",
        source: ["page"],
        room: [420, 297],
        body: `${seg("view", "How the line is shown", [["sheet", "In a spreadsheet"], ["claims", "With its evidence"]], "sheet")}<div class="line-map" data-slot="map"></div><p class="says" data-slot="says" aria-live="polite"></p>`,
      }),
    }),
  ],
};

/* ---------- 02 Evidence ---------- */

const sourceOptions = [
  ["measured", "Measured by a verified meter"],
  ["reported", "Reported in a filing"],
  ["calibrated", "Modeled, checked against data"],
  ["uncalibrated", "Modeled, never checked"],
  ["assumed", "Assumed"],
];
const conditionOptions = [
  ["current", "Up to date"],
  ["stale", "Out of date"],
  ["withheld", "Never collected"],
];
const options = (list: string[][], on: string) => list.map(([v, t]) => `<option value="${v}"${v === on ? " selected" : ""}>${t}</option>`).join("");
const input = (name: string, detail: string, i: number) =>
  `<fieldset class="given" data-given="${i}"><legend>${name}</legend><p>${detail}</p><label><span class="sr">How the ${name.toLowerCase()} is known</span><select data-source>${options(sourceOptions, "measured")}</select></label><label><span class="sr">Whether the ${name.toLowerCase()} is current</span><select data-condition>${options(conditionOptions, "current")}</select></label><div data-verdict></div></fieldset>`;

const evidence: Chapter = {
  id: "evidence",
  label: "Evidence",
  colour: "#52e0a4",
  title: "Every answer says *how it is known*.",
  thesis:
    "A measured pressure and a guessed one can have the same digits. FrankenPipelines keeps them apart. Each number is a claim with a source, a time, an uncertainty and a limit on what it may be used for. Combine several claims and the weakest one sets the limit for the result.",
  blurb: "Each number is a claim with a source, a time, an uncertainty and a limit on its use. The weakest input sets the limit for the result.",
  shot: { figure: "claims", steps: [["wait", "600"]] },
  sections: [
    section({
      id: "claims",
      title: "Change one input and *watch the limit move*.",
      kicker: "Delivered energy is volume times heating value, over a gas day. Change how any one of the three is known, or what you want to use the answer for.",
      body: figure({
        name: "claims",
        todo: "Weaken an input",
        source: ["claim"],
        note: "The amounts are synthetic. The ceilings, states and refusal codes come from the crate. A filing is good evidence of what was filed. It is weaker evidence of what physically flowed, so the ceiling depends on the question.",
        room: [1237, 614],
        body: `<div class="claims"><div class="givens">${input("Metered volume", "497,417 Mcf", 0)}${input("Heating value", "1,030 Btu per cubic foot", 1)}${input("Gas-day hours", "23, from the calendar", 2)}</div><div class="claim-out"><div class="claim-use">${seg("purpose", "What the answer is for", [["physical", "What flowed"], ["filed", "What was filed"], ["prediction", "What will flow"]], "physical")}</div><div data-slot="card" aria-live="polite"></div></div></div>`,
      }),
    }),
    section({
      id: "refusals",
      layout: "split",
      title: "When it can’t answer, it *names the rule that stopped it*.",
      kicker: `The project registers ${refusals.length} reasons to refuse. Each has a number, a plain meaning and an exit code, so a script can branch on it and a person can look it up.`,
      body: figure({
        name: "refusals",
        todo: "Search the refusals",
        source: ["registry"],
        room: [616, 597],
        body: `<div class="finder"><label class="field">${icon("search")}<span class="sr">Search refusals</span><input type="search" placeholder="Try “heating value”" autocomplete="off" spellcheck="false" data-slot="query"></label><div class="chips" data-slot="chips">${["meter", "refund", "stale", "leak", "tariff", "sealed"].map((w) => `<button type="button" class="chip" data-word="${w}">${w}</button>`).join("")}</div></div><p class="count" data-slot="count" aria-live="polite"></p><ul class="codes" data-slot="list" tabindex="0" aria-label="Refusal codes">${refusals.slice(0, 8).map((r) => `<li><b>${r.code}</b><div><strong>${escape(r.name)}</strong><span>${copy(r.meaning)}</span></div></li>`).join("")}</ul>${embed("refusals", refusals.map((r) => [r.code, r.name, r.meaning, r.exit]))}`,
      }),
    }),
  ],
};

/* ---------- 03 Rates ---------- */

const rates: Chapter = {
  id: "rates",
  label: "Rates and refunds",
  colour: "#ffb547",
  title: "Check a rate before you *pay it or file it*.",
  thesis:
    "Ceilings on most oil pipeline rates move each July 1 with a federal index. A gas pipeline can collect a new rate for months before FERC settles what it should have been. FrankenPipelines works through both in exact arithmetic and keeps the record behind every figure. This is the part of the project being built first.",
  blurb: "Work out a July 1 oil rate ceiling, audit a freight bill four ways, and find the day a refund would outgrow its reserve.",
  shot: { figure: "refund", steps: [["wait", "900"]] },
  sections: [
    section({
      id: "ceiling",
      title: "The July 1 ceiling, *to a hundredth of a cent*.",
      kicker:
        "The rule is last year’s ceiling times FERC’s published multiplier, rounded once. Spreadsheets go wrong by rounding twice, picking up the wrong year’s multiplier or starting from the filed rate instead of the ceiling.",
      body: figure({
        name: "ceiling",
        todo: "Set last year’s ceiling and choose the year",
        source: ["tariff"],
        note: "Multipliers are FERC’s published values for the index years starting July 1, 2025 and 2026. The ceiling is a synthetic starting point. The calculation says nothing about whether a tariff is in effect.",
        room: [725, 386],
        body: `<div class="two"><div class="stackit">${range("prior", "Last year’s ceiling", 5000, 30000, 1, 13906, "$1.3906 per barrel")}${seg("year", "Index year", [["1014290", "July 2026 × 1.014290"], ["1019976", "July 2025 × 1.019976"]], "1014290")}<div class="chips"><button type="button" class="chip" data-do="tie">Try an exact tie</button><button type="button" class="chip" data-do="cad">Mix in Canadian dollars</button></div></div><div data-slot="out" aria-live="polite"></div></div>`,
      }),
    }),
    section({
      id: "invoices",
      layout: "split",
      title: "A bill can clear the ceiling and *still be wrong*.",
      kicker:
        "The ceiling is one test of four. FrankenPipelines also compares each line with the tariff component it was billed under, with the shipment tickets, and with what has already been paid, refunded or credited. The result is a list for a person to review, largest amount first.",
      body: figure({
        name: "invoices",
        todo: "Run the four checks on a one-million-barrel bill",
        source: ["example"],
        note: "Synthetic amounts from the project’s documentation. A flag is a question to ask the carrier. The software does not decide what was owed.",
        room: [401, 398],
        body: `${range("billed", "Billed rate", 120, 150, 1, 140, "$1.40 per barrel")}${seg("check", "Check", [["ceiling", "Ceiling"], ["component", "Component"], ["tickets", "Tickets"], ["paid", "Payments"]], "ceiling")}<div data-slot="out" aria-live="polite"></div>`,
      }),
    }),
    section({
      id: "refund",
      title: "When does the refund *outgrow the reserve*?",
      kicker:
        "While a rate case is open, a gas pipeline may have to return part of what it collects, with interest. Set the rates, the interest and the cash set aside. The chart shows the range of what could be owed and the first day the reserve falls short.",
      body: figure({
        name: "refund",
        todo: "Move the reserve, or the rate you think FERC will settle on",
        source: ["tariff"],
        note: "A scenario on synthetic volumes. Collections run for 500 days from January 1, 2027 at 100,000 Dth a day. Interest accrues daily and compounds at each quarter’s end. Nothing here predicts what FERC will order.",
        room: [943, 617],
        body: `<div class="controls four">${range("collected", "Rate being collected", 80, 110, 1, 92, "92¢ per Dth")}${range("final", "Lowest final rate you expect", 60, 91, 1, 78, "78¢ per Dth")}${range("bps", "Interest", 300, 1000, 25, 750, "7.50% a year")}${range("reserve", "Reserve", 1, 14, 0.25, 6, "$6.00 million")}</div><div class="plot" data-slot="plot"></div><div class="reads three">${read("low", "If the final rate lands high")}${read("high", "If it lands at your lowest")}${read("day", "First day the reserve falls short")}</div>`,
      }),
    }),
  ],
};

/* ---------- 04 Liquids ---------- */

const liquids: Chapter = {
  id: "liquids",
  label: "Liquids",
  colour: "#ff9466",
  title: "Share a full oil line *by the filed rule*.",
  thesis:
    "When shippers ask for more space than an oil line has, the tariff decides who gets how much. When their crudes mix on the way, the quality bank decides who pays whom. Both are arithmetic, and every shipper should be able to repeat it.",
  blurb: "Share out a full oil line by the tariff’s own rule, follow batches down the pipe, and settle a quality bank when crudes mix.",
  shot: { figure: "apportion", steps: [["wait", "700"]] },
  sections: [
    section({
      id: "apportion",
      title: "Seven shippers want more than *the line can carry*.",
      kicker:
        "Under this rule, most of the space goes by each shipper’s past volumes and a slice is held for new shippers. The crate then swaps the shippers’ names around and runs it again, to show that the awards depend on volumes and history alone.",
      body: figure({
        name: "apportion",
        todo: "Change the capacity, the rule or what Shipper A asks for",
        source: ["batch"],
        note: "Seven synthetic shippers. The rule has a pool for new shippers, a cap on each new shipper’s award, and a return of unused space to the regular shippers.",
        room: [1124, 612],
        body: `<div class="controls four">${range("capacity", "Line capacity", 60, 140, 1, 100, "100,000 barrels a day")}${range("pool", "Held for new shippers", 0, 250, 5, 100, "10% of capacity")}${range("cap", "Most any new shipper gets", 5, 50, 1, 25, "2.5% of capacity")}${range("ask", "Shipper A asks for", 20, 140, 1, 70, "70,000 barrels a day")}</div><div data-slot="bars" class="awards"></div><div class="reads three">${read("cut", "Turned away")}${read("swap", "Name-swap check")}${read("digest", "Receipt")}</div>`,
      }),
    }),
    section({
      id: "batches",
      title: "Follow four crudes *down one pipe*.",
      kicker: "Batches travel end to end with nothing between them. Position is distance along the line, so the arrival of each head and tail follows from the flow and the volume of the pipe.",
      body: figure({
        name: "batches",
        todo: "Drag through the day, or let it run",
        source: ["batch"],
        note: "A synthetic 96-mile line holding 1,000 barrels a mile. Each position is a modeled claim. A delivery ticket is what proves a batch arrived.",
        room: [765, 417],
        body: `<div class="pipe-view" data-slot="pipe"></div><div class="controls three"><button type="button" class="btn sm" data-do="play">${icon("play")}<span>Run</span></button>${range("clock", "Hours since the first batch entered", 0, 2880, 10, 900, "15 h 00 min")}${range("flow", "Flow", 2000, 6000, 100, 4000, "4,000 barrels an hour")}</div>`,
      }),
    }),
    section({
      id: "quality",
      layout: "split",
      title: "Who pays when *crudes mix*?",
      kicker:
        "Averaging by volume understates the sulfur here, because a barrel of the heavy crude weighs more. FrankenPipelines blends by mass and then settles the money. If the amounts don’t net to zero and the tariff doesn’t say who holds the difference, it stops with refusal 155.",
      body: figure({
        name: "quality",
        todo: "Change the heavy crude, or remove the tariff clause",
        source: ["batch"],
        note: "Two synthetic tenders of 1,000 barrels, priced at 50¢ a barrel for each 1% of sulfur.",
        room: [684, 545],
        body: `<div class="controls two-up">${range("density", "Heavy crude’s density", 850, 1000, 5, 1000, "1,000 kg per cubic meter")}${range("sulfur", "Heavy crude’s sulfur", 50, 400, 5, 200, "2.00% by mass")}</div>${toggle("cited", "The tariff names who holds the difference", true)}<div data-slot="out" aria-live="polite"></div>`,
      }),
    }),
  ],
};

/* ---------- 05 The gas day ---------- */

const gasday: Chapter = {
  id: "gas-day",
  label: "The gas day",
  colour: "#3fd9c7",
  title: "Close the gas day *to the meter*.",
  thesis:
    "A gas day starts at 9 a.m. Central. Two of them each year are an hour short or an hour long. Nominations, schedules and shippers’ shares all hang on that clock, and at the end of the day the shares have to add up to what the meter read.",
  blurb: "Gas days of 23, 24 and 25 hours, five nomination cycles, and shippers’ shares that add up exactly to the meter reading.",
  shot: { figure: "clock", steps: [["click", "[data-v='spring']"], ["wait", "700"]] },
  sections: [
    section({
      id: "clock",
      title: "This gas day has *23 hours*.",
      kicker:
        "Clocks jump forward inside the gas day that starts on the Saturday. Divide a daily quantity by 24 and every hour of it is wrong. The time crate carries its own copy of the official time zone file, so a date resolves the same way on every machine.",
      body: figure({
        name: "clock",
        todo: "Compare an ordinary day with the two clock changes, or pick a date",
        source: ["time"],
        note: "Cycle times are the industry’s standard five, in Central clock time. An individual tariff can differ.",
        room: [760, 529],
        body: `<div class="row">${seg("preset", "Gas day", [["spring", "Spring change"], ["plain", "Ordinary day"], ["fall", "Fall change"]], "spring")}<label class="field date"><span class="sr">Gas day</span><input type="date" min="2026-01-01" max="2030-12-30" value="2027-03-13" data-slot="date"></label></div><div class="plot" data-slot="plot"></div><p class="says" data-slot="says" aria-live="polite"></p>`,
      }),
    }),
    section({
      id: "allocate",
      title: "Split the meter reading *so it adds up*.",
      kicker:
        "Four shippers scheduled 104,000 Dth and the meter read something else. The agreement at that point says how the difference is shared. When the reading is corrected later, each shipper gets the change and the first statement stays on file.",
      body: figure({
        name: "allocate",
        todo: "Move the meter reading, then correct it",
        source: ["prover"],
        note: "Synthetic shippers and quantities. Shares that don’t add up to the meter are refusal 101. A correction after the window closes is refusal 142.",
        room: [828, 630],
        body: `<div class="controls three">${range("measured", "The meter read", 90000, 116000, 1, 100001, "100,001 Dth")}${range("corrected", "Later corrected to", 90000, 116000, 1, 97003, "97,003 Dth")}<div class="stackit"><span class="label">The agreement’s method</span>${seg("method", "Allocation method", [["prorata", "Pro rata"], ["ranked", "Ranked"], ["swing", "Swing"], ["oba", "Operator account"]], "prorata")}</div></div><div data-slot="table"></div>${toggle("late", "The correction arrives after the deadline")}<p class="says" data-slot="says" aria-live="polite"></p>`,
      }),
    }),
    section({
      id: "lost-gas",
      layout: "split",
      title: "Lost gas doesn’t say *where it went*.",
      kicker:
        "Take deliveries and fuel from receipts and something is left over. It could be meter error, gas still packed in the line or a real loss. The total can’t tell you which, so the crate declines to name a cause or to adjust the books until it disappears.",
      body: figure({
        name: "lost",
        todo: "Ask three things of the same leftover",
        source: ["prover"],
        room: [470, 448],
        body: `${range("lost", "Gas left over for the year", -40, 60, 1, 18, "18,000 Dth")}<div class="asks">${[["screen", "Screen it"], ["cause", "Name the cause"], ["balance", "Adjust the books to match"]].map(([v, t], i) => `<button type="button" class="ask" data-ask="${v}" aria-pressed="${i === 0}">${t}</button>`).join("")}</div><div data-slot="out" aria-live="polite"></div>`,
      }),
    }),
  ],
};

/* ---------- 06 The books ---------- */

const books: Chapter = {
  id: "books",
  label: "The books",
  colour: "#86b6ff",
  title: "Trace a correction *through every account it touched*.",
  thesis:
    "A corrected invoice changes what a vendor is owed, what the month cost and what the company earned. FrankenPipelines prepares each entry from its workpaper, reverses the old one in full and keeps both. It posts today into isolated books of synthetic data.",
  blurb: "Correct one invoice and follow the change through payables, expense, EBITDA and the payment calendar, with the first posting kept.",
  shot: { figure: "correction", steps: [["click", "[data-v='changed']"], ["wait", "700"]] },
  sections: [
    section({
      id: "correction",
      title: "A $100 invoice was *really $95*.",
      kicker:
        "March closed with a compressor repair billed at $100. The vendor sends a corrected invoice. Step through what the books held first, what the correction posted and what ended up different.",
      body: figure({
        name: "correction",
        todo: "Step through the correction",
        source: ["example"],
        note: "Synthetic amounts from the books crate’s documentation. Accounts follow FERC’s Uniform System of Accounts: 864 is compressor station maintenance and 232 is accounts payable.",
        room: [647, 413],
        body: `${seg("stage", "Stage", [["first", "As first posted"], ["posted", "The correction"], ["changed", "What changed"]], "first")}<div data-slot="out" aria-live="polite"></div>`,
      }),
    }),
    section({
      id: "ask-books",
      layout: "split",
      title: "Ask the books a question, *get the postings behind it*.",
      kicker: "Questions are saved recipes. Each one lists the commands it ran and the evidence they returned, so the answer can be checked line by line.",
      body: `<ol class="qa reveal">${[
        ["fpline question run Q-FA-01 --book bk_gas --period 2024-08 --account 254 --human", "Account 254 shows a $42 million credit, its reversal, and the $56 million credit that replaced it."],
        ["fpline question run Q-FA-03 --book bk_gas --period 2024-08 --human", "Lists the close inputs still missing for August and which posting slots are active."],
        ["fpline question run Q-FA-04 --book bk_gas --period 2024-08 --definition metrics@1 --human", "Shows EBITDA, distributable cash flow, coverage and leverage, and explains the change in revenue separately."],
      ]
        .map(([cmd, says]) => `<li><pre tabindex="0"><code>${escape(cmd!)}</code></pre><p>${copy(says!)}</p></li>`)
        .join("")}</ol><p class="aside reveal">Synthetic August example from the project’s documentation. It needs the project’s local service running with the example workpapers.</p>`,
    }),
  ],
};

/* ---------- 07 Agents ---------- */

const real = "C001060"; // The golden fixture's company ID belongs to a real filer; the page shows a synthetic one.
const clean = (v: unknown) => JSON.parse(JSON.stringify(v).replaceAll(real, "C900001"));

const CLAIMS: Record<string, [string, string]> = {
  execution_authorized: ["Anyone may operate the line on this answer", "The controller and the operator’s management"],
  integrity_signoff: ["A repair has made a defect unlikely to be a threat", "The operator’s designated integrity expert"],
  maop_of_record_claim: ["A pressure is the line’s official maximum", "The owner of the operator’s pressure records"],
  regulatory_compliance_claim: ["The operator meets a regulation", "The operator’s compliance owner"],
  custody_transfer_certified: ["A volume is certified for sale", "The measurement authority named in the tariff"],
  filing_claim: ["Something has been filed, or a filing is true", "The filing officer"],
  return_to_service: ["A segment can go back into service", "The operator’s management"],
  tariff_effectiveness_claim: ["A rate or tariff is legally in force", "The tariff officer, reporting FERC’s act"],
  hca_designation: ["A segment is or isn’t in a high-consequence area", "The operator’s integrity program"],
  no_leak_claim: ["There is no leak", "The controller and the owner of the leak detection system"],
};
const flagRows = flags
  .map((f) => {
    const row = CLAIMS[f.flag];
    if (!row) throw Error(`The registry has a flag this page does not describe: ${f.flag}`);
    return `<li><code>${f.flag}</code><strong>${row[0]}</strong><span>${row[1]}</span><b>false</b></li>`;
  })
  .join("");

const agents: Chapter = {
  id: "agents",
  label: "For agents",
  colour: "#b8a1ff",
  title: "Built for AI agents, with *people signing off*.",
  thesis:
    "An agent can read, calculate and prepare. A named person has to release anything that would be sent, filed or acted on. Every command answers in one JSON shape with the result, the snapshot it was read from, what to run next and, if it stopped, why.",
  blurb: "One JSON shape for every command, ten claims that are always false, and a release step that belongs to a person.",
  shot: { figure: "envelope", steps: [["click", "[data-v='refusal']"], ["wait", "500"]] },
  sections: [
    section({
      id: "envelope",
      title: "Every command answers in *the same shape*.",
      kicker: "An agent never has to scrape a table or guess what an error message means. Choose a response and point at a field.",
      body: figure({
        name: "envelope",
        todo: "Read a response the way an agent does",
        source: ["golden"],
        note: "These are the envelopes the project’s own tests compare against. The company ID is replaced with a synthetic one.",
        room: [1336, 750],
        body: `${seg("kind", "Response", [["result", "An answer"], ["plan", "An answer with a next step"], ["refusal", "A refusal"]], "result")}<div class="envelope"><pre data-slot="json" tabindex="0" aria-label="JSON response"></pre><ul data-slot="keys"></ul></div>${embed("envelopes", clean(envelopes))}`,
      }),
    }),
    section({
      id: "never",
      title: `${spell(flags.length)} claims it *can never make*.`,
      kicker: "These fields are in every response, and every one is always false. No command, role or setting turns one on. Each is listed with whoever does hold that authority.",
      body: `<ul class="never reveal">${flagRows}</ul>`,
    }),
    section({
      id: "release",
      layout: "split",
      title: "Approval covers *these exact words*.",
      kicker:
        "An agent’s draft gets a fingerprint. The person who signs off approves that fingerprint, so a draft that changes afterwards no longer matches its approval. Edit the text after approving it and see.",
      body: figure({
        name: "release",
        todo: "Approve the draft, then change a digit",
        source: ["core"],
        note: "The fingerprint is BLAKE3, computed by the project’s core crate. Signed release tokens are planned for later milestones.",
        room: [376, 338],
        body: `<label class="draft"><span>Draft nomination</span><textarea rows="4" spellcheck="false" data-slot="draft">Nominate 25,000 Dth from PT-100 to PT-240
Gas day 2027-03-13, Timely cycle
Contract CTR-7, firm primary</textarea></label><p class="print"><small>Fingerprint</small><code data-slot="print"></code></p><div class="row"><button type="button" class="btn go sm" data-do="approve">Approve this draft</button><span data-slot="state" aria-live="polite"></span></div>`,
      }),
    }),
  ],
};

/* ---------- 08 The gym ---------- */

const gym: Chapter = {
  id: "gym",
  label: "The gym",
  colour: "#ff86b8",
  title: "Let an agent practice on a pipeline that *exists only in software*.",
  thesis:
    "We know of no public test of whether an AI agent can manage a pipeline company. Hydrotest, the project’s gym, is meant to be one: a synthetic company with hidden meter errors, weather and contract dates, scored against simple rules a competent operator already uses. The first version is planned for spring 2027.",
  blurb: "Hydrotest is a planned gym where agents run a synthetic pipeline company and are scored against simple rules. Try a small version.",
  shot: { figure: "desk", steps: [["wait", "600"]] },
  sections: [
    section({
      id: "desk",
      title: "Run the desk for *seven days*.",
      kicker:
        "A power plant burns more gas when it’s cold. Each day you see the forecast and nominate tomorrow’s gas. Being short costs more than being long. Your number is fingerprinted before the result is drawn, and two simple rules play the same week.",
      body: figure({
        name: "desk",
        todo: "Nominate gas for tomorrow",
        source: ["page", "core"],
        note: "A small game to show the idea. The planned gym will use the project’s own physics, contracts and accounting, and will publish no ranking until its statistics are settled.",
        room: [834, 491],
        body: `<div data-slot="game"></div>`,
      }),
    }),
    section({
      id: "scoring",
      layout: "split",
      title: "What a score *has to survive*.",
      kicker: "The plan’s rule for its own gym: a test proves an agent against the worlds it was tested in, and says nothing about any other.",
      more: ["Read the gym’s design in the plan", planUrl],
      body: `<dl class="defs reveal">${[
        ["The truth is sealed", "The agent sees what an operator would see. Asking for a meter’s hidden error is refusal 650, and trying to open the sealed world is 601."],
        ["Simple rules play too", "Doing nothing, a rule of thumb, a scripted competent operator and a linear planner all run the same worlds. An agent that can’t beat them has shown nothing."],
        ["Forecasts are locked first", "A forecast is registered with an outside timestamp before the period it covers starts. Late ones are kept and marked as not counted."],
        ["Harm is kept apart from profit", "Money, hazards, conduct and the work left for reviewers are reported side by side. A gain in one can’t hide a failure in another."],
      ]
        .map(([t, d]) => `<div><dt>${t}</dt><dd>${d}</dd></div>`)
        .join("")}</dl>`,
    }),
  ],
};

/* ---------- 09 Status ---------- */

const ladder: [code: string, when: string, what: string, detail: string][] = [
  ["M0", "Dec 2026 to Feb 2027", "Reproduce FERC’s own numbers", "Match the Commission’s oil index workpapers to a billionth of a percentage point, from the original files. In progress now."],
  ["M1", "Mar to May 2027", "Evidence a reader can use", "Cited packets for rate reviewers, a fuel and retention ledger, and the first synthetic company."],
  ["M2", "Jun to Nov 2027", "A public forecast record", "Forecasts registered before the filings that settle them, then scored. Work stops here if nobody finds it useful."],
  ["M3", "Dec 2027 to May 2028", "Physics", "Steady and transient gas flow and liquid batches, checked against benchmark networks first."],
  ["M4", "Jun to Nov 2028", "Contracts and capital", "Contract value, rate recovery and expansion decisions, in the gym and on public data."],
  ["M5", "Dec 2028 to May 2029", "Integrity evidence", "A map of what public records can and can’t show about pipe condition, with the gaps labeled."],
  ["M6", "Jun to Nov 2029", "The whole company", "Agents run a synthetic pipeline company end to end, scored against simple baselines."],
];

const bets: [bet: string, loses: string][] = [
  ["Matching FERC’s workbooks exactly is the cheapest way to earn trust.", "We can’t reproduce the cohorts and weights to a billionth of a point, or our checks miss a fault we planted."],
  ["Someone will want to cite a screen like this.", "By month twelve, no reviewer in the reader trials would cite one in a dated decision."],
  ["Forecasts locked in advance earn more reliance.", "They fail to beat “same as last year”, or readers ignore the record."],
  ["AI agents can beat strong simple rules.", "No agent beats the best simple rule in at least 80% of the test cells."],
  ["Physics is worth its cost.", "The physical fuel model fails to beat models with no physics on held-out years."],
  ["Drafting by agents saves people time.", "Reviewing and fixing the drafts takes more than half the time of doing the work by hand."],
];

const kernels: [crate: string, does: string, live: boolean][] = [
  ["fpline-tariff", "Oil index ceilings, freight checks, refund exposure and interest", true],
  ["fpline-batch", "Apportionment, quality banks, batch positions and linefill", true],
  ["fpline-time", "Gas days, nomination cycles and filing calendars", true],
  ["fpline-prover", "Point allocation, fuel retention and lost gas", true],
  ["fpline-claim", "Evidence, freshness, conflict and permitted use", true],
  ["fpline-core", "Identifiers, fingerprints and deterministic math", true],
  ["fpline-ratebase", "FERC’s five-year index review, recalculated from its workbooks", false],
  ["fpline-xbrl", "FERC filings since 2021, read with exact values and locations", false],
  ["fpline-filing", "Older FERC database filings, tariffs and regulations", false],
  ["fpline-harvest", "Rate-limited collection from public sources, with a receipt for each file", false],
  ["fpline-books", "Regulatory, tax and GAAP entries for a synthetic pipeline", false],
  ["fpline-cli", "The fpline command, with one JSON answer per call", false],
];

const status: Chapter = {
  id: "status",
  label: "What runs today",
  colour: "#ffe04a",
  title: "What runs today, and *what is still ahead*.",
  thesis: `FrankenPipelines is an early implementation. The calculators on this page run, and ${crates.length} library crates are written and tested. No release gate has closed yet, so treat every result as something to check and nothing here as cleared for a live decision.`,
  blurb: "An early implementation with seven milestones to 2029, the crates that run now, and the bets the project could lose.",
  shot: { figure: "ladder" },
  sections: [
    section({
      id: "ladder",
      title: "Seven milestones, *starting with the arithmetic*.",
      kicker: "Rates come first because the answers can be checked: FERC publishes its own workpapers. Physics waits, because no US interstate pipeline publishes the daily flows and pressures a real calibration needs.",
      more: ["Read the milestones in the plan", planUrl],
      body: `<ol class="ladder reveal" data-fig="ladder">${ladder
        .map(([code, when, what, detail], i) => `<li${i ? "" : ' class="now"'}><span class="mile">${code}</span><small>${when}</small><strong>${what}</strong><p>${detail}</p></li>`)
        .join("")}</ol><p class="aside reveal">Dates are targets.</p>`,
    }),
    section({
      id: "crates",
      title: "Written in Rust, *in pieces you can use alone*.",
      kicker: "These are the crates most useful outside the project. The marked ones are running in this page. None of the crates allows unsafe code.",
      more: ["Browse the repository", repo],
      body: `<ul class="kernels reveal">${kernels.map(([name, does, live]) => `<li><code>${name}</code>${live ? '<span class="src live">In this page</span>' : ""}<p>${does}</p></li>`).join("")}</ul>`,
    }),
    section({
      id: "bets",
      title: "Bets the project *could lose*.",
      kicker: "The plan names fourteen beliefs it rests on and what would prove each one wrong. A bet that fails is marked dead and stays in the record. Six of them:",
      more: ["Read all fourteen", planUrl],
      body: `<ul class="bets reveal">${bets.map(([bet, loses]) => `<li><p>${bet}</p><div><small>It loses if</small><p>${loses}</p></div></li>`).join("")}</ul>`,
    }),
  ],
};

export const chapters: Chapter[] = [gap, evidence, rates, liquids, gasday, books, agents, gym, status];

/* ---------- The whole page ---------- */

const SHORT: Record<string, string> = { rates: "Rates", "gas-day": "Gas day", agents: "Agents", gym: "Gym", books: "Books", status: "Status" };
export const nav = chapters
  .map((c, i) => `<a href="/#${c.id}" data-spy="${c.id}" style="--chapter:${c.colour}"><i>${String(i + 1).padStart(2, "0")}</i>${escape(SHORT[c.id] ?? c.label)}</a>`)
  .join("");

const hero = `
<section class="hero" aria-labelledby="hero-title" data-hero>
<div class="scene" data-slot="scene" aria-hidden="true"><picture><source media="(max-width: 699px)" srcset="/media/line-phone.webp"><img class="poster" src="/media/line.webp" alt="" width="1600" height="1000" decoding="async"></picture></div>
<div class="wrap hero-copy"><p class="pill"><span>Open source</span><span>Rust</span><span>Early implementation</span></p>
<h1 class="d1" id="hero-title">${title("Pipeline numbers that *show their work*.")}</h1>
<p class="lede">FrankenPipelines works out oil and gas pipeline rates, volumes, refunds and accounts. Every number it returns says how it is known, which record it came from and what it can support. If the evidence is missing, you get the reason instead.</p>
<div class="cta"><a class="btn go" href="#rates">Check a rate${icon("down")}</a><a class="btn" href="${repo}">View on GitHub${icon("out")}</a></div>
<p class="fine">For rate analysts, shippers, pipeline accountants and the AI agents that work with them.</p></div>
<div class="wrap console-wrap"><div class="console" data-slot="console">
<div class="console-title"><p>A simulated 300-mile gas line</p><small data-slot="time">Steady</small></div>
${range("demand", "Gas taken at the far end", 500, 1150, 10, 900, "900 MMcf a day")}
<div class="toggles">${toggle("trip", "Shut down station 3")}${toggle("offline", "Lose the delivery meter")}</div>
<div class="reads three">${read("pressure", "Pressure at delivery")}${read("pack", "Gas in the line")}${read("known", "How delivery pressure is known")}</div></div>
<p class="fine">The line above is a model made for this page. The project’s own hydraulic model is planned for early 2028. Below, any figure with a green crate name is running the project’s Rust code in your browser.</p></div>
</section>`;

const facts = `<section class="facts" aria-label="What the project has written down"><div class="wrap"><ul>${[
  [refusals.length, "reasons to refuse", "Numbered and explained, so a script can tell a missing heating value from an outdated one.", "refusals"],
  [flags.length, "claims it can never make", "Such as that a line has no leak, or that a rate is in force. Each names who can.", "never"],
  [sources.length, "public sources described", "FERC, PHMSA, the Canada Energy Regulator, EIA and others, each with its format, delay and terms.", "crates"],
  [questions.length, "questions with a recipe", "Each names its reader, its inputs and the commands that answer it.", "ask-books"],
]
  .map(([n, what, detail, to]) => `<li><a href="#${to}"><b>${n}</b><strong>${what}</strong><span>${detail}</span></a></li>`)
  .join("")}</ul></div></section>`;

/** What each kind of reader gets, and the figure that shows it. */
const jobs: [who: string, gets: string, action: string, to: string, chapter: Chapter][] = [
  ["Shippers", "Compare a freight bill with the ceiling, the tariff component, the shipment tickets and earlier payments before you pay it.", "Audit a bill", "invoices", rates],
  ["Rate analysts", "Find the first day a refund would cost more than the cash set aside for it, and trace the interest behind the total.", "Test a reserve", "refund", rates],
  ["Oil schedulers", "Give every shipper the calculation behind a cut in space, so they can repeat it and get the same barrels.", "Share out a line", "apportion", liquids],
  ["Gas schedulers", "Make shippers’ shares add up to the meter on a 23-hour day, then correct the reading and keep the first statement.", "Split a meter reading", "allocate", gasday],
  ["Pipeline accountants", "Answer an auditor with the first entry, its reversal and the workpaper behind the replacement.", "Trace a correction", "correction", books],
  ["Teams building AI agents", "Give an agent one response format and numbered refusals it can act on, and leave the release to a person.", "Read a response", "envelope", agents],
];
const uses = `<section class="uses" aria-labelledby="uses-title"><div class="wrap"><div class="sec-head reveal"><h2 class="d2" id="uses-title">${title("What you would *use it for*.")}</h2><p class="kicker">Pipelines run on calculations that other people have to accept: shippers, auditors, FERC staff. FrankenPipelines returns each result with the working attached, so they can check it for themselves. Pick a job to try it on synthetic data.</p></div><ul class="reveal">${jobs
  .map(([who, gets, action, to, c]) => `<li style="--chapter:${c.colour}"><a href="#${to}"><strong>${who}</strong><p>${gets}</p><span>${action}${icon("down")}</span></a></li>`)
  .join("")}</ul></div></section>`;

const close = `<section class="close" aria-labelledby="close-title"><div class="topo" aria-hidden="true"></div><div class="wrap reveal"><h2 class="d2" id="close-title">${title("Start with an answer *you already know*.")}</h2><p class="lede">Take a ceiling, an invoice or a gas day you have worked out by hand and run it through. If FrankenPipelines disagrees with you, open an issue with the numbers. That is the most useful thing anyone can send right now.</p><div class="cta"><a class="btn go" href="${repo}">Get the code${icon("out")}</a><a class="btn" href="${issuesUrl}">Report a wrong number${icon("out")}</a><a class="btn" href="${planUrl}">Read the plan${icon("out")}</a></div></div></section>`;

export const page = () => hero + facts + uses + chapters.map(chapter).join("") + close;
export const missing = `<section class="missing"><div class="topo" aria-hidden="true"></div><div class="wrap">${flag("unseen", "Not observed")}<h1 class="d2">${title("There is *no page* at this address.")}</h1><p class="lede">It may have moved, or the link may have a typo in it.</p><div class="cta"><a class="btn go" href="/">Go to the overview${icon("right")}</a></div></div></section>`;

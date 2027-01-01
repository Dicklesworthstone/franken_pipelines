/** The national map's page: what stands around the map, and what a reader gets with no WebGL at all. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { copy, escape, eyebrow, flag, grouped, icon, title } from "../parts";
import type { Border, Canada, Facts, Layer } from "./data";
import { LAYERS, lines, unpack } from "./data";
import { capital, PRODUCT } from "./look";
import { average, moving } from "./oil";
import { type Kind, KINDS, ORDER, type SitesFile } from "./sites";

export const facts: Facts = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/facts.json"), "utf8"));
const canada: Canada = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/canada.json"), "utf8"));
export const plants: SitesFile = JSON.parse(new TextDecoder().decode(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/national/sites.json.gz")))));
const stores: number = unpack(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/national/months.bin.gz")))).head.stores.length;
/** What the close map holds of the pipelines in Texas and under federal waters. */
export const finer: { side: number; tiles: [number, number][]; sources: Record<"texas-pipelines" | "offshore-pipelines", { products: Record<string, { miles: number; repeated: number; ours: number }> }> } = JSON.parse(readFileSync(join(import.meta.dir, "../../data/national/finer/about.json"), "utf8"));
/** Miles of them, each pipe once. */
export const closer = grouped(Math.round(Object.values(finer.sources).flatMap((s) => Object.values(s.products)).reduce((n, p) => n + p.miles - p.repeated, 0)));
/** What OpenStreetMap's volunteers have mapped in the other states. */
export const mapped: { as_of: string; side: number; tiles: [number, number][]; products: Record<string, { miles: number; ours: number; sized: number }> } = JSON.parse(readFileSync(join(import.meta.dir, "../../data/openstreetmap/close/about.json"), "utf8"));
/** Their miles, to the nearest thousand. */
const mappedMiles = grouped(Math.round(Object.values(mapped.products).reduce((n, p) => n + p.miles, 0) / 1000) * 1000);
/** The lines that EIA never drew, by whose route they follow. */
const filed = facts.added.filter((a) => a.route.startsWith("filed with Texas")), volunteered = facts.added.filter((a) => a.route.startsWith("that OpenStreetMap"));
const other = facts.added.filter((a) => !filed.includes(a) && !volunteered.includes(a));
const miled = (some: typeof facts.added) => grouped(Math.round(some.reduce((n, a) => n + a.miles, 0)));
const net = lines(unpack(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/national/lines.bin.gz")))));
const oil = moving(net, facts);
/** Miles an hour for the average barrel. */
const walk = average(net, oil.of) * 2.236936;
const unfit = oil.left ? ` ${oil.left === 1 ? "One is" : `${oil.left} are`} left out, because the pipe drawn couldn’t carry that much.` : "";
const older = facts.companies.reduce((n, c) => n + Object.keys(c.barrels_year ?? {}).length, 0);
const total = (key: "miles" | "features" | "listed") => LAYERS.reduce((sum, l) => sum + facts.totals[l][key], 0);
export const miles = grouped(Math.round(total("miles") + facts.north.miles));
export const about = `${miles} miles of oil and gas pipeline from public maps, with the gas of the US and Canada and the country’s crude oil moving through it. Shut a gas line and watch the pressure fall, slam a valve on an oil line and watch the jump run, or stand beside it in 3D.`;
const COUNT = ["none", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty"];
const pct = (v: number) => `${(v * 100).toFixed(0)}%`;
const bcf = (v: number) => grouped(Math.round(Math.abs(v)));

/** The crude oil: what was held out beside the first answer and the one on the map, and what each of EIA's five districts did with its oil. */
const crude = facts.crude, moved = crude.beside;
const DISTRICTS = ["", "East Coast", "Midwest", "Gulf Coast", "Rocky Mountains", "West Coast"];
const POINTS: Record<string, string> = {
  Gretna: "Into the US at Gretna, Manitoba *", Sarnia: "Into Canada at Sarnia, Ontario *", Keystone: "Into the US on Keystone", "Line 9": "Along Line 9 to Montreal", Burnaby: "To Burnaby on Trans Mountain", Sumas: "To Washington on Trans Mountain",
};
const kbd = (v: number) => grouped(Math.round(v) * 1000), signed = (v: number) => (Math.round(v) === 0 ? "0" : `${v < 0 ? "−" : ""}${kbd(Math.abs(v))}`);
const compared = [...Object.entries(moved.moves).map(([k, v]) => [k.split(">").map((d) => DISTRICTS[Number(d)]).join(" to "), v] as const), ...Object.entries(moved.points).map(([k, v]) => [POINTS[k]!, v] as const)]
  .map(([name, [first, here, said]]) => `<tr><th scope="row">${escape(name)}</th><td>${kbd(said)}</td><td>${kbd(here)}</td><td>${kbd(first)}</td></tr>`).join("");
const districts = Object.entries(crude.districts).map(([d, a]) => {
  const year = (...k: (keyof typeof a)[]) => k.reduce((n, one) => n + a[one][0]!, 0);
  return `<tr><th scope="row">${DISTRICTS[Number(d)]}</th>${[year("pumped"), year("blended", "adjusted"), year("landed"), year("lines"), year("rail", "ships"), year("refined"), year("sent"), year("stored"), year("missing")].map((v) => `<td>${signed(v)}</td>`).join("")}</tr>`;
}).join("");
const crudeHead = unpack(Bun.gunzipSync(readFileSync(join(import.meta.dir, "../../data/national/crude.bin.gz")))).head, counted = COUNT[crude.counted] ?? String(crude.counted);
const million = (v: number) => (v / 1000).toFixed(1), pumped = Object.values(crude.districts).reduce((n, a) => n + a.pumped[0]!, 0);

const layers = LAYERS.map(
  (l: Layer) => `<button type="button" class="nat-layer" data-layer="${l}" aria-pressed="true" style="--c:${PRODUCT[l].colour}"><i></i><span>${PRODUCT[l].name}</span><small>${grouped(Math.round(facts.totals[l].miles + (l === "gas" ? facts.north.miles : 0)))} mi</small></button>`,
).join("");
/** How many of each kind the map has. */
export const counts = Object.fromEntries(ORDER.map((k) => [k, k === "compressors" ? facts.stations.length : k === "stores" ? stores + plants.kinds.stores!.count : plants.kinds[k]!.count])) as Record<Kind, number>;
const every = Object.values(counts).reduce((a, b) => a + b, 0);
const kinds = ORDER.map(
  (k) => `<button type="button" class="nat-layer" data-kind="${k}" aria-pressed="false" style="--c:${KINDS[k].colour}"><i class="nat-sign ${KINDS[k].shape}"></i><span>${KINDS[k].many}</span><small>${grouped(counts[k])}</small></button>`,
).join("");
const of = (k: Kind) => plants.kinds[k]!;
const colours = [["product", "Product"], ["flow", "Flow"], ["pressure", "Pressure"], ["size", "Size"], ["company", "Company"]]
  .map(([v, text]) => `<button type="button" data-colour="${v}" aria-pressed="${v === "product"}">${text}</button>`)
  .join("");

/** The largest borders by reported flow. Direction follows what was reported. */
const crossed = (b: Border) => b.reported + b.unreported;
const borders = [...facts.borders].sort((a, b) => Math.abs(crossed(b)) - Math.abs(crossed(a))).slice(0, 24);
const most = Math.max(...borders.map((b) => Math.max(Math.abs(crossed(b)), Math.abs(b.hidden))));
/** The borders whose reports leave gas out, the most first, each from the state it left. */
const missed = facts.borders.filter((b) => b.unreported).sort((a, b) => Math.abs(b.unreported) - Math.abs(a.unreported));
const between = (b: Border) => (b.unreported > 0 ? [b.from, b.to] : [b.to, b.from]).map((s) => facts.states[s]!).join(" to ");
const table = borders
  .map((b) => {
    const [from, to] = crossed(b) >= 0 ? [b.from, b.to] : [b.to, b.from];
    const solved = b.hidden * Math.sign(crossed(b) || 1);
    const bar = (v: number, kind: string) => `<span class="${kind}" style="--w:${((Math.max(0, v) / most) * 100).toFixed(1)}%">${solved < 0 && kind === "solved" ? `${bcf(v)} the other way` : bcf(v)}</span>`;
    return `<tr><th scope="row">${escape(facts.states[from]!)} <i aria-hidden="true">→</i><span class="sr"> to </span> ${escape(facts.states[to]!)}${b.unreported ? " *" : ""}</th><td>${bar(Math.abs(crossed(b)), "reported")}</td><td>${bar(solved, "solved")}</td></tr>`;
  })
  .join("");

/** Canada's turn: what the regulator measured beside what the map has, the largest first, and each province's account. */
const north = facts.north, passed = north.points.filter((p) => p.solved !== undefined).sort((a, b) => b.measured - a.measured), none = north.points.filter((p) => p.solved === undefined);
const largest = Math.max(...passed.flatMap((p) => [p.measured, p.solved!]));
const beside = (v: number, kind: string, most: number) => `<td><span class="${kind}" style="--w:${((Math.abs(v) / most) * 100).toFixed(1)}%">${Math.abs(v).toFixed(1)}</span></td>`;
const points = passed.map((p) => `<tr><th scope="row">${escape(p.name)}</th>${beside(p.measured, "reported", largest)}${beside(p.solved!, "solved", largest)}</tr>`).join("");
const provinces = Object.entries(north.sent).sort(([, a], [, b]) => Math.abs(b[1]) - Math.abs(a[1]));
const sends = Math.max(...provinces.flatMap(([, v]) => v.map(Math.abs)));
const balance = provinces.map(([p, [here, said]]) => `<tr><th scope="row">${escape(facts.states[p]!)} ${said > 0 ? "sends out" : "takes in"}</th>${beside(said, "reported", sends)}${beside(here, "solved", sends)}</tr>`).join("");
/** The month in which a province's account is furthest from the one that Statistics Canada gives. */
const furthest = provinces.flatMap(([p, _]) => north.months[p]!.map(([here, said], m) => ({ p, m, by: Math.abs(here - said) }))).reduce((a, b) => (b.by > a.by ? b : a));
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const imported = north.crossings.reduce((n, c) => n + Math.max(0, c.into_us), 0) * 365 / 28.316846592 / Object.values(facts.accounts).reduce((n, a) => n + (a.consumption ?? 0), 0);
const km = (v: number) => `${grouped(v)} km`;
const systems = north.systems
  .map((s) => `<tr><th scope="row">${escape(s.name)}</th><td>${km(s.km)}</td><td>${km(s.pipes)}</td><td>${s.reported ? km(s.reported) : "not given"}</td><td>${s.unmapped ? km(s.unmapped) : "none"}</td></tr>`)
  .join("");

const SOURCES: [name: string, what: string, url: string][] = [
  ["EIA pipeline maps", "The routes and owners of every line drawn", "https://www.eia.gov/maps/layer_info-m.php"],
  ["Railroad Commission of Texas pipeline data", "Every pipeline the state lists in service, with its operator, its size and the route on file, December 2026. Those still to open are dashed, by the state’s construction reports and their owners’ dates", "https://www.rrc.texas.gov/resource-center/research/data-sets-available-for-download/"],
  ["BOEM and BSEE pipeline data", "Every oil and gas line in use under federal waters, December 2026", "https://www.data.boem.gov/Main/Mapping.aspx"],
  ["EIA natural gas data", `Production, use, storage and border trade by month, and state-to-state flow, ${facts.year}`, "https://www.eia.gov/naturalgas/data.php"],
  ["EIA petroleum data", `Crude oil pumped, landed, refined, shipped and stored by month, and who in the US bought each cargo from abroad, ${crude.year}. Also what pipelines took between regions, which only checks the map`, "https://www.eia.gov/petroleum/data.php"],
  ["Where the oil is pumped", `County by county, ${crude.year}: ${[["Texas’s districts", "www.rrc.texas.gov/oil-and-gas/research-and-statistics/production-data/monthly-crude-oil-production-by-district-and-field/"], ["Texas’s counties", "www.rrc.texas.gov/oil-and-gas/research-and-statistics/production-data/texas-monthly-oil-gas-production-by-county-ranking/"], ["North Dakota", "www.dmr.nd.gov/oilgas/stats/countymot.pdf"], ["the federal leases elsewhere in the West", "revenuedata.doi.gov/downloads/production/"]].map(([name, at]) => `<a class="txt" href="https://${at}">${name}</a>`).join(", ")}`, "https://www.rrc.texas.gov/oil-and-gas/research-and-statistics/"],
  ["FERC Form 6", "The sizes and the order of places on each company’s crude oil lines, as it files them", "https://www.ferc.gov/general-information-0/electric-industry-forms/form-6-6-q-overview-orders"],
  ["Papers on crude oil lines", `The most that a line can carry: ${[["Enterprise", "fortune.com/company-assets/1671/quartr/annual-report-10-k-70255-2026-02-27-03-42-23.pdf"], ["Phillips 66", "fortune.com/company-assets/1514/quartr/annual-report-10-k-89c70-2026-02-20-05-15-47.pdf"], ["Energy Transfer", "www.sec.gov/Archives/edgar/data/1276187/000127618723000014/et-20221231.htm"], ["S&amp;P Global on Enbridge", "www.spglobal.com/platts/en/market-insights/latest-news/oil/110521-enbridge-next-focused-on-adding-crude-capacity-connections-to-texas-gulf-coast"], ["the Canada Energy Regulator", "www.cer-rec.gc.ca/en/data-analysis/facilities-we-regulate/pipeline-profiles/"], ["Global Energy Monitor", "www.gem.wiki/Category:Oil_pipelines"], ["Hart Energy", "hartenergy.com/news/mplx-restart-ozark-crude-pipeline-after-outage-180292"], ["Oil &amp; Gas Journal", "www.ogj.com/pipelines-transportation/pipelines/article/14185571/winktowebster-permian-crude-pipeline-begins-service"]].map(([name, at]) => `<a class="txt" href="https://${at}">${name}</a>`).join(", ")}`, "https://www.cer-rec.gc.ca/en/data-analysis/facilities-we-regulate/pipeline-profiles/"],
  ["EIA Form 176", `What each company sent over each state line by pipeline, ${facts.year}, as tables by Catalyst Cooperative’s PUDL, under CC BY 4.0`, "https://docs.catalyst.coop/pudl/en/stable/data_sources/eia176.html"],
  ["EIA gas reserves", `How the gas of Texas, New Mexico, Louisiana and California is split between producing districts, ${facts.districts.TX!.year}`, "https://www.eia.gov/naturalgas/crudeoilreserves/"],
  ["Railroad Commission of Texas", "The counties in each of the state’s oil and gas districts", "https://rrc.texas.gov/about-us/locations/oil-gas-counties-districts"],
  ["EIA Form 923", `Gas burned by each power plant, ${facts.year}`, "https://www.eia.gov/electricity/data/eia923/"],
  ["PHMSA annual reports", `Each operator’s miles of pipe by size and its barrel-miles, ${facts.year}, or an earlier year where a line was sold or the latest report can’t be right`, "https://www.phmsa.dot.gov/data-and-statistics/pipeline/gas-distribution-gas-gathering-gas-transmission-hazardous-liquids"],
  ["PHMSA underground storage reports", `Where each gas store lies, how deep, what it holds, and what it gave back and took in, ${facts.year}`, "https://www.phmsa.dot.gov/data-and-statistics/pipeline/gas-distribution-gas-gathering-gas-transmission-hazardous-liquids"],
  ["PHMSA incident reports", "The most pressure a line may hold, which each company gives when it reports an incident on it, 2002 to 2026. The figure is on the map and the incident isn’t", "https://www.phmsa.dot.gov/data-and-statistics/pipeline/distribution-transmission-gathering-lng-and-liquid-accident-and-incident-data"],
  ["Federal Register and FERC", "The same for the lines that a federal order or notice gives it for", "https://www.federalregister.gov/"],
  ["HIFLD compressor stations", "Where stations stand, with units and horsepower", "https://catalog-old.data.gov/dataset/natural-gas-compressor-stations"],
  ["EPA Greenhouse Gas Reporting Program", "The transmission compressor stations that reported for 2023, with each one’s rated power", "https://www.epa.gov/ghgreporting/data-sets"],
  ["HIFLD petroleum terminals", `Tank farms, what each holds and how it moves, last checked in ${of("tanks").year}`, "https://services5.arcgis.com/HDRa0B57OVrv2E1q/arcgis/rest/services/Petroleum_Terminals/FeatureServer/0"],
  ["HIFLD pumping stations", `The pump stations on oil and fuel lines, last checked in ${of("pumps").year}`, "https://services8.arcgis.com/llOiK2G4U90VVgb7/arcgis/rest/services/HIFLD_POL_Pumping_Stations/FeatureServer/0"],
  ["HIFLD LNG terminals", `Where the big LNG terminals stand, last checked in ${of("lng").also![0]!.year}`, "https://services8.arcgis.com/F4PZauczk4B8PwoA/arcgis/rest/services/LNG_Import_Export_Terminals_/FeatureServer/0"],
  ["EIA refineries", `Every refinery and the crude it can take in, January ${of("refineries").year}`, "https://www.eia.gov/petroleum/refinerycapacity/"],
  ["North American Cooperation on Energy Information", `The refineries, gas plants, LNG terminals and gas-fired power plants of Canada and Mexico, and Canada’s gas stores, ${of("processing").also![0]!.year}. Contains information licensed under the Open Government Licence – Canada`, "https://open.canada.ca/data/en/dataset/aae6619f-f9f3-435d-bc32-42decd58b674"],
  ["LNG terminals in the news", `How many great tanks three terminals have: ${[["Saint John", "www.saintjohnlng.com/post/canaport-lng-announces-completion-of-third-tank"], ["Kitimat", "www.lngcanada.ca/news/coverage/lng-canada-raises-roof-on-storage-tank/"], ["Manzanillo", "www.ogj.com/pipelines-transportation/article/17267244/cfe-awards-lng-terminal-to-japanese-korean-group"]].map(([name, at]) => `<a class="txt" href="https://${at}">${name}</a>`).join(", ")}`, "https://www.lngcanada.ca/"],
  ["Wikipedia", `Three large plants opened since that list was made: ${[["LNG Canada", "en.wikipedia.org/wiki/LNG_Canada"], ["the Sturgeon refinery", "en.wikipedia.org/wiki/Sturgeon_Refinery"], ["the Olmeca refinery", "es.wikipedia.org/wiki/Refiner%C3%ADa_Olmeca"]].map(([name, at]) => `<a class="txt" href="https://${at}">${name}</a>`).join(", ")}`, "https://www.wikipedia.org/"],
  ["EIA Form 757", `Gas processing plants, what each can handle and what it took in, ${of("processing").year}`, "https://www.eia.gov/naturalgas/ngqs/"],
  ["EIA energy atlas", `Ethylene crackers, ${of("crackers").year}, and crude oil rail terminals, ${of("rail").year}`, "https://atlas.eia.gov/"],
  ["PHMSA LNG reports", `What each LNG plant can chill, warm and hold, ${of("lng").year}`, "https://www.phmsa.dot.gov/data-and-statistics/pipeline/gas-distribution-gas-gathering-gas-transmission-hazardous-liquids"],
  ["US Department of Energy", "The Strategic Petroleum Reserve’s four sites and their caverns", "https://www.energy.gov/hgeo/opr/strategic-petroleum-reserve"],
  ["Terrain Tiles on AWS", "Ground height. USGS 3DEP, SRTM and others, by Mapzen", "https://registry.opendata.aws/terrain-tiles/"],
  ["USGS National Map", "The ground in photographs: from aeroplanes close in, and from space, by NASA and Landsat, further out", "https://basemap.nationalmap.gov/"],
  ["USGS and USDA aerial photographs", "The ground close to you in the 3D view, half a metre to a pixel", "https://imagery.nationalmap.gov/arcgis/rest/services/USGSNAIPPlus/ImageServer"],
  ["ESA WorldCover", "The ground in the 3D view in Canada and Mexico, from the Sentinel-2 satellites, ten metres to a pixel. © ESA WorldCover project 2021, with modified Copernicus Sentinel data (2021) processed by the ESA WorldCover consortium. CC BY 4.0", "https://esa-worldcover.org/en/data-access"],
  ["National Hydrography Dataset", "Lakes, rivers and shores in the 3D view, by the USGS", "https://www.usgs.gov/national-hydrography/national-hydrography-dataset"],
  ["OpenStreetMap", "The routes close up in every state but Texas, four gas lines in Louisiana that EIA never drew, lines in Canada and Mexico, and where each storage tank stands and how wide it is, as far as volunteers have drawn them. Open Database License", "https://www.openstreetmap.org/copyright"],
  ["Natural Resources Canada", "The routes of Canada’s gas lines, from the CanVec topographic maps. Contains information licensed under the Open Government Licence – Canada", "https://open.canada.ca/data/en/dataset/92dbea79-f644-4a62-b25e-8eb993ca0264"],
  ["Statistics Canada", `The gas each province made, used, stored and sent on, by month, ${canada.year}, in table 25-10-0086, and its crude oil in table 25-10-0063. Reproduced and distributed on an “as is” basis with the permission of Statistics Canada`, "https://www150.statcan.gc.ca/t1/tbl1/en/tv.action?pid=2510008601"],
  ["Environment and Climate Change Canada", "Where Canada’s compressor stations, gas plants and large gas users stand, and what each gives off. Contains information licensed under the Open Government Licence – Canada", "https://open.canada.ca/data/en/dataset/40e01423-7728-429c-ac9d-2954385ccdfb"],
  ["Papers on Canada’s lines", `The size of pipe and the most it may hold: ${[["the Canadian Mainline", "ncsp.tamu.edu/reports/TSB/p95h0036.htm"], ["the line to Kingsgate", "bst.gc.ca/eng/rapports-reports/pipeline/2018/p18h0088/p18h0088.html"], ["Dawn to Parkway", "www.rds.oeb.ca/CMWebDrawer/Record/657226/File/document"], ["Foothills", "www.ogj.com/refining-processing/gas-processing/new-plants/article/17237694/alberta-expansion1-angts-prebuild-expansion-solves-pressure-constraints"], ["Alliance", "www.pembina.com/operations/pipelines/alliance-pipeline"]].map(([name, at]) => `<a class="txt" href="https://${at}">${name}</a>`).join(", ")}`, "https://www.bst-tsb.gc.ca/eng/rapports-reports/pipeline/index.html"],
  ["GeoNames", "Canada’s towns and how many live in each, which shares out the gas that homes use. CC BY 4.0", "https://www.geonames.org/"],
  ["Canada Energy Regulator", `Flow past ${canada.points.length} points on Canada’s pipelines, ${canada.year}. Contains information licensed under the Open Government Licence – Canada`, canada.source],
  ["Roanoke County, Virginia", "The route of the Mountain Valley Pipeline, from FERC, the company and the state’s Department of Environmental Quality", "https://arcgis.roanokecountyva.gov/arcgisweb/rest/services/MVP/MVP_March_2021/MapServer"],
  ["US Census Bureau", "State outlines, and the middle of each town and ZIP code", "https://www.census.gov/geographies/mapping-files/time-series/geo/cartographic-boundary.html"],
];

export const page = () => `<section class="nat" data-national aria-label="National pipeline map">
<canvas class="nat-map" tabindex="0" role="application" aria-label="Map of the country’s pipelines. Arrow keys move it, plus and minus zoom, Enter picks the plant or line at the centre."></canvas>
<span class="nat-cross" aria-hidden="true"></span>
<div class="nat-tip" data-slot="tip" hidden></div>
<div class="nat-top">
  <div class="nat-card nat-head">
    <h1>${title("The country’s pipelines, *running*.")}</h1>
    <p>${miles} miles from public maps, their gas solved on your device. <button type="button" class="txt" data-do="texas" title="Every working pipeline the state has on file">Go close in Texas</button></p>
    <label class="nat-find">${icon("search")}<span class="sr">Find a company, plant or state</span><input type="search" placeholder="Find a company, plant or state" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="false" aria-controls="nat-found" aria-autocomplete="list"></label>
    <ul id="nat-found" role="listbox" aria-label="Matches" hidden></ul>
  </div>
  <div class="nat-card nat-layers" role="group" aria-label="What to show">${layers}</div>
  <details class="nat-card nat-plants"><summary><i class="nat-fold"></i><span>Plants and stations</span><small>${grouped(every)}</small></summary><div role="group" aria-label="Plants and stations to show">${kinds}</div></details>
  <div class="nat-card nat-colour"><div class="seg mini" role="group" aria-label="Colour lines by">${colours}</div></div>
</div>
<aside class="nat-card nat-side" aria-live="polite" data-slot="side" hidden></aside>
<div class="nat-low"><div class="nat-card nat-clock" data-slot="clock" hidden>
  <button type="button" class="btn sm" data-do="play" aria-label="Pause">${icon("pause")}</button>
  <dl><div><dt>Since it began</dt><dd data-slot="hours"></dd></div><div><dt>Gas delivered</dt><dd data-slot="served"></dd></div><div><dt>Gas in the pipes</dt><dd data-slot="pack"></dd></div></dl>
  <button type="button" class="btn sm" data-do="reset">Put it back</button>
</div>
<div class="nat-foot"><div class="nat-card nat-legend"><div data-slot="legend"></div><ul class="nat-spots" data-slot="spots" aria-label="Squares on the map"></ul></div><div class="nat-card nat-need"><label for="nat-need">Demand <output data-slot="need">average</output></label><input id="nat-need" type="range" min="60" max="160" step="5" value="100"></div><div class="nat-card nat-year" hidden data-slot="year"><div><b data-slot="when"></b><button type="button" class="btn sm" data-do="tour">Play the year</button></div><div class="nat-months" role="group" aria-label="Months of ${facts.year}" data-slot="months"></div><p data-slot="weather"></p></div><div class="nat-zoom"><button type="button" data-do="in" aria-label="Zoom in">+</button><button type="button" data-do="out" aria-label="Zoom out">−</button><button type="button" data-do="all">US</button><button type="button" data-do="continent" aria-label="Show North America">All</button></div><div class="nat-scale" data-slot="scale" aria-hidden="true"></div></div></div>
<p class="nat-credit">Lines abroad, close up and some in Louisiana, and tanks © <a href="https://www.openstreetmap.org/copyright">OpenStreetMap contributors</a></p>
<p class="nat-word" data-slot="word" role="status">Loading ${miles} miles of pipeline…</p>
<noscript><p class="nat-word">The map needs JavaScript. The state-to-state flows are below.</p></noscript>
</section>
<section class="wrap nat-more" id="flows">
${eyebrow("Held to the record")}
<h2>${title("Every number here was hidden. *The solver had to find it.*")}</h2>
<p class="kicker">The solver gets each state’s production and use, every power plant’s burn, what crosses the country’s edge, and what crossed the state borders by EIA’s totals and by each pipeline company’s own report. To test it, we hide a fifth of those reports, have it work them out from everything else, and go round until every border has had its turn. Here is what it said of the ${borders.length} busiest, next to what EIA reported.</p>
<div class="nat-score"><div><b>${pct(facts.checks.error)}</b><span>average miss on a hidden border, weighted by volume, over ${facts.borders.length} state borders</span></div><div><b>${pct(facts.checks.physics_error)}</b><span>with every border hidden at once, from the pipes and the accounts alone</span></div><div><b>${pct(facts.checks.simple_rule_error)}</b><span>for the usual shortcut, sharing gas out by pipeline capacity</span></div><div><b>${pct(facts.checks.least_error)}</b><span>the least any flow could miss by, because EIA’s state accounts and border flows don’t agree with each other</span></div></div>
<div class="nat-table"><table><caption class="sr">Gas carried between states in ${facts.year}, billion cubic feet</caption><thead><tr><th scope="col">Billion ft³ in ${facts.year}</th><th scope="col">${flag("reported", "Reported")}</th><th scope="col">${flag("modelled", "Simulated")}</th></tr></thead><tbody>${table}</tbody></table></div>
<p class="nat-open">* EIA’s border report leaves gas out here, and its own accounts of the two states show how much: ${missed.map((b) => `${bcf(b.unreported)} billion cubic feet from ${between(b)}`).join(", and ")}. That is counted in. With ${missed.length === 1 ? "this border" : `these ${["no", "one", "two", "three", "four"][missed.length] ?? missed.length} borders`} left out altogether the average miss is ${pct(facts.checks.sound_error)}, and against EIA’s report as it stands it is ${pct(facts.checks.raw_error)}. Which company’s line took the gas is harder to work out than how much crossed: with a border hidden, the miss on each company’s own share of it averages ${pct(facts.checks.filed.error)}.</p>
</section>
<section class="wrap nat-more" id="canada">
${eyebrow("North of the border")}
<h2>${title("Canada’s gas moves too. *The regulator’s meters check it.*")}</h2>
<p class="kicker">As much gas comes down from Canada as ${pct(imported)} of what the US burns. So ${grouped(Math.round(north.miles / 100) * 100)} miles of Canada’s gas lines are in the solver with the US ones, joined at ${north.crossings.length} border crossings. Shut the great line across Alberta, and half a day later the pressure is falling in Montana. The Canada Energy Regulator publishes what passes ${north.points.length} points on them, and none of those figures goes into the map. Here is what it has at the ${passed.length} its lines reach.</p>
<div class="nat-score"><div><b>${pct(north.error)}</b><span>average miss over those ${passed.length} points, weighted by volume</span></div><div><b>${pct(north.line_error)}</b><span>at the points on a single line</span></div><div><b>${pct(north.area_error)}</b><span>for whole areas, such as the Oil sands or Edmonton</span></div><div><b>${north.stations}</b><span>compressor stations, standing where Canada’s own register has them</span></div></div>
<div class="nat-table"><table><caption class="sr">Gas past the regulator’s points in ${canada.year}, million cubic metres a day</caption><thead><tr><th scope="col">Million m³ a day in ${canada.year}</th><th scope="col">${flag("reported", "Measured")}</th><th scope="col">${flag("modelled", "Simulated")}</th></tr></thead><tbody>${points}</tbody></table></div>
<p class="nat-open">This is a check, and not a blind test like the one above: where the first comparison showed a line missing a link, or a rule that made no sense, we mended it and compared again. No line of ours passes ${new Intl.ListFormat("en").format(none.map((p) => p.name.replace(", New Brunswick", "")))}.</p>
<div class="nat-table"><table><caption class="sr">What each province sends out or takes in, million cubic metres a day</caption><thead><tr><th scope="col">Million m³ a day in ${canada.year}</th><th scope="col">${flag("reported", "Reported")}</th><th scope="col">${flag("modelled", "Simulated")}</th></tr></thead><tbody>${balance}</tbody></table></div>
<p class="nat-open">The reported figures are Statistics Canada’s. Month by month the two are furthest apart in ${facts.states[furthest.p]!} in ${MONTHS[furthest.m]!}, by ${furthest.by.toFixed(1)} million m³ a day.</p>
<div class="nat-table"><table class="plain"><caption class="sr">How much of each Canadian system is on the map</caption><thead><tr><th scope="col">System</th><th scope="col">Route here</th><th scope="col">Pipe here</th><th scope="col">The regulator’s length</th><th scope="col">Drawn straight</th></tr></thead><tbody>${systems}</tbody></table></div>
<p class="nat-open">The routes are Natural Resources Canada’s topographic maps, which are older than some of the pipe. Where they lack a stretch of a system’s way, it is drawn straight from one station to the next. Lines too new for them are missing: Maritimes & Northeast, the Brunswick Pipeline, Coastal GasLink and the latest parts of NGTL. ${grouped(Math.round(north.sized / 10) * 10)} miles have their real size, from papers filed on them. The rest are as wide as their gas needs.</p>
</section>
<section class="wrap nat-more" id="oil">
${eyebrow("From the well to the refinery")}
<h2>${title("Every barrel has somewhere to be. *The map finds its way there.*")}</h2>
<p class="kicker">In ${crude.year} the US pumped ${million(pumped)} million barrels of crude oil a day and refined ${million(crude.refined)} million. EIA counts, month by month, what each state pumped, what landed from abroad, and what each part of the country refined, shipped and stored. The map sends all of it on its way over ${grouped(Math.round(crude.moving / 100) * 100)} miles of line, each barrel by the cheapest way there is. A line costs more as it fills, and none takes more than it can carry. So every crude line has its own flow and its own speed, in every month. What the lines really carried is never given to the map, so here is the map beside the record.</p>
<div class="nat-score"><div><b>${pct(moved.moves_error[1])}</b><span>average miss on the oil that EIA counts through pipelines from one part of the country to another, weighted by volume</span></div><div><b>${pct(moved.points_error[1])}</b><span>at ${COUNT[Object.keys(moved.points).length]} places where the Canada Energy Regulator measures the flow</span></div><div><b>${pct(moved.companies_error[1])}</b><span>on the barrel-miles of ${moved.companies} companies, as each reported its own</span></div><div><b>${((crude.other / crude.refined) * 100).toFixed(1)}%</b><span>of the oil found no way through, and is left out</span></div></div>
<div class="nat-table"><table class="plain"><caption class="sr">Crude oil moved by pipeline in ${crude.year}, barrels a day</caption><thead><tr><th scope="col">Barrels a day in ${crude.year}</th><th scope="col">${flag("reported", "Reported")}</th><th scope="col">${flag("modelled", "Simulated")}</th><th scope="col">The first answer</th></tr></thead><tbody>${compared}</tbody></table></div>
<p class="nat-open">* These two have some gas liquids in them, and the map has only crude. The last column is what the map said before we had set it beside any of these figures. It missed what EIA counts between regions by ${pct(moved.moves_error[0])}, the regulator’s points by ${pct(moved.points_error[0])} and the companies’ barrel-miles by ${pct(moved.companies_error[0])}. Then we looked for what was wrong. Oil could slip from one tank farm to the next through a county’s own small lines for nothing, so now those run only from the wells. Canada’s heavy oil goes on to the Gulf, where the refineries that can use it are. The lines that gather North Dakota’s oil carry none of Canada’s. What lands in the Rockies is held to EIA’s count, oil that ships bring isn’t counted twice, and a few lines are joined up as their companies file them. So the comparison is a check now, and no longer a blind test.</p>
<div class="nat-table"><table class="plain"><caption class="sr">Where each region’s crude oil came from and went in ${crude.year}, barrels a day</caption><thead><tr><th scope="col">Barrels a day</th><th scope="col">Pumped</th><th scope="col">Blended in, or unexplained</th><th scope="col">From abroad</th><th scope="col">By line from other regions</th><th scope="col">By rail and ship</th><th scope="col">Refined</th><th scope="col">Sent abroad</th><th scope="col">Put in tanks</th><th scope="col">Not placed</th></tr></thead><tbody>${districts}</tbody></table></div>
<p class="nat-open">Nearly all of it is EIA’s. What came by line is the map’s, and so is what it couldn’t place. The ships from the Gulf to the East Coast carry what EIA’s account of the East Coast leaves over. Below nothing, more went out than came in. ${capital(COUNT[crude.still.length]!)} lines carried no crude, or next to none: ${new Intl.ListFormat("en").format(crude.still.map((s) => `${s.name}, ${grouped(Math.round(s.miles))} miles (${s.why})`))}. Another ${grouped(Math.round(crude.unused / 10) * 10)} miles are empty here because the cheapest ways pass them by.</p>
</section>
<section class="wrap nat-more" id="how">
${eyebrow("How it works")}
<h2>${title("Real routes, real accounts, *real physics*.")}</h2>
<div class="nat-how">
<div><h3>The network</h3><p>${copy(`EIA draws ${grouped(total("features") + facts.checks.without_a_line + facts.checks.converted)} separate lines, and all but ${facts.checks.without_a_line} come with a route to draw. The map leaves off ${facts.checks.converted} that show two lines as the gas lines they were. Pony Express has carried crude oil since 2014, and it’s drawn as that. Trailblazer has carried carbon dioxide since 2025. EIA has never drawn ${COUNT[facts.added.length] ?? facts.added.length} big lines, ${new Intl.ListFormat("en").format(facts.added.filter((a) => a.layer === "gas").map((a) => a.name))} among them. So about ${grouped(Math.round(filed.reduce((n, a) => n + a.miles, 0) / 100) * 100)} miles follow the routes filed with Texas, ${other.map((a) => `${a.name}’s ${miled([a])} the one ${a.route}`).join(", ")}, and ${miled(volunteered)} in Louisiana the ones that OpenStreetMap’s volunteers mapped. Golden Pass takes its last 11 miles from them too, past the Texas line, and of TransCameron’s 23 miles they have 13. The build joins the ends that meet, then lets gas pass where lines cross or one company’s drawing breaks off, which ties ${(facts.checks.in_one_piece * 100).toFixed(1)}% of gas mileage into one system. Those ${grouped(Object.values(facts.checks.supposed).reduce((a, b) => a + b, 0))} links are the model’s own.`)}</p></div>
<div><h3>The pipes</h3><p>${copy(`Texas and the bureau that watches the sea floor, BSEE, list the size of every pipe they oversee. Companies that carry crude oil between states file the size of theirs with FERC, which covers ${grouped(Math.round(crude.filed / 100) * 100)} miles. So ${grouped(Math.round(total("listed") / 100) * 100)} miles of trunk line have their real size here, marked **Listed**. Those of Golden Pass, Gulf Run, Mountain Valley and TransCameron come from their papers at FERC, and that of Louisiana Energy Access from OpenStreetMap. Everywhere else, every operator reports its miles of pipe of each diameter, state by state. In each state its largest pipe goes to its trunk lines, the ones that move the most gas or that EIA lists with the most capacity over a state border, and its smaller pipe to the rest. A line grows only if it couldn’t move its listed capacity at its own pressure even with a station every 40 miles, or if it’s too small for its busiest month. Then it takes the next size its owner has there. The line to a gas store can look idle over a year and run full in January. Then the companies’ reports go in, and ${grouped(Math.round(facts.totals.gas.widened / 100) * 100)} miles grow again, until a station every 40 miles is enough for the gas that was sent through them. A line sold since the map was drawn takes its sizes from the last report of the owner it names. Those sizes are marked **Estimated**, and say whether they come from the company’s own pipe or, for a company that reports none, from the sizes common all over the country.`)}</p></div>
<div><h3>The physics</h3><p>${copy(`Gas pressure falls with friction and height, stations raise it again, and the pipes store gas as pressure. The solver is Rust, with [FrankenSim](https://frankensim.org)’s sparse factorization inside, and it runs in your browser. Stop a station and the next ones work harder, up to the horsepower each is listed with. Every line has a most that it may hold. For ${grouped(Math.round(facts.totals.gas.limited / 100) * 100)} miles that comes from what its company told the government at points along it, or from a federal order or notice, up to the ${grouped(Math.max(...facts.limits.map((l) => l.psi)))} psi of Gulfstream’s line under the Gulf. For the rest the map supposes 1,000, a typical figure for long lines. Stations lift the gas back to that, or as near as their horsepower can, and where a strong line feeds a weaker one a regulator lets it down. The model adds a station of its own wherever a line would fall under half of what it may hold, or arrive too low to join a bigger one. Where a real station ahead can do the rest, the added one lifts the gas just far enough to reach it.`)}</p></div>
<div><h3>The seasons</h3><p>${copy("Pick a month and the whole country changes. January burns far more gas than May, and much of the difference comes back out of the ground, from old gas fields, water-bearing rock and salt caverns filled over the summer. Each month’s production, use, storage and border trade are EIA’s own figures, state by state, and your browser balances the network again for every one. A store’s part in its state’s month is the part it played in the year.")}</p></div>
<div><h3>The reports</h3><p>${copy(`Gas goes where contracts send it, and not only where it flows most easily. Every company tells EIA how much it sent over each state line, and to whom. So each line over a state border gets a push toward what its own company sent there, weighed against friction, and the solver balances the whole country again with those pushes in. Fitted to every report at once, the map’s flows miss the companies’ reports by ${pct(facts.checks.filed.fitted_error)} and the state totals by ${pct(facts.checks.fitted_error)}. Pick a line near a state border to see its company’s report beside the map’s flow.`)}</p></div>
<div><h3>The oil</h3><p>${copy(`Oil and fuel travel at a slow walk. For crude, the map has what every line carries, worked out from where the oil was pumped and refined. ${capital(counted)} of the lines have a limit that their owner or a regulator has published. The others are held to ${(crudeHead.supposed * 2.236936).toFixed(0)} mph, the speed at which a line of that kind is usually full. ${capital(COUNT[crude.undrawn.length] ?? String(crude.undrawn.length))} lines that companies file, and that EIA’s map leaves out, carry their share of the oil though they aren’t drawn. For fuels and gas liquids nobody publishes enough to do the same. There a line moves at its company’s average speed, from the barrel-miles it reported and what its pipes hold. Over all of them, crude too, that average is ${walk.toFixed(1)} mph, so 100 miles takes a barrel ${Math.round(100 / walk)} hours. On the Trans-Alaska line it lands within 1% of the operator’s own figures. Of the ${oil.reports} volumes, ${older} come from an earlier report. Those lines have been sold since, or the latest report gives a speed no working pipe could have, or under a third of the usual volume.${unfit} What friction takes on the way is the solver’s work.`)}</p></div>
<div><h3>The plants</h3><p>${copy(`Pipelines run between things, and the map has ${grouped(every)} of them: plants that clean raw gas, compressors and pumps along the way, tank farms, refineries, power plants, and terminals that chill gas into a liquid for ships. The biggest show from far off, and the rest come up as you move in. Press a button to bring up a whole kind at once. Then pick a plant and see it from the air, or stand among its tanks in 3D: tens of thousands of them are where they really are, and as wide as they really are.`)}</p></div>
<div><h3>A slammed valve</h3><p>${copy("Pick an oil line and slam a valve shut on it. The oil stops, its pressure jumps, and the jump runs off along the pipe at the speed of sound, more than 1,600 miles an hour. It splits where lines join, turns back at the tanks where they end, and fades as it spends itself on the oil still moving ahead. At the valve the pressure keeps climbing for minutes, because the oil still on its way packs the line. Past the valve the pressure drops just as far, because the oil there runs on. The solver follows it all in steps of a tenth of a second. It has only the pipe in its way: no pumps, and none of the relief valves that catch such a jump on a real line. Its oil also never breaks. In a real line with less pressure to lose than the drop, the oil would boil and pull apart there.")}</p></div>
<div><h3>The routes</h3><p>${copy(`EIA’s routes are drawn for maps, so a line can sit some way from the pipe itself. Come close in Texas or the Gulf and the map changes to the routes that operators file with the state and with the federal offshore bureaus. That is ${closer} miles, from the trunk lines down to the small pipes that gather oil and gas from the wells, each with its operator and its real size. In the other states OpenStreetMap’s volunteers have mapped ${mappedMiles} miles, from the air and from the markers that stand over every pipeline, and close up those take over there. Where EIA has the same pipe, the gas you see running along it is the solver’s. To dig, call [811](https://call811.com) first.`)}</p></div>
</div>
<h3>Sources</h3>
<ul class="nat-sources">${SOURCES.map(([name, what, url]) => `<li><a class="txt" href="${url}">${name}</a><span>${what}</span></li>`).join("")}</ul>
<p class="nat-open">The Canada and Mexico layer is free to download and reuse under the same license: <a class="txt" href="/data/openstreetmap/canada-mexico.geojson.gz" download>GeoJSON, gzipped</a>. So are the routes in the other states, in ${mapped.tiles.length} squares that <a class="txt" href="/data/openstreetmap/close/about.json">this index</a> lists.</p>
</section>`;

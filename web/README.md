# franken-pipelines.com

The project's website: a static page built with bun, with the repository's own Rust crates compiled to WebAssembly and run on public FERC records in the reader's browser.

```bash
bun install
bun run dev      # build and serve at http://localhost:8790
bun run test     # types, the engine and the hero's gas line
bun run build    # build out/ and check links, ids, link previews and the wording rules
bun run deploy   # build, then wrangler deploy to franken-pipelines.com and www
```

| Path | What it holds |
|---|---|
| `src/content.ts` | All the copy, chapter by chapter |
| `src/parts.ts`, `src/layout.ts` | The chapter, section and figure frames, and the page around them |
| `src/panels.ts` | Graphics drawn at build time for the chapter openers and still figures |
| `src/figures/` | The interactive figures. `proof.ts` holds the three that run on real filings, `terminal.ts` the command line and `seal.ts` the sealed forecast |
| `src/client/` | The opening scene, the model company, search, share buttons, the dot charts (`swarm.ts`) and the bridge to the engine |
| `src/data.ts` | Reads refusals, questions and crates from the repository, and the last commit, at build time |
| `src/wording.ts` | Tidies registry text for display |
| `src/styles/` | `1-base.css` for the page, `2-figures.css` for the figures, `3-places.css` for the model company, `4-stages.css` for the large demos, `5-national.css` for the national map |
| `engine/` | The Rust bridge, built as two modules: `engine.wasm` for the calculations and `terminal.wasm` for the `fpline` catalog and parser |
| `filings/` | The public records the demos run on |
| `src/places.ts` | Photographs the model company into `media/places/`, with the position of each label in `marks.json` |
| `src/share.ts` | Renders the link previews and the hero's still image |
| `worker.js`, `wrangler.jsonc` | Redirects, headers and the Cloudflare routes |

Run `bun run wasm` after changing `engine/` or one of the crates it uses, then commit both files in `engine/dist/`. A site build does not need Rust.

## Where the numbers come from

| File | Source |
|---|---|
| `filings/oil-index.json` | The two workbooks behind FERC's 2026 oil pipeline index: eLibrary accessions 20251120-3018 (proposal) and 20260424-4000 (final rule) |
| `filings/page-700.xml` | KPL Northern States' Form 6 page 700 for 2025, from the raw FERC archive that Catalyst Cooperative's PUDL project publishes on Zenodo (record 21965243) |
| `filings/gas-accounts.json` | Form 2 page 520, lines 16, 30, 32 and 34, for 2024 and 2025, from the same project (doi 10.5281/zenodo.23296841) |

FERC filings are public records. Values are as filed. Each pipeline carries the name in its latest Form 2 or Form 6 and the owners that filing lists on page 102: its main parent, or each joint owner. Capitals and obvious typing slips in names are tidied. People's names and contact details are left out. `src/panels.ts` runs the crates over all three files on every build and stops it if the oil index no longer matches FERC's workbook to 15 digits or a gas account no longer matches its filed arithmetic. `src/engine.test.ts` checks the same results.

## The national map

`/map/` draws every line in EIA's four pipeline layers and solves the gas network in the reader's browser.

| Path | What it does |
|---|---|
| `scripts/national/` | Builds the map's files in Python with numpy and scipy. `network.py` joins the lines, `facts.py` reads the public sources, `model.py` sizes the pipes from what each operator reports in each state and balances the flows, `check.py` scores the flows against EIA, `fit.py` fits them to EIA's border reports and to what each company filed there, which `filings.py` reads |
| `data/national/` | What the page downloads: `lines.bin.gz`, `flow.bin.gz`, `months.bin.gz` (each month's gas at every place, and the underground stores of the United States), `crude.bin.gz` (the crude oil in every line by month, with what goes in and out at each place), `facts.json`, `states.json`, `canada.json`, the flows Canada's pipelines report, and `sites.json.gz`, the plants. `finer/` has every pipeline in Texas and under federal waters, in squares 100 km wide that are fetched as they come into view. `added.json.gz` and `listed.json.gz` aren't downloaded: they give the build the large lines that EIA never drew, and the listed size of each line that has one |
| `data/openstreetmap/` | Lines in Canada and Mexico, `tanks.bin.gz`, the storage tanks beside the plants, and `close/`, the routes in the states other than Texas once the map is near. All are under the Open Database License, so keep them in files of their own, and never size a pipe or make a national file from them |
| `data/overhead/` | The ground round each plant abroad that has a 3D view, from space: ESA WorldCover's picture of 2021, under CC BY 4.0 (`credit.json`) |
| `flow/` | The network solver, in Rust. FrankenSim's sparse factorization makes the first round of the opening balance, and finds the order that `net.rs` eliminates every later round and time step in. `bun run wasm flow` builds it |
| `src/national/` | The page: the WebGL2 map, the solver's worker and the 3D view |

```bash
python3 -B scripts/national/added.py TWIN SOURCES            # the large lines that EIA never drew, if `LINES` or `ELSEWHERE` in it or Texas's list changes: data/national/added.json.gz. Then run laid.py
python3 -B scripts/national/laid.py TWIN SOURCES             # which lines have a listed size, if EIA's drawing or the lists change: data/national/listed.json.gz. Several minutes
python3 -B scripts/national/build.py TWIN SOURCES            # rebuild data/national
python3 -B scripts/national/fit.py                           # then fit its flows to EIA's border reports and the companies' own, about a minute
python3 -B scripts/national/years.py TWIN SOURCES            # then score the fit on 2022 to 2024, for facts.json. Several minutes
python3 -B scripts/national/abroad.py TWIN SOURCES           # rebuild data/openstreetmap
python3 -B scripts/national/canada.py TWIN                   # rebuild data/national/canada.json
python3 -B scripts/national/join.py TWIN SOURCES             # then put Canada's gas network into the files that build.py, fit.py and years.py wrote, after abroad.py and canada.py. Needs bun, several minutes
python3 -B scripts/national/crude.py TWIN SOURCES            # then send the crude oil over its lines: data/national/crude.bin.gz, and its lines' pipe in lines.bin.gz. Twenty seconds
python3 -B scripts/national/sites.py TWIN SOURCES            # rebuild data/national/sites.json.gz, the plants on the map
python3 -B scripts/national/tanks.py SOURCES                 # then rebuild data/openstreetmap/tanks.bin.gz, which counts tanks by plant
python3 -B scripts/national/finer.py SOURCES                 # rebuild data/national/finer, the lines of Texas and federal waters, after build.py. Several minutes
python3 -B scripts/national/mapped.py TWIN SOURCES         # then rebuild data/openstreetmap/close, the lines of the other states. A minute
python3 -B scripts/national/overhead.py                      # then cut the ground for any plant abroad that has none, needs Pillow
python3 -B scripts/national/photos.py SOURCES                # which photographs the USGS has, if its coverage changes: data/national/photos.json
python3 -B scripts/national/check.py TWIN SOURCES 2025 2024  # score the flows
python3 -B -m unittest discover -s scripts/national          # test the build. With NATIONAL_TWIN and NATIONAL_SOURCES set, also hold the plants to their sources
bun scripts/national/browse.ts [FOLDER]                      # use the built page in Chrome, Safari and Firefox, and keep pictures
bun scripts/national/alliance.ts TWIN/study/Gas.sqlite       # score the solver on Alliance's reported compressor fuel
```

`TWIN` holds the captured EIA, PHMSA, Census and Canada Energy Regulator files, and `SOURCES` the station list, terrain tiles and OpenStreetMap extracts.

PHMSA says how many miles of each size a company has in a state, not where they lie. `lanes` in `model.py` lays a gas company's pipe widest first: one pipe along all its lines, the busiest of them first, then a second along those that have more than one. So a line can have 36 and 30 inches side by side, and the panel and the 3D view show both. What is less than half as wide as the pipe beside it is taken for one of the branches that EIA doesn't draw, and left off. In `lines.bin`, `mix` says which of the header's `mixes` a line has. Oil and products lines have like pipes side by side (`diameters`).

EIA's state-to-state flows never place any gas, and `gasnet.py` sizes no pipe by them: `check.py` scores the plain model on them, so keep them out of there. Only `fit.py` uses them. It gives each run over a state border a drive toward the reported flow, and scores the result on borders whose reports it kept from the fit. It also makes an estimated pipe wider where the reports put more gas on it than one station every 40 miles could keep moving at its own pressure. Pipes on a public list never change. Up to twice as wide (`WIDEST`) is free; past that a valve holds the gas back too, so it takes another way if there is one, and the valve's part is in `drive`. Every hidden fold widens pipes for itself, from only the reports it may see. `wide` in `flow.bin` says how much wider each run became, and `fit.py` won't run twice on the same files: run `build.py` first. The same goes for what each company files with EIA (Form 176): how much gas it sent out of a state, to which other state and to whom. EIA's flows are the sums of those. `filings.py` puts each filing on the company's own line, through the states between if the two don't touch, and `CALLED` in it has the few names that the words alone don't match to the map's. A filing pulls ten times as hard as a border's total. Where EIA's reports leave gas out, though, no filing says whose line took it, so there each pulls only as hard as the total: at full strength all 5.8 billion cubic feet a day that nobody filed from New Mexico to Texas squeezed into the one line whose owner files nothing. What a company's lines carry over a border stays within what EIA lists them for there, which `facts.json` has in `rooms`: EIA gives a row to each line, and they add up. A company that files that it carried more has a listing that is out of date, and its filing counts instead. The page's solver keeps to the same limits, in the base state and as things change: `border`, `across` and `room` in `flow.bin` say which runs cross which border, which way, and how much may go over in all. Gas that has no other way goes through a full line all the same, and `test_filings.py` keeps count of those. With a border hidden, every filing that has to do with it is hidden too. `facts.json` has each one in `filed`, with what the map sends there, and `checks.filed` and `checks.years` have the scores.

Every gas line runs at its own pressure, up to the most it may hold. `pressures.py` finds that in published papers and in nothing else: what each company told PHMSA when it reported an incident on the line, and federal orders and notices. `facts.json` lists them in `limits`, and `limit` in `lines.bin` says which one is whose. A report speaks for its own company's line only, and on large pipe two that agree speak for what lies between them. Left out one at a time, the reports' own figures are found within 5% four times in five. A line that no paper speaks for is supposed to run at 1,000 psi. That is so for four miles in five, and the panel says so. The files are in `SOURCES/phmsa-incidents/`, `SOURCES/federal-register-pressures/` and `SOURCES/ferc-pressures/`, each with where it is from and its hash. They have the names and telephone numbers of the people who filed them, which `pressures.py` never reads.

Where lines of unlike limits meet, `build.py` cuts the place into one for each limit, with a metering run between them. Gas goes down through a regulator, which sags a little as its flow grows, as real ones do, and up through a station with a tight check valve. A listed station that several short lines run into sags too (`SHARING` in `net.rs`), so that each line takes its share of a busier day. Without that nothing says which of them carries what, and the gas goes round from one to the next. Behind a shut valve the pipe fills up. From its limit on, whoever puts gas in there eases off, and 3% over it (`HELD`) nobody puts in any.

Where gas would fall under half of what its line may hold and no station is listed, the solver supposes one. It lifts the gas no further than the next listed station needs, and a listed station does all that it can alone before another is supposed on the way to it. So the real stations do the work that they can. A station's listed horsepower works on the gas that goes through it, and not on what only fills the pipe before it (`able` in `net.rs`). Matching the reports sends some gas round in circles, where each pressure depends on the next. There the solver goes over the network again until none of them moves (`AROUND` in `net.rs`), and a loop with no station on it gets one, since gas loses pressure all the way round.

Gas also loses pressure where lines meet. Each such end of a line counts as 98 lengths of its own bore more: a tee taken by its branch, an open gate valve and a bend, by the usual tables (`JOINT` in `model.py`). On a long line that is next to nothing. At a hub, where pieces are a hundred yards long, it is most of the resistance there is, and without it the browser's solver goes round in circles.

The filings are in `SOURCES/eia-176/`, from PUDL's `stable` release, under CC BY 4.0: `core_eia176__yearly_gas_exports.parquet` and `core_eia176__yearly_gas_imports.parquet` at `https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/stable/`. `python3 -B scripts/national/filings.py SOURCES` makes the text files that the build reads, and is the only step that needs pyarrow.

The page shows those scores and predictions, never the fitted ones as if they were blind: a panel that sets a company's report beside the map's own flow says that the flow is fitted to it. Links the map doesn't draw are supposed by `ties.py` and never shown as pipe. The page tags flows Simulated, and a pipe's size Listed where Texas or BSEE lists it for that very place and Estimated everywhere else.

EIA's border reports leave gas out in places, and its own state accounts show where. What New Mexico has to spare each year is what Texas is short of, 2,108 billion cubic feet in 2025, and since Mountain Valley opened the same goes for West Virginia and Virginia. `unreported` in `check.py` finds such pairs by one rule for every border, and adds what both accounts agree on to the report. The solver starts from those same accounts, so `facts.json` has the score three ways: with that gas counted in (`error`), with those borders left out altogether (`sound_error`), and against the reports as they stand (`raw_error`), which `check.py` prints too.

EIA's gas map has none of the three big lines that opened out of the Permian Basin from 2021 to 2024. `added.py` takes them from Texas's list, and a crude and a gas liquids line that are missing too. Each is in the model from its first full year. If EIA draws one some day, `added.py` stops and says so, and it comes out of `LINES`.

Mountain Valley is missing from it too. Its route is the one that Roanoke County, Virginia publishes, in `SOURCES/mountain-valley/`; that map server also has parcels and people's addresses, so take only the route from it. `ELSEWHERE` in `added.py` has its size and whom it meets at either end, from its certificate from FERC. `ties.py` ties it to them there, since EIA drew those lines up to 2 km off. A line outside Texas goes in the same way.

Four gas lines that take Louisiana's gas to its coast are missing too: Golden Pass, Gulf Run, Louisiana Energy Access and TransCameron. No public list has their routes outside Texas, so they are the ones that OpenStreetMap's volunteers mapped, by the numbers of its ways in `ELSEWHERE`. Its license asks that what is made from it says so and stays open under the same terms, so every file in `data/national/` that these routes go into carries both (`CREDIT` in `network.py`), and the page gives the credit. The model takes nothing else from OpenStreetMap: a way is added by its number, for a line that no public list has. Their sizes are from their papers at FERC, and Louisiana Energy Access's is OpenStreetMap's, which its owner's own figure bears out. Volunteers have mapped 13 of TransCameron's 23 miles, so here it ends at Bridgeline's, the nearest of the three lines that feed it. Neither list has Golden Pass's last stretch under the Sabine, so `mapped.py` draws that as the national map does, from the end of Texas's line to the start of the mapped one.

`laid.py` reads those sizes off the lines that `finer.py` finds beside EIA's. Some that EIA drew kilometres off are found by name, in `CALLED`. A line drawn as one and listed in one size keeps that size where the sketch strays from the filed route, and is still tagged Estimated there. A company's other lines in the state share out what is left of the pipe it reports. Line ends give and take gas by what their pipes carry, and a plant, store or border crossing is put on the nearest line whose listed pipe can carry its gas. Over a year a gas store takes in what it gives back, so its lines look idle and would get small pipes. So the estimated pipes are opened up wherever a month's gas can't get from where it goes in to where it comes out (`squeezed` in `model.py`).

What a company reports to PHMSA is the pipe it has, state by state, and the map gives it more only where it has to. EIA's listed capacity over a border is taken through the company's own lines (`designed`), and a line gets more pipe only if it couldn't pass that at its own pressure with a station every 40 miles (`factors`). A test keeps the map's pipe miles from running past the reports. `UNTIL` in `network.py` has the lines that stopped carrying gas within the years the map is scored on, with the last full year of each.

The compressor stations are two federal lists made one by `stations.py`. HIFLD's has few of those built since 2018. EPA's has every transmission station that reports its greenhouse gases, with its power, and one on both has EPA's. The two can have a station 35 miles apart, so its name and company tell that it is one (`paired`), and the older list has a few twice (`once`). Whose line a station is on comes from its name or its owners, in `SHORT` and `OWNERS`, and `build.py` cuts the line where the station stands. Of its company's lines about, it is on the likeliest: one gets less likely the further off EIA draws it (`ASTRAY`), and so does one with too little gas for the station's power (`DOUBLING`), or 58,200 horsepower would stand on a 4-inch branch half a mile off and not on the 36-inch main behind it. One may be five miles from the nearest of them (`ON_LINE`), for EIA draws the lines roughly: half the stations are within 0.77 miles of their own and nine in ten within 3.2. Within two miles of a place where lines meet it stands at that place (`AT_JOINT`), as the drawing can't tell the two apart. Where lines of unlike limits meet, it works for the highest level whose gas could take its power (`lifted`): North Alva's 6,900 horsepower is for the 30-inch line beside it, and not for a branch at a higher pressure with a hundredth of the gas. EPA stopped at 2023, so Mountain Valley's three are in `PERMITTED`, from the line's permit. Both files in `SOURCES/epa-ghgrp/` are as EPA's service at `data.epa.gov/efservice/` gives them: `transmission-compression-2023.json` is `PUB_DIM_FACILITY/YEAR/2023/REPORTED_INDUSTRY_TYPES/CONTAINING/NGTC/JSON`, and `overview-2023.json` is `EF_W_FACILITY_OVERVIEW/REPORTING_YEAR/2023/TABLE_NUM/Table%20AA.4/JSON`. They have street addresses, which `stations.py` never reads.

The plants come from public lists that also have street addresses and telephone numbers. `sites.py` never reads those, and tests look for them in what it writes. Canada's and Mexico's are from the list the three governments keep together (NACEI), last issued in 2017, and `OPENED` in `sites.py` has the large ones opened since. That list puts six power plants miles from where they are, so `ASTRAY` leaves them out. Canada's gas stores come from it too. Nobody publishes what one of those takes in and gives back each month, so they have a colour of their own and stay as they are when a month is picked. PHMSA gives an LNG plant's ZIP code and no position, so most stand at the middle of their ZIP code and their panels say so. `src/national/sites.ts` has the kinds, when each shows and what its panel says, and `signs.ts` draws their marks.

The close map's lines are the ones Texas's Railroad Commission and BSEE list as in use, on the routes their operators filed. Texas lists a line from the day it has a permit, so `finer.py` also has a table of the ones that aren't open yet, `OPENS`. Take a permit out of it once its line opens. `finer.py` fetches both lists if `SOURCES` hasn't got them. It never asks for the contacts' telephone numbers, leaves out the names of operators who are private people, and names a system only if it is in `SYSTEMS`, since the rest are often called after leases, and leases after people. EIA's drawing of the same pipe gives way to the filed one when the map is close. `Twins` decides which are the same by who runs a line and how near and how far the two run together.

In the other states they are the lines that OpenStreetMap's volunteers mapped, read by `mapped.py` with `finer.py`'s own rules for which of EIA's lines each one is. A line that doesn't say what it carries is left out. `MENDED` corrects what volunteers mistyped, and a name is kept only if it reads as a pipeline's and its lines run 25 miles or more, so that none is a landowner's. A square of the map can have two files, one filed and one mapped, and no line of EIA's gives way in both. The filed lists go on past the edges of the states that `mapped.py` cuts by: Texas's to the middle of a river, the federal one up to the shore. So a mapped line gives way where a filed one of its product runs within 30 m (`Filed`). Without that, 335 miles were drawn twice, 323 of them along the Gulf shore from Louisiana to Alabama.

The storage tanks stand where OpenStreetMap's volunteers drew them and as wide as they drew them. Few say how high a tank is, so `tall` in `src/national/tanks.ts` works out the rest from the width, and the 3D view says so. `farm.ts` draws them. Each is counted with the nearest plant within a mile, so run `tanks.py` again after `sites.py`.

Never read the names in PHMSA's storage reports: Part D lists people, and Part C has wells called after them (`PARTC_INDICATOR_WELL_TEXT`).

The ground under the map and in the 3D view loads in the reader's browser from Terrain Tiles on AWS and the USGS National Map. So do the lakes, rivers and shores in the 3D view, which the National Map draws from the National Hydrography Dataset. The dataset has one shape for a whole estuary, so its marshes are laid over that as land. Some hours the service that draws them is slow or down, and then `src/national/water.ts` reads the same water off the National Map's ready-made tiles.

### Canada's gas network

`join.py` adds Canada's main gas lines to the finished US files. It refuses files that have them already, so start again from `build.py` and `fit.py`. Nothing on the US side changes: take Canada's links out with `fit.alone` and every array is what `build.py` wrote. The squares of the close map still count links that way, and `finer.ts` adds the difference as it reads one.

- **Routes.** `canvec.py` puts them together from Natural Resources Canada's topographic maps, the 1:50,000 one first and the 1:250,000 one where that has nothing (`SOURCES/canvec/`, from `https://ftp.maps.canada.ca/pub/nrcan_rncan/vector/canvec/shp/Res_MGT/`). The maps break off at the edges of their sheets, so lines are joined over gaps, and a great line's own breaks are closed where the only way round is over 20 km (`mended`). They don't say whose a line is. `north.py` walks each great system from station to station by the names in Environment Canada's register, and what the walk runs along is that system's. Where no map has a stretch, it is a straight line, and the page says how many kilometres of each system those are.
- **Sizes and limits.** Only what a document on that line gives (`north.py`, and `NUMBER` in `join.py` has the documents): 23% of the miles for a limit, and fewer for a size. Every other line gets the least common size that carries its gas in the busiest month, from 8 inches up, or from 24 on a great system, and is supposed to hold 1,000 psi like the rest of the map. A document gives one system's pipe and no more. Where NGTL follows the same drawn route as Foothills, from James River to Empress, it has a line of its own beside it (`second`).
- **Gas.** Statistics Canada's table 25-10-0086 says what each province makes, uses and stores by month. It goes to gas plants, factories and towns by what each reports to Environment Canada or by its people. Crossings carry EIA's figures.
- **The check.** The Canada Energy Regulator measures the flow at 32 places, and two pairs of meters that stand side by side make them 30 points. None of it goes into the network, and `north.against` holds the result to it. The miss is over all 30: a point that no line here passes counts as carrying nothing. `reached_error` leaves those four out. Be plain about what that is worth: it is a check and no blind test. The first comparison missed by 62% over the 28 places it reached, and the next three by 47, 38 and 31% at the points on single lines. They showed breaks in the lines, a station on the wrong line, sizes supposed too small and comparisons drawn in the wrong place, and those were put right with the regulator's figures in view. Giving NGTL its own pipe beside Foothills came last, and took the miss at the points reached from 12.9% up to 14.6%. The boxes that stand for its areas (Calgary, Edmonton, the Oil sands) are ours. Don't tune anything to lower the miss.
- **Joints.** Each crossing is a short run with a push, like a line over a state border. `pushes.ts` settles the pushes with the solver that the page runs, for the year and each month, so that each carries what EIA measured. Python can't do that alone: it doesn't know which state borders are full in a cold month. Massena has no gas line on the US side of the map, so its gas is still taken out in Canada.
- **`brim`.** Gas that stands still is denser at the foot of a hill. Kingsgate lies 600 m below the station at Crowsnest, so a line filled to its limit up there would be 5% over it down here. Each Canadian place has the most that wells, stations and regulators may fill it to. Keep it unrounded: rounded to whole psi, wells on a slope start to ease off at once and the network creeps. US places have none yet.

What is missing: Maritimes & Northeast, the Brunswick Pipeline, Coastal GasLink and NGTL's newest lines, which are younger than the maps.

### Crude oil

`crude.py` sends the crude oil of 2025 over the lines of the map, each month by itself. Nobody publishes what a line carries, but EIA counts what every state pumps and what every part of the country lands, refines, ships and stores. So each barrel takes the cheapest way from where it is pumped or landed to where it is used. A line costs more as it fills, and never takes more than it can carry. It is a linear program, solved by SciPy's HiGHS in under a second a month. The file has every flow, and everything that goes in or out at each place, so a test can add up every junction from what is shipped.

- **Held out.** EIA's pipeline movements between districts (`MCRMP…`), the companies' barrel-miles and the Canada Energy Regulator's measured flows never size a pipe, place oil or set a cost. `compared` sets the answer beside them, and a test solves it again with the barrel-miles made ten times larger and gets the same file. `FIRST` keeps what the very first answer said, before any of them was looked at. Everything since was mended with them in view, so the page calls the comparison a check. Don't tune anything to lower the miss.
- **The lines.** `FILED` says which way each line runs and the pipe its company files with FERC, by the line's number in EIA's drawing, and the build stops if a number no longer has the name it was written for. `UNDRAWN` has the lines that companies file and EIA leaves out. They carry oil but aren't drawn. `IDLE` has the ones that carried none, and why.
- **Limits.** `CAPACITY` and `TOGETHER` have the published ones and whose they are. Every other line is held to the speed at which the middle one of those is full, 8.8 feet a second. A few lines with a published limit go faster than ten when full, up to Wink to Webster's 14.5.
- **Two oils.** Canada's is kept apart, because most of it is heavy and a refinery built for light oil can't take it. What EIA's list of cargoes has with no buyer named, or with a Midwest refinery that says it got less, goes on to the Gulf.
- **What doesn't fit.** About 0.6% of the oil finds no way, mostly at small refineries and wells that no line on the map reaches, and is in the file as `other`. Refineries on the East Coast and at Pascagoula get theirs by ship.

What is missing: pressure and pumps along the oil lines, Canada's own lines, and the same for fuels and gas liquids, which still move at their company's average speed.

## Pictures

The pipeline company in the pictures is a 3D model in `src/client/world.ts`. It runs live in the jobs section on screens at least 900px wide. The chapter openers, phones and browsers without WebGL get photographs of it, so after changing the model run `bun run places`.

Every address has its own pair of link previews in `media/share/`: `<id>.jpg` at 1200×630 for `og:image` and `<id>-wide.jpg` at 1200×600 for `twitter:image`. Each is a photograph of the model with the readings its chapter opens on. A reading that has no room clear of the type is left out, and the script says so. After changing the model, a chapter's pins or the counts, run

```bash
bun run build && bun run share && bun run build
```

`bun run share gas-day engine` renders only those two. The `filings` card is drawn from the live oil index chart instead of a photograph.

A figure's opening headline is written in `src/content.ts` so that it reads without JavaScript, and is replaced by the computed one when the figure starts. If you change a figure's starting values, change its headline too.

`bun run build` overwrites `out/` and never deletes from it. Scripts from the last two days are deployed again, because a page opened before a deploy loads its figures as the reader scrolls. Any other file left from an earlier build is listed in `out/.assetsignore`, which keeps it out of a deploy.

`src/check.ts` holds the site to the project's own wording rules. It fails on a list of claims the project does not make, both in the pages and in the text the figures write as they run.

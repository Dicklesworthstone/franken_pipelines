/**
 * Uses the national map as a reader would, in three browsers and two sizes: bun scripts/national/browse.ts [folder]
 *
 * Runs on the built site in out/. Each pass brings up kinds of plants, picks some, finds a company, picks a line, shuts it, lets the solver run on, puts it back
 * and stands beside it in 3D, and among the tanks at Cushing. Then come the cases a reader seldom meets, photographs that fail among them. With a folder, it leaves a picture of every stage there. Any page error fails the run.
 *
 * The sharper photograph of the ground is a drawn one here. The USGS cuts the real one to order, which takes it up to a
 * minute, and it shouldn't be asked for one at every visit of a test.
 */
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Browser, type BrowserType, chromium, firefox, type Page, webkit } from "playwright-core";
import { serve } from "../../src/serve";

const root = resolve(import.meta.dir, "../..");
/** What went wrong, with the button it was about and what lay over it. */
const told = (e: unknown) => {
  if (!(e instanceof Error)) return String(e);
  const lines = e.message.replace(/\x1b\[\d+m/g, "").split("\n");
  return [lines[0], ...new Set(lines.filter((l) => /waiting for|intercepts/.test(l)).map((l) => l.trim()))].join(" ").slice(0, 400);
};
const folder = process.argv[2], only = process.env.ONLY?.split(",");
if (folder) mkdirSync(folder, { recursive: true });
const server = serve(join(root, "out"), 0, "127.0.0.1");
const KINDS: [name: string, type: BrowserType, launch: Parameters<BrowserType["launch"]>[0]][] = [
  ["chrome", chromium, { channel: "chrome", args: ["--use-angle=metal"] }],
  ["safari", webkit, {}],
  ["firefox", firefox, { firefoxUserPrefs: { "webgl.force-enabled": true } }],
];
/** Where a gathering line is, a gas trunk line that both EIA and the state have, one from far out, one that isn’t open yet, and one that EIA never drew.
 *  VALLEY is on another of those, outside Texas, and BAYOU on one that OpenStreetMap's volunteers mapped. Golden Pass is filed with Texas as
 *  far as the SABINE, and mapped from there to STARKS.
 *  MAPPED and OURS are lines outside Texas that OpenStreetMap has: one that EIA hasn’t, and one that it has. */
const GATHERS = "-102.0676,31.8974,15", TRUNK = "-102.0890,31.1505,15", LISTED = "-104.1003,31.4369,300", COMING = "-96.2030,29.7303,15", ADDED = "-98.2743,30.0713", VALLEY = "-80.6910,38.2767", BAYOU = "-93.4506,31.7738", SABINE = "-93.6995,30.2660", STARKS = "-93.6046,30.3134", MAPPED = "-97.7695,40.9655,15", OURS = "-99.2567,45.8292,15";
const SIZES: [name: string, width: number, height: number][] = [["desk", 1440, 900], ["phone", 390, 844]];

/** Waits until everything the page asked for has come. Playwright's own "networkidle" is met once a page and stays met. */
function downloads(page: Page) {
  let open = 0;
  page.on("request", () => open++);
  page.on("requestfinished", () => open--);
  page.on("requestfailed", () => open--);
  return async () => {
    for (let quiet = 0, tries = 0; quiet < 4 && tries < 200; tries++) {
      await page.waitForTimeout(150);
      quiet = open ? 0 : quiet + 1;
    }
  };
}

const PHOTOGRAPH = /https:\/\/basemap\.nationalmap\.gov\/arcgis\/rest\/services\/USGSImageryOnly\/MapServer\/tile\/\d+\/\d+\/\d+/;
const SHARPER = "**/USGSNAIPPlus/**";
/** A picture to stand for the USGS's sharper photograph: stripes, so that a look at the shots tells whether it was laid. */
async function stripes(page: Page) {
  const url = await page.evaluate(() => {
    const canvas = document.createElement("canvas"), pen = canvas.getContext("2d")!;
    canvas.width = canvas.height = 512;
    for (let i = 0; i < 64; i++) {
      pen.fillStyle = i % 2 ? "#5d7a45" : "#8d8a68";
      pen.fillRect(i * 8, 0, 8, 512);
    }
    return canvas.toDataURL("image/jpeg");
  });
  return { status: 200, contentType: "image/jpeg", headers: { "access-control-allow-origin": "*" }, body: Buffer.from(url.split(",")[1]!, "base64") };
}

/** Loads the map at a place. An open map follows a changed address and starts to fetch, so the page is left first. */
async function fresh(page: Page, at: string) {
  await page.goto("about:blank");
  await page.goto(`${server.url.href}map/#at=${at}`);
}

async function pass(browser: Browser, name: string, width: number, height: number) {
  const failed: string[] = [], phone = width < 600;
  const page = await (await browser.newContext({ viewport: { width, height }, hasTouch: phone })).newPage();
  const come = downloads(page);
  // Safari now and then refuses a blob that the site never asked for. Playwright cuts such a message at its first colon.
  let since = Date.now();
  page.on("framenavigated", () => (since = Date.now()));
  page.on("pageerror", (e) => failed.push(`page error ${Date.now() - since} ms after coming to ${page.url()}: ${e.name}: ${e.message} ${(e.stack ?? "").split("\n").slice(1, 4).join(" ")}`));
  // The USGS now and then refuses a photograph that it gives a moment later, and the browser says so before the page can ask again. That is no
  // fault of the page's unless the address is wrong. `corners` refuses some on purpose, and holds the page to asking again.
  const answers = new Map<string, number>(), refused = new Set<string>();
  page.on("response", (r) => PHOTOGRAPH.test(r.url()) && answers.set(r.url(), r.status()));
  page.on("console", (m) => {
    if (m.type() !== "error") return;
    const photo = PHOTOGRAPH.exec(`${m.location().url} ${m.text()}`)?.[0], answer = photo ? (answers.get(photo) ?? 503) : 0;
    if (photo && (answer < 400 || answer >= 500)) refused.add(photo);
    else failed.push(`console: ${m.text().slice(0, 200)} ${m.location().url.slice(0, 200)}`);
  });
  const need = (what: string, ok: boolean) => {
    if (!ok) failed.push(what);
  };
  const shot = async (stage: string) => {
    if (folder) await page.screenshot({ path: join(folder, `${name}-${stage}.png`) });
  };
  const text = (slot: string) => page.locator(`[data-slot="${slot}"]`).innerText();
  const share = async () => parseFloat(await text("served"));
  const frames = () =>
    page.evaluate(() => new Promise<number>((done) => {
      const from = performance.now();
      let count = 0;
      const tick = () => (performance.now() - from < 3000 ? (count++, requestAnimationFrame(tick)) : done((count * 1000) / (performance.now() - from)));
      requestAnimationFrame(tick);
    }));
  try {
    const drawn = await stripes(page);
    await page.route(SHARPER, (route) => route.fulfill(drawn));
    // The squares of the close map that the page has asked for.
    const squares: string[] = [];
    page.on("request", (r) => {
      const square = /\/finer\/(-?\d+\.-?\d+)\.bin\.gz/.exec(r.url());
      if (square) squares.push(square[1]!);
    });
    await page.goto(`${server.url.href}map/`);
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    const solved = await page.locator("[data-national]").getAttribute("data-solved");
    await page.waitForTimeout(2500);
    await shot("1-country");
    const spots = () => text("spots").then((t) => t.split("\n").map((s) => s.trim()).filter(Boolean).join(", "));
    // The plants. On a phone and in a low window their buttons wait behind their heading.
    await page.waitForSelector("[data-national][data-plants]", { timeout: 20_000 });
    need(`over the whole country the key to the squares reads ${await spots()}`, (await spots()) === "Underground store, Canadian store, Canadian flow point");
    const drawer = page.locator(".nat-plants"), kind = (k: string) => page.locator(`[data-kind="${k}"]`), state = (k: string) => kind(k).getAttribute("aria-pressed");
    need(`the plants' buttons start ${phone ? "open" : "closed"}`, (await drawer.evaluate((d) => (d as HTMLDetailsElement).open)) === !phone);
    if (phone) await page.click(".nat-plants summary");
    const listed = await page.locator("[data-kind] small").allInnerTexts();
    need(`the plants' buttons count ${listed}`, listed.length === 11 && listed.every((c) => Number(c.replace(",", "")) > 0));
    need(`the plants' heading counts ${await page.locator(".nat-plants summary small").innerText()}`, Number((await page.locator(".nat-plants summary small").innerText()).replace(",", "")) === listed.reduce((a, c) => a + Number(c.replace(",", "")), 0));
    need(`over the country compressors are ${await state("compressors")}, stores ${await state("stores")} and pumps ${await state("pumps")}`, (await state("compressors")) === "mixed" && (await state("stores")) === "true" && (await state("pumps")) === "false");
    await kind("stores").click();
    need(`with the stores off the key to the squares reads ${await spots()}`, (await spots()) === "Canadian flow point" && (await state("stores")) === "false");
    await kind("stores").click();
    await page.click('[data-layer="gas"]');
    need(`with the gas lines off the key to the squares reads ${await spots()}`, (await spots()) === "Underground store, Canadian store, Canadian flow point");
    await page.click('[data-layer="gas"]');
    await kind("pumps").click();
    need("pressing for pumps brings up all of them", (await state("pumps")) === "true");
    await shot("1-pumps");
    await kind("pumps").click();
    need("pressing again takes the pumps away", (await state("pumps")) === "false");
    if (phone) await page.click(".nat-plants summary");
    const choose = async (words: string, hit: RegExp) => {
      await page.locator(".nat-find input").fill(words);
      await page.locator("#nat-found [data-hit]", { hasText: hit }).first().click();
      await page.waitForTimeout(1500);
      return (await text("side")).replace(/\s+/g, " ");
    };
    need(`over the whole country the page fetched ${squares.length} squares of the close map`, squares.length === 0);
    const abroad = [await choose("empress", /Gas processing plant.*Medicine Hat/), await choose("lng canada", /LNG export terminal/), await choose("tula", /Oil refinery/)];
    need(`plants in Mexico and Canada read ${abroad.join(" / ")}`, /Medicine Hat, Alberta, Canada, run by Plains Midstream Canada\. Can handle [\d.]+ billion/.test(abroad[0]!) && /Kitimat, British Columbia, Canada, .* 1\.84 billion ft³ a day .* Wikipedia, 2026\./.test(abroad[1]!) && /Tula de Allende, Hidalgo, Mexico, run by Pemex\. Can take in 315,000 barrels a day .* NACEI .*, 2017\./.test(abroad[2]!));
    const kept = [await choose("aeco suffield", /Underground gas store/), await choose("leidy gas store", /Underground gas store, Pennsylvania/)];
    need(`gas stores in Canada and at home read ${kept.join(" / ")}`, /In Alberta, Canada, run by Niska Gas Storage\. Holds when full 84 billion cubic feet Reported Can give back 1\.8 billion ft³ a day .* NACEI .*, 2017\./.test(kept[0]!) && /Underground store Leidy .* under Pennsylvania/.test(kept[1]!));
    await choose("tula", /Oil refinery/);
    // Tula is over 500 km from any line on the map of the United States.
    await page.click('[data-do="yard"]', { timeout: 20_000 });
    await page.waitForSelector(".nat-stand [data-view=tanks]", { timeout: 60_000 });
    const tula = (await page.locator(".nat-stand-foot").innerText()).replace(/\s+/g, " ");
    need(`the 3D view of Tula reads ${tula}`, /Tanks nearest its mark \d{3}, up to \d+ feet wide Mapped/.test(tula) && /ESA WorldCover project 2021/.test(tula) && !/USGS/.test(tula));
    await page.waitForTimeout(3000);
    await shot("1-tula");
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });
    squares.length = 0;
    const sabine = await choose("sabine pass lng", /LNG terminal/);
    need(`Sabine Pass reads ${sabine}`, /LNG terminal Sabine Pass LNG Terminal .* In Louisiana, run by .* Can turn gas to liquid 5\.1 billion ft³ a day .* PHMSA LNG annual reports, 2025\./.test(sabine));
    await page.click('[data-do="closer"]');
    await page.waitForTimeout(3000);
    await shot("1-plant");
    // Every line in Texas. The way here from Tula crosses the whole state, and only the squares at its end are fetched.
    need(`at Sabine Pass the page fetched ${squares.length} squares of the close map`, squares.length > 0 && squares.length <= 4 && new Set(squares).size === squares.length);
    await page.click('[data-slot="side"] [data-do="close"]');
    squares.length = 0;
    const near = (at: string) => async () => {
      await fresh(page, at);
      await page.waitForSelector("[data-national][data-solved][data-near]", { timeout: 60_000 });
      await come();
      await page.waitForTimeout(600);
    };
    await near("-102.08,31.9,60")();
    const lines = Number(await page.locator("[data-national]").getAttribute("data-near"));
    need(`round Midland the map has ${lines} lines in ${squares.length} squares`, lines > 5000 && squares.length <= (phone ? 4 : 6));
    await shot("1-midland");
    const enter = async () => {
      await page.locator(".nat-map").focus();
      await page.keyboard.press("Enter");
      return (await page.locator('[data-slot="side"]').isHidden()) ? "nothing" : (await text("side")).replace(/\s+/g, " ");
    };
    await near(GATHERS)();
    const gathers = await enter();
    need(`a gathering line near Midland reads ${gathers.slice(0, 260)}`, /Gathering line .+ from the wells to a plant, to tanks or to a larger line\. Pipe [\d.]+ inches across Listed Listed by the Railroad Commission of Texas, December 2026\./i.test(gathers));
    await shot("1-gathering");
    // With its product off it is gone, and so is its panel.
    const product = await page.evaluate(() => document.querySelector(".nat-side .nat-kind")!.textContent!.split(" · ")[0]!.trim()), toggle = page.locator(".nat-layer[data-layer]", { hasText: product });
    await toggle.click();
    need(`with ${product} off, the panel of a line of it stays`, await page.locator('[data-slot="side"]').isHidden());
    const other = await enter();
    need(`with ${product} off, the cross still finds ${other.slice(0, 80)}`, !other.startsWith(`× ${product}`));
    if (!(await page.locator('[data-slot="side"]').isHidden())) await page.click('[data-slot="side"] [data-do="close"]');
    await toggle.click();
    // A trunk line that EIA has too: who runs it today and its real size, with the solver's gas and the way in beside it.
    await near(TRUNK)();
    const trunk = await enter();
    need(`a trunk line on both maps reads ${trunk.slice(0, 400)}`, /Natural gas .+ Gas moving (in both pipes )?[\d.,]+ (m|b)illion ft³ a day Simulated .*Pipe [\d.]+ inches across Listed .*Listed by the Railroad Commission of Texas, December 2026\./i.test(trunk) && !/Estimated/.test(trunk));
    need("a trunk line on both maps has no way to stand beside it", (await page.locator('[data-slot="side"] [data-do="stand"]').count()) === 1);
    await shot("1-trunk");
    await page.click('[data-slot="side"] [data-do="close"]');
    // The state lists a line from the day it has a permit. One that isn't open yet is dashed, and says when it will be.
    await near(COMING)();
    const later = await enter(), key = (await page.locator('[data-slot="spots"]').textContent()) ?? "";
    need(`a line that isn’t open reads ${later.slice(0, 300)}`, /Not open yet .*The Eiger Express pipeline will carry gas\. It’s due to open in mid-2028\. Pipe 48 inches across Listed/i.test(later));
    need(`the key by it reads ${key}`, key.includes("Dashed: not open yet"));
    await shot("1-coming");
    await page.click('[data-slot="side"] [data-do="close"]');
    // From far out only the national map's own lines are drawn. One that Texas lists has its real size there too, and in the 3D view.
    // Its address is put into the bar of the open map, which goes there without being loaded again.
    await page.goto(`${server.url.href}map/#at=${LISTED}`);
    await page.waitForTimeout(600);
    const real = /Pipe, as listed by Texas 42 inches Listed/i, far = await enter();
    need(`a listed trunk line from far out reads ${far.slice(0, 300)}`, /Comanche Trail/.test(far) && real.test(far));
    await page.click('[data-slot="side"] [data-do="stand"]');
    await page.waitForSelector(".nat-stand-foot dl", { timeout: 60_000 });
    const ground = (await page.locator(".nat-stand-foot").innerText()).replace(/\s+/g, " ");
    need(`its 3D view reads ${ground.slice(0, 300)}`, real.test(ground));
    await shot("1-listed");
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });
    await page.click('[data-slot="side"] [data-do="close"]');
    // Permian Highway isn't on EIA's map. It is there from far out all the same, with its gas, and close up it is drawn once.
    await page.goto(`${server.url.href}map/#at=${ADDED},300`);
    await page.waitForTimeout(600);
    const extra = await enter(), whose = /EIA hasn’t drawn it, so this is the route filed with Texas/;
    need(`a line that EIA never drew reads ${extra.slice(0, 400)}`, /Permian Highway Pipeline [\d,.]+ miles drawn here in Texas/.test(extra) && whose.test(extra) && /Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe, as listed by Texas 42 inches Listed/i.test(extra));
    await shot("1-added");
    await page.click('[data-slot="side"] [data-do="close"]');
    await near(`${ADDED},15`)();
    const close = await enter();
    need(`close up it reads ${close.slice(0, 400)}`, /Kinder Morgan Texas Pipeline Part of the Permian Highway pipeline, which carries gas\. Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe 42 inches across Listed/i.test(close) && !/federal map has it/.test(close));
    await page.click('[data-slot="side"] [data-do="close"]');
    // Gulf Run's route is a volunteer's. The page gives the credit for it, and close up it is drawn once.
    await page.goto(`${server.url.href}map/#at=${BAYOU},300`);
    await page.waitForTimeout(600);
    const bayou = await enter(), credit = await page.locator(".nat-credit").innerText();
    need(`Gulf Run reads ${bayou.slice(0, 420)}`, /Gulf Run Pipeline [\d,.]+ miles drawn here in Louisiana, of 13\d miles on the map\. EIA hasn’t drawn it, so this is the route that OpenStreetMap’s volunteers mapped Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe, as approved by FERC 42 inches Listed/i.test(bayou));
    need(`the credit reads ${credit}`, /some in Louisiana.*© OpenStreetMap contributors/.test(credit));
    // The station where it meets Enterprise's line is Enterprise's.
    need(`its station reads ${bayou.slice(300, 900)}`, /Compressor station Mansfield, 67,780 hp, on Acadian Haynesville Pipeline Listed/.test(bayou));
    await shot("1-bayou");
    await page.click('[data-slot="side"] [data-do="close"]');
    await near(`${BAYOU},15`)();
    const beside = await enter();
    need(`close up it reads ${beside.slice(0, 400)}`, /Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe 42 inches across Mapped/i.test(beside) && !/federal map has it/.test(beside));
    await page.click('[data-slot="side"] [data-do="close"]');
    // Golden Pass is there from one side of the river to the other, with its gas.
    await near(`${SABINE},15`)();
    const river = await enter();
    need(`under the Sabine it reads ${river.slice(0, 400)}`, /Golden Pass Pipeline [\d,.]+ miles drawn here in .*EIA hasn’t drawn it, .*Gas moving [\d.]+ (m|b)illion ft³ a day Simulated/i.test(river));
    await shot("1-sabine");
    await page.click('[data-slot="side"] [data-do="close"]');
    await near(`${STARKS},15`)();
    const starks = await enter();
    need(`past the Sabine it reads ${starks.slice(0, 400)}`, /Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe 42 inches across Mapped/i.test(starks) && !/federal map has it/.test(starks));
    await page.click('[data-slot="side"] [data-do="close"]');
    // Mountain Valley isn't on EIA's map either, and its route is a county's.
    await page.goto(`${server.url.href}map/#at=${VALLEY},300`);
    await page.waitForTimeout(600);
    const valley = await enter();
    need(`Mountain Valley reads ${valley.slice(0, 420)}`, /Mountain Valley Pipeline [\d,.]+ miles drawn here in West Virginia, of 30\d miles on the map\. EIA hasn’t drawn it, so this is the route that Roanoke County, Virginia publishes Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe, as approved by FERC 42 inches Listed/i.test(valley));
    await shot("1-valley");
    await page.click('[data-slot="side"] [data-do="close"]');
    await near(`${VALLEY},15`)();
    const nearby = await enter();
    need(`close up it reads ${nearby.slice(0, 400)}`, /Mountain Valley Pipeline A main line\. It carries gas\. Gas moving [\d.]+ (m|b)illion ft³ a day Simulated .*Pipe 42 inches across Mapped/i.test(nearby) && !/Texas/.test(nearby));
    await page.click('[data-slot="side"] [data-do="close"]');
    // Outside Texas the lines close up are OpenStreetMap's. One that EIA hasn't got says who runs it, what it carries and who mapped it.
    await near(MAPPED)();
    const volunteers = await enter();
    need(`a mapped line reads ${volunteers.slice(0, 300)}`, /Ammonia NuStar Pipeline Operating Partnership Known as NuStar Ammonia Pipeline\. It carries ammonia\. Pipe 6\.63 inches across Mapped Mapped by OpenStreetMap’s volunteers, December 2026\./i.test(volunteers) && !/Railroad Commission|across Texas/.test(volunteers));
    need("OpenStreetMap is credited by it", /Lines abroad, close up and some in Louisiana, and tanks © OpenStreetMap contributors/.test((await page.locator(".nat-credit").innerText()).replace(/\s+/g, " ")) && (await page.locator(".nat-credit").isVisible()));
    await shot("1-mapped");
    await page.click('[data-slot="side"] [data-do="close"]');
    // One that EIA has too has the solver's gas in it, and can be shut.
    await near(OURS)();
    const both = await enter();
    need(`a mapped line on both maps reads ${both.slice(0, 400)}`, /Natural gas .*Northern Border Pipeline A main line\. It carries gas\. Gas moving [\d.]+ (m|b)illion ft³ a day Simulated Pressure [\d,]+ psi Simulated The most it may hold 1,4\d\d psi (Told to )?PHMSA, \d{4} Gas speed [\d.]+ mph Simulated Pipe 42 inches across Mapped/i.test(both));
    await page.click('[data-slot="side"] [data-do="shut"]');
    need("a mapped line can't be shut", await page.waitForFunction(() => /None: shut/.test(document.querySelector('[data-slot="side"]')!.textContent!), null, { timeout: 40_000 }).then(() => true, () => false));
    await shot("1-ours");
    await page.click('[data-slot="side"] [data-do="shut"]');
    await page.waitForFunction(() => !/None: shut/.test(document.querySelector('[data-slot="side"]')!.textContent!), null, { timeout: 40_000 });
    await page.click('[data-slot="side"] [data-do="close"]');
    // With the terminal in the middle of the screen, a click finds it there, or a finger on a phone, and so does the keyboard.
    await come();
    await fresh(page, "-93.870,29.748,40");
    await page.waitForSelector("[data-national][data-plants]", { timeout: 40_000 });
    for (const [how, pick] of [phone ? ["a finger", () => page.locator(".nat-map").tap()] : ["a click", () => page.locator(".nat-map").click()], ["the keyboard", () => page.locator(".nat-map").press("Enter")]] as const) {
      await pick();
      const found = await text("side").catch(() => "nothing");
      need(`${how} on Sabine Pass's mark finds ${found.replace(/\s+/g, " ").slice(0, 80)}`, /Sabine Pass LNG Terminal/.test(found));
      need("Sabine Pass has a way in among its tanks", await page.waitForSelector('[data-do="yard"]', { timeout: 20_000 }).then(() => true, () => false));
      await page.click('[data-slot="side"] [data-do="close"]');
    }
    const hopkinton = await choose("hopkinton lng", /Hopkinton LNG/);
    need(`Hopkinton reads ${hopkinton}`, /peak-shaving plant Hopkinton LNG .* only its ZIP code or town/.test(hopkinton) && !/from the air|in 3D|° N/.test(hopkinton));
    const cushing = await choose("cushing tank farms", /Tank farm, Cushing, Oklahoma/);
    need(`Cushing reads ${cushing}`, /Tank farm .* Holds crude oil\. In Cushing, Oklahoma.* Its tanks hold [\d.]+ million barrels/.test(cushing));
    // The tanks at Cushing, in 3D.
    await page.click('[data-do="yard"]', { timeout: 20_000 });
    await page.waitForSelector(".nat-stand [data-view=tanks]", { timeout: 60_000 });
    const farm = (await page.locator(".nat-stand-foot").innerText()).replace(/\s+/g, " ");
    need(`the 3D view of Cushing reads ${farm}`, /Its tanks hold [\d.]+ million barrels Reported .* Tanks nearest its mark \d+, up to \d+ feet wide Mapped .* those hold [\d.]+ million barrels Worked out .* OpenStreetMap contributors drew it.*[Hh]eights are estimated from the widths/.test(farm));
    need("no pipe is dug up among the tanks", (await page.locator(".nat-stand [data-view=pipe]").count()) === 0);
    await page.waitForTimeout(3000);
    await shot("1-tanks");
    const among = await frames();
    need(`among the tanks Chrome draws ${among.toFixed(0)} frames a second`, phone || !name.startsWith("chrome") || among >= 30);
    await page.click(".nat-stand [data-view=foot]");
    await page.waitForTimeout(1200);
    await shot("1-tank");
    const tight = await page.evaluate(() => document.querySelector(".nat-stand")!.scrollWidth <= innerWidth + 1);
    need("the 3D view of the tanks is wider than the screen", tight);
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });
    need("after the tanks the farm's panel is back", /Tank farm/.test(await text("side")) && (await page.locator('[data-do="yard"]:not([aria-busy])').count()) === 1);
    if (phone) await page.click('[data-slot="side"] [data-do="close"]');
    else {
      await kind("tanks").click();
      need("putting tank farms away closes the panel of one", await page.locator('[data-slot="side"]').isHidden());
      await kind("tanks").click();
    }
    need("the page is wider than the screen", await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1));

    await page.locator(".nat-find input").fill("panhandle eastern");
    await page.waitForSelector("#nat-found [data-hit]");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(1800);
    await shot("2-company");

    await page.locator(".nat-find input").fill("kingsgate");
    await page.waitForSelector("#nat-found [data-hit]");
    await page.keyboard.press("Enter");
    need("a point in Canada gives its flow and way", /leaving Canada[\s\S]*billion ft³ a day/.test(await text("side")));
    await page.waitForTimeout(1200);
    await shot("2-canada");

    // Safari reports a download cut off by leaving the page as an error of the page's.
    await come();
    // Northern Border in Montana, a trunk line from Canada with no other line within 12 km.
    await fresh(page, "-106.878,48.632,300");
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    await page.locator(".nat-map").focus();
    await page.keyboard.press("Enter");
    await page.waitForSelector('[data-slot="side"]:not([hidden]) [data-do="shut"]', { timeout: 5000 });
    const picked = await text("side");
    need("the picked line shows a pressure, and the most it may hold by whose word", /Pressure\s+[\d,]+ psi\s+Simulated\s+The most it may hold\s+1,4\d\d psi\s+(Told to )?PHMSA, \d{4}/i.test(picked));
    need("the picked line shows its product, company and length", /Natural gas/i.test(picked) && /Northern Border/.test(picked) && /miles? drawn here in Montana/.test(picked));
    need("the picked line shows its size and where that is from", /from the company’s own sizes\s+\d+ inches\s+Estimated/i.test(picked));
    if (!phone) {
      const [button, panel] = [await page.locator('[data-slot="side"] [data-do="shut"]').boundingBox(), await page.locator('[data-slot="side"]').boundingBox()];
      need("the picked line's buttons are out of sight below its figures", !!button && !!panel && button.y + button.height <= panel.y + panel.height);
    }
    // Rows whose words run into each other or out of their panel.
    const crowded = (where: string) =>
      page.evaluate((w) => {
        const panel = document.querySelector(w)!.getBoundingClientRect();
        const rows = [...document.querySelectorAll(`${w} dl > div`)].filter((row) => {
          const parts = [...row.children].map((c) => {
            const words = document.createRange();
            words.selectNodeContents(c);
            return (c.matches(".flag") ? c : words).getBoundingClientRect();
          });
          return parts.some((a, i) => a.left < panel.left || a.right > panel.right || parts.slice(i + 1).some((b) => a.left < b.right - 2 && b.left < a.right - 2 && a.top < b.bottom - 4 && b.top < a.bottom - 4));
        });
        return rows.map((row) => row.querySelector("dt")!.textContent!).join("; ");
      }, where);
    const squeezed = await crowded('[data-slot="side"]');
    need(`words on the map run into each other: ${squeezed}`, !squeezed);
    // Cards that lie on one another hide each other's buttons. On a phone the panel is meant to cover the foot until it is closed.
    const piled = () =>
      page.evaluate((small) => {
        const cards = [...document.querySelectorAll<HTMLElement>(".nat > .nat-card, .nat-top, .nat-low > .nat-card, .nat-foot > *")].filter((c) => c.getClientRects().length && !(small && c.matches(".nat-side, .nat-scale, .nat-top")));
        const over = (a: DOMRect, b: DOMRect) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;
        return cards.flatMap((a, i) => cards.slice(i + 1).filter((b) => over(a.getBoundingClientRect(), b.getBoundingClientRect())).map((b) => `${a.className} and ${b.className}`)).join("; ");
      }, phone);
    // What lies under a phone's open panel is reached by closing it. The line is picked again afterwards.
    const under = async (act: () => Promise<unknown>) => {
      if (phone) await page.click('[data-slot="side"] [data-do="close"]');
      await act();
      if (!phone) return;
      await page.locator(".nat-map").focus();
      await page.keyboard.press("Enter");
      await page.waitForSelector('[data-slot="side"]:not([hidden]) [data-do="shut"]', { timeout: 5000 });
    };
    await shot("3-picked");
    await page.click('[data-do="shut"]');
    await page.locator('[data-do="shut"]').evaluate((b) => (b as HTMLElement).focus());
    const button = await page.locator('[data-do="shut"]').elementHandle();
    await page.waitForFunction(() => /(\d+ d )?[\d.]+ h/.test(document.querySelector('[data-slot="hours"]')?.textContent ?? "") && parseFloat(document.querySelector('[data-slot="hours"]')!.textContent!) >= 2, undefined, { timeout: 90_000 });
    need("the shut line says so", /None: shut/.test(await text("side")));
    await page.waitForSelector('[data-slot="year"]:not([hidden])', { timeout: 20_000 });
    const pile = await piled();
    need(`cards lie on one another: ${pile}`, !pile);
    // A panel rebuilt with every step loses clicks and the keyboard's place.
    need("the buttons stay put while the network runs", await button!.evaluate((b) => b.isConnected && document.activeElement === b));
    const held = await share();
    need(`deliveries read ${held}%`, held > 50 && held <= 100);
    await shot("4-shut");
    // Gas goes on coming from Canada until the pipe before the shut valve holds what it may, and no more than a twentieth over it.
    const eight = await page.waitForFunction(() => parseFloat(document.querySelector('[data-slot="hours"]')?.textContent ?? "") >= 8, undefined, { timeout: 180_000 }).then(() => true, () => false);
    const [, holds, may] = (await text("side")).replaceAll(",", "").match(/Pressure\s+(\d+) psi[^]*?The most it may hold\s+(\d+) psi/) ?? [];
    need(`Northern Border holds ${holds} psi of ${may} after ${await text("hours")} shut`, eight && Number(holds) > 0 && Number(holds) <= 1.05 * Number(may));
    // Windows between a phone's and a desk's, and low ones, with every card out and the widest key.
    if (!phone) {
      await page.click('[data-colour="flow"]');
      for (const [w, h] of [[768, 700], [1024, 768], [1366, 650], [1440, 800], [width, height]] as const) {
        await page.setViewportSize({ width: w, height: h });
        await page.waitForTimeout(400);
        const tight = await piled();
        const off = await page.locator(".nat button").evaluateAll((all) => all.filter((b) => b.getClientRects().length && b.getBoundingClientRect().right > innerWidth + 1).map((b) => b.textContent).join(", "));
        need(`in a window of ${w} by ${h} cards lie on one another: ${tight}`, !tight);
        need(`in a window of ${w} by ${h} these buttons are off the screen: ${off}`, !off);
        await shot(`4-shut-${w}`);
      }
      await page.setViewportSize({ width, height });
      await page.click('[data-colour="pressure"]');
      const key = (await text("legend")).replace(/\s+/g, " ");
      need(`the key to the pressures reads ${key}`, /400 psi ?1,000 ?2,200/.test(key));
      await shot("4-pressure");
      await page.click('[data-colour="product"]');
    }
    await page.click('[data-do="reset"]');
    await page.waitForFunction(() => document.querySelector<HTMLElement>('[data-slot="clock"]')!.hidden);
    need("the line opens again", !/None: shut/.test(await text("side")));
    // The year: January takes gas from storage, May puts it in, and the same button leads back to the year.
    const moving = async () => (await text("side")).match(/Gas moving\s+([\d.,]+ [a-z]+)/)?.[1];
    const dated = (m: number) => page.waitForFunction((v) => document.querySelector<HTMLElement>("[data-national]")!.dataset.dated === v, String(m), { timeout: 60_000 }).then(() => true, () => false);
    const [average, whole] = [await moving(), await text("weather")];
    await under(async () => {
      await page.click('[data-month="0"]');
      need("January is solved", await dated(0));
    });
    need(`January says ${await text("when")}, ${await text("weather")}`, /^January 2025$/.test(await text("when")) && /\d+ from storage/.test(await text("weather")) && (await text("weather")) !== whole);
    need(`the picked line moves ${await moving()} in January and ${average} over the year`, !!average && (await moving()) !== average);
    await shot("4-january");
    await under(async () => {
      await page.click('[data-month="4"]');
      need("May is solved", await dated(4));
    });
    need(`May says ${await text("weather")}`, /\d+ into storage/.test(await text("weather")));
    await shot("4-may");
    await under(async () => {
      await page.click('[data-month="4"]');
      await dated(-1);
    });
    need("the year comes back", (await dated(-1)) && (await moving()) === average && (await text("weather")) === whole);
    await under(async () => {
      await page.click('[data-do="tour"]');
      need("the year plays on by itself", await dated(2));
      await page.click('[data-do="tour"]');
      await page.click('[data-month][aria-pressed="true"]');
      need("and stops", await dated(-1));
    });

    // The slider's two ends ask the most of the network.
    for (const [to, reads] of [["60", "−40%"], ["160", "+60%"]] as const) {
      await page.locator("#nat-need").evaluate((e, v) => {
        (e as HTMLInputElement).value = v;
        e.dispatchEvent(new Event("input", { bubbles: true }));
      }, to);
      const goes = await page.waitForFunction(() => parseFloat(document.querySelector('[data-slot="hours"]')?.textContent ?? "") >= 2, undefined, { timeout: 90_000 }).then(() => true, () => false);
      need(`with demand at ${reads} the day goes on: it reads ${await text("need")} after ${await text("hours")}`, goes && (await text("need")) === reads);
      await page.click('[data-do="reset"]');
      await page.waitForFunction(() => document.querySelector<HTMLElement>('[data-slot="clock"]')!.hidden);
    }

    const asked = Date.now();
    await page.click('[data-do="stand"]');
    await page.waitForSelector(".nat-stand [data-view=pipe]", { timeout: 60_000 });
    const opened = Date.now() - asked;
    await page.waitForTimeout(4000);
    await shot("5-pipe");
    const readings = (where: string) =>
      page.evaluate((w) => Object.fromEntries([...document.querySelectorAll(`${w} dl > div`)].map((d) => [d.querySelector("dt")!.textContent!.split(",")[0]!, d.querySelector("dd")!.textContent!])), where);
    const [map, view] = [await readings('[data-slot="side"]'), await readings(".nat-stand")];
    for (const k of ["Gas moving", "Pressure", "The most it may hold", "Gas speed", "Pipe"]) need(`${k} reads ${view[k]} in the 3D view and ${map[k]} on the map`, !!map[k] && map[k] === view[k]);
    const cramped = await crowded(".nat-stand-foot");
    need(`words in the 3D view run into each other: ${cramped}`, !cramped);
    need("every reading in the 3D view says what it is", await page.locator(".nat-stand-foot dl > div").evaluateAll((rows) => rows.length > 3 && rows.every((row) => !!row.querySelector(".flag")?.getBoundingClientRect().width)));
    const flagged = async (what: string) => (await page.locator(".nat-stand-foot dl > div").filter({ has: page.locator("dt", { hasText: what }) }).innerText()).replace(/\s+/g, " ");
    for (const [what, want] of [["Soil over it", /3 feet, the usual depth Assumed/i], ["Pipe", /42 inches Estimated/i]] as const) {
      const said = await flagged(what);
      need(`the 3D view's ${what} reads ${said}`, want.test(said));
    }
    const rate = await frames();
    need("the sharper photograph came and was not laid", await page.waitForSelector(".nat-stand[data-sharp]", { timeout: 20_000 }).then(() => true, () => false));
    await page.click(".nat-stand [data-view=air]");
    await page.waitForTimeout(1200);
    await shot("6-air");
    need("the 3D view gives a gas speed", /mph/.test(await page.locator(".nat-stand").innerText()));
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });

    // Gas Transmission Northwest in Oregon: a 36-inch line with a 42-inch one laid beside it later, and no other line within 48 km.
    await come();
    await fresh(page, "-121.6888,42.6486,300");
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    await page.locator(".nat-map").focus();
    await page.keyboard.press("Enter");
    await page.waitForSelector('[data-slot="side"]:not([hidden]) [data-do="stand"]', { timeout: 5000 });
    const pair = (await readings('[data-slot="side"]')).Pipe;
    need(`a line with pipes of two sizes reads ${pair}`, /^42 and 36 inches, side by side/.test(pair ?? "") && /Gas Transmission/.test(await text("side")));
    await page.click('[data-do="stand"]');
    await page.waitForSelector(".nat-stand [data-view=pipe]", { timeout: 60_000 });
    await page.waitForTimeout(3000);
    await shot("7-pair");
    const dug = (await readings(".nat-stand")).Pipe;
    need(`beside its dig it reads ${dug}`, dug === pair);
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });

    // Pegasus in Arkansas has carried no oil for years, and says so. Keystone in Kansas carries Canada's: as much as the month has, at its own speed.
    await fresh(page, "-91.843,35.361,300");
    await page.waitForSelector("[data-national][data-solved][data-oiled]", { timeout: 90_000 });
    const empty = await enter();
    need(`a line with no oil in it reads ${empty.slice(0, 300)}`, /Oil moving None Reported Pegasus No company files it with FERC for \d{4} Reported/i.test(empty) && !(await page.locator('[data-do="slam"]').count()));
    await fresh(page, "-97.042,37.074,300");
    await page.waitForSelector("[data-national][data-solved][data-oiled]", { timeout: 90_000 });
    const filled = await enter(), barrels = (said: string) => Number(said.match(/Oil moving ([\d,]+) barrels a day Simulated/i)?.[1]?.replaceAll(",", ""));
    need(`a crude line reads ${filled.slice(0, 500)}`, barrels(filled) > 1e5 && /Oil speed [\d.]+ mph: 100 miles in \d+ hours Simulated From Canada \d+% of it Simulated It can carry, says the Canada Energy Regulator 630,000 barrels a day Published .*Pipe, as its company files it 36 inches Listed/i.test(filled));
    await page.waitForSelector('[data-slot="year"]:not([hidden])', { timeout: 20_000 });
    // On a phone the months lie under the open panel, so it is closed for the click. On a desk it stays, and its figures change.
    const pick = async () => {
      if (phone) await page.click('[data-slot="side"] [data-do="close"]');
      await page.click('[data-month="0"]');
    };
    await pick();
    need("January is solved with a crude line picked", await dated(0));
    const january = phone ? await enter() : (await text("side")).replace(/\s+/g, " ");
    need(`in January the same line reads ${january.slice(0, 300)}`, barrels(january) > 1e5 && barrels(january) !== barrels(filled));
    await pick();
    need("the year comes back with a crude line picked", await dated(-1));
    if (phone) await enter();
    await page.click('[data-do="slam"]', { timeout: 5000 });
    await page.waitForSelector("[data-national][data-slammed]", { timeout: 30_000 });
    await page.waitForFunction(() => /Rise at the valve after ([1-9]\d*:|0:[2-5])/.test(document.querySelector('[data-slot="side"]')!.textContent ?? ""), undefined, { timeout: 30_000 });
    const rise = Number((await text("side")).match(/Rise at the valve after [\d:]+\s*([\d,]+) psi/)?.[1]?.replace(",", ""));
    need(`the slammed valve reads ${rise} psi`, rise > 50 && rise < 500);
    await shot("7-slam");
    await page.click('[data-do="slam"]');
    need("the valve opens again", !/Rise at the valve/.test(await text("side")));

    // Leidy in Pennsylvania, one of the country's largest gas stores.
    await fresh(page, "-77.858,41.448,60");
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    await page.waitForSelector('[data-slot="year"]:not([hidden])', { timeout: 20_000 });
    for (const [m, reads] of [[6, /Takes in during July\s+[\d.]+ million/], [0, /Gives back in January\s+[\d.]+ million/]] as const) {
      if (await page.locator('[data-slot="side"]').isVisible()) await page.click('[data-slot="side"] [data-do="close"]');
      await page.click(`[data-month="${m}"]`);
      need(`month ${m + 1} is solved beside the store`, await dated(m));
      const key = await spots();
      need(`close to the stores in month ${m + 1} the key reads ${key}`, /^Store .*Canadian store, Canadian flow point$/.test(key) && (await state("compressors")) === "true" && key.includes(m ? "Store taking in" : "Store giving back") && !key.includes("Underground store"));
      await page.locator(".nat-map").click();
      const store = await text("side");
      need(`the store at Leidy reads ${store.replace(/\s+/g, " ").slice(0, 300)}`, /Underground store\s+Leidy/.test(store) && reads.test(store) && /Pennsylvania’s stores at the end of \w+\s+\d+% full/.test(store));
    }
    await shot("8-store");
    console.log(`${name}: ${failed.length ? "FAILED" : "passed"}, solved in ${solved} ms, ${held}% delivered after two hours shut, 3D open in ${opened} ms at ${rate.toFixed(0)} frames a second, a rise of ${rise} psi on an oil line`);
  } catch (e) {
    failed.push(told(e));
    await shot("failed").catch(() => undefined);
    console.log(`${name}: FAILED`);
  }
  for (const f of new Set(failed)) console.log(`  ${f}`);
  if (refused.size) console.log(`  the USGS refused ${refused.size} photographs at first`);
  await page.context().close();
  return failed.length;
}

/** What a reader seldom meets: a browser with no WebGL2, lines under the sea and a river, and the 3D view opened again and again. */
async function corners(browser: Browser, name: string) {
  const failed: string[] = [], context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const word = '[data-slot="word"]', settled = "[data-national][data-solved]";
  try {
    const plain = await context.newPage();
    await plain.addInitScript(() => {
      const get = HTMLCanvasElement.prototype.getContext as (...a: unknown[]) => unknown;
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...a: unknown[]) {
        return a[0] === "webgl2" ? null : get.apply(this, a);
      } as typeof HTMLCanvasElement.prototype.getContext;
    });
    await plain.goto(`${server.url.href}map/`);
    await plain.waitForFunction((w) => /needs WebGL 2/.test(document.querySelector(w)!.textContent!), word, { timeout: 30_000 });
    if (!(await plain.locator("#flows table").isVisible())) failed.push("with no WebGL2 the table of flows is missing");
    await plain.close();

    const page = await context.newPage(), come = downloads(page), drawn = await stripes(page);
    // Every graphics context that the page makes is kept here, to be asked whether it is still alive. The map has one.
    await page.addInitScript(() => {
      const made = new Set<WebGL2RenderingContext>(), get = HTMLCanvasElement.prototype.getContext as (...a: unknown[]) => unknown;
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...a: unknown[]) {
        const got = get.apply(this, a);
        if (got && a[0] === "webgl2") made.add(got as WebGL2RenderingContext);
        return got;
      } as typeof HTMLCanvasElement.prototype.getContext;
      Object.assign(window, { alive: () => [...made].filter((gl) => !gl.isContextLost()).length });
    });
    // A view that is closed lets its trees arrive before it gives its context back.
    const freed = async (what: string) => {
      const alive = () => (window as unknown as { alive: () => number }).alive();
      const alone = page.waitForFunction(() => (window as unknown as { alive: () => number }).alive() === 1, undefined, { timeout: 10_000 });
      if (!(await alone.then(() => true, () => false)))
        failed.push(`${what} left ${await page.evaluate(alive)} graphics contexts alive, where the map has one`);
    };
    // The sharper photograph is refused once, refused for good, or never answered. `asks` counts what this visit asked for.
    let way: "comes" | "late" | "refused" | "silent" = "comes", asks = 0;
    await page.route(SHARPER, (route) => {
      asks++;
      if (way === "silent") return;
      return route.fulfill(way === "refused" || (way === "late" && asks === 1) ? { status: 502, body: "" } : drawn);
    });
    const stand = async (at: string) => {
      await fresh(page, at);
      await page.waitForSelector(settled, { timeout: 90_000 });
      await page.locator(".nat-map").focus();
      await page.keyboard.press("Enter");
      await page.click('[data-do="stand"]', { timeout: 5000 });
    };
    // Someone types before the plants have come. The search says so, and answers when they do.
    let release = () => {};
    const held = new Promise<void>((go) => (release = go));
    await page.route("**/sites.json.gz*", async (route) => {
      await held;
      await route.continue().catch(() => undefined);
    });
    await fresh(page, "-96,38,2000");
    await page.waitForSelector(settled, { timeout: 90_000 });
    await page.locator(".nat-find input").fill("cushing tank farms");
    const early = await page.locator("#nat-found").innerText();
    if (!/Still loading the plants/.test(early)) failed.push(`before the plants have come, the search says ${early}`);
    release();
    await page.locator("#nat-found [data-hit]", { hasText: /Tank farm, Cushing, Oklahoma/ }).first().waitFor({ timeout: 30_000 })
      .catch(async () => failed.push(`what was typed before the plants came is answered with ${await page.locator("#nat-found").innerText()}`));
    await page.unroute("**/sites.json.gz*");
    await come();
    // Selma on Southern Natural Gas does most of its line's work. With it stopped, Elmore on the same line works harder until it gives all it is listed with, and the panel says so of a station that does and of no other.
    await page.goto(`${server.url.href}map/#at=-86.93091,32.52638,120`);
    await page.waitForSelector(settled, { timeout: 90_000 });
    await page.locator(".nat-map").focus();
    await page.keyboard.press("Enter");
    const panel = '[data-slot="side"]:not([hidden])', number = (s: string | undefined) => Number((s ?? "0").replace(/,/g, ""));
    const station = (await page.locator(panel).innerText()).replace(/\s+/g, " ");
    if (!/Compressor station Selma .* In Alabama, run by Southern Natural Gas.* Can give 33,320 hp from 3 compressors .* HIFLD compressor stations, with the power that EPA lists, 2023\./i.test(station)) failed.push(`Selma reads ${station.slice(0, 300)}`);
    const low = await page.locator(`${panel} [data-do="stop"]`).boundingBox(), box = await page.locator(panel).boundingBox();
    if (!low || !box || low.y + low.height > box.y + box.height) failed.push("a station's own stop button is out of sight on a desk's screen");
    const [, takes, all] = /Power it takes now\s+([\d,]+) hp(, all it has)?/.exec(await page.locator(panel).innerText()) ?? [], works = number(takes);
    if (works < 5000 || works > 33_320 || !all !== works < 0.999 * 33_320) failed.push(`a large station of 33,320 hp takes ${works}${all ?? ""}`);
    const comes = number(/ Pressure ([\d,]+) psi/.exec(station)?.[1]), leaves = number(/Sends the gas on at ([\d,]+) psi/.exec(station)?.[1]);
    if (!(comes > 100 && leaves > 1.05 * comes)) failed.push(`a large station takes gas in at ${comes} psi and sends it on at ${leaves}`);
    await page.click(`${panel} [data-do="stop"]`);
    const load = await page.waitForFunction((where) => /Taking up its load\s+(.+), ([\d,]+) hp more, all it has/.exec(document.querySelector<HTMLElement>(where)?.innerText ?? ""), panel, { timeout: 60_000 })
      .then((found) => found.jsonValue(), () => null);
    if (!/Elmore/.test(load?.[1] ?? "") || number(load?.[2]) < 5000 || number(load?.[2]) > works) failed.push(`with Selma stopped, ${load?.[0] ?? "no station takes up its load with all it has"}`);
    // Tarrant, near Birmingham on the same line, gives all it is listed with. Then two that opened since the older list: EPA's Devils River on Gulf Coast Express, and Bradshaw on Mountain Valley, whose permit gives its power.
    for (const [at, says] of [
      ["-86.76751,33.59361,120", /Compressor station Tarrant .* In Alabama, run by Southern Natural Gas.* Can give 12,050 hp from 8 compressors .* Power it takes now 12,050 hp, all it has /i],
      ["-100.80219,29.82835,120", /Compressor station Devils River .* In Texas, run by Gulf Coast Express.* Can give 55,400 hp from 2 compressors .* EPA’s greenhouse gas reports, 2023\./i],
      ["-80.53420,39.53208,120", /Compressor station Bradshaw .* In West Virginia, run by Mountain Valley Pipeline.* Can give 89,600 hp .* FERC’s permit for the line, 2017\./i],
    ] as const) {
      await fresh(page, at);
      await page.waitForSelector(settled, { timeout: 90_000 });
      await page.locator(".nat-map").focus();
      await page.keyboard.press("Enter");
      const reads = (await page.locator(panel).innerText()).replace(/\s+/g, " ");
      if (!says.test(reads) || !/Power it takes now [\d,]+ hp/.test(reads)) failed.push(`a new station reads ${reads.slice(0, 400)}`);
    }
    // Rockies Express in Indiana: the gas it told EIA that it took over the border with Ohio, beside what the map sends there.
    await fresh(page, "-85.3,39.47525,300");
    await page.waitForSelector(settled, { timeout: 90_000 });
    await page.locator(".nat-map").focus();
    await page.keyboard.press("Enter");
    const line = (await page.locator(panel).innerText()).replace(/\s+/g, " ");
    const sent = /Rockies Express Pipeline .* Sent from Ohio to Indiana, 2025 ([\d.]+) billion ft³ a day Reported On this map, fitted to that ([\d.]+) billion ft³ a day Simulated/i.exec(line);
    if (Number(sent?.[1]) !== 1.93 || Math.abs(Number(sent?.[2]) - 1.93) > 0.193) failed.push(`Rockies Express near Ohio reads ${line.slice(0, 500)}`);
    // What a company's lines can carry over a border: Mountain Valley has room to spare, and Natural Gas Pipeline's lines into Texas are full.
    for (const [at, says] of [
      ["-80.5727,37.3278,120", /Mountain Valley Pipeline .* Its lines (?:there|between Virginia and West Virginia) can carry 2\.00? billion ft³ a day Listed by EIA/i],
      ["-103.0268,33.8533,120", /Natural Gas Pipeline .* Its lines (?:there|between New Mexico and Texas) can carry 656 million ft³ a day, all in use now Listed by EIA/i],
    ] as const) {
      await fresh(page, at);
      await page.waitForSelector(settled, { timeout: 90_000 });
      await page.locator(".nat-map").focus();
      await page.keyboard.press("Enter");
      const reads = (await page.locator(panel).innerText()).replace(/\s+/g, " ");
      if (!says.test(reads)) failed.push(`at ${at}, where a border has only so much room, the panel reads ${reads.slice(0, 600)}`);
    }
    // Far out in the Gulf no trench is dug. Under the harbour at Memphis the dig moves along the line to the bank.
    const wet = async (at: string, picture: string) => {
      await stand(at);
      await page.waitForSelector(".nat-stand [data-view=hill]", { timeout: 60_000 });
      if (folder) {
        await page.click(".nat-stand [data-view=hill]");
        await page.waitForSelector(".nat-stand[data-trees]", { timeout: 60_000 });
        await page.screenshot({ path: join(folder, `${name}-${picture}.png`) });
      }
      const foot = await page.locator(".nat-stand-foot").innerText(), digs = await page.locator(".nat-stand [data-view=pipe]").count();
      await page.keyboard.press("Escape");
      await page.waitForSelector(".nat-stand", { state: "detached" });
      return { foot, digs };
    };
    // Some hours the USGS takes long to draw the water. So its real pictures are fetched on a first look, with a minute to
    // come, and the page is then given those: it is the page that is tested here.
    const pictures = new Map<string, Promise<Buffer | undefined>>(), tries = new Set<string>();
    let water: "given" | "cut off" | "all cut off" = "given", ready = 0;
    const picture = (url: string) => {
      if (!pictures.has(url)) pictures.set(url, page.request.get(url, { timeout: 60_000 }).then((r) => (r.ok() ? r.body() : undefined)).catch(() => undefined));
      return pictures.get(url)!;
    };
    await page.route("**/hydro.nationalmap.gov/**", async (route) => {
      const url = route.request().url();
      tries.add(url);
      // One picture fails and the next is never answered.
      if (water !== "given") return [...tries].indexOf(url) % 2 ? undefined : route.abort();
      const body = await picture(url);
      // By now the page may have given up on it.
      await (body ? route.fulfill({ body, contentType: "image/png", headers: { "access-control-allow-origin": "*" } }) : route.abort()).catch(() => undefined);
    });
    // The same water in ready-made tiles, which the page turns to when the service lets it down.
    await page.route("**/USGSHydroCached/**", (route) => {
      ready++;
      return water === "all cut off" ? route.abort() : route.continue();
    });
    const look = async (at: string) => {
      water = "given";
      // Where the dig moves, the page asks for more, but only once the first have come in time. So it looks until nothing new is asked for.
      for (let had = -1; had !== pictures.size; ) {
        had = pictures.size;
        await stand(at);
        await page.waitForSelector(".nat-stand [data-view=hill]", { timeout: 60_000 });
        await Promise.all(pictures.values());
      }
      const came = await Promise.all(pictures.values());
      if (!came.length || came.includes(undefined)) failed.push(`the USGS did not draw the water at ${at} in a minute, so what the page makes of it was not checked`);
      tries.clear();
      ready = 0;
    };
    await look("-93.1996,28.9129,60");
    const sea = await wet("-93.1996,28.9129,60", "sea");
    if (!/No aerial photograph covers this place/.test(sea.foot)) failed.push("the view does not say that no aerial photograph shows the open sea");
    if (!/on the bottom, under open water/.test(sea.foot) || sea.digs) failed.push(`a line under the open sea is shown with a trench: ${sea.foot.slice(-200)}`);
    water = "cut off";
    const river = await wet("-90.0927,35.0987,20", "river");
    if (tries.size < 2 || ready < 50) failed.push(`with ${tries.size} pictures of the water cut off, ${ready} tiles were asked for in their place`);
    water = "all cut off";
    const unknown = await wet("-90.0927,35.0987,20", "unknown");
    // In the marsh south of Houma the USGS has one shape for all of Terrebonne's estuary. The marshes in it are land.
    await look("-90.6902,29.3625,20");
    const marsh = await wet("-90.6902,29.3625,20", "marsh");
    await page.unroute("**/hydro.nationalmap.gov/**");
    await page.unroute("**/USGSHydroCached/**");
    if (!/nearest dry ground on it, \d+ feet along/.test(marsh.foot) || !marsh.digs) failed.push(`a line through a marsh in Louisiana has no dig on the marsh: ${marsh.foot.slice(-500)}`);
    if (!/The shores didn’t come this time/.test(unknown.foot) || /and shores from/.test(unknown.foot)) failed.push(`the view does not say that the shores are missing: ${unknown.foot.slice(-500)}`);
    if (/shores didn’t come/.test(river.foot) || !/and shores from/.test(river.foot)) failed.push(`shores from the ready-made tiles are not shown: ${river.foot.slice(-300)}`);
    if (/No aerial photograph/.test(river.foot)) failed.push("the view says that Memphis has no aerial photograph");
    if (!/nearest dry ground on it, \d+ feet along/.test(river.foot) || !river.digs) failed.push(`a dig under a river did not move to its bank: ${river.foot.slice(-400, -200)}`);
    await come();
    // There is no view without the ground's heights, and the page says that they are what is missing.
    await page.route("**/elevation-tiles-prod/**", (route) => route.abort());
    await stand("-106.878,48.632,300");
    await page.waitForSelector('[data-do="stand"]:not([aria-busy])', { timeout: 60_000 });
    const missing = await page.locator(word).innerText();
    if (!/The 3D view didn’t open: The ground’s heights didn’t download/.test(missing)) failed.push(`with no heights for the ground the page says ${missing || "nothing"}`);
    await freed("a 3D view that failed to open");
    await page.unroute("**/elevation-tiles-prod/**");
    // Browsers keep about sixteen WebGL contexts and drop the oldest, the map's own, when a page leaks them.
    for (let i = 0; i < 17; i++) {
      await page.click('[data-do="stand"]');
      await page.waitForSelector(".nat-stand [data-view=pipe]", { timeout: 60_000 });
      await page.keyboard.press("Escape");
      await page.waitForSelector(".nat-stand", { state: "detached" });
      await page.waitForSelector('[data-do="stand"]:not([aria-busy])');
      await freed(`visit ${i + 1} to the 3D view`);
    }
    for (way of ["late", "refused", "silent"] as const) {
      asks = 0;
      await stand("-96.55,38.42,300");
      await page.waitForSelector(".nat-stand [data-view=pipe]", { timeout: 60_000 });
      const laid = await page.waitForSelector(".nat-stand[data-sharp]", { timeout: way === "late" ? 20_000 : 7000 }).then(() => true, () => false);
      if (laid !== (way === "late")) failed.push(`a sharper photograph that was ${way} was ${laid ? "" : "not "}laid`);
      if (asks !== (way === "silent" ? 1 : 2)) failed.push(`a sharper photograph that was ${way} was asked for ${asks} times`);
      await page.keyboard.press("Escape");
      await page.waitForSelector(".nat-stand", { state: "detached" });
    }
    way = "comes";
    // The map's own photographs. Every fifth fails the first time, and the map asks again until it has them all.
    const tiles = new Map<string, number>(), planted = new Set<string>(), had = new Set<string>();
    page.on("requestfinished", (r) => had.add(r.url()));
    await page.route(PHOTOGRAPH, (route) => {
      const url = route.request().url(), times = (tiles.get(url) ?? 0) + 1;
      tiles.set(url, times);
      if (times > 1 || tiles.size % 5) return route.continue();
      planted.add(url);
      return route.abort();
    });
    await fresh(page, "-98.53,43.87,40");
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    await page.waitForTimeout(3000);
    await come();
    const never = [...planted].filter((url) => !had.has(url));
    if (planted.size < 3 || never.length) failed.push(`of ${planted.size} photographs of the map that failed once, ${never.length} never came: ${never.join(" ")}`);
    await page.unroute(PHOTOGRAPH);
    // Woods north of Houston. Every fifth photograph fails the first time it is asked for, and then one fails every time.
    const asked = new Map<string, number>();
    let broken = "";
    await page.route("**/USGSImageryOnly/MapServer/tile/16/**", (route) => {
      const url = route.request().url(), times = (asked.get(url) ?? 0) + 1;
      if (!asked.has(url) && asked.size === 12) broken ||= url;
      asked.set(url, times);
      return (times === 1 && asked.size % 5 === 0) || (again && url === broken) ? route.abort() : route.continue();
    });
    let again = false;
    const open = async () => {
      await page.waitForSelector(".nat-stand[data-trees]", { timeout: 60_000 });
      const box = page.locator(".nat-stand");
      return { trees: Number(await box.getAttribute("data-trees")), foot: await box.innerText() };
    };
    await stand("-95.2,30.1,300");
    const first = await open();
    if (first.trees < 10_000) failed.push(`only ${first.trees} trees grew in the woods north of Houston`);
    if (/photographs didn’t come/.test(first.foot)) failed.push("a photograph that failed once was not asked for again");
    if (folder) await page.screenshot({ path: join(folder, `${name}-woods.png`) });
    again = true;
    await page.keyboard.press("Escape");
    await page.waitForSelector('[data-do="stand"]:not([aria-busy])');
    await stand("-95.2,30.1,300");
    if (!/coarser ones stand in/.test((await open()).foot)) failed.push("the view doesn’t say that a photograph is missing");
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });
    if (await page.evaluate(() => (document.querySelector(".nat-map") as HTMLCanvasElement).getContext("webgl2")!.isContextLost())) failed.push("opening the 3D view 17 times cost the map its graphics");
  } catch (e) {
    failed.push(told(e));
  }
  console.log(`${name}: ${failed.length ? "FAILED" : "passed"} with no WebGL2, under the sea and a river, 17 visits to the 3D view, and photographs that failed`);
  for (const f of failed) console.log(`  ${f}`);
  await context.close();
  return failed.length;
}

let bad = 0;
await Promise.all(
  KINDS.filter(([kind]) => !only || only.includes(kind)).map(async ([kind, type, launch]) => {
    const browser = await type.launch(launch);
    for (const [size, width, height] of SIZES) {
      // Counted after the wait. Adding straight onto an awaited call drops what the other browsers added meanwhile.
      const failed = await pass(browser, `${kind}-${size}`, width, height);
      bad += failed;
    }
    const odd = await corners(browser, kind);
    bad += odd;
    await browser.close();
  }),
);
await server.stop(true);
process.exit(bad ? 1 : 0);

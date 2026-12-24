/**
 * Uses the national map as a reader would, in three browsers and two sizes: bun scripts/national/browse.ts [folder]
 *
 * Runs on the built site in out/. Each pass finds a company, picks a line, shuts it, lets the solver run on, puts it back
 * and stands beside it in 3D. With a folder, it leaves a picture of every stage there. Any page error fails the run.
 */
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Browser, type BrowserType, chromium, firefox, webkit } from "playwright-core";
import { serve } from "../../src/serve";

const root = resolve(import.meta.dir, "../..");
const folder = process.argv[2], only = process.env.ONLY?.split(",");
if (folder) mkdirSync(folder, { recursive: true });
const server = serve(join(root, "out"), 0);
const KINDS: [name: string, type: BrowserType, launch: Parameters<BrowserType["launch"]>[0]][] = [
  ["chrome", chromium, { channel: "chrome", args: ["--use-angle=metal"] }],
  ["safari", webkit, {}],
  ["firefox", firefox, { firefoxUserPrefs: { "webgl.force-enabled": true } }],
];
const SIZES: [name: string, width: number, height: number][] = [["desk", 1440, 900], ["phone", 390, 844]];

async function pass(browser: Browser, name: string, width: number, height: number) {
  const failed: string[] = [], phone = width < 600;
  const page = await (await browser.newContext({ viewport: { width, height }, hasTouch: phone })).newPage();
  page.on("pageerror", (e) => failed.push(`page error: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") failed.push(`console: ${m.text().slice(0, 200)}`);
  });
  const need = (what: string, ok: boolean) => {
    if (!ok) failed.push(what);
  };
  const shot = async (stage: string) => {
    if (folder) await page.screenshot({ path: join(folder, `${name}-${stage}.png`) });
  };
  const text = (slot: string) => page.locator(`[data-slot="${slot}"]`).innerText();
  const share = async () => parseFloat(await text("served"));
  try {
    await page.goto(`${server.url.href}map/`);
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    const solved = await page.locator("[data-national]").getAttribute("data-solved");
    await page.waitForTimeout(2500);
    await shot("1-country");
    need("the page is wider than the screen", await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1));

    await page.locator(".nat-find input").fill("panhandle eastern");
    await page.waitForSelector("#nat-found [data-hit]");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(1800);
    await shot("2-company");

    // Safari reports a download cut off by leaving the page as an error of the page's.
    await page.waitForLoadState("networkidle");
    // Northern Border in Montana, a trunk line from Canada with no other line within 12 km.
    await page.goto(`${server.url.href}map/#at=-106.878,48.632,300`);
    await page.reload();
    await page.waitForSelector("[data-national][data-solved]", { timeout: 90_000 });
    await page.locator(".nat-map").focus();
    await page.keyboard.press("Enter");
    await page.waitForSelector('[data-slot="side"]:not([hidden]) [data-do="shut"]', { timeout: 5000 });
    need("the picked line shows a pressure", /psi/.test(await text("side")));
    await shot("3-picked");
    await page.click('[data-do="shut"]');
    await page.locator('[data-do="shut"]').evaluate((b) => (b as HTMLElement).focus());
    const button = await page.locator('[data-do="shut"]').elementHandle();
    await page.waitForFunction(() => /(\d+ d )?[\d.]+ h/.test(document.querySelector('[data-slot="hours"]')?.textContent ?? "") && parseFloat(document.querySelector('[data-slot="hours"]')!.textContent!) >= 2, undefined, { timeout: 90_000 });
    need("the shut line says so", /None: shut/.test(await text("side")));
    // A panel rebuilt with every step loses clicks and the keyboard's place.
    need("the buttons stay put while the network runs", await button!.evaluate((b) => b.isConnected && document.activeElement === b));
    const held = await share();
    need(`deliveries read ${held}%`, held > 50 && held <= 100);
    await shot("4-shut");
    await page.click('[data-do="reset"]');
    await page.waitForFunction(() => document.querySelector<HTMLElement>('[data-slot="clock"]')!.hidden);
    need("the line opens again", !/None: shut/.test(await text("side")));

    await page.click('[data-do="stand"]');
    await page.waitForSelector(".nat-stand [data-view=pipe]", { timeout: 60_000 });
    await page.waitForTimeout(4000);
    await shot("5-pipe");
    await page.click(".nat-stand [data-view=air]");
    await page.waitForTimeout(1200);
    await shot("6-air");
    need("the 3D view gives a gas speed", /mph/.test(await page.locator(".nat-stand").innerText()));
    await page.keyboard.press("Escape");
    await page.waitForSelector(".nat-stand", { state: "detached" });
    console.log(`${name}: ${failed.length ? "FAILED" : "passed"}, solved in ${solved} ms, ${held}% delivered after two hours shut`);
  } catch (e) {
    failed.push(e instanceof Error ? e.message.split("\n")[0]! : String(e));
    await shot("failed").catch(() => undefined);
    console.log(`${name}: FAILED`);
  }
  for (const f of new Set(failed)) console.log(`  ${f}`);
  await page.context().close();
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
    await browser.close();
  }),
);
await server.stop(true);
process.exit(bad ? 1 : 0);

/**
 * Photographs the built site in Chrome for its still images:
 *   media/share/<id>.jpg, <id>-wide.jpg      link previews at 1200x630 and 1200x600, built around a live figure
 *   media/line.webp, media/line-phone.webp   the opening scene, shown until WebGL starts or where it can't
 *   static/apple-touch-icon.png              the icon at 180 px
 *
 *   bun run build && bun src/share.ts [home chapter-id ... poster icon] && bun run build
 *
 * A preview is laid over the running page and borrows a figure from it, so a card shows the same
 * numbers as the site. `ART` says which figure, and what to do to it first.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium, type Browser, type Page } from "playwright-core";
import { chapters } from "./content";
import { crates, plannedCrates, questions, refusals, sources, totals } from "./data";
import { mark } from "./layout";
import { escape, grouped, title } from "./parts";
import { serve } from "./serve";

const root = resolve(import.meta.dir, "..");
const only = new Set(process.argv.slice(2));
const wanted = (id: string) => !only.size || only.has(id);
const server = serve(join(root, "out"), 0);
const base = server.url.href;
const into = join(root, "media/share");
mkdirSync(into, { recursive: true });
const browser: Browser = await chromium.launch({ channel: "chrome", args: ["--use-angle=metal"] });

/* ---------- Link previews ---------- */

interface Art {
  /** The element to borrow, how wide to lay it out, and how much to enlarge it. */
  take: string;
  width: number;
  zoom: number;
  /** What to hide or restyle inside it. */
  css: string;
  /** The chapter's title again, where its lines need breaking by hand. */
  headline?: string;
  /** Up to three numbers, worded to make sense away from the page. */
  tiles: [value: string, label: string][];
  /** A label over the art. */
  extra?: string;
  /** Moves the figure into a telling state. */
  before?: (page: Page) => Promise<unknown>;
}

const ART: Record<string, Art> = {
  gap: {
    take: "#fig-handoffs",
    width: 1200,
    zoom: 0.9,
    tiles: [],
    css: "#art{left:54px;right:auto;top:auto;bottom:14px}#card .say{top:108px;width:1080px}#card h1{max-height:124px}.fig .seg,.fig .reader,.fig .row{display:none!important}",
  },
  evidence: {
    take: "#fig-refusals",
    headline: "Every answer\nsays *how\nit is known*.",
    width: 640,
    zoom: 1,
    tiles: [
      [String(refusals.length), "numbered reasons to refuse"],
      ["5 levels", "of evidence, from assumed to measured"],
      [String(sources.length), "public sources on record"],
    ],
    extra: '<p class="callout" style="--tone:#ff9466;left:104px;top:306px"><b>403</b>“No leak” from bad telemetry</p>',
    css: "#art{right:-76px;top:92px;bottom:auto;transform:perspective(1500px) rotateY(-14deg) rotateX(4deg)}.fig .finder,.fig aside,.fig h4{display:none!important}.matrix,.matrix [data-slot=grid]{display:block!important}.cells{grid-template-columns:repeat(19,1fr)!important;gap:5px!important;margin-bottom:5px}.cells button{min-height:0!important;background:color-mix(in srgb,var(--c) 58%,#0c1c20)}.cells button.on{background:var(--c)}#art .callout{z-index:2}",
  },
  rates: {
    take: "#fig-refund",
    width: 470,
    zoom: 1.12,
    tiles: [
      ["1 rounding", "in a ceiling, to $0.0001"],
      ["10⁻⁹", "error allowed on FERC’s index"],
      ["4 checks", "on each freight bill"],
    ],
    css: "#art{right:48px}.fig .controls{display:none!important}.fig .reads{grid-template-columns:1fr 1fr!important;margin-top:4px}.fig .reads>:last-child{display:none}.fig .reads>*{grid-column:auto!important}",
  },
  liquids: {
    take: "#fig-apportion",
    width: 470,
    zoom: 1.14,
    tiles: [
      ["7 shippers", "sharing a line that is full"],
      ["96 miles", "of four crudes, tracked"],
      ["1.11%", "sulfur, blended by mass"],
    ],
    css: "#art{right:44px}.fig .controls,.fig .reads{display:none!important}",
  },
  "gas-day": {
    take: "#gas-day .panel",
    width: 500,
    zoom: 1.06,
    tiles: [
      ["23 hours", "in the gas day of March 13, 2027"],
      ["±0 Dth", "between the shares and the meter"],
      ["3 causes", "that one leftover can’t tell apart"],
    ],
    css: ".panel footer{display:none}",
  },
  books: {
    take: "#books .panel",
    headline: "Trace a correction\n*through every\naccount it touched*.",
    width: 470,
    zoom: 1.13,
    tiles: [
      ["3 entries", "behind one $5 correction"],
      ["5 figures", "moved by one invoice"],
      ["0 edits", "to what was already posted"],
    ],
    css: ".panel footer{display:none}.ripple{padding-bottom:1.3rem}",
  },
  agents: {
    take: "#fig-release",
    headline: "Built for AI agents,\nwith *people\nsigning off*.",
    width: 530,
    zoom: 1,
    tiles: [
      ["1 shape", "for every response"],
      [String(questions.length), "saved questions with recipes"],
      ["10 claims", "it can never make"],
    ],
    css: ".fig .stackit,.fig [data-slot=digest]{display:none!important}.fig .split{display:block!important}.fig .prints{gap:14px 26px!important}.fig .prints small{font-size:18px;font-weight:600;color:var(--soft)}.fig .prints p{font-size:19px}.fig .prints .flag{font-size:16px}",
    before: async (page) => {
      await page.locator("#fig-release [data-do=approve]").click();
      const draft = page.locator("#fig-release textarea");
      await draft.fill((await draft.inputValue()).replace("25,000", "26,000"));
    },
  },
  gym: {
    take: "#fig-desk",
    width: 530,
    zoom: 1.02,
    tiles: [
      ["7 days", "to try on the gas desk"],
      ["4 scores", "side by side, never netted"],
      ["30 years", "simulated, planned for 2029"],
    ],
    css: ".fig .desk-side{display:none!important}.fig .desk{display:block!important}.fig .column{height:285px!important}.fig .legend{margin-top:14px;font-size:15px}",
    before: async (page) => {
      for (let day = 0; day < 6; day++) await page.locator("#fig-desk [data-do=lock]").click();
    },
  },
  status: {
    take: "#fig-crates",
    width: 1040,
    zoom: 1.04,
    tiles: [
      [`${crates.length} of ${plannedCrates}`, "planned crates written"],
      [grouped(totals.tests), "tests in them"],
      ["0 closed", "release gates so far"],
    ],
    css: "#art{left:592px;right:auto;top:112px;-webkit-mask-image:linear-gradient(90deg,#000 44%,transparent 62%)}.fig .about{display:none!important}",
  },
};

const card = (o: { eyebrow: string; headline: string; extra?: string; tiles: [value: string, label: string][] }) =>
  `<div class="topo"></div><div id="art">${o.extra ?? ""}</div><div class="shade"></div><i class="tick"></i><i class="tick"></i>
<header><div class="brand">${mark}<span>FrankenPipelines</span></div><code>franken-pipelines.com</code></header>
<div class="say"><p class="eyebrow">${escape(o.eyebrow)}</p><h1${o.headline.includes("\n") ? ' style="white-space:nowrap"' : ""}>${title(o.headline.replaceAll("\n", "¶")).replaceAll("¶", "<br>")}</h1></div>
${o.tiles.length ? `<ul class="nums">${o.tiles.map(([value, label]) => `<li><b>${value}</b><span>${escape(label)}</span></li>`).join("")}</ul>` : ""}<i class="spectrum"></i>`;

const CSS = `
html{overflow:hidden!important}body>*:not(#card):not(main),main>*:not(.hero){display:none!important}
#card{position:fixed;inset:0;z-index:99;overflow:hidden;font-size:16px;background:radial-gradient(760px 520px at 0 0,color-mix(in srgb,var(--chapter) 20%,transparent),transparent 72%),radial-gradient(820px 560px at 100% 60%,color-mix(in srgb,var(--chapter) 13%,transparent),transparent 72%),var(--ink)}
#card .topo{opacity:.3;z-index:0}
#card .shade{position:absolute;inset:0;pointer-events:none}
#card>header{position:absolute;inset:40px 60px auto;display:flex;justify-content:space-between;align-items:center;height:48px;padding:0}
#card .brand{display:flex;align-items:center;gap:14px;font-size:27px;font-weight:720;letter-spacing:-.035em}#card .mark{width:52px;height:auto}
#card>header code{padding:9px 17px 10px;border:1px solid var(--line-3);border-radius:12px;background:rgb(4 11 13/.82);font-size:19px;color:var(--text)}
#card .say{position:absolute;left:60px;top:124px;width:512px}
#card .eyebrow{font-size:18px;letter-spacing:.16em;color:var(--chapter);margin:0 0 20px}
#card h1{margin:0;max-height:292px;font-weight:800;font-size:76px;line-height:1.0;letter-spacing:-.055em;text-wrap:balance;color:#fff}
#card h1 .g{display:inline;background:linear-gradient(100deg,var(--chapter),color-mix(in srgb,var(--chapter) 55%,#fff));-webkit-background-clip:text;background-clip:text;color:transparent;padding-right:.07em;margin-right:-.07em;-webkit-box-decoration-break:clone;box-decoration-break:clone}
#card .nums{position:absolute;left:60px;width:512px;bottom:38px;display:flex;gap:10px;list-style:none;margin:0;padding:0}
#card .nums li{flex:1 1 0;padding:12px 14px 14px;border:1px solid color-mix(in srgb,var(--c,var(--chapter)) 34%,var(--line));border-radius:15px;background:linear-gradient(165deg,color-mix(in srgb,var(--c,var(--chapter)) 12%,rgb(7 19 22/.95)),rgb(7 19 22/.93) 75%)}
#card .nums b{display:block;font-size:31px;line-height:1.1;font-weight:790;letter-spacing:-.05em;color:var(--c,var(--chapter));font-variant-numeric:tabular-nums;white-space:nowrap}
#card .nums span{display:block;margin-top:2px;font-size:16px;line-height:1.25;color:var(--soft);text-wrap:balance}
#card .spectrum{position:absolute;inset:auto 0 0;height:7px;background:linear-gradient(90deg,#ffe04a,#52e0a4,#3fd9c7,#86b6ff,#b8a1ff,#ff86b8,#ff9466,#ffb547)}
#card .tick{position:absolute;top:20px;width:20px;height:20px;border:solid var(--line-3);border-width:1.5px 0 0 1.5px;left:22px}#card .tick+.tick{left:auto;right:22px;border-width:1.5px 1.5px 0 0}
#art{position:absolute;right:56px;top:108px;bottom:34px;display:grid;align-content:center}
#art .callout{position:absolute;display:flex;align-items:center;gap:10px;padding:9px 11px 9px 15px;border:1px solid color-mix(in srgb,var(--tone) 60%,transparent);border-radius:12px;background:rgb(4 12 14/.94);box-shadow:0 18px 40px -8px #000;font-size:19px;font-weight:600;color:#fff;white-space:nowrap}#art .callout b{font-family:var(--mono);color:var(--tone)}
#art .reveal,#art .fig{opacity:1!important;transform:none!important}
#art .fig{margin:0;padding:0;border:0;background:none;box-shadow:none}#art .fig::before,#art .fig::after{content:none}
#art .fig-head,#art figcaption{display:none!important}#art .fig-body{min-height:0!important;padding:0!important}
`;

/** Shrinks a headline until it fits the room it has. */
const fit = (page: Page) =>
  page.evaluate(() => {
    const h = document.querySelector<HTMLElement>("#card h1")!;
    const room = parseFloat(getComputedStyle(h).maxHeight);
    for (let size = 76; size > 40 && (h.scrollHeight > room || h.scrollWidth > h.clientWidth); size -= 1) h.style.fontSize = `${size}px`;
  });

/** Photographs at twice the size and scales down, which draws thin lines and small type more cleanly. */
async function shoot(page: Page, id: string, height: number) {
  await page.setViewportSize({ width: 1200, height });
  // A panel has a visible edge, so it has to clear the address above it and the stripe below.
  await page.evaluate(() => {
    const [slot, panel] = [document.querySelector<HTMLElement>("#art"), document.querySelector<HTMLElement>("#art > .panel")];
    if (!slot || !panel) return;
    for (let zoom = Number(slot.style.zoom); zoom > 0.6 && panel.getBoundingClientRect().height > innerHeight - 138; zoom -= 0.01) slot.style.zoom = zoom.toFixed(2);
  });
  await page.waitForTimeout(500);
  if (/NaN|undefined|Infinity/.test(await page.locator("body").innerText())) throw Error(`${id} shows a number that isn’t one`);
  const large = (await page.screenshot({ type: "png" })).toString("base64");
  const small = await page.evaluate(
    async ([src, h]) => {
      const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${src}`)).blob());
      const canvas = new OffscreenCanvas(1200, h);
      const pen = canvas.getContext("2d")!;
      pen.imageSmoothingQuality = "high";
      pen.drawImage(image, 0, 0, 1200, h);
      const bytes = new Uint8Array(await (await canvas.convertToBlob({ type: "image/jpeg", quality: 0.9 })).arrayBuffer());
      let text = "";
      for (const b of bytes) text += String.fromCharCode(b);
      return btoa(text);
    },
    [large, height] as const,
  );
  const jpg = Buffer.from(small, "base64");
  writeFileSync(join(into, `${id}.jpg`), jpg);
  console.log(`share/${id}.jpg ${(jpg.length / 1024).toFixed(0)} KB`);
}
const both = async (page: Page, id: string) => {
  await shoot(page, id, 630);
  await shoot(page, `${id}-wide`, 600);
};

async function open() {
  const page = await browser.newPage({ viewport: { width: 1200, height: 900 }, deviceScaleFactor: 2 });
  // The gas desk draws its weather at random; a fixed seed gives every run the same week.
  await page.addInitScript(() => {
    let seed = 20270313;
    crypto.getRandomValues = <T extends ArrayBufferView | null>(into: T) => {
      if (into instanceof Uint32Array) for (let i = 0; i < into.length; i++) into[i] = seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      return into;
    };
  });
  await page.goto(base, { waitUntil: "load" });
  return page;
}

async function chapterCard(c: (typeof chapters)[number], i: number) {
  const art = ART[c.id];
  if (!art) throw Error(`No share art for ${c.id}`);
  const page = await open();
  await page.locator(art.take).first().scrollIntoViewIfNeeded();
  if (art.take.startsWith("#fig-")) await page.waitForSelector(`${art.take}[data-ready]`);
  await art.before?.(page);
  const html = card({
    eyebrow: c.label,
    headline: art.headline ?? c.title,
    extra: art.extra,
    tiles: art.tiles,
  });
  await page.evaluate(
    ({ html, colour, take, width, zoom, n }) => {
      const el = document.createElement("div");
      el.id = "card";
      el.style.cssText = `--chapter:${colour};--n:${n}`;
      el.innerHTML = html;
      const slot = el.querySelector<HTMLElement>("#art")!;
      slot.style.cssText = `width:${width}px;zoom:${zoom}`;
      slot.append(document.querySelector(take)!);
      document.body.append(el);
    },
    { html, colour: c.colour, take: art.take, width: art.width, zoom: art.zoom, n: i },
  );
  await page.addStyleTag({ content: `${CSS}main{display:none!important}${art.css}` });
  await fit(page);
  await page.waitForTimeout(700);
  await both(page, c.id);
  await page.close();
}

async function homeCard() {
  const page = await open();
  await page.setViewportSize({ width: 1200, height: 630 });
  await page.waitForSelector("[data-hero][data-live]");
  // Station 3 is down and the delivery meter is off, so the readings are known in different ways.
  for (const n of [1, 2]) await page.locator(`.console .toggles > :nth-child(${n})`).click();
  const html = card({
    eyebrow: "Rates to refunds",
    headline: "Pipeline numbers\nthat *show\ntheir work*.",
    tiles: [
      [String(refusals.length), "reasons to refuse"],
      [String(questions.length), "saved questions"],
      [String(sources.length), "public sources"],
      [String(crates.length), "Rust crates"],
      [grouped(totals.tests), "tests"],
    ],
  });
  await page.evaluate((html) => {
    const el = document.createElement("div");
    el.id = "card";
    el.style.cssText = "--chapter:#ffe04a";
    el.innerHTML = html;
    document.body.append(el);
  }, html);
  await page.addStyleTag({
    content: `${CSS}#card{background:none}#card .topo{display:none}#card .shade{background:linear-gradient(90deg,var(--ink) 8%,rgb(4 11 13/.7) 34%,transparent 56%),linear-gradient(transparent 62%,rgb(4 11 13/.85) 92%)}
.hero-copy,.console-wrap{display:none!important}.hero{min-height:0!important;height:100vh!important;padding:0!important}.scene{position:absolute!important;inset:44px -46px -44px 46px!important;height:auto!important;margin:0!important}.scene::after{content:none!important}
.pin{font-size:19px}.pin[data-cell="48"]{display:none}.pin[data-cell="36"]>div{left:auto;right:-.75rem}#card .say{width:660px}#card h1{font-size:84px}#card .nums{width:auto;right:60px}#card .nums li{flex:1 1 auto}#card .nums b{font-size:38px}#card .nums span{font-size:18px}#card h1 .g{background-image:linear-gradient(95deg,#ffe04a,#52e0a4 35%,#3fd9c7 60%,#6aa0ff)}
#card .nums li:nth-child(1){--c:#ff7474}#card .nums li:nth-child(2){--c:#b8a1ff}#card .nums li:nth-child(3){--c:#3fd9c7}#card .nums li:nth-child(4){--c:#ffe04a}#card .nums li:nth-child(5){--c:#52e0a4}`,
  });
  await page.waitForTimeout(6000);
  await both(page, "home");
  await page.close();
}

/* ---------- Posters and the icon ---------- */

async function poster(name: string, width: number, height: number) {
  const phone = width < 700;
  const page = await browser.newPage({ viewport: { width, height: height + (phone ? 900 : 0) }, deviceScaleFactor: phone ? 2 : 1 });
  await page.goto(base, { waitUntil: "load" });
  await page.waitForSelector("[data-hero][data-live]");
  await page.addStyleTag({
    content: `.hero-copy,.console-wrap,.top,.poster,.facts,.pin{display:none!important}.scene::after{content:none!important}.hero{min-height:0!important;height:${height}px;padding:0!important}.scene{height:${height}px!important;margin:0!important;mask-image:none!important;-webkit-mask-image:none!important}`,
  });
  await page.waitForTimeout(1500);
  const png = join(tmpdir(), `fpline-${name}.png`);
  writeFileSync(png, await page.locator(".scene").screenshot({ type: "png" }));
  await page.close();
  const file = join(root, "media", `${name}.webp`);
  const code = await Bun.spawn(["cwebp", "-quiet", "-q", "72", png, "-o", file]).exited;
  if (code) throw Error("cwebp failed");
  console.log(`${name}.webp ${(readFileSync(file).length / 1024).toFixed(0)} KB`);
}

async function icon() {
  const page = await browser.newPage({ viewport: { width: 180, height: 180 } });
  await page.setContent(`<style>*{margin:0}body{background:#0a1b1f}svg{display:block;width:180px;height:180px}</style>${readFileSync(join(root, "static/icon.svg"), "utf8")}`);
  await page.screenshot({ path: join(root, "static/apple-touch-icon.png") });
  await page.close();
}

const jobs: (() => Promise<unknown>)[] = [];
if (wanted("home")) jobs.push(homeCard);
if (wanted("poster")) jobs.push(() => poster("line", 1600, 1000), () => poster("line-phone", 390, 352));
if (wanted("icon")) jobs.push(icon);
chapters.forEach((c, i) => wanted(c.id) && jobs.push(() => chapterCard(c, i)));
// A few pages at a time: each one runs the whole site.
const next = async (): Promise<void> => {
  const job = jobs.shift();
  if (!job) return;
  await job();
  return next();
};
await Promise.all([next(), next(), next()]);
await browser.close();
server.stop(true);

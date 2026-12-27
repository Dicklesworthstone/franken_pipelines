/**
 * Makes the site's still images in Chrome:
 *   media/share/<id>.jpg, <id>-wide.jpg      link previews at 1200x630 and 1200x600
 *   media/line.webp, media/line-phone.webp   the opening scene, shown until WebGL starts or where it can't
 *   static/apple-touch-icon.png              the icon at 180 px
 *
 *   bun run build && bun src/share.ts [home chapter-id ... poster icon] && bun run build
 *
 * A preview is a photograph of the model company, framed for the card, with the chapter's title, the
 * same pinned readings the chapter opens on, and three numbers. The type comes from the built site.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium, type Browser, type Page } from "playwright-core";
import type { Mark, Shot } from "./client/world";
import { chapters } from "./content";
import { crates, refusals, totals } from "./data";
import { mark } from "./layout";
import { miles } from "./national/page";
import { escape, flag, grouped, type Pinned, title } from "./parts";
import { cli } from "./panels";
import { PHOTOS, studio } from "./places";
import { serve } from "./serve";

const root = resolve(import.meta.dir, "..");
const only = new Set(process.argv.slice(2));
const wanted = (id: string) => !only.size || only.has(id);
const server = serve(join(root, "out"), 0);
const base = server.url.href;
const into = join(root, "media/share");
mkdirSync(into, { recursive: true });
const browser: Browser = await chromium.launch({ channel: "chrome", args: ["--use-angle=metal"] });
const room = await studio(browser);

/* ---------- Link previews ---------- */

interface Card {
  id: string;
  colour: string;
  eyebrow: string;
  /** Lines are broken by hand; one phrase is picked out, as in a chapter title. */
  headline: string;
  place: keyof typeof PHOTOS;
  /** Where from, if not from the place's own view. */
  shot?: Shot;
  shift?: number;
  rise?: number;
  pins: (Omit<Pinned, "known" | "tag"> & { known?: Pinned["known"]; tag?: string; colour?: string })[];
  /** Up to three numbers, worded to make sense away from the page. */
  tiles: [value: string, label: string][];
  css?: string;
}

const COPY: Record<string, { headline: string; tiles: Card["tiles"]; shift?: number; rise?: number }> = {
  filings: {
    headline: "FERC’s review of 196 oil pipelines,\nmatched to *all 15 digits*.",
    tiles: [],
  },
  evidence: {
    rise: 0.11,
    headline: "Every answer\nsays *how\nit is known*.",
    tiles: [
      [String(refusals.length), "numbered reasons to stop an answer"],
      ["5 levels", "of evidence, from assumed to measured"],
      ["0 ≠ 0", "nothing found, and nobody looked"],
    ],
  },
  rates: {
    headline: "Check a rate\nbefore you *pay it\nor file it*.",
    tiles: [
      ["$6.1394", "FERC’s own worked example, reproduced"],
      ["4 checks", "on every freight bill"],
      ["1 date", "when a refund outgrows its reserve"],
    ],
  },
  liquids: {
    headline: "Share a full\noil line *by the\nfiled rule*.",
    tiles: [
      ["7 shippers", "sharing a line that is full"],
      ["96 miles", "of four crudes, with every arrival time"],
      ["1.11%", "sulfur by mass; by volume you’d get 1.00%"],
    ],
  },
  "gas-day": {
    rise: 0,
    headline: "Close the\ngas day *to\nthe meter*.",
    tiles: [
      ["23 hours", "in the gas day of March 13, 2027"],
      ["±0 Dth", "between the shippers’ shares and the meter"],
      ["5 cycles", "of nominations, with every deadline"],
    ],
  },
  books: {
    shift: 0.27,
    headline: "Trace a correction\n*through every\naccount it touched*.",
    tiles: [
      ["3 entries", "behind one $5 correction"],
      ["5 figures", "moved by one invoice"],
      ["0 edits", "to what was already posted"],
    ],
  },
  agents: {
    rise: 0,
    headline: "Built for AI agents,\nwith *people\nsigning off*.",
    tiles: [
      [`${cli.total}`, "commands, with the real parser live on the site"],
      ["1 shape", "of JSON for answers, plans and refusals"],
      ["64 digits", "tie an approval to its exact words"],
    ],
  },
  gym: {
    headline: "A pipeline company\nthat *exists only\nin software*.",
    tiles: [
      ["7 days", "to try on the gas desk"],
      ["1 seal", "proves you called the index first"],
      ["Spring 2027", "when Hydrotest opens to agents"],
    ],
  },
  engine: {
    rise: 0,
    headline: "Built in Rust,\nin pieces you\n*can use alone*.",
    tiles: [
      [String(crates.length), "crates, with no unsafe code"],
      // Rounded down, because the exact count changes with nearly every commit and a card is not redrawn as often.
      [`${grouped(Math.floor(totals.tests / 100) * 100)}+`, "tests, FERC’s own answers among them"],
      ["In your browser", "the same code, as WebAssembly"],
    ],
  },
};

const home: Card = {
  id: "home",
  colour: "#ffe04a",
  eyebrow: "FERC’s own answers, rerun in your browser",
  headline: "Pipeline numbers\nthat *show their work*.",
  place: "meter",
  shot: { eye: [0.6, 1.62, 1.95], look: [-0.02, 1.2, 0], fov: 38 },
  shift: 0.13,
  rise: -0.17,
  pins: [],
  tiles: [],
  css: "#card .say{width:1080px;top:112px}#card h1{font-size:90px;max-height:190px}#card .shade{background:linear-gradient(rgb(4 11 13/.93),rgb(4 11 13/.72) 36%,transparent 62%),linear-gradient(transparent 86%,rgb(4 11 13/.6))}#card h1 .g{background-image:linear-gradient(95deg,#ffe04a,#52e0a4 35%,#3fd9c7 60%,#6aa0ff)}",
};

const cards: Card[] = [
  home,
  ...chapters.map((c): Card => {
    const words = COPY[c.id];
    if (!words) throw Error(`No share card for ${c.id}`);
    return { rise: 0.07, id: c.id, colour: c.colour, eyebrow: c.label, place: c.place.name, pins: c.place.pins, ...words };
  }),
];

const markup = (c: Card, image: string, at: (m: string) => readonly [number, number]) =>
  `<img class="back" src="${image}" alt=""><div class="shade"></div>
${c.pins
  .map((p) => {
    const [left, top] = at(p.mark);
    return `<div class="pin" data-kind="${p.known ?? "measured"}" style="left:${left * 100}%;top:${top * 100}%${p.colour ? `;--tone:${p.colour}` : ""}"><i></i><div><small>${escape(p.label)}</small><b>${escape(p.value)}</b>${p.known && p.tag ? flag(p.known, p.tag) : ""}</div></div>`;
  })
  .join("")}
<header><div class="brand">${mark}<span>FrankenPipelines</span></div><code>franken-pipelines.com</code></header>
<div class="say"><p class="eyebrow">${escape(c.eyebrow)}</p><h1>${title(c.headline.replaceAll("\n", "¶")).replaceAll("¶", "<br>")}</h1></div>
${c.tiles.length ? `<ul class="nums">${c.tiles.map(([value, label]) => `<li><b>${value}</b><span>${escape(label)}</span></li>`).join("")}</ul>` : ""}<i class="spectrum"></i>`;

const CSS = `
html{overflow:hidden!important}body>*:not(#card){display:none!important}
#card{position:fixed;inset:0;z-index:99;overflow:hidden;font-size:16px;background:var(--ink)}
#card .back{position:absolute;inset:0;width:100%;height:100%;filter:saturate(1.08)}
#card .shade{position:absolute;inset:0;background:linear-gradient(90deg,rgb(4 11 13/.95) 6%,rgb(4 11 13/.74) 32%,rgb(4 11 13/.12) 56%,transparent 66%),linear-gradient(rgb(4 11 13/.8),transparent 24%),linear-gradient(transparent 66%,rgb(4 11 13/.88)),radial-gradient(640px 460px at 0 46%,color-mix(in srgb,var(--chapter) 26%,transparent),transparent 74%)}
#card>header{position:absolute;inset:36px 60px auto;display:flex;justify-content:space-between;align-items:center;height:52px;padding:0}
#card .brand{display:flex;align-items:center;gap:15px;font-size:31px;font-weight:740;letter-spacing:-.035em;color:#fff}#card .mark{width:60px;height:auto}
#card>header code{padding:9px 17px 10px;border:1px solid var(--line-3);border-radius:12px;background:rgb(4 11 13/.82);font-size:21px;color:var(--text)}
#card .say{position:absolute;left:60px;top:122px;width:660px}
#card .eyebrow{width:fit-content;font-size:20px;letter-spacing:.14em;color:var(--chapter);margin:0 0 16px}
#card h1{margin:0;max-height:262px;font-weight:800;font-size:82px;line-height:1.02;letter-spacing:-.055em;white-space:nowrap;color:#fff;text-shadow:0 2px 26px rgb(4 11 13/.75)}
#card h1 .g{display:inline;background:linear-gradient(100deg,var(--chapter),color-mix(in srgb,var(--chapter) 55%,#fff));-webkit-background-clip:text;background-clip:text;color:transparent;text-shadow:none;padding-right:.07em;margin-right:-.07em;-webkit-box-decoration-break:clone;box-decoration-break:clone}
#card .nums{position:absolute;inset:auto 60px 34px;display:grid;grid-template-columns:repeat(3,1fr);gap:14px;list-style:none;margin:0;padding:0}
#card .nums li{padding:13px 20px 16px;border:1px solid color-mix(in srgb,var(--chapter) 42%,var(--line));border-radius:18px;background:linear-gradient(165deg,color-mix(in srgb,var(--chapter) 15%,rgb(7 19 22/.93)),rgb(7 19 22/.92) 75%)}
#card .nums b{display:block;font-size:42px;line-height:1.12;font-weight:800;letter-spacing:-.05em;color:var(--chapter);font-variant-numeric:tabular-nums;white-space:nowrap}
#card .nums span{display:block;margin-top:2px;font-size:19px;line-height:1.25;color:var(--text);text-wrap:balance}
#card .spectrum{position:absolute;inset:auto 0 0;height:8px;background:linear-gradient(90deg,#ffe04a,#52e0a4,#3fd9c7,#86b6ff,#b8a1ff,#ff86b8,#ff9466,#ffb547)}
#card .pin{z-index:1;display:block}#card .pin>i{width:2px}
#card .pin>div{display:flex;align-items:center;gap:10px;padding:8px 11px 9px 15px;border-radius:14px;background:rgb(4 12 14/.92);border-color:color-mix(in srgb,var(--tone) 60%,transparent)}
#card .pin small{font-size:18px}#card .pin b{font:700 22px/1.2 var(--sans);letter-spacing:-.035em;color:#fff}#card .pin .flag{margin:0;font-size:15px;padding:4px 9px}
`;

/** The first chapter's card is its own chart: every pipeline in FERC's review, drawn by the page itself. */
const FIELD_CSS = `
#card .field{position:absolute;left:95px;top:148px;width:1010px;height:auto;clip-path:inset(21% 0 16% 0)}
#card .ends{position:absolute;inset:auto 64px 128px;display:flex;justify-content:space-between;font-size:19px;color:var(--soft)}
@media (max-height:610px){#card .field{left:122px;top:149px;width:955px}#card .answer{bottom:22px!important}#card .ends{bottom:118px}}
#card .shade{background:radial-gradient(760px 380px at 50% 62%,color-mix(in srgb,var(--chapter) 13%,transparent),transparent 74%),linear-gradient(rgb(4 11 13/.2),transparent 40%)}
#card .say{top:104px;width:1080px}#card h1{font-size:62px;max-height:136px;line-height:1.04}#card .eyebrow{display:none}
#card .answer{position:absolute;inset:auto 60px 30px;height:88px;display:flex;align-items:center;justify-content:space-between;padding:0 28px;border:1px solid color-mix(in srgb,var(--chapter) 45%,var(--line));border-radius:20px;background:rgb(5 15 17/.94)}
#card .answer small{display:block;font-size:17px;color:var(--soft)}
#card .answer b{display:block;font:700 33px/1.2 var(--mono);letter-spacing:-.045em;color:var(--measured)}
#card .answer p+p b{color:#fff}
#card .answer .match{font-size:23px;padding:9px 22px;align-self:center}
`;
async function field(page: Page) {
  const canvas = page.locator("#oil-index canvas");
  await page.locator("#oil-index").scrollIntoViewIfNeeded();
  await page.waitForSelector("#oil-index .fig[data-ready] .match.ok");
  await canvas.scrollIntoViewIfNeeded();
  await page.waitForTimeout(4500);
  const read = (slot: string) => page.locator(`#oil-index [data-slot=${slot}]`).innerText();
  return {
    image: await canvas.evaluate((c) => (c as HTMLCanvasElement).toDataURL("image/png")),
    answer: `<p class="ends"><span>← Cost per barrel-mile fell</span><span>rose →</span></p><div class="answer"><p><small>FrankenPipelines, in your browser</small><b>${(await read("ours")).replace(/\s/g, "")}</b></p><p><small>FERC’s published workbook</small><b>${await read("theirs")}</b></p><span class="match ok">${await read("match")}</span></div>`,
  };
}

/** Shrinks a headline until it fits the room it has. */
const fit = (page: Page) =>
  page.evaluate(() => {
    const h = document.querySelector<HTMLElement>("#card h1")!;
    const style = getComputedStyle(h);
    const room = parseFloat(style.maxHeight);
    for (let size = parseFloat(style.fontSize); size > 40 && (h.scrollHeight > room || h.scrollWidth > h.clientWidth); size -= 1) h.style.fontSize = `${size}px`;
  });

/**
 * Finds each pin's plate a spot clear of the type, the numbers and the other plates, by sliding it along,
 * lengthening its stalk or hanging it below its point. Returns the labels of any that had no room and were taken off.
 */
const settle = (page: Page) =>
  page.evaluate(() => {
    type Box = { x: number; y: number; r: number; b: number };
    const box = (r: DOMRect, pad = 10): Box => ({ x: r.left - pad, y: r.top - pad, r: r.right + pad, b: r.bottom + pad });
    const meet = (a: Box, b: Box) => a.x < b.r && b.x < a.r && a.y < b.b && b.y < a.b;
    const lines = document.createRange();
    lines.selectNodeContents(document.querySelector("#card h1")!);
    const taken = [
      ...[...lines.getClientRects()].map((r) => ({ x: r.left - 14, y: r.top + r.height * 0.16, r: r.right + 14, b: r.bottom - r.height * 0.04 })),
      ...[...document.querySelectorAll("#card .brand, #card > header code, #card .eyebrow, #card .nums li")].map((e) => box(e.getBoundingClientRect())),
    ];
    const out: string[] = [];
    for (const pin of document.querySelectorAll<HTMLElement>("#card .pin")) {
      const [stalk, plate] = [pin.querySelector<HTMLElement>("i")!, pin.querySelector<HTMLElement>("div")!];
      const at = pin.getBoundingClientRect();
      const { width, height } = plate.getBoundingClientRect();
      // A negative height hangs the plate below its point.
      const tries = [40, 58, 78, 24, 100, 126, -34, -52, 156, -76].flatMap((up, i) => Array.from({ length: 18 }, (_, n) => 0.06 + n * 0.05).map((along) => ({ up, along, cost: i * 2 + Math.abs(along - 0.3) * 3 })));
      const found = tries
        .sort((a, b) => a.cost - b.cost)
        .find(({ up, along }) => {
          const x = at.left - width * along;
          const y = up > 0 ? at.top - up - height : at.top - up;
          const here = { x, y, r: x + width, b: y + height };
          const post = { x: at.left - 2, y: Math.min(at.top, at.top - up), r: at.left + 2, b: Math.max(at.top, at.top - up) };
          return here.x > 30 && here.r < innerWidth - 24 && here.y > 24 && !taken.some((t) => meet(here, t) || meet(post, t));
        });
      if (!found) {
        out.push(plate.innerText.replaceAll("\n", " "));
        pin.remove();
        continue;
      }
      const [near, far] = found.up > 0 ? ["bottom", "top"] : ["top", "bottom"];
      Object.assign(stalk.style, { height: `${Math.abs(found.up) + 1}px`, [near]: "0", [far]: "auto", rotate: found.up > 0 ? "none" : "180deg" });
      Object.assign(plate.style, { [near]: `${Math.abs(found.up)}px`, [far]: "auto", left: `${-width * found.along}px`, right: "auto" });
      taken.push(box(plate.getBoundingClientRect(), 8));
    }
    return out;
  });

/** Photographs at twice the size and scales down, which draws thin lines and small type more cleanly. */
async function shoot(page: Page, id: string, height: number) {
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

async function preview(c: Card) {
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 2 });
  await page.goto(base, { waitUntil: "load" });
  const chart = c.id === "filings" ? await field(page) : undefined;
  await page.addStyleTag({ content: CSS + (chart ? FIELD_CSS : "") + (c.css ?? "") });
  for (const [name, height] of [
    [c.id, 630],
    [`${c.id}-wide`, 600],
  ] as const) {
    const back = await room.take({ ...PHOTOS[c.place]!, shot: c.shot, marks: c.pins.map((p) => p.mark as Mark), width: 2400, height: height * 2, shift: c.shift ?? 0.2, rise: c.rise, over: 1.5, type: "image/png" });
    await page.setViewportSize({ width: 1200, height });
    const html = chart
      ? markup({ ...c, pins: [] }, chart.image, (m) => back.marks[m as Mark]!).replace('class="back"', 'class="field"') + chart.answer
      : markup(c, `data:image/png;base64,${back.image.toString("base64")}`, (m) => back.marks[m as Mark]!);
    await page.evaluate(
      async ({ html, colour }) => {
        const el = document.querySelector("#card") ?? document.body.appendChild(document.createElement("div"));
        el.id = "card";
        el.setAttribute("style", `--chapter:${colour}`);
        el.innerHTML = html;
        await el.querySelector("img")!.decode();
        await document.fonts.ready;
      },
      { html, colour: c.colour },
    );
    await fit(page);
    for (const label of await settle(page)) console.warn(`${name}: no room for the pin “${label}”, so it is left out`);
    await shoot(page, name, height);
  }
  await page.close();
}

/** The national map's card is the map itself, moved over to leave the title room. */
async function atlas() {
  const card: Card = {
    id: "map",
    colour: "#3fd9c7",
    eyebrow: "The national map",
    headline: "The country’s\npipelines,\n*running*.",
    place: "all",
    pins: [],
    tiles: [
      [`${miles} miles`, "of oil and gas pipeline, from federal and Texas maps"],
      ["Live physics", "gas flow and pressure, solved in your browser"],
      ["3D anywhere", "stand beside any line, on the real ground"],
    ],
  };
  for (const [name, height] of [["map", 630], ["map-wide", 600]] as const) {
    const page = await browser.newPage({ viewport: { width: 1200, height }, deviceScaleFactor: 2 });
    await page.goto(`${base}map/#at=-101.5,37.2,4300`, { waitUntil: "load" });
    await page.waitForSelector("[data-national][data-solved]", { timeout: 60_000 });
    const plain = await page.addStyleTag({ content: ".top,.nat>*:not(canvas),.nat-more,.end{display:none!important}.nat{position:fixed!important;inset:0;height:auto!important;margin:0!important}" });
    // The ground comes in tile by tile.
    await page.waitForTimeout(7000);
    const image = `data:image/png;base64,${(await page.screenshot({ type: "png" })).toString("base64")}`;
    await plain.evaluate((e) => (e as Element).remove());
    await page.addStyleTag({ content: CSS });
    await page.evaluate(
      async ({ html, colour }) => {
        const el = document.body.appendChild(document.createElement("div"));
        el.id = "card";
        el.setAttribute("style", `--chapter:${colour}`);
        el.innerHTML = html;
        await el.querySelector("img")!.decode();
        await document.fonts.ready;
      },
      { html: markup(card, image, () => [0, 0]), colour: card.colour },
    );
    await fit(page);
    await shoot(page, name, height);
    await page.close();
  }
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

const jobs: (() => Promise<unknown>)[] = cards.filter((c) => wanted(c.id)).map((c) => () => preview(c));
if (wanted("map")) jobs.push(atlas);
if (wanted("poster")) jobs.push(() => poster("line", 1600, 1000), () => poster("line-phone", 390, 352));
if (wanted("icon")) jobs.push(icon);
// A few pages at a time: each one loads the whole site.
const next = async (): Promise<void> => {
  const job = jobs.shift();
  if (!job) return;
  await job();
  return next();
};
await Promise.all([next(), next(), next()]);
await room.close();
await browser.close();
server.stop(true);

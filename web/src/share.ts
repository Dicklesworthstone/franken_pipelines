/**
 * Photographs the built site in Chrome for its still images:
 *   media/line.webp, media/line-phone.webp   the opening scene, shown until WebGL starts or where it can't
 *   media/share/<id>.jpg                     1200x630 link previews: a headline beside a live figure
 *   static/apple-touch-icon.png              the icon at 180 px
 *
 *   bun run build && bun src/share.ts [home chapter-id ... poster icon] && bun run build
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium, type Browser } from "playwright-core";
import { chapters } from "./content";
import { mark, tagline } from "./layout";
import { escape, title } from "./parts";
import { serve } from "./serve";

const root = resolve(import.meta.dir, "..");
const only = new Set(process.argv.slice(2));
const wanted = (id: string) => !only.size || only.has(id);
const server = serve(join(root, "out"), 0);
const base = server.url.href;
const into = join(root, "media/share");
mkdirSync(into, { recursive: true });
const browser: Browser = await chromium.launch({ channel: "chrome", args: ["--use-angle=metal"] });

/** The scene alone, or as the hero shows it. */
async function scene(width: number, height: number, pins: boolean) {
  const page = await browser.newPage({ viewport: { width, height: height + (width < 700 ? 900 : 0) }, deviceScaleFactor: width < 700 ? 2 : 1 });
  await page.goto(base, { waitUntil: "load" });
  await page.waitForSelector("[data-hero][data-live]");
  await page.addStyleTag({
    content: `.hero-copy,.console-wrap,.top,.poster,.facts${pins ? "" : ",.pin"}{display:none!important}.scene::after{content:none!important}.hero{min-height:0!important;height:${height}px;padding:0!important}.scene{height:${height}px!important;margin:0!important;mask-image:none!important;-webkit-mask-image:none!important}`,
  });
  await page.waitForTimeout(1500);
  const shot = await page.locator(".scene").screenshot({ type: "png" });
  await page.close();
  return shot;
}

async function poster(name: string, width: number, height: number) {
  const png = join(tmpdir(), `fpline-${name}.png`);
  writeFileSync(png, await scene(width, height, false));
  const file = join(root, "media", `${name}.webp`);
  const code = await Bun.spawn(["cwebp", "-quiet", "-q", "72", png, "-o", file]).exited;
  if (code) throw Error("cwebp failed");
  console.log(`${name}.webp ${(readFileSync(file).length / 1024).toFixed(0)} KB`);
}

const data = (png: Uint8Array) => `data:image/png;base64,${Buffer.from(png).toString("base64")}`;
const card = (o: { colour: string; post: string; headline: string; line: string; image: string; full?: boolean }) => `<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="${base}site.css"><style>
html{font-size:16px}body{width:1200px;height:630px;min-height:0;overflow:hidden;position:relative;--chapter:${o.colour};--read:.55}
.back{position:absolute;inset:0;background:var(--chapter);opacity:.26;-webkit-mask:url(${base}topo.svg) 30% 40%/1500px auto,linear-gradient(90deg,#000,transparent 70%);-webkit-mask-composite:source-in}
.photo{position:absolute;${o.full ? "inset:0" : "right:-70px;top:50%;width:700px;transform:translateY(-50%) perspective(1700px) rotateY(-15deg) rotateX(5deg);border-radius:18px;overflow:hidden;box-shadow:0 0 0 1px color-mix(in srgb,var(--chapter) 55%,transparent),0 50px 120px #000"}}
.photo img{display:block;width:100%;${o.full ? "height:100%;object-fit:cover" : "max-height:590px;object-fit:cover;object-position:left top"}}
.shade{position:absolute;inset:0;background:linear-gradient(90deg,#050f11 ${o.full ? "20%,rgb(5 15 17/.72) 44%,transparent 72%" : "38%,rgb(5 15 17/.6) 50%,transparent 62%"})}
.copy{position:absolute;left:60px;top:52px;bottom:52px;width:${o.full ? 640 : 530}px;display:flex;flex-direction:column}
.brand{font-size:26px}.mark{width:50px}.post{margin-top:auto;font-size:21px}.post b{font-size:20px;height:38px}
h1{margin:20px 0 22px;font-weight:800;font-size:${o.full ? 92 : 64}px;line-height:.99;letter-spacing:-.045em;text-wrap:balance}.line{margin-bottom:auto;font-size:23px;line-height:1.45;color:var(--soft);text-wrap:pretty}
</style><body><div class="back"></div><div class="photo"><img src="${o.image}"></div><div class="shade"></div><div class="copy"><div class="brand">${mark}<span>FrankenPipelines</span></div><p class="post">${o.post}</p><h1${o.full ? ' class="d1"' : ""}>${title(o.headline)}</h1><p class="line">${escape(o.line)}</p></div>`;

async function save(id: string, html: string) {
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
  await page.goto(base + "robots.txt");
  await page.setContent(html, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: join(into, `${id}.jpg`), type: "jpeg", quality: 86 });
  await page.close();
  console.log(`share/${id}.jpg`);
}

async function chapterCard(c: (typeof chapters)[number], i: number) {
  const page = await browser.newPage({ viewport: { width: 1000, height: 1000 }, deviceScaleFactor: 1.5 });
  await page.goto(base, { waitUntil: "load" });
  const fig = page.locator(`[data-fig="${c.shot!.figure}"]`).first();
  await fig.scrollIntoViewIfNeeded();
  await page.waitForTimeout(900);
  for (const [action, target] of c.shot!.steps ?? []) {
    if (action === "click") await fig.locator(target).first().click();
    else await page.waitForTimeout(Number(target));
  }
  await page.addStyleTag({ content: ".top{display:none!important}.ladder{padding:1.6rem;background:var(--panel)}" });
  const image = data(await fig.screenshot({ type: "png" }));
  await page.close();
  await save(c.id, card({ colour: c.colour, post: `<b>${String(i + 1).padStart(2, "0")}</b>${escape(c.label)}`, headline: c.title, line: c.blurb, image }));
}

const jobs: (() => Promise<unknown>)[] = [];
if (wanted("poster")) jobs.push(() => poster("line", 1600, 1000), () => poster("line-phone", 390, 336));
if (wanted("home"))
  jobs.push(async () =>
    save("home", card({ colour: "#ffe04a", post: "", headline: "Pipeline numbers that *show their work*.", line: tagline, image: data(await scene(1200, 630, true)), full: true })),
  );
if (wanted("icon"))
  jobs.push(async () => {
    const page = await browser.newPage({ viewport: { width: 180, height: 180 } });
    await page.setContent(`<style>*{margin:0}body{background:#0a1b1f}svg{display:block;width:180px;height:180px}</style>${readFileSync(join(root, "static/icon.svg"), "utf8")}`);
    await page.screenshot({ path: join(root, "static/apple-touch-icon.png") });
    await page.close();
  });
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

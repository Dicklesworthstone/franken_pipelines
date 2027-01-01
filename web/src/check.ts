/**
 * Checks the built site before it ships: one h1 and a title on every page, no leaked `undefined` or
 * `NaN`, unique ids, links and anchors that resolve, link previews at the right size, and none of the
 * words the project bars from its own output (registries and ANTIGOAL-005), in the pages or in what the
 * figures write once they run. Every address with a version in it names the version that was built, and
 * worker.js lets a browser keep only that one.
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { refusals } from "./data";
import { origin } from "./layout";

const out = resolve(import.meta.dir, "..", process.env.OUT_DIR ?? "out");
const problems: string[] = [];
const skipped = new Set(readFileSync(join(out, ".assetsignore"), "utf8").trim().split("\n"));
const walk = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => (statSync(join(dir, name)).isDirectory() ? walk(join(dir, name)) : [join(dir, name)]));
const files = walk(out).filter((f) => !skipped.has(relative(out, f)));
const pages = files.filter((f) => f.endsWith(".html"));
const isLocal = (url: string) => !/^(?:[a-z]+:|\/\/|data:)/i.test(url);
const target = (url: string) => {
  const path = join(out, decodeURI(url.split(/[?#]/)[0]!));
  return [path, join(path, "index.html")].find((p) => existsSync(p) && statSync(p).isFile());
};
/** Width and height from a JPEG's start-of-frame segment. */
function jpegSize(b: Buffer): [width: number, height: number] {
  for (let i = 2; i + 9 < b.length; i += 2 + b.readUInt16BE(i + 2)) {
    const kind = b[i + 1]!;
    if (kind >= 0xc0 && kind <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(kind)) return [b.readUInt16BE(i + 7), b.readUInt16BE(i + 5)];
  }
  return [0, 0];
}
const idsIn = (markup: string) => [...markup.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]!);
const BARRED = /\b(safe|optimal|compliant|over-earning|violation|unjust|just and reasonable|no leaks?|leak-free|in compliance|fit for service|filed with ferc|certified volume|the rate is in effect|authorized to execute)\b/i;
// The registry's own meanings are quoted as they stand.
const quoted = refusals.map((r) => r.meaning);

for (const page of pages) {
  const html = readFileSync(page, "utf8");
  const name = relative(out, page);
  const markup = html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/g, "");
  let text = markup.replace(/<[^>]+>/g, " ").replaceAll("&amp;", "&").replaceAll("&quot;", '"');
  const h1 = markup.match(/<h1\b/g)?.length ?? 0;
  if (h1 !== 1) problems.push(`${name}: ${h1} h1 elements`);
  if (!/<title>[^<]+<\/title>/.test(html)) problems.push(`${name}: no title`);
  for (const bad of ["undefined", "NaN", "[object Object]"]) if (text.includes(bad) || markup.includes(`="${bad}"`)) problems.push(`${name}: "${bad}" in the markup`);
  const ids = idsIn(markup);
  for (const id of new Set(ids)) if (ids.filter((x) => x === id).length > 1) problems.push(`${name}: duplicate id #${id}`);
  for (const [, url] of markup.matchAll(/\s(?:href|src)="([^"]+)"/g)) {
    if (!isLocal(url!)) continue;
    const [path, hash] = url!.split("#");
    const file = path ? target(path) : page;
    if (!file) problems.push(`${name}: ${url} does not resolve`);
    else if (hash && !idsIn(readFileSync(file, "utf8")).includes(hash)) problems.push(`${name}: ${url} has no target`);
  }
  if (name !== "404.html")
    for (const [tag, height] of [["og:image", 630], ["twitter:image", 600]] as const) {
      const url = html.match(new RegExp(`(?:property|name)="${tag}" content="https://[^/"]+([^"]+)"`))?.[1];
      const file = url && target(url);
      if (!file) problems.push(`${name}: ${tag} is missing`);
      else if (jpegSize(readFileSync(file)).join("x") !== `1200x${height}`) problems.push(`${name}: ${tag} is not 1200x${height}`);
    }
  for (const q of quoted) text = text.replaceAll(q.replaceAll("`", ""), "");
  for (const [rule, what] of [[BARRED, "a word the project bars"], [/ — |—/, "an em dash"]] as const) {
    const hit = text.match(rule);
    if (hit) problems.push(`${name}: ${what}: …${text.slice(Math.max(0, hit.index! - 40), hit.index! + 40).replace(/\s+/g, " ")}…`);
  }
}
// A figure's words are in its script, so those are read too. Comments never ship.
for (const dir of ["figures", "client"])
  for (const name of readdirSync(join(import.meta.dir, dir)).filter((n) => n.endsWith(".ts") && !n.endsWith(".test.ts"))) {
    const code = readFileSync(join(import.meta.dir, dir, name), "utf8").replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
    for (const [rule, what] of [[BARRED, "a word the project bars"], [/—/, "an em dash"]] as const) {
      const hit = code.match(rule);
      if (hit) problems.push(`${dir}/${name}: ${what}: …${code.slice(Math.max(0, hit.index! - 40), hit.index! + 40).replace(/\s+/g, " ")}…`);
    }
  }
for (const css of files.filter((f) => f.endsWith(".css")))
  for (const [, url] of readFileSync(css, "utf8").replace(/url\((["'])data:[\s\S]*?\1\)/g, "").matchAll(/url\(["']?([^"')]+)["']?\)/g))
    if (isLocal(url!) && !target(url!)) problems.push(`${relative(out, css)}: ${url} does not resolve`);

const versions: Record<string, string> = JSON.parse(readFileSync(join(out, "versions.json"), "utf8"));
const asked = new Map<string, string>();
for (const file of Object.keys(versions).filter((f) => /\.(html|js|css|json|svg)$/.test(f)))
  for (const [, path, v] of readFileSync(join(out, file), "utf8").replaceAll(origin, "").matchAll(/(\/[\w./-]+)\?v=(\w+)/g)) {
    asked.set(path!, v!);
    if (versions[path!] !== v) problems.push(`${file}: asks for ${path}?v=${v}, and ${versions[path!] ?? "no such file"} was built`);
  }
if (asked.size < 50) problems.push(`only ${asked.size} addresses with a version in them were found`);
// The server's own script, on the files that were built.
const path = join(import.meta.dir, "../worker.js");
const worker: { fetch(r: Request, env: object): Promise<Response> } = (await import(path)).default;
const ASSETS = { fetch: async (r: Request) => new Response(Bun.file(target(new URL(r.url).pathname)!)) };
const caching = async (file: string, v: string) => (await worker.fetch(new Request(`${origin}${file}?v=${v}`), { ASSETS })).headers.get("Cache-Control");
for (const [file, v] of asked) {
  if (!versions[file]) continue;
  const [same, other] = [await caching(file, v), await caching(file, "0000000000")];
  if (same !== "public, max-age=31536000, immutable") problems.push(`worker.js sends ${file} with ${same}`);
  if (other !== "no-store") problems.push(`worker.js sends another version of ${file} with ${other}`);
}

if (problems.length) {
  console.error([...new Set(problems)].map((p) => `  ✗ ${p}`).join("\n"));
  process.exit(1);
}
console.log(`check: ${pages.length} pages, ${files.length} files; links, ids, wording and ${asked.size} versions pass`);

/**
 * Builds the site into out/. Files are written in place and never removed: every address is fixed,
 * and its `?v=` carries the content hash. A file that a later version drops stays on disk until
 * someone deletes it, so leftovers are listed in out/.assetsignore and not uploaded, apart from recent scripts.
 */
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { chapters, missing, nav, page, search } from "./content";
import { revision } from "./data";
import { origin, shell, tagline, type Shell } from "./layout";
import { MAPPED } from "./national/finer";
import { about, finer, page as national } from "./national/page";
import { topo } from "./topo";

const root = resolve(import.meta.dir, "..");
const out = resolve(root, process.env.OUT_DIR ?? "out");
const written = new Set<string>();
const hash = (data: string | Uint8Array) => Bun.hash(data).toString(16).padStart(16, "0").slice(0, 10);
const versions = new Map<string, string>();

function emit(path: string, data: string | Uint8Array) {
  const dest = join(out, path);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, data);
  written.add(path.replace(/^\//, ""));
  versions.set("/" + path.replace(/^\//, ""), hash(data));
}
const version = (file: string) => {
  const v = versions.get(file);
  if (!v) throw Error(`${file} has not been built yet`);
  return `${file}?v=${v}`;
};
const walk = (dir: string, under = ""): string[] =>
  existsSync(dir) ? readdirSync(dir).flatMap((name) => (statSync(join(dir, name)).isDirectory() ? walk(join(dir, name), `${under}${name}/`) : [under + name])) : [];

/* ---------- Files ---------- */
for (const [name, crate] of [["engine", "engine"], ["terminal", "engine"], ["machines", "machines"], ["flow", "flow"]]) {
  const module = join(root, `${crate}/dist/${name}.wasm`);
  if (!existsSync(module)) throw Error(`${module} is missing: run \`bun run wasm\` first.`);
  emit(`wasm/${name}.wasm`, readFileSync(module));
}
const filings = walk(join(root, "filings")).filter((f) => /\.(json|xml)$/.test(f));
for (const file of filings) emit(`filings/${file}`, readFileSync(join(root, "filings", file)));
for (const file of walk(join(root, "static"))) if (!file.startsWith(".")) emit(file, readFileSync(join(root, "static", file)));
for (const file of walk(join(root, "media"))) if (!file.includes(".DS_Store")) emit(`media/${file}`, readFileSync(join(root, "media", file)));
for (const [font, pkg, file] of [
  ["inter-latin", "inter", "inter-latin-opsz-normal"],
  ["mono-latin", "jetbrains-mono", "jetbrains-mono-latin-wght-normal"],
] as const) {
  const dir = join(root, "node_modules/@fontsource-variable", pkg);
  emit(`fonts/${font}.woff2`, readFileSync(join(dir, "files", `${file}.woff2`)));
  emit(`fonts/${pkg}-license.txt`, readFileSync(join(dir, "LICENSE")));
}

for (const file of ["lines.bin.gz", "flow.bin.gz", "months.bin.gz", "crude.bin.gz", "facts.json", "states.json", "canada.json", "sites.json.gz"]) emit(`data/national/${file}`, readFileSync(join(root, "data/national", file)));
for (const file of ["canada-mexico.geojson.gz", "tanks.bin.gz"]) emit(`data/openstreetmap/${file}`, readFileSync(join(root, "data/openstreetmap", file)));
const close = readdirSync(join(root, "data/national/finer")).filter((f) => f.endsWith(".bin.gz"));
for (const file of close) emit(`data/national/finer/${file}`, readFileSync(join(root, "data/national/finer", file)));
const open = readdirSync(join(root, "data/openstreetmap/close")).filter((f) => /\.(bin\.gz|json)$/.test(f));
for (const file of open) emit(`data/openstreetmap/close/${file}`, readFileSync(join(root, "data/openstreetmap/close", file)));
const overhead = readdirSync(join(root, "data/overhead")).filter((f) => f.endsWith(".webp"));
for (const file of overhead) emit(`data/overhead/${file}`, readFileSync(join(root, "data/overhead", file)));

const styles = join(root, "src/styles");
emit("site.css", walk(styles).sort().map((f) => readFileSync(join(styles, f), "utf8")).join("\n"));
emit("topo.svg", topo());
const body = page();
emit("search.json", JSON.stringify(search()));

/* ---------- Scripts ---------- */
const script = async (entry: string) => {
  const made = await Bun.build({ entrypoints: [join(root, entry)], target: "browser", format: "esm", minify: true });
  if (!made.success) throw new AggregateError(made.logs, `${entry} did not bundle`);
  return made.outputs[0]!.text();
};
emit("assets/world.js", await script("src/client/world-worker.ts"));
emit("assets/refund.js", await script("src/client/engine-worker.ts"));
emit("assets/flow.js", await script("src/national/flow-worker.ts"));
emit("assets/wind.js", await script("src/national/wind-worker.ts"));
// Chunks import each other by name, so their names carry the hash and the entry point's version covers them.
const bundle = await Bun.build({
  entrypoints: [join(root, "src/client/home.ts"), join(root, "src/national/app.ts")],
  target: "browser",
  format: "esm",
  splitting: true,
  minify: true,
  naming: { entry: "[name].[ext]", chunk: "[name]-[hash].[ext]" },
  define: {
    ENGINE_URL: JSON.stringify(version("/wasm/engine.wasm")),
    TERMINAL_URL: JSON.stringify(version("/wasm/terminal.wasm")),
    SEARCH_URL: JSON.stringify(version("/search.json")),
    WORLD_URL: JSON.stringify(version("/assets/world.js")),
    REFUND_URL: JSON.stringify(version("/assets/refund.js")),
    SOLVER_URL: JSON.stringify(version("/wasm/machines.wasm")),
    FLOW_WASM_URL: JSON.stringify(version("/wasm/flow.wasm")),
    FLOW_WORKER_URL: JSON.stringify(version("/assets/flow.js")),
    WIND_WORKER_URL: JSON.stringify(version("/assets/wind.js")),
    LINES_URL: JSON.stringify(version("/data/national/lines.bin.gz")),
    FLOW_URL: JSON.stringify(version("/data/national/flow.bin.gz")),
    MONTHS_URL: JSON.stringify(version("/data/national/months.bin.gz")),
    CRUDE_URL: JSON.stringify(version("/data/national/crude.bin.gz")),
    FACTS_URL: JSON.stringify(version("/data/national/facts.json")),
    STATES_URL: JSON.stringify(version("/data/national/states.json")),
    SITES_URL: JSON.stringify(version("/data/national/sites.json.gz")),
    TANKS_URL: JSON.stringify(version("/data/openstreetmap/tanks.bin.gz")),
    OVERHEAD: JSON.stringify(Object.fromEntries(overhead.map((f) => [f.replace(".webp", ""), version(`/data/overhead/${f}`)]))),
    FINER: JSON.stringify({ side: finer.side, urls: Object.fromEntries([...close.map((f) => [f.replace(".bin.gz", ""), version(`/data/national/finer/${f}`)]), ...open.filter((f) => f.endsWith(".gz")).map((f) => [MAPPED + f.replace(".bin.gz", ""), version(`/data/openstreetmap/close/${f}`)])]) }),
    CANADA_URL: JSON.stringify(version("/data/national/canada.json")),
    ABROAD_URL: JSON.stringify(version("/data/openstreetmap/canada-mexico.geojson.gz")),
    FILINGS: JSON.stringify(Object.fromEntries(filings.map((f) => [f.replace(/\.\w+$/, ""), version(`/filings/${f}`)]))),
  },
});
if (!bundle.success) throw new AggregateError(bundle.logs, "The figures did not bundle");
for (const file of bundle.outputs) emit(`assets/${file.path.replace(/^\.?\//, "")}`, new Uint8Array(await file.arrayBuffer()));

/* ---------- Pages ---------- */
const plain = (s: string) => s.replace(/\*|`/g, "");
const share = (name: string, alt: string): Shell["share"] => {
  const pick = (kind: string) => {
    const file = [`/media/share/${name}${kind}.jpg`, `/media/share/home${kind}.jpg`].find((f) => versions.has(f));
    if (!file) console.warn(`No share image for ${name}${kind} yet: run \`bun run share\`.`);
    return file ? version(file) : "/media/share/home.jpg";
  };
  return { src: pick(""), wide: pick("-wide"), alt };
};
const stamp = `engine ${revision.hash}, ${revision.date}`;
const scripts = `<link rel="modulepreload" href="${version("/assets/home.js")}"><script type="module" src="${version("/assets/home.js")}" onerror="document.documentElement.classList.remove('js')"></script><script defer src="${version("/site.js")}"></script>`;
const headline = "Pipeline numbers that show their work";
emit(
  "index.html",
  shell({ path: "/", title: `FrankenPipelines · ${headline}`, body, nav, scripts, version, stamp, share: share("home", `${headline}. A model pipeline company in a Pennsylvania river valley: an oil terminal, a compressor station and a power plant, with a number pinned to each.`) }),
);
for (const c of chapters)
  emit(
    `${c.id}/index.html`,
    shell({ path: `/${c.id}/`, title: c.label, description: c.blurb, body, nav, scripts, version, stamp, start: c.id, share: share(c.id, `${plain(c.title)} ${c.place.alt}`) }),
  );
emit(
  "map/index.html",
  shell({
    path: "/map/",
    title: "The national pipeline map",
    description: about,
    body: national(),
    nav,
    version,
    stamp,
    find: false,
    share: share("map", "The country’s oil and gas pipelines on one map, coloured by what they carry."),
    scripts: `<link rel="modulepreload" href="${version("/assets/app.js")}"><script type="module" src="${version("/assets/app.js")}"></script><script defer src="${version("/site.js")}"></script>`,
  }),
);
emit("404.html", shell({ path: "/404/", title: "Page not found", body: missing, nav, version, stamp, share: share("home", tagline), scripts: `<script defer src="${version("/site.js")}"></script>` }));

emit(
  "sitemap.xml",
  `<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${["/", "/map/", ...chapters.map((c) => `/${c.id}/`)]
    .map((p) => `<url><loc>${origin}${p}</loc></url>`)
    .join("")}</urlset>`,
);
emit("robots.txt", `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);
emit("_headers", ["/assets/*-*.js", "/fonts/*"].map((p) => `${p}\n  Cache-Control: public, max-age=31536000, immutable\n`).join(""));
// Figures load as the reader scrolls, so a page opened before a deploy still asks for the scripts it was
// built with. Those stay up for two days. Everything else this build didn't write is listed for wrangler to skip.
const recent = (f: string) => /^assets\/[\w-]+-\w+\.js$/.test(f) && Date.now() - statSync(join(out, f)).mtimeMs < 2 * 86_400_000;
const stale = walk(out).filter((f) => !written.has(f) && f !== ".assetsignore" && f !== "versions.json" && !recent(f));
// worker.js carries this list, to know which version of each file it has.
writeFileSync(join(out, "versions.json"), JSON.stringify(Object.fromEntries(versions)));
writeFileSync(join(out, ".assetsignore"), [".assetsignore", "versions.json", ...stale].join("\n") + "\n");
console.log(`Built ${out}: ${written.size} files${stale.length ? `, ${stale.length} older ones left alone and not deployed` : ""}.`);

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
| `src/styles/` | `1-base.css` for the page, `2-figures.css` for the figures, `3-places.css` for the model company, `4-stages.css` for the large demos |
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

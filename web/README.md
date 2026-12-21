# franken-pipelines.com

The project's website: a static page built with bun, with the repository's own Rust crates compiled to WebAssembly for the calculators.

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
| `src/panels.ts` | Graphics drawn at build time: chapter openers, the roadmap, the bets |
| `src/figures/` | The interactive figures, one file per chapter |
| `src/client/` | The opening scene, search, share buttons and the bridge to the engine |
| `src/data.ts` | Reads refusals, flags, questions, sources and crates from `registries/` and the last commit at build time |
| `src/styles/` | `1-base.css` for the page, `2-figures.css` for the figures |
| `engine/` | The Rust bridge to `fpline-tariff`, `-batch`, `-time`, `-prover`, `-claim` and `-core` |
| `src/share.ts` | Renders the link previews and the hero's still image from the built site |
| `worker.js`, `wrangler.jsonc` | Redirects, headers and the Cloudflare routes |

Run `bun run wasm` after changing `engine/` or one of the crates it uses, then commit `engine/dist/engine.wasm`. A site build does not need Rust.

Every address has its own pair of link previews in `media/share/`: `<id>.jpg` at 1200×630 for `og:image` and `<id>-wide.jpg` at 1200×600 for `twitter:image`. Each one borrows a live figure from the page, so after changing a figure or its copy, run

```bash
bun run build && bun run share && bun run build
```

`bun run share gas-day status` renders only those two.

A figure's opening headline is written in `src/content.ts` so that it reads without JavaScript, and is replaced by the computed one when the figure starts. If you change a figure's starting values, change its headline too.

`bun run build` overwrites `out/` and never deletes from it. Files left from earlier builds are listed in `out/.assetsignore`, which keeps them out of a deploy.

`src/check.ts` holds the site to the project's own wording rules. It fails on a list of claims the project does not make and on the names of real pipelines.

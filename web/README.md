# franken-pipelines.com

The project's website: a static page built with bun, with the repository's own Rust crates compiled to WebAssembly for the calculators.

```bash
bun install
bun run dev      # build and serve at http://localhost:8790
bun run test     # types, the engine and the hero's gas line
bun run build    # build out/ and check links, ids and the wording rules
bun run deploy   # build, then wrangler deploy to franken-pipelines.com and www
```

| Path | What it holds |
|---|---|
| `src/content.ts` | All the copy, chapter by chapter |
| `src/figures/`, `src/client/` | The interactive figures and the opening scene |
| `src/data.ts` | Reads refusals, flags, questions, sources and crates from `registries/` and the workspace at build time |
| `engine/` | The Rust bridge to `fpline-tariff`, `-batch`, `-time`, `-prover`, `-claim` and `-core` |
| `src/share.ts` | Photographs the built site for link previews and the hero's still image |
| `worker.js`, `wrangler.jsonc` | Redirects, headers and the Cloudflare routes |

Run `bun run wasm` after changing `engine/` or one of the crates it uses, then commit `engine/dist/engine.wasm`. A site build does not need Rust.

After changing the copy or a figure's look, run `bun run build && bun run share` and build again, so that link previews match the page.

`bun run build` overwrites `out/` and never deletes from it. Files left from earlier builds are listed in `out/.assetsignore`, which keeps them out of a deploy.

`src/check.ts` holds the site to the project's own wording rules. It fails on a list of claims the project does not make and on the names of real pipelines.

---
"rust:canvist_website": feat
---

# Complete the website port to LeptosKit 0.5.0 and distroless LeptosKit Cloud deployment

Port every route, documentation pipeline, interactive widget, live editor, playground, and admin console in `website/` from Astro + Deno + TypeScript + Caddy to a pure-Rust LeptosKit `0.5.0` crate (`canvist_website`) deployed on LeptosKit Cloud.

- **Server & routing (`leptoskit_web` + `leptoskit_axum`)**: serve `/`, `/pricing`, `/services`, `/services/*`, `/changelog`, `/playground`, `/admin`, `/docs/**`, `/docs/search-index.json`, `/llms.txt`, `/llms-full.txt`, `/sitemap.xml`, `/robots.txt`, brand/font/docs assets, nearest-route 404 recovery, `/healthz`, `/readyz`, and the `/v1/events` + `/v1/admin/*` reverse proxy to `canvist-cloud` from one Rust binary.
- **Docs & search (`leptoskit_docs`)**: parse and render all `docs/src/**/*.md`, `crates/*/readme.md`, and `packages/*/readme.md` pages with Arborium syntax highlighting, typographic polish, dark-twin `<picture>` sizing, missing-glyph SVG masks, and client-side full-text + best-bet search.
- **Interactive `wasm32` islands**: hydrate `SiteChrome`, `PixelDemo`, `Everywhere`, `Together`, `Pricing`, `DocsPage`, `Playground` (all 51 live-switchable extensions and multi-peer CRDT sync over `canvist_headless` + `canvist_layout`), and `AdminConsole` natively from precompressed `/pkg/*`.
- **Container & CI**: rewrite `website/Dockerfile` to build with `lk build --release --platform web` and run on `gcr.io/distroless/cc-debian13:nonroot` (`USER 65532:65532`), retire obsolete Astro/Deno/Caddy files, and run `canvist_website` integration tests in CI.

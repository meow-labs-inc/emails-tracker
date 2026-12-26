# AGENTS.ai.md

AI handoff notes reflecting the current repository state.

## Implemented Features

- **Tracking worker (`src/lib.rs`, `src/consts.rs`, `src/telegram.rs`)**
  - Tracks **only** `/img/<id>` (1x1 transparent PNG pixel) and `/go/<id>?to=https://...` (HTTP redirect; returns `204` if `to` is missing/invalid).
  - Serves `/card/<label>` without tracking; all other unmatched routes and Cloudflare ping IP `2a06:98c0:3600::103` return `204 No Content` without logging or DB writes.
  - Records every tracked hit to Workers Logs, optional `LOGS` KV binding, and D1 (`DB` binding) inside `ctx.wait_until`.
  - Auto-creates rows in `pixels` on first event hit (`INSERT OR IGNORE`, `pixel_id` = path without leading `/`, e.g. `img/alice.png`, `go/link1`); stores all 15 `LogEntry` fields (`path`, `ip`, `xff`, `xrip`, `via`, `forwarded`, `country`, `region`, `city`, `postal`, `isp`, `asn`, `lang`, `ua`, `referer`) in `events`.
  - Sends Telegram notifications only when both global `settings.tg_enabled` and per-pixel `pixels.notify_tg` are enabled.

- **Admin panel & JSON API under `/admin` (`src/admin.rs`, `src/db.rs`, `web/`)**
  - Served via **Cloudflare Workers Static Assets** (`[assets]` in `wrangler.toml`: `directory = "./web/dist"`, `binding = "ASSETS"`, `run_worker_first = ["/admin", "/admin/*"]`), so `/admin`, `/admin/`, `/admin/app.js`, and `/admin/styles.css` pass through `src/admin.rs` auth first and are then served from `env.assets("ASSETS")`.
  - Optional auth via `ADMIN_TOKEN` secret/var (HTTP Basic Auth or Bearer token); open if unset (e.g. behind Cloudflare Access).
  - PureScript + Halogen frontend in `web/` styled with plain CSS (`web/public/styles.css`) and built into `web/dist/` via `scripts/build.sh` (hooked into `wrangler.toml` `[build]`).
  - Global Telegram toggle (`GET`/`PUT /admin/api/settings`) and per-pixel toggle & metadata editing (`PATCH /admin/api/pixel?id=...`).
  - Pixel listing (`GET /admin/api/pixels`, no manual pixel creation) and paginated event inspection (`GET /admin/api/events?pixel_id=...`) displaying full proxy headers, geo, ISP/ASN, UA, lang, referer, and linked Mailsuite matches.
  - Mailsuite event import and matching (`POST /admin/api/mailsuite/match`, `GET`/`DELETE /admin/api/mailsuite`): client-side PDF text extraction via PDF.js (`web/src/Interop.js`), pure PureScript certificate/CSV parser (`web/src/Mailsuite.purs`), IANA timezone conversion with DST support, 1-to-1 greedy matching within a configurable time window around minute-precision timestamps, duplicate detection, and preview-before-commit workflow.

## Relevant Files

- `src/lib.rs` — Worker `fetch` entrypoint, `/img/` & `/go/` tracking gate, `/admin` routing, D1 persistence, Telegram dispatch.
- `src/db.rs` — D1 queries and 1-to-1 Mailsuite event matching logic.
- `src/admin.rs` — `/admin` auth, `ASSETS` static passthrough, and JSON API endpoints.
- `src/telegram.rs` — Telegram Bot API client and message formatter.
- `web/package.json`, `web/spago.yaml`, `web/spago.lock` — PureScript 0.15.17, Spago 1.0.6 (registry 88.0.0), Halogen 7, esbuild.
- `web/public/index.html`, `web/public/styles.css`, `web/public/_headers` — HTML shell, plain CSS theme, and Cloudflare asset headers (`X-Robots-Tag: noindex, nofollow`).
- `web/src/Main.purs`, `web/src/App.purs` — Halogen admin UI.
- `web/src/Types.purs`, `web/src/Api.purs`, `web/src/Api.js` — JSON codecs and typed `fetch` API client.
- `web/src/Mailsuite.purs`, `web/src/Interop.purs`, `web/src/Interop.js` — PureScript Mailsuite parser and browser FFI (PDF.js, `Intl` timezone conversion, drag-and-drop).
- `web/test/Test/Main.purs` — PureScript unit tests for Mailsuite PDF/DST/CSV parsing.
- `scripts/build.sh` — Builds `web/` (PureScript + static files into `web/dist/`) and then runs `worker-build --release`.
- `migrations/0001_init.sql` — Initial schema (`settings`, `pixels`, `events`, `mailsuite_events`).
- `migrations/0002_event_details.sql` — Adds `path`, `xff`, `xrip`, `via`, `forwarded`, `region`, `postal`, `lang` columns to `events`.
- `wrangler.toml` — Production, `[previews]`, and `[env.stage]` Cloudflare Worker, `[build]`, `[assets]`, and D1 configuration.

## Validation Performed

- `sh scripts/build.sh` — PureScript Halogen bundle (`web/dist/admin/app.js`, 0 warnings) + Rust `worker-build --release` succeed.
- `cargo fmt --check`, `cargo test` (6/6 passing), `cargo clippy --target wasm32-unknown-unknown -- -D warnings` (0 warnings).
- `npm --prefix web test` — PureScript `spago test` suite passes (Mailsuite certificate, DST, click/open, CSV tests).
- `npx wrangler@latest deploy --dry-run` and `npx wrangler@latest deploy -e stage --dry-run` — both run `scripts/build.sh`, pick up `web/dist` assets, and bind `env.ASSETS` + `env.DB` cleanly.

## Known Limitations & Pending Work

- Per-RCPT tracking under `/imgs/` is planned and not implemented yet.
- Email provider proxy fingerprinting / forwarding detection is not implemented yet.
- `migrations/0002_event_details.sql` must be applied remotely (`wrangler d1 migrations apply`) to `<your-d1-database>` and `<your-d1-database>` before deploying the updated Worker.
- PDF parsing in the admin UI loads `pdfjs-dist` dynamically from public CDNs (`jsdelivr` with `cdnjs` fallback); pasting extracted text or CSV works without CDN access.

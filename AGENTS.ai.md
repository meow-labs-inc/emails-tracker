# AGENTS.ai.md

AI handoff notes reflecting the current repository state.

## Implemented Features

- **Tracking worker (`src/lib.rs`, `src/consts.rs`, `src/telegram.rs`)**
  - Tracks **only** `/img/<id>` (1x1 transparent PNG pixel) and `/go/<id>?to=https://...` (HTTP redirect; returns `204` if `to` is missing/invalid).
  - Serves `/card/<label>` without tracking; all other unmatched routes and Cloudflare ping IP `2a06:98c0:3600::103` return `204 No Content` without logging or DB writes.
  - Records every tracked hit to Workers Logs, optional `LOGS` KV binding, and D1 (`DB` binding) inside `ctx.wait_until`.
  - Auto-creates rows in `pixels` on first event hit (`INSERT OR IGNORE`, `pixel_id` = path without leading `/`, e.g. `img/alice.png`, `go/link1`); stores all 15 `LogEntry` fields (`path`, `ip`, `xff`, `xrip`, `via`, `forwarded`, `country`, `region`, `city`, `postal`, `isp`, `asn`, `lang`, `ua`, `referer`) in `events`.
  - Sends Telegram notifications only when both global `settings.tg_enabled` and per-pixel `pixels.notify_tg` are enabled.

- **Admin panel & JSON API under `/admin` (`src/admin.rs`, `src/admin_ui.html`, `src/db.rs`)**
  - Optional auth via `ADMIN_TOKEN` secret/var (HTTP Basic Auth or Bearer token); open if unset (e.g. behind Cloudflare Access).
  - `GET /admin` serves the embedded single-page English UI (`src/admin_ui.html`).
  - Global Telegram toggle (`GET`/`PUT /admin/api/settings`) and per-pixel toggle & metadata editing (`PATCH /admin/api/pixel?id=...`).
  - Pixel listing (`GET /admin/api/pixels`, no manual pixel creation) and paginated event inspection (`GET /admin/api/events?pixel_id=...`) displaying full proxy headers, geo, ISP/ASN, UA, lang, referer, and linked Mailsuite matches.
  - Mailsuite event import and matching (`POST /admin/api/mailsuite/match`, `GET`/`DELETE /admin/api/mailsuite`): client-side PDF parsing via PDF.js (plus CSV and plain text), IANA timezone conversion with DST support, 1-to-1 greedy matching within a configurable time window around minute-precision timestamps, duplicate detection, and preview-before-commit workflow.

## Relevant Files

- `src/lib.rs` — Worker `fetch` entrypoint, `/admin` routing, D1 persistence, Telegram dispatch.
- `src/db.rs` — D1 queries and 1-to-1 Mailsuite event matching logic.
- `src/admin.rs` — `/admin` auth, HTML delivery, and JSON API endpoints.
- `src/admin_ui.html` — Embedded English admin UI and client-side Mailsuite PDF/CSV parser.
- `src/telegram.rs` — Telegram Bot API client and message formatter.
- `migrations/0001_init.sql` — Initial schema (`settings`, `pixels`, `events`, `mailsuite_events`).
- `migrations/0002_event_details.sql` — Adds `path`, `xff`, `xrip`, `via`, `forwarded`, `region`, `postal`, `lang` columns to `events`.
- `wrangler.toml` — Production, `[previews]`, and `[env.stage]` Cloudflare Worker + D1 configuration.

## Validation Performed

- `cargo fmt`, `cargo test` (6/6 unit tests passing), `cargo clippy --target wasm32-unknown-unknown -- -D warnings` (0 warnings).
- `worker-build --release` (WASM bundle builds cleanly).
- Node.js syntax check and parser verification on sample Mailsuite Email Delivery Certificate text, DST conversions, and CSV input.

## Known Limitations & Pending Work

- Admin UI is currently plain HTML/JS embedded in the Rust Worker; migration to in-browser PureScript is deferred per user request.
- Per-RCPT tracking under `/imgs/` is planned and not implemented yet.
- Email provider proxy fingerprinting / forwarding detection is not implemented yet.
- `migrations/0002_event_details.sql` must be applied remotely (`wrangler d1 migrations apply`) to `<your-d1-database>` and `<your-d1-database>` before deploying the updated Worker.
- PDF parsing in the admin UI loads `pdfjs-dist` dynamically from public CDNs (`jsdelivr` with `cdnjs` fallback); pasting extracted text or CSV works without CDN access.

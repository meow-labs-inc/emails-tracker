# AGENTS.ai.md

Concise AI handoff notes reflecting the current repository state.

## Implemented Features

- Tracking worker (`worker::Router` in `src/lib.rs`):
  - Tracks only `GET`/`HEAD` on `/img/*id` (nested slashes supported) and `/go/*id` (redirects to `?to=http(s)://...`, else `204`).
  - `/img/*id` serves payload by extension (`.woff2`, `.css`, `.svg` with `Access-Control-Allow-Origin: *`, default dynamically built transparent 5×3 PNG with a `tEXt` `Comment` chunk containing a 4-hex-char hash of the pixel name) using minimal cache/security headers (`Cache-Control: max-age=60, private`, `X-Frame-Options: deny`, `X-Robots-Tag: noindex, nofollow`); `OPTIONS /img/*id` returns `204` CORS preflight without recording a hit.
  - `/card/*label` serves `CARD_HTML` without tracking; all other routes and Cloudflare ping IP `2a06:98c0:3600::103` return `204`.
  - Persists hits asynchronously via `ctx.wait_until`: auto-creates `pixels` (`pixel_id` = path without leading `/`), inserts all 15 `LogEntry` header/geo fields into `events`, optionally writes to `LOGS` KV, and sends Telegram pushes only when both `settings.tg_enabled` and `pixels.notify_tg` are enabled.
- Admin panel & API (`/admin`, `src/admin.rs`, `src/db.rs`, `web/`):
  - PureScript (Halogen 7) + plain CSS UI built into `web/dist/` by `scripts/build.sh` and served via Cloudflare Workers Static Assets (`ASSETS` binding, `run_worker_first = ["/admin", "/admin/*"]`).
  - Optional auth via `ADMIN_TOKEN` secret/var (Basic or Bearer); open if unset.
  - Global & per-pixel Telegram toggles, pixel list & metadata editing (no manual pixel creation), paginated events view with backend-computed email provider/proxy tags (`src/proxy.rs`: Google, Yahoo CIDR/UA, named AI/SEO/preview/CLI bots like GPTBot/ClaudeBot/Amazonbot/AhrefsBot/Meta, Apple MPP, Apple Mail, Proton, Outlook, Fastmail, DuckDuckGo, Yandex, Mail.ru, Gmail UI) rendered as compact pastel pills under ISP/ASN, Mailsuite PDF/CSV/text parsing (including multi-line and vertically-centered `Sent to` cells) with IANA timezone/DST conversion, exact-email display in admin UI, and 1-to-1 greedy matching (preview + commit + delete), and recipient behavior profiling (`src/behavior.rs`, `recipient_behaviors` table): exact-email (no canonicalization) client/proxy probability maps updated via scoped indexed per-email recomputation (`rebuild_behaviors_for_emails` using `idx_ms_recipient_email`) on Mailsuite match/delete, plus full idempotent backfill/recompute via `POST /admin/api/behaviors/rebuild`, rendered inline next to recipient names as a small `conic-gradient` bar disk with a hover tooltip (percentage & last used time).

## Relevant Files

- `src/lib.rs`, `src/admin.rs`, `src/db.rs`, `src/png.rs`, `src/proxy.rs`, `src/behavior.rs`, `src/telegram.rs`, `src/consts.rs` — Rust Worker, routing, D1 layer, PNG generator, proxy classifier, recipient behavior aggregator, Telegram client.
- `migrations/0001_init.sql`, `migrations/0002_event_details.sql`, `migrations/0003_recipient_behaviors.sql`, `migrations/0004_behavior_indexes.sql` — D1 schema (`settings`, `pixels`, `events`, `mailsuite_events`, `recipient_behaviors`) and indexes.
- `web/` — PureScript 0.15 / Spago 1.0.6 / Halogen 7 admin UI (`web/src/`, `web/public/`, `web/test/Test/Main.purs`).
- `tests/integration.rs` — End-to-end Rust integration test running `wrangler dev --local -c wrangler.example.toml` with isolated D1 and Static Assets.
- `scripts/build.sh`, `wrangler.example.toml`, `.dev.vars.example` — Build pipeline and template configs (`wrangler.toml` and `.dev.vars` are gitignored).
- `README.md`, `README.fr.md`, `NOTES.md`, `docs/screenshots/` — Docs (EN + auto-translated FR) and sanitized synthetic-data screenshots.

## Validation Performed

- `sh scripts/build.sh` — PureScript bundle (0 warnings) + Rust `worker-build --release`.
- `cargo clippy --target wasm32-unknown-unknown -- -D warnings` and `cargo clippy --tests -- -D warnings` — 0 warnings.
- `cargo test` — DB unit tests + `tests/integration.rs` (local Wrangler + D1 + Static Assets) pass.
- `npm --prefix web test` — PureScript Mailsuite parser tests pass.

## Known Limitations & Pending Work

- Per-RCPT tracking is not implemented yet.
- Handling ambiguous Mailsuite `"one of the recipients"` opens (including forwarded opens where Mailsuite loses per-recipient query parameters) and forwarding detection:
  - Planned: Bayesian attribution over `Sent to` candidates using `recipient_behaviors` (optionally with an email-domain prior for cold start), keeping ambiguous events out of `recipient_behaviors` unless manually confirmed, and flagging opens whose detected client/proxy has zero probability across all known recipients as a possible forward / unusual client.
- PDF extraction in the admin UI dynamically loads `pdfjs-dist` from public CDNs (`jsdelivr` with `cdnjs` fallback); pasted text and CSV work without CDN access.

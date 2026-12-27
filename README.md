# Emails Tracker

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-red.svg)](https://github.com/the-shop/mitnc/blob/v1.1/LICENSE)

A self-hosted email tracking pixel and click-redirect service for **personal use**, running on **Cloudflare Workers** (**Rust** + **D1** + **Static Assets**) with a **PureScript (Halogen)** admin dashboard, optional **Telegram** push notifications, and **Mailsuite** delivery certificate matching.

> **License note:** This project is **Source-Available** under [MITNC-1.1](LICENSE) (*not* an OSI-approved open-source license). See [License](#license) for details.

## Screenshots

> *Note: All screenshots below are sanitized demo captures using synthetic data (fictional names, emails, subjects, dates, and RFC 5737/3849 documentation or public proxy IPs).*

### Admin — Pixels & Events

![Admin Pixels and Events](docs/screenshots/admin-pixels-events.png)

### Admin — Mailsuite PDF / CSV Matching

![Admin Mailsuite Matching](docs/screenshots/admin-mailsuite-matching.png)

## Features

- **Strict route tracking** (`worker::Router`):
  - `GET` / `HEAD /img/<id>` (nested slashes supported, e.g. `/img/2026/09/q3-roadmap-sync.png`) — returns a 1×1 transparent PNG by default, or experimental probe payloads by extension (`.woff2` → `font/woff2`, `.css` → `text/css`, `.svg` → 1×1 `image/svg+xml`) with `Access-Control-Allow-Origin: *` and non-tracked `OPTIONS` CORS preflight.
  - `GET` / `HEAD /go/<id>?to=https://...` — tracks click events and redirects (`302`) to `http`/`https` targets.
  - All other unmatched routes (scanners, `/`, `/favicon.ico`, `/robots.txt`, bare `/img/` or `/go/`, and Cloudflare ping IPs) quietly return `204 No Content` without writing to D1 or notifying Telegram.
- **Zero-touch pixel creation & rich telemetry in Cloudflare D1**:
  - Pixels are auto-created on first event hit (`INSERT OR IGNORE`).
  - Persists timestamp, `path`, IP, proxy headers (`X-Real-Ip`, `X-Forwarded-For`, `Via`, `Forwarded`), Cloudflare geolocation (`country`, `region`, `city`, `postal`), `ISP` / `ASN`, `Accept-Language`, `User-Agent`, and `Referer`.
- **Telegram notifications**:
  - Global kill switch (`settings.tg_enabled`) and per-pixel toggles (`pixels.notify_tg`), both editable from `/admin`.
- **Admin UI (`/admin`)**:
  - Built in **PureScript + Halogen 7** with plain CSS and served via **Cloudflare Workers Static Assets** (`run_worker_first = ["/admin", "/admin/*"]`).
  - Optional HTTP Basic / Bearer authentication when `ADMIN_TOKEN` is configured (or protect externally with Cloudflare Access).
  - Client-side **Mailsuite Email Delivery Certificate PDF** (via PDF.js), CSV, and plain-text parser with IANA timezone/DST conversion, 1-to-1 greedy timestamp matching, preview-before-commit workflow, and duplicate detection.

## Architecture

| Layer | Tech | Location |
| --- | --- | --- |
| Edge Worker & REST API | Rust (`worker` crate, `worker::Router`) | `src/lib.rs`, `src/admin.rs`, `src/db.rs`, `src/telegram.rs` |
| Database | Cloudflare D1 (SQLite) | `migrations/0001_init.sql`, `migrations/0002_event_details.sql` |
| Admin UI | PureScript 0.15 + Halogen 7 + plain CSS | `web/src/`, `web/public/` |
| Build pipeline | `sh scripts/build.sh` (hooked into Wrangler `[build]`) | `scripts/build.sh`, `wrangler.example.toml` |
| Tests | Rust unit + local Wrangler/D1 integration test, Spago unit tests | `tests/integration.rs`, `web/test/` |

## Setup & Deployment

### Prerequisites

- Rust toolchain (`wasm32-unknown-unknown` target) and `worker-build`
- Node.js 24+ and npm
- Cloudflare account + Wrangler (`npx wrangler@latest`)

### 1. Configure Wrangler & Secrets

```bash
cp wrangler.example.toml wrangler.toml
cp .dev.vars.example .dev.vars
```

Create your D1 database(s) and put the resulting `database_name` and `database_id` values into your gitignored `wrangler.toml`:

```bash
npx wrangler@latest d1 create emails-tracker-db
```

Apply D1 migrations (locally and/or remotely):

```bash
# Local D1
npx wrangler@latest d1 migrations apply DB --local

# Remote D1 (production / stage)
npx wrangler@latest d1 migrations apply DB --remote
npx wrangler@latest d1 migrations apply DB -e stage --remote
```

Set runtime secrets (never commit real tokens or chat IDs):

```bash
npx wrangler@latest secret put TG_TOKEN
npx wrangler@latest secret put TG_CHAT_ID
npx wrangler@latest secret put ADMIN_TOKEN   # optional; omit if using Cloudflare Access
```

For staging, pass `-e stage` to each `secret put` command.

### 2. Local Development

```bash
npx wrangler@latest dev
```

Wrangler automatically runs `scripts/build.sh` (PureScript Halogen bundle + static assets into `web/dist/` + `worker-build --release`) and serves the admin panel at `http://localhost:8787/admin/`.

### 3. Deploy

```bash
npx wrangler@latest deploy
# or staging:
npx wrangler@latest deploy -e stage
```

## Inserting a Tracking Pixel

Always embed pixels as an external `https://` `<img>` tag (never `cid:` or `data:` URIs, which email clients turn into file attachments on reply/forward):

```html
<img
  src="https://your-worker.example.com/img/2026/09/q3-roadmap-sync.png"
  width="1"
  height="1"
  alt=""
  border="0"
  style="width:1px;height:1px;max-width:1px;max-height:1px;border:0;outline:none;text-decoration:none;"
/>
```

See [NOTES.md](NOTES.md) for a Gmail compose bookmarklet example.

## Testing & Verification

```bash
# Full build (PureScript + Rust WASM)
sh scripts/build.sh

# PureScript Mailsuite parser unit tests
npm --prefix web test

# Rust unit tests + end-to-end local Wrangler/D1/Static Assets integration test
# (uses wrangler.example.toml, no Cloudflare account required)
cargo test

# Linting
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo clippy --tests -- -D warnings
```

## Roadmap

- Per-RCPT tracking
- Known email provider proxy fingerprinting (Gmail `GoogleImageProxy`, Apple MPP, Outlook, Yahoo) and forwarding indicators

## License

Copyright (c) 2026 Meow Labs Inc.

Licensed under the **MIT + No Capture License (MITNC-1.1)** (`SPDX-License-Identifier: LicenseRef-MITNC-1.1`) — a **Source-Available License (Not OSI Open Source)**. See [LICENSE](LICENSE) for the full text.

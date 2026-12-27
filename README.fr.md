# Emails Tracker

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-red.svg)](https://github.com/the-shop/mitnc/blob/v1.1/LICENSE)

[English](README.md) | Français

> Note de traduction : cette version française a été traduite automatiquement à des fins d'apprentissage personnel du français par l'auteure. La version anglaise ([README.md](README.md)) fait foi.

Un service auto-hébergé de pixel de suivi d'e-mails et de redirection de clics pour usage personnel, exécuté sur Cloudflare Workers (Rust + D1 + Static Assets) avec un panneau d'administration en PureScript (Halogen), des notifications Telegram optionnelles et la mise en correspondance des certificats de livraison Mailsuite.

> Note sur la licence : ce projet est distribué en mode Source-Available sous licence [MITNC-1.1](LICENSE) (ce n'est pas une licence open source approuvée par l'OSI). Voir la section [Licence](#licence) pour plus de détails.

## Captures d'écran

> *Note : toutes les captures d'écran ci-dessous sont des exemples anonymisés utilisant des données synthétiques (noms, adresses e-mail, objets et dates fictifs, ainsi que des adresses IP de documentation RFC 5737/3849 ou de proxys publics).*

### Administration — Pixels et événements

![Administration — Pixels et événements](docs/screenshots/admin-pixels-events.png)

### Administration — Correspondance PDF / CSV Mailsuite

![Administration — Correspondance Mailsuite](docs/screenshots/admin-mailsuite-matching.png)

## Fonctionnalités

- Routage de suivi strict (`worker::Router`) :
  - `GET` / `HEAD /img/<id>` (les sous-chemins avec barres obliques sont pris en charge, par ex. `/img/2026/09/q3-roadmap-sync.png`) — renvoie par défaut un PNG transparent 1×1, ou des réponses expérimentales selon l'extension (`.woff2` → `font/woff2`, `.css` → `text/css`, `.svg` → `image/svg+xml` 1×1) avec `Access-Control-Allow-Origin: *` et une réponse `OPTIONS` CORS non suivie.
  - `GET` / `HEAD /go/<id>?to=https://...` — enregistre l'événement de clic et redirige (`302`) vers les cibles `http`/`https`.
  - Toutes les autres routes non reconnues (robots, `/`, `/favicon.ico`, `/robots.txt`, `/img/` ou `/go/` vides, ainsi que les requêtes ping de Cloudflare) renvoient silencieusement `204 No Content` sans écriture dans D1 ni notification Telegram.
- Création automatique des pixels et télémétrie complète dans Cloudflare D1 :
  - Les pixels sont créés automatiquement lors du premier événement (`INSERT OR IGNORE`).
  - Enregistre l'horodatage, `path`, l'IP, les en-têtes proxy (`X-Real-Ip`, `X-Forwarded-For`, `Via`, `Forwarded`), la géolocalisation Cloudflare (`country`, `region`, `city`, `postal`), `ISP` / `ASN`, `Accept-Language`, `User-Agent` et `Referer`.
- Notifications Telegram :
  - Interrupteur global (`settings.tg_enabled`) et interrupteurs par pixel (`pixels.notify_tg`), tous deux modifiables depuis `/admin`.
- Interface d'administration (`/admin`) :
  - Développée en PureScript + Halogen 7 avec du CSS pur et servie via Cloudflare Workers Static Assets (`run_worker_first = ["/admin", "/admin/*"]`).
  - Authentification HTTP Basic / Bearer optionnelle lorsque `ADMIN_TOKEN` est configuré (ou protection externe via Cloudflare Access).
  - Analyse côté client des certificats PDF Mailsuite (via PDF.js), des fichiers CSV et du texte brut, avec conversion de fuseau horaire IANA et heure d'été (DST), appariement glouton 1-pour-1 par fenêtre temporelle, aperçu avant enregistrement et détection des doublons.

## Architecture

| Couche | Technologie | Emplacement |
| --- | --- | --- |
| Worker Edge et API REST | Rust (crate `worker`, `worker::Router`) | `src/lib.rs`, `src/admin.rs`, `src/db.rs`, `src/telegram.rs` |
| Base de données | Cloudflare D1 (SQLite) | `migrations/0001_init.sql`, `migrations/0002_event_details.sql` |
| Interface d'administration | PureScript 0.15 + Halogen 7 + CSS pur | `web/src/`, `web/public/` |
| Chaîne de build | `sh scripts/build.sh` (connecté au `[build]` de Wrangler) | `scripts/build.sh`, `wrangler.example.toml` |
| Tests | Tests unitaires Rust + test d'intégration local Wrangler/D1, tests unitaires Spago | `tests/integration.rs`, `web/test/` |

## Installation et déploiement

### Prérequis

- Chaîne d'outils Rust (cible `wasm32-unknown-unknown`) et `worker-build`
- Node.js 24+ et npm
- Compte Cloudflare + Wrangler (`npx wrangler@latest`)

### 1. Configurer Wrangler et les secrets

```bash
cp wrangler.example.toml wrangler.toml
cp .dev.vars.example .dev.vars
```

Créez votre ou vos bases de données D1 puis renseignez les valeurs `database_name` et `database_id` obtenues dans votre `wrangler.toml` (ignoré par Git) :

```bash
npx wrangler@latest d1 create emails-tracker-db
```

Appliquez les migrations D1 (en local et/ou à distance) :

```bash
# D1 local
npx wrangler@latest d1 migrations apply DB --local

# D1 distant (production / stage)
npx wrangler@latest d1 migrations apply DB --remote
npx wrangler@latest d1 migrations apply DB -e stage --remote
```

Définissez les secrets d'exécution (ne committez jamais de vrais jetons ni d'identifiants de chat) :

```bash
npx wrangler@latest secret put TG_TOKEN
npx wrangler@latest secret put TG_CHAT_ID
npx wrangler@latest secret put ADMIN_TOKEN   # optionnel ; omettre si vous utilisez Cloudflare Access
```

Pour l'environnement `stage`, ajoutez `-e stage` à chaque commande `secret put`.

### 2. Développement local

```bash
npx wrangler@latest dev
```

Wrangler exécute automatiquement `scripts/build.sh` (bundle PureScript Halogen + fichiers statiques dans `web/dist/` + `worker-build --release`) et sert l'interface d'administration sur `http://localhost:8787/admin/`.

### 3. Déploiement

```bash
npx wrangler@latest deploy
# ou pour stage :
npx wrangler@latest deploy -e stage
```

## Insérer un pixel de suivi

Intégrez toujours le pixel via une balise `<img>` externe en `https://` (jamais via `cid:` ni `data:`, que les clients de messagerie transforment en pièces jointes lors d'une réponse ou d'un transfert) :

```html
<img
  src="https://your-worker.example.com/img/2026/09/urgent-mom-job-search.png"
  width="1"
  height="1"
  alt=""
  border="0"
  style="width:1px;height:1px;max-width:1px;max-height:1px;border:0;outline:none;text-decoration:none;"
/>
```

Voir [NOTES.md](NOTES.md) pour un exemple de bookmarklet destiné à Gmail.

## Tests et vérification

```bash
# Build complet (PureScript + Rust WASM)
sh scripts/build.sh

# Tests unitaires PureScript du parseur Mailsuite
npm --prefix web test

# Tests unitaires Rust + test d'intégration complet local Wrangler/D1/Static Assets
# (utilise wrangler.example.toml, aucun compte Cloudflare requis)
cargo test

# Analyse statique
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo clippy --tests -- -D warnings
```

## Feuille de route

- Suivi par destinataire (per-RCPT)
- Identification des proxys de fournisseurs de messagerie connus (Gmail `GoogleImageProxy`, Apple MPP, Outlook, Yahoo) et indicateurs de transfert

## Licence

Copyright (c) 2026 Meow Labs Inc.

Distribué sous licence MIT + No Capture License (MITNC-1.1) (`SPDX-License-Identifier: LicenseRef-MITNC-1.1`) — une licence Source-Available (non approuvée OSI Open Source). Voir [LICENSE](LICENSE) pour le texte complet.

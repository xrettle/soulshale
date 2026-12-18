# Soulshale Inclusive Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `soulshale-inclusive`, a minimal fork of `hthoene/soulshale` that defaults to inclusive offline mode (both Microsoft-authenticated and offline players can join simultaneously), defaults `motd` to `"Minecraft Server"`, safely tracks its own fork releases via `SOULSHALE_UPDATES_REPO`, syncs/builds/releases via GitHub Actions, and deploys a GitHub Pages browser host with a full Settings UI and COOP/COEP service worker.

**Architecture:** Apply a tiny, merge-friendly patch across config defaults (`online-mode`, `enforce-secure-profile`, `motd`), `soulshale-web`, and `updates.rs`. Add three GitHub Actions workflows (`sync-upstream.yml`, `inclusive-release.yml`, `pages.yml`) derived from `${{ github.repository }}` so no local builds or hardcoded repo names are needed. Upgrade `crates/soulshale-web/web/` into a clean, accessible browser server console with a real Settings panel and `coi-serviceworker.js` for GitHub Pages.

**Tech Stack:** Rust (Soulshale workspace, `wasm32-wasip1-threads`), GitHub Actions, GitHub Pages, HTML/CSS/ES Modules, Service Worker.

**Spec:** `docs/superpowers/specs/2026-12-18-soulshale-inclusive-design.md`

## Global Constraints
- Default `online-mode` is `false` across Java (`server.properties`), Bedrock, proxy, and `NetConfig`, keeping `online-mode=true` toggleable.
- Default `enforce-secure-profile` is `false`.
- Default `motd` is `"Minecraft Server"` (editable anytime in `server.properties` and browser Settings).
- Do NOT delete `crates/soulshale-net/src/auth.rs` or rewrite login cryptography (keep upstream merges conflict-free).
- Do NOT bypass Cloudflare Turnstile / CAPTCHA on `tunnel.soulshale.org`.
- Do NOT send unencrypted offline traffic silently through `tunnel.soulshale.org`; surface clear guidance and a custom Relay Gateway setting in the browser UI.
- Never hardcode a personal GitHub username; derive repo slugs from `${{ github.repository }}` and compile-time `SOULSHALE_UPDATES_REPO`.
- Preserve `LICENSE` and `NOTICE` (Apache 2.0).
- Heavy Rust / WASM / WASI SDK builds run on GitHub Actions, not on the user's device.
- UI changes in `crates/soulshale-web/web/` must follow `oil-ui` + `senior-design-orchestrator` rules (single protagonist, single primary action, grayscale structure first, 4.5:1 contrast, `tabular-nums`, accessible labels/focus rings, and headless Chrome screenshot inspection).

## Review Focus
- Existing `server.properties` with an explicit `motd=...` or `online-mode=true` must keep its configured value instead of being overwritten on load.
- `updates.rs` compiled without `SOULSHALE_UPDATES_REPO` (local dev builds) must NOT hit `hthoene/soulshale` releases or overwrite a `soulshale-inclusive` binary.
- `soulshale-web/web/runtime.js` must reject arbitrary `?gateway=` query params on non-localhost production origins while still accepting user-entered relay URLs from the local Settings UI.
- `coi-serviceworker.js` must avoid infinite reload loops if the browser refuses service worker registration or already has `crossOriginIsolated === true`.
- `sync-upstream.yml` must skip already-synced tags and open a PR/issue (never force-push) when an upstream merge has a conflict.

---

### Task 1: Inclusive Offline & MOTD Defaults Patch

**Files:**
- Modify: `crates/soulshale-config/src/properties.rs:298,342,346,533-535`
- Modify: `crates/soulshale-config/src/catalogue.rs:707`
- Modify: `crates/soulshale-net/src/config.rs:239`
- Modify: `crates/soulshale-bedrock/src/lib.rs:138`
- Modify: `crates/soulshale-proxy/src/config.rs:25,197,407,495,751`
- Modify: `crates/soulshale-web/src/defaults.rs:18-24`
- Modify: `crates/soulshale-web/src/settings.rs:23-34`

**Interfaces:**
- Produces: Default `ServerProperties.online_mode == false`, `ServerProperties.enforce_secure_profile == false`, `ServerProperties.motd == "Minecraft Server"`, `BedrockRules.online_mode == false`, `NetConfig::default().online_mode == false`, `BedrockConfig::default().online_mode == false`, proxy `online-mode` defaults `false`, and `"online-mode"` exposed in `soulshale-web` `settings get` / `settings set`.

- [ ] **Step 1: Update unit test expectation in `crates/soulshale-config/src/properties.rs`**
  Update `default_motd_only_fills_a_missing_key` to assert `"Minecraft Server"` for a fresh file, add assertions that `fresh.online_mode == false` and `fresh.enforce_secure_profile == false`, and verify an explicit `online-mode=true` and `motd=Custom Name` in an existing file are preserved untouched.

- [ ] **Step 2: Apply minimal default flips**
  - `crates/soulshale-config/src/properties.rs`:
    - `enforce_secure_profile` default `true` -> `false`
    - `motd` default `"A Soulshale Server".to_owned()` -> `"Minecraft Server".to_owned()`
    - `online_mode` default `true` -> `false`
  - `crates/soulshale-config/src/catalogue.rs`:
    - `bedrock.online_mode`: `vanilla = true` -> `vanilla = false`
  - `crates/soulshale-net/src/config.rs`: `online_mode: true` -> `online_mode: false`
  - `crates/soulshale-bedrock/src/lib.rs`: `online_mode: true` -> `online_mode: false`
  - `crates/soulshale-proxy/src/config.rs`: `online-mode = true` -> `false` in template strings (lines 25, 197) and Rust defaults (lines 407, 495, 751)
  - `crates/soulshale-web/src/defaults.rs`: remove the forced `config.properties.online_mode = true;` override (log an info/warn note when `!config.properties.online_mode` noting that the public `tunnel.soulshale.org` relay requires encrypted/online traffic and offline play needs a self-hosted relay)
  - `crates/soulshale-web/src/settings.rs`: add `"online-mode"` to `PROPERTIES`

- [ ] **Step 3: Review diff for scope and commit**
  Verify `git diff` touches only the listed lines and keeps existing comments accurate.
  Commit: `feat: default online-mode and enforce-secure-profile to false and motd to Minecraft Server`

---

### Task 2: Fork-Safe Auto-Updater (`SOULSHALE_UPDATES_REPO`)

**Files:**
- Modify: `crates/soulshale-server/src/updates.rs:20-35,118-135,195-250`
- Modify: `crates/soulshale-server/src/updates/download.rs:86-96`
- Modify: `crates/soulshale-config/src/catalogue.rs:300-316`

**Interfaces:**
- Produces: `pub(super) fn updates_repo() -> Option<&'static str>` reading `option_env!("SOULSHALE_UPDATES_REPO")` (trimmed, non-empty, ignoring values without `'/'`). `releases()`, `own_release()`, and `plugin_build()` build URLs from that repo instead of hardcoding `hthoene/soulshale`.

- [ ] **Step 1: Add `updates_repo()` and URL helpers in `crates/soulshale-server/src/updates.rs`**
  - Define `const DEFAULT_DOWNLOADS: &str = "https://github.com/hthoene/soulshale/releases";` only as a fallback? No — return `None` when `SOULSHALE_UPDATES_REPO` is unset or empty so local builds never silently download official `hthoene/soulshale` binaries.
  - When `test_releases()` is `None` and `updates_repo()` is `None`, `run()` logs at `debug` level (`"Update check skipped: SOULSHALE_UPDATES_REPO is not set"`) and returns without making HTTP requests.
  - When `updates_repo()` is `Some(repo)`, query:
    - `https://api.github.com/repos/{repo}/releases?per_page=30`
    - `https://api.github.com/repos/{repo}/releases/tags/v{version}%2Bmc{minecraft}`
    - `https://github.com/{repo}/releases`
  - Add a unit test module in `updates.rs` testing URL formatting for a sample repo (`owner/soulshale-inclusive`) and confirming `parse_repo("") == None` and `parse_repo("invalid") == None`.

- [ ] **Step 2: Update `crates/soulshale-server/src/updates/download.rs`**
  - Update `plugin_build()` to use `super::downloads_url()` (returning `""` or skipping remote download cleanly when no repo is configured).

- [ ] **Step 3: Update doc comments in `crates/soulshale-config/src/catalogue.rs:300-316`**
  - Document that update checks target this fork's configured `SOULSHALE_UPDATES_REPO` and are skipped if unset.

- [ ] **Step 4: Commit**
  Commit: `feat(updates): target SOULSHALE_UPDATES_REPO instead of upstream hthoene/soulshale`

---

### Task 3: GitHub Actions Auto-Sync, Release, and Pages Workflows

**Files:**
- Create: `.github/workflows/sync-upstream.yml`
- Create: `.github/workflows/inclusive-release.yml`
- Create: `.github/workflows/pages.yml`
- Create: `.github/upstream-version.txt` (initialized to current synced tag `v0.1.0-beta.34+mc26.4`)

**Interfaces:**
- Consumes: `SOULSHALE_UPDATES_REPO=${{ github.repository }}` env var (from Task 2) and `crates/soulshale-web/web/` static site files (from Task 4).
- Produces: Automated upstream sync, multi-platform binaries + `soulshale-web` bundle GitHub Releases, and deployed GitHub Pages site.

- [ ] **Step 1: Create `.github/upstream-version.txt`**
  Write `v0.1.0-beta.34+mc26.4` (matching the tag cloned from upstream).

- [ ] **Step 2: Create `.github/workflows/sync-upstream.yml`**
  - Triggers: `schedule` (`cron: '0 */6 * * *'`), `workflow_dispatch`.
  - Permissions: `contents: write`, `pull-requests: write`, `actions: write`.
  - Steps:
    1. Checkout fork `main` with full history (`fetch-depth: 0`).
    2. Add `upstream` remote (`https://github.com/hthoene/soulshale.git`) and fetch tags.
    3. Pick latest non-draft release tag from `https://api.github.com/repos/hthoene/soulshale/releases/latest` (or newest `v*+mc*` release tag via releases list since upstream publishes beta prereleases!).
    4. Compare against `.github/upstream-version.txt`; exit cleanly if already synced.
    5. Create branch `sync/<tag>`, merge `<tag>` with `--no-edit`.
    6. On merge conflict: abort merge, open a PR/issue (via `gh` CLI with `GITHUB_TOKEN`) describing the conflicted files so nothing is force-pushed.
    7. On clean merge: update `.github/upstream-version.txt` to `<tag>`, verify key inclusive defaults remain `false` / `"Minecraft Server"` (fail loud if upstream moved them!), push to `main`, push tag `<tag>-inclusive`, and trigger `inclusive-release.yml`.

- [ ] **Step 3: Create `.github/workflows/inclusive-release.yml`**
  - Triggers: `push` tags matching `v*-inclusive` and `workflow_dispatch` (optional `tag` input).
  - Permissions: `contents: write`.
  - Global env: `SOULSHALE_UPDATES_REPO: ${{ github.repository }}`.
  - Jobs:
    - `vanilla-data`: reuse Soulshale's existing vanilla data extraction step from `.github/workflows/release.yml` (check exact commands in `release.yml` first!).
    - `build`: matrix for `linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `windows-x86_64` compiling `cargo build --release -p soulshale` with `SOULSHALE_UPDATES_REPO`.
    - `web`: install `wasm32-wasip1-threads` + `wasi-sdk-34` (same pinned URL & SHA-256 from `.github/workflows/release.yml:386-411`) + `cargo-about`, run `cargo xtask web-bundle`, upload `web-bundle` artifact.
    - `publish`: generate `SHA256SUMS` and publish release via `softprops/action-gh-release@v2` (or `gh release create`).

- [ ] **Step 4: Create `.github/workflows/pages.yml`**
  - Triggers: `workflow_run` on `inclusive-release.yml` completion (`success`), `push` to `main` touching `crates/soulshale-web/web/**` or `.github/workflows/pages.yml`, and `workflow_dispatch`.
  - Permissions: `contents: read`, `pages: write`, `id-token: write`.
  - Steps:
    1. Build or download the latest `web-bundle` artifact from the latest release (fallback: build `soulshale-web` with `wasi-sdk-34` if no release asset exists yet).
    2. Copy `crates/soulshale-web/web/*` (including `coi-serviceworker.js`) over the extracted bundle root, preserving `soulshale-web.wasm` and `manifest.json`.
    3. Write `.nojekyll` and deploy via `actions/upload-pages-artifact` + `actions/deploy-pages`.

- [ ] **Step 5: Validate YAML syntax locally**
  Run: `python3 -c "import yaml, glob; [yaml.safe_load(open(f)) for f in glob.glob('.github/workflows/*.yml')]; print('YAML OK')"`
  (Or fallback parser check if PyYAML is not installed.)

- [ ] **Step 6: Commit**
  Commit: `ci: add upstream sync, inclusive release, and GitHub Pages workflows`

---

### Task 4: GitHub Pages Browser Host UI & COOP/COEP Service Worker

**Files:**
- Create: `crates/soulshale-web/web/coi-serviceworker.js`
- Modify: `crates/soulshale-web/web/runtime.js:49-96,340-382`
- Modify: `crates/soulshale-web/web/index.html`
- Modify: `crates/soulshale-web/web/style.css`
- Modify: `crates/soulshale-web/web/app.js`

**Interfaces:**
- Consumes: `rt.settings.get(id)` / `rt.settings.set(id, values)` (now including `online-mode` from Task 1) and `soulshale-web.wasm`.
- Produces:
  - `coi-serviceworker.js`: injects `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` on Pages responses so `SharedArrayBuffer` works; guards against reload loops if `crossOriginIsolated` stays false.
  - `runtime.js`: adds `configureRelay({ gateway, apiRelay, captcha })` for user-entered Settings UI values (still never allowing untrusted URL query params on non-localhost origins).
  - Clean, accessible `index.html`, `style.css`, and `app.js` following `oil-ui` + `senior-design-orchestrator` rules:
    - North Star: *A quiet, utilitarian server console built for clarity — one live status panel, one primary Start/Stop control, zero clutter.*
    - Dedicated Settings panel (no `prompt()` JSON): **Server Name**, **Description (`motd`, default `"Minecraft Server"`)**, **Online Mode** (default Off, with clear note explaining mixed Microsoft + offline access and public vs custom relay policy), **Relay Gateway URL** (optional custom relay), **Memory**, **Game Mode**, **Difficulty**, **Max Players**, **View Distance**, **Simulation Distance**, **World Seed**, **Whitelist**, **Performance Profile**.
    - Live console with `session.complete` Tab completion, TPS/MSPT/RAM/players readouts (`tabular-nums`), ZIP import/export, optional local folder sync, and Turnstile check link when using a public relay.

- [ ] **Step 1: Add `coi-serviceworker.js` and register it in `index.html`**
  Implement minimal dual-mode (window + service worker) script that skips reloading when `window.crossOriginIsolated` is true or when `sessionStorage` marks a failed attempt.

- [ ] **Step 2: Add `configureRelay()` in `crates/soulshale-web/web/runtime.js`**
  - Keep `configure()` restricted to `DEVELOPER` (localhost) for URL-param protection.
  - Add `configureRelay({ gateway, apiRelay, captcha })` that validates `wss://` (or `ws://` on localhost) and updates `endpoints` when explicitly saved by the user in Settings (`localStorage`).

- [ ] **Step 3: Build `index.html`, `style.css`, and `app.js` (grayscale structure first, then craft polish)**
  - Clean two-column desktop / stacked mobile layout: server sidebar/header selector + primary Start/Stop button, live metrics strip, console pane + command form, and slide/tab Settings panel.
  - Load `oil-ui` / `better-*` / `emil-design-eng` craft principles: 4px spacing grid, crisp hairline borders, 4.5:1+ contrast, `tabular-nums`, keyboard focus rings, `active:scale-[0.98]` press states gated with `@media (hover: hover)`, `prefers-reduced-motion`.

- [ ] **Step 4: Syntax check & visual screenshot inspection loop**
  - Run `node --check crates/soulshale-web/web/*.js`.
  - Serve `crates/soulshale-web/web/` locally on a quick static Python HTTP server, capture desktop & mobile screenshots in headless Chrome, inspect via `read_file`, fix any layout/contrast/typography issues, and re-screenshot until satisfied.

- [ ] **Step 5: Commit**
  Commit: `feat(web): add GitHub Pages COOP/COEP worker and server settings console UI`

---

### Task 5: README & Docs Update

**Files:**
- Modify: `README.md` (add concise Soulshale Inclusive section at the top explaining default offline mode, `"Minecraft Server"` MOTD, GitHub Actions auto-sync, GitHub Pages hosting setup, and Horizon/Eaglercraft compatibility — keeping upstream README credits and Apache 2.0 attribution intact).

- [ ] **Step 1: Add Soulshale Inclusive quick-start & setup guide to `README.md`**
  Include exact 3-step setup after pushing to GitHub:
  1. Push this repo to GitHub (`Settings -> Actions -> General`: allow Read and write permissions).
  2. Enable GitHub Pages (`Settings -> Pages -> Source: GitHub Actions`).
  3. Trigger `Sync Upstream` (or wait for the 6-hour schedule) to publish the first release and live Pages site.

- [ ] **Step 2: Commit**
  Commit: `docs: document soulshale-inclusive setup, offline defaults, and Pages hosting`

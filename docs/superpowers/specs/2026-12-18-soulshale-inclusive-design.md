# Soulshale Inclusive Design

## Intent & Why

Official Soulshale defaults to `online-mode=true`, so offline clients (such as Horizon offline in `horizon-main` or Eaglercraft via proxy) hit:
`"Failed to connect to the server. Failed to log in: This server requires a Microsoft-authenticated Minecraft account"`.

`soulshale-inclusive` is a minimal, continuously synced fork of `hthoene/soulshale` that:
1. Works out of the box without Microsoft authentication so everyone can join (Java 1.20–26.4.1 including Horizon's 26.3, plus Bedrock).
2. Delegates syncing, building, releasing, and browser hosting to **GitHub Actions** and **GitHub Pages** so nothing needs to be built on the user's machine.
3. Provides a **GitHub Pages browser host** (using Soulshale's existing `soulshale-web` WebAssembly build) with a clean UI to launch/manage a server in the browser and configure server name and description (`motd`).

## Goals, Non-Goals, and Anti-Goals

### Goals
- **Minimal, merge-friendly offline patch:** Flip `online-mode` and `enforce-secure-profile` defaults to `false` across Java (`server.properties`), Bedrock, proxy, and `NetConfig`, and let `soulshale-web` honor `online-mode` instead of unconditionally forcing `true`. With `online-mode=false`, **both** Microsoft-authenticated players and offline players can join the same server at the same time (clients with Microsoft accounts join seamlessly when the server skips the auth challenge, and offline clients like Horizon offline join using their username). `online-mode=true` remains toggleable if an operator ever wants strict verification or the public `tunnel.soulshale.org` relay.
- **Safe self-updating:** Wire `updates.rs` to a build-time `SOULSHALE_UPDATES_REPO` (set by GitHub Actions to `${{ github.repository }}`) so `soulshale-inclusive` servers never overwrite themselves with official `hthoene/soulshale` releases. If built without it, disable upstream auto-update downloads rather than reverting to official binaries.
- **Automated upstream sync & release (GitHub Actions):**
  - Scheduled workflow (`.github/workflows/sync-upstream.yml`) checks `hthoene/soulshale` for new release tags, merges the tag into the fork branch, resolves/flags conflicts cleanly, and triggers a release build.
  - Builds release binaries (via existing release workflow patterns, reusing `ubuntu-latest` / `macos-latest` runners) and the `soulshale-web` WASM bundle, publishing them to the fork's GitHub Releases.
- **GitHub Pages browser host:**
  - Deploys a polished static site from `soulshale-web` via `.github/workflows/pages.yml` to GitHub Pages.
  - Includes a small COOP/COEP service worker (`coi-serviceworker.js`) so `SharedArrayBuffer` / WASM threads work on GitHub Pages (which cannot set custom HTTP response headers).
  - Replaces the bare developer JSON `prompt()` settings with a real UI form covering:
    - **Server name** (stored in browser server metadata, shown in the page/console, and optionally passed as `server-name` / first line label)
    - **Server description (`motd`)** (persisted to `server.properties`, defaulting to `"Minecraft Server"` and editable anytime)
    - **Online mode** toggle (`false` default for offline play; `true` available for official Microsoft auth / public relay)
    - **Relay gateway** setting (supports custom self-hosted relay for offline browser play, while warning clearly when using `tunnel.soulshale.org` — see Constraints)
    - Core controls: Create/rename/remove server, EULA checkbox, memory picker, Start/Stop, live console with command input, player/TPS stats, ZIP import/export, optional folder sync, and settings for gamemode, difficulty, max players, view distance, seed, and whitelist.
- **Configurable server name & description in core config:**
  - Update default `motd` in `crates/soulshale-config/src/properties.rs` from `"A Soulshale Server"` to `"Minecraft Server"` (configurable anytime via `server.properties` `motd=...` and the browser UI).
  - Add `"online-mode"` to `crates/soulshale-web/src/settings.rs` so the browser Settings UI can read/write it directly.
  - Add optional `server-name` display label support in `soulshale-web` metadata/settings and clarify in docs/UI that Minecraft Java Edition's multiplayer server list shows `motd` (description) while the title in a player's server list is local to their client.

### Non-Goals
- Removing `crates/soulshale-net/src/auth.rs` or rewriting login cryptography (keeping the patch small guarantees clean automatic merges with future `hthoene/soulshale` releases).
- Bypassing or automating Cloudflare Turnstile / CAPTCHA on `tunnel.soulshale.org` (users complete it themselves in the popup window when using that relay).
- Sending unencrypted offline traffic through `tunnel.soulshale.org` against its stated encrypted-traffic requirement.
- Modifying `horizon-main`.

### Anti-Goals
- Upstream auto-updates silently reverting a `soulshale-inclusive` binary back to official `online-mode=true`.
- Local-only build scripts that require running Rust/WASI builds on the user's device.
- Breaking existing `online-mode=true` compatibility if an operator chooses to turn it on for a public relay or mixed server.

## Constraints
- **Public relay policy (`tunnel.soulshale.org`):** Upstream `crates/soulshale-web/src/defaults.rs` notes that `tunnel.soulshale.org` is meant to carry encrypted (online-mode) Minecraft play traffic. On the GitHub Pages UI, offline mode (`online-mode=false`) is the default for direct/self-hosted relays; if the user enables the public `tunnel.soulshale.org` relay, the UI explains the requirement and lets them switch `online-mode` on or supply a custom relay URL.
- **GitHub Pages headers:** Pages does not send `Cross-Origin-Opener-Policy: same-origin` or `Cross-Origin-Embedder-Policy: require-corp`, so the Pages bundle uses a lightweight COOP/COEP service worker to enable `SharedArrayBuffer`.
- **Vanilla data & WASI SDK:** Building `soulshale-web` requires `wasi-sdk-34` and extracted Vanilla data (already handled in `.github/workflows/release.yml` on GitHub Actions runners).
- **Repo identity:** The local clone currently points `origin` to `hthoene/soulshale`. All workflows derive repo names from `${{ github.repository }}` so they work immediately once pushed to the user's fork/repo.
- **Notice / Licensing:** Preserve Apache 2.0 `LICENSE` and `NOTICE` per Soulshale's terms.

## Approaches Considered

1. **Fork + GitHub Actions auto-sync/release + GitHub Pages browser host (Picked):**
   - Minimal source patch flipping defaults to `false`, configurable `SOULSHALE_UPDATES_REPO`, automated upstream release sync workflow, full Actions-built releases + WASM bundle deployed to GitHub Pages with COOP/COEP service worker and improved web UI.
   - *Trade-off:* Requires pushing to the user's own GitHub repo and enabling Pages/Actions permissions. Zero work on the user's local machine.
2. **Local sync & rebuild script:**
   - Rejected by the user ("Nothing should run on my device unless I am running a server").
3. **Unmodified official binary + wrapper:**
   - Rejected because the user specifically wants a `soulshale-inclusive` distribution that works offline out of the box without users editing `server.properties`.

## Design Breakdown (Builder Calls Marked)

1. **Minimal Offline Patch**
   - `crates/soulshale-config/src/properties.rs`:
     - `online_mode` default `true` -> `false`
     - `enforce_secure_profile` default `true` -> `false`
     - `motd` default `"A Soulshale Server"` -> `"Minecraft Server"` (and update matching unit test assertion)
   - `crates/soulshale-config/src/catalogue.rs`:
     - `bedrock.online_mode` default `vanilla = false`
   - `crates/soulshale-net/src/config.rs`:
     - `online_mode: false`
   - `crates/soulshale-bedrock/src/lib.rs`:
     - `online_mode: false`
   - `crates/soulshale-proxy/src/config.rs`:
     - `online_mode: false` (defaults and TOML template comments)
   - `crates/soulshale-web/src/defaults.rs`:
     - Respect `server.properties` `online-mode` instead of forcing `true` (and log a clear note when running offline over a relay).
   - `crates/soulshale-web/src/settings.rs`:
     - Add `"online-mode"` to `PROPERTIES` so the browser Settings panel reads/writes it.
   - `crates/soulshale-web/web/runtime.js`:
     - Allow configuring custom relay endpoints (`gateway`, `apiRelay`, `captcha`) from the user's own Settings UI on GitHub Pages (still never from arbitrary URL query parameters on production sites). *(Builder call: prevents link-spoofing while letting self-hosted relay users actually use offline mode in the browser.)*

2. **Safe Auto-Updater Wiring**
   - `crates/soulshale-server/src/updates.rs`:
     - Use `option_env!("SOULSHALE_UPDATES_REPO")` (falling back to checking disabled / log-only when unset) for `RELEASES`, `RELEASE_BY_TAG`, and `DOWNLOADS` instead of hardcoding `hthoene/soulshale`.
     - Existing `updates.check` stays `true` only when `SOULSHALE_UPDATES_REPO` is configured (or points cleanly to the fork).

3. **GitHub Actions Workflows**
   - `.github/workflows/sync-upstream.yml`:
     - Runs on a schedule (e.g., every 6 hours) + `workflow_dispatch`.
     - Fetches `upstream` (`https://github.com/hthoene/soulshale.git`) tags, compares newest release tag against a tracked marker/last synced tag, merges the new tag into `main` (preferring our fork branch on predictable files or opening a PR/issue on conflict), pushes, and triggers release + Pages build.
     - *(Builder call: auto-opens a PR/issue instead of force-pushing if an upstream merge has a real conflict.)*
   - `.github/workflows/inclusive-release.yml`:
     - Triggered by new synced tags or `workflow_dispatch`.
     - Builds platform binaries and `soulshale-web` WASM bundle with `SOULSHALE_UPDATES_REPO=${{ github.repository }}` (reusing the repo's existing release build setup & `wasi-sdk-34` pin).
     - Publishes release assets + `SHA256SUMS`.
   - `.github/workflows/pages.yml`:
     - Triggered after `inclusive-release.yml` succeeds, on web UI pushes, or `workflow_dispatch`.
     - Assembles the static GitHub Pages artifact from the built `soulshale-web` bundle + `coi-serviceworker.js` + polished `index.html`, `style.css`, and `app.js`, and deploys via `actions/deploy-pages`.

4. **GitHub Pages Browser Host UI (`crates/soulshale-web/web/`)**
   - Designed under `oil-ui` + `senior-design-orchestrator` principles: clean, restraint-focused server console aesthetic with a single primary action (Start/Stop server), grayscale structure first, crisp typography (`tabular-nums` for TPS/MSPT/RAM/players), accessible labels/focus states, and visual verification via headless Chrome screenshots.
   - Includes a real Settings drawer/panel (no raw `prompt()` JSON):
     - Server Name (browser/console display name)
     - Description / MOTD (sent to Minecraft's multiplayer server list)
     - Online Mode toggle (default Off) + clear note about public vs custom relay
     - Custom Relay Gateway URL (optional; defaults to `tunnel.soulshale.org` with clear guidance)
     - Game mode, difficulty, max players, view distance, simulation distance, world seed, whitelist toggle & list, performance profile, memory MiB selector.
   - Console view with live output, command input, Tab completion (`session.complete`), live status badge, TPS/memory metrics, ZIP export/import, and optional local folder sync.
   - Includes `coi-serviceworker.js` for automatic COOP/COEP cross-origin isolation on GitHub Pages.

## Left to the Builder
- Exact release target matrix (start with Linux x86_64/aarch64, macOS aarch64/x86_64, Windows x86_64, plus `web` bundle — keeping Actions runtime reasonable and free on public repos).
- Exact visual styling and layout details of the GitHub Pages UI (verified via screenshot inspection loop).
- Checking `cargo test` on modified Rust crates and `node --check` / headless Chrome rendering on the web UI (delegating heavy full release/WASI compilation to GitHub Actions if local `wasi-sdk` isn't installed).

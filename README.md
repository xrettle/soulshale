<p align="center">
  <img src="docs/assets/logo.svg" width="112" alt="Soulshale logo">
</p>

<h1 align="center">Soulshale Inclusive</h1>

<p align="center">
  <b>Vanilla Minecraft in Rust — open to authenticated and offline players alike.</b><br>
  A minimal, auto-synced fork of <a href="https://github.com/hthoene/soulshale">hthoene/soulshale</a> that defaults to inclusive offline mode (<code>online-mode=false</code>) and ships with GitHub Actions auto-sync and a GitHub Pages browser host.
</p>

## Soulshale Inclusive changes

- **Inclusive access by default:** `online-mode=false` and `enforce-secure-profile=false` across Java (`server.properties`), Bedrock, proxy, and `NetConfig`. Both Microsoft-authenticated players and offline players (such as Horizon offline) can join the same server at the same time. Set `online-mode=true` anytime if you want strict verification.
- **Cheats enabled by default (`allow-cheats=true`):** Non-operator players get permission level 2 (`GAMEMASTERS`), so anyone can switch game modes (`/gamemode creative|survival|adventure|spectator` or `F3+F4`), change difficulty (`/difficulty peaceful|easy|normal|hard` or the Pause Menu selector), and use `/effect`, `/give`, `/tp`, `/time`, and `/weather`. Admin/owner commands (`/op`, `/deop`, `/kick`, `/ban`, `/whitelist`, `/stop`) stay restricted to operators (levels 3–4). Set `allow-cheats=false` in `server.properties` or **Options** to lock commands back to operators.
- **Fullbright for Horizon players:** [xrettle/horizon](https://github.com/xrettle/horizon) allows toggling Horizon's built-in **Video Settings → Fullbright** (and `key.fullbright`) on multiplayer servers instead of holding it off. On unmodified clients, players can run `/effect give @s night_vision infinite 0 true` anytime because cheats are on by default.
- **Default MOTD:** `"Minecraft Server"` (editable anytime in `server.properties` or in the browser host's Options screen).
- **Fork-safe auto-updates:** `updates.rs` reads `SOULSHALE_UPDATES_REPO` at build time (set by GitHub Actions to your repository slug) so servers never overwrite themselves with official `hthoene/soulshale` binaries. Local builds without `SOULSHALE_UPDATES_REPO` skip remote update checks.
- **Automated upstream sync & releases (GitHub Actions):**
  - `.github/workflows/sync-upstream.yml` checks `hthoene/soulshale` every 6 hours, merges new release tags into `main`, verifies inclusive defaults survived the merge, and triggers a release build (opening a GitHub issue on merge conflicts instead of force-pushing).
  - `.github/workflows/inclusive-release.yml` builds Linux (`x86_64`, `aarch64`), macOS (`aarch64`), Windows (`x86_64`), Linux launcher jars (`soulshale-inclusive-linux-x86_64.jar`, plus versioned `linux-x86_64` and `linux-aarch64` jars), and the `soulshale-web` WASM bundle and publishes them to GitHub Releases.
  - `.github/workflows/pages.yml` deploys the browser host (with `coi-serviceworker.js` for `SharedArrayBuffer` / WASM threads and a Windows 95 React95 UI) to GitHub Pages.
- **Public relay note:** Soulshale's public `tunnel.soulshale.org` relay expects encrypted `online-mode` traffic. For offline browser hosting, configure a self-hosted relay URL (`wss://...`) in **Options → Relay Gateway URL** or switch **Online Mode** ON.

### Free 24/7 hosting (no credit card required)

Every release ships `soulshale-inclusive-linux-x86_64.jar` (built via `tools/jar-launcher` and `scripts/release/inclusive-jar.sh`), which runs on any host that accepts a custom Minecraft `.jar`:

1. Download `soulshale-inclusive-linux-x86_64.jar` from the [latest release](https://github.com/xrettle/soulshale/releases/latest) (plus `server.properties` and `eula.txt` exported from the **Free Hosts** tab on GitHub Pages).
2. Create a free server on a no-card host such as **TickHosting** (4–8 GB RAM, custom `.jar` + SFTP, timer renewal), **FalixNodes** (~3 GB RAM, panel/SFTP, auto-sleep / wake-on-join), or **Minefort** (1 GB RAM, SFTP, auto-sleep / wake-on-join).
3. Upload the files via File Manager or SFTP, rename the jar to `server.jar` if required, select it in the panel's startup settings, and click **Start**.

> **Important caveats:** **Wispbyte** prohibits Minecraft servers on its free tier (bots/APIs only; Minecraft requires a paid plan). If a free host mounts your server directory with `noexec`, the launcher jar prints an error and exits — switch to another host or run the native binary locally with free [playit.gg](https://playit.gg/).

### GitHub setup (zero local builds needed)

1. Push this repo (branch `main`) to your own GitHub repository.
2. In **Settings → Actions → General**, enable **Read and write permissions** (and allow Actions to create/approve PRs if desired).
3. In **Settings → Pages**, set **Source** to **GitHub Actions**.
4. Run **Actions → Sync Upstream Soulshale** (or **Inclusive Release**) to publish the first release and deploy the browser host.

---

<h1 align="center">Soulshale</h1>

<p align="center">
  <b>Vanilla Minecraft. Written in Rust.</b><br>
  A Minecraft: Java Edition server that aims to play exactly like Vanilla, while being fast and light on memory.
</p>

<p align="center">
  <a href="https://github.com/hthoene/soulshale/actions/workflows/ci.yml?query=branch%3Adev"><img src="https://img.shields.io/github/actions/workflow/status/hthoene/soulshale/ci.yml?branch=dev&label=CI&logo=github" alt="CI status on dev"></a>
  <a href="https://github.com/hthoene/soulshale/releases"><img src="https://img.shields.io/github/v/release/hthoene/soulshale?include_prereleases&sort=semver&label=release" alt="Latest release"></a>
  <a href="https://hub.docker.com/r/thoenehannes/soulshale"><img src="https://img.shields.io/docker/v/thoenehannes/soulshale/beta?label=docker&logo=docker&logoColor=white" alt="Docker image"></a>
  <img src="https://img.shields.io/badge/Minecraft-26.4.1-62b47a" alt="Minecraft 26.4.1">
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fhthoene%2Fsoulshale%2Fdev%2FCargo.toml&query=%24.workspace.package%5B%22rust-version%22%5D&label=rust&logo=rust&color=dea584" alt="Rust version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/hthoene/soulshale?color=blue" alt="License: Apache 2.0"></a>
  <a href="https://github.com/hthoene/soulshale/stargazers"><img src="https://img.shields.io/github/stars/hthoene/soulshale?style=flat&logo=github" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="https://soulshale.org"><img src="https://img.shields.io/badge/website-soulshale.org-e2ac3f" alt="Website"></a>
  <a href="https://docs.soulshale.org"><img src="https://img.shields.io/badge/docs-docs.soulshale.org-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#try-it">Try it</a> ·
  <a href="#features">Features</a> ·
  <a href="#how-light-is-it">Benchmarks</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="https://github.com/hthoene/soulshale/releases">Downloads</a>
</p>

> **Beta.** Soulshale `0.1.0-beta.34` is a beta. Back up your worlds and report problems in the
> [issues](https://github.com/hthoene/soulshale/issues) or on [Discord](https://discord.soulshale.org).

> **Built with AI.** Soulshale is developed with AI. How we use it and how we keep the quality up:
> [Transparency regarding the use of AI](https://docs.soulshale.org/use-of-ai).

## Why I'm building this

My goal with Soulshale has been, from the very beginning of development, to create a clean, high-performance, and customizable structure that can be easily expanded upon with AI models. I don’t want the project to end up as AI slop, which is why I place a great deal of importance on its architecture. I want to keep Soulshale up to date, fix bugs, and maintain a strong foundation. Major changes can be made easily in plugins or forks—the code is built for that.

— Hannes (Translated with DeepL)

## Try it

Join the public test server with Minecraft: Java Edition 26.4.1 (or any version from 1.20):

```
soulshale.org
```

The test server runs the newest development build, and its world is reset every Monday.

Or get your own free Soulshale test server at [megapanel.cloud](https://megapanel.cloud).

## Features

- **Plays like Vanilla.** Minecraft 26.4.1 with Vanilla world generation, mobs, redstone, commands and survival.
- **Every player joins.** Java clients from 1.20 to 26.4.1, and Bedrock players (built in).
- **Native and WebAssembly (WASM) plugins.** Native plugins in Rust or C load directly with a
  stable API; WASM plugins load through an optional layer.
- **Paper and Spigot plugins (beta).** Put the jars into `plugins/`.
  The [Open Bukkit Layer](https://github.com/hthoene/open-bukkit-layer) can also be used by other
  servers; its interface is still being reworked for that, so expect changes.
- **Your worlds.** Vanilla, Paper and Spigot worlds open as they are.
- **Profiles.** `balanced` (default: faster than Vanilla without changes players notice) or
  `vanilla` for the most exact Vanilla behaviour.
- **Runs anywhere.** Windows, Linux, macOS, Docker and Pterodactyl. No Java needed.

## How light is it?

| | Soulshale | Paper 26.3 |
|---|---:|---:|
| RAM at idle | **47 MiB** | 1366 MiB |
| RAM with 100 players | **304 MiB** | 3003 MiB |
| Start (existing world) | **0.5 s** | 13.6 s |

All numbers, charts and how they were measured:
[soulshale.org/benchmarks](https://soulshale.org/benchmarks).

### Even on a Raspberry Pi Zero 2 W

[![Soulshale on a Raspberry Pi Zero 2 W](https://img.youtube.com/vi/9KON9IM9CcQ/maxresdefault.jpg)](https://youtu.be/9KON9IM9CcQ)

A test with Soulshale `0.1.0-beta.13` on a Raspberry Pi Zero 2 W (four 1 GHz cores, 512 MB RAM),
Raspberry Pi OS Lite 64-bit, a SanDisk Ultra microSD card and the built-in WiFi. Friends joined
from outside over the internet.

- Started in about **5 seconds** with a new world, limited to 3 of the 4 cores.
- About **155 MiB RAM** with one player.
- **8–11 ms per tick** while playing (50 ms is the limit for 20 ticks per second).

## Quick start

### Download

Get the program for your system from the
[releases](https://github.com/hthoene/soulshale/releases), put it into its own folder and start it.
On Linux take the `.tar.xz` archive (`tar -xf <file>`): it also holds `soulshale-gnu`, which loads
the plugins. The single Linux program loads plugins only together with it; it downloads it from its
own release on the first start with plugins.
On the first start, accept the [Minecraft EULA](https://aka.ms/MinecraftEULA).

### Linux and Raspberry Pi (64-bit, systemd), with autostart

```sh
curl -fsSL https://raw.githubusercontent.com/hthoene/soulshale/main/scripts/install.sh | sudo sh
```

It installs the newest release into `/opt/soulshale` as a service; run it again to update. Read
[the script](scripts/install.sh) first if you like; `sh install.sh --help` lists its options.

### Docker

```sh
docker run -d -p 25565:25565 -v soulshale-data:/data -e SOULSHALE_EULA=true thoenehannes/soulshale
```

### Hosts that only start a jar

Upload `soulshale-<version>-mc<minecraft>-<os>-<arch>.jar` for the host's system (or `soulshale-<version>-mc<minecraft>.jar` for every system) from the release as the server jar ([details](docs/server-jar.md)).

### Next steps

- [Documentation](https://docs.soulshale.org): installation, Pterodactyl, configuration and everything else
- [Configuration](docs/configuration.md) · [Commands](docs/commands.md) · [Worlds](docs/worlds.md) · [Updating](docs/updating.md)

## Contributing

The project owner ([@hthoene](https://github.com/hthoene)) decides what goes into Soulshale and
how it changes. Bug fixes are always welcome as pull requests. For features and other changes,
open an issue and agree on them first; pull requests without that may be closed. Base pull
requests on `dev`. See [CONTRIBUTING.md](CONTRIBUTING.md) and the
[architecture guide](docs/architecture/README.md). Report security problems privately, see
[SECURITY.md](SECURITY.md).

## Star History

<a href="https://www.star-history.com/?repos=hthoene%2Fsoulshale&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=hthoene/soulshale&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=hthoene/soulshale&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=hthoene/soulshale&type=date&legend=top-left" width="520" />
 </picture>
</a>

## License

Licensed under the [Apache License, Version 2.0](LICENSE); see
[NOTICE](NOTICE).

Soulshale is not an official Minecraft product and is not approved by or associated with Mojang
or Microsoft. It contains no Minecraft code or assets.

<div align="center">

<img src="public/looma-one-logo.svg" alt="Looma One" width="96" height="96" />

# Looma One

**The home of the Looma Suite.**<br />
Install and update every Looma app, sign in once, and share one private AI engine across the whole suite.
Native Rust, checksum-verified downloads, local models, and it keeps working without internet.

[![Latest release](https://img.shields.io/github/v/release/Boxode/looma-one?display_name=tag&sort=semver&label=release&color=2F6BFF)](https://github.com/Boxode/looma-one/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/Boxode/looma-one/release.yml?label=build)](https://github.com/Boxode/looma-one/actions/workflows/release.yml)
[![Tests and security](https://img.shields.io/github/actions/workflow/status/Boxode/looma-one/ci.yml?label=tests%20and%20security)](https://github.com/Boxode/looma-one/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache%202.0-D22128)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-1f2937)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-native%20core-000000?logo=rust&logoColor=white)
![React 19](https://img.shields.io/badge/React-19-149ECA?logo=react&logoColor=white)

[Download](https://github.com/Boxode/looma-one/releases/latest) ·
[Website](https://getlooma.one/apps/desktop) ·
[Documentation](docs) ·
[Report an issue](https://github.com/Boxode/looma-one/issues)

<p align="center">
  <img src="docs/images/home.png" alt="Looma One home screen: a single stats card (apps in the suite, installed, updates) above one card per Looma app with its version, installer size and an accent bar." width="100%" />
  <br />
  <sub><b>One window for the whole suite.</b> Screenshots show the Spanish interface, the only one for now.</sub>
</p>

</div>

---

> **Project status:** version **0.1.0**. This is an early release: the foundation works and is tested
> automatically, but it is not a stable version yet. Use it knowing that things will change and bugs remain to be fixed.
> [Known gaps](#status-and-known-gaps) are listed openly below.

## A tour

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/apps.png" alt="Applications screen: Looma Docs lit up in blue with its version and an Open button; Looma Sheets, Slides and PDF in grey with a Coming soon tag." width="100%" />
      <p align="center"><sub><b>Your suite, at a glance.</b> What is installed lights up; the rest waits in grey. Every download is checked against its sha256 before it runs.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/ai.png" alt="AI and MCP screen: hardware summary, the shared engine connected to every app, a running local model, connected apps with a Allow cloud switch, and cloud providers with your own keys." width="100%" />
      <p align="center"><sub><b>One engine for every app.</b> Install a model once and every app of the suite uses it, privately, on your machine.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/account.png" alt="Account screen: a large welcome headline, the suite app chips, an Optional notice, and a sign-in card with email, password and Google, Microsoft and GitHub buttons." width="100%" />
      <p align="center"><sub><b>Sign in once.</b> Your name and photo follow you into every app. Only your identity is shared, never your session.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/files.png" alt="Files screen shown offline: recent documents from the suite on the left and an offline queue with a pending Looma Sheets install on the right." width="100%" />
      <p align="center"><sub><b>Works without internet.</b> Recent documents from all apps, and an offline queue that finishes your installs when the connection returns.</sub></p>
    </td>
  </tr>
  <tr>
    <td colspan="2" valign="top">
      <img src="docs/images/settings.png" alt="Settings and diagnostics: Looma One update, looma:// link registration, data and cache folders, and a copyable diagnostic report." width="100%" />
      <p align="center"><sub><b>Settings and diagnostics.</b> Self-update, <code>looma://</code> links, data folders, and a diagnostic report that never includes keys, tokens or your documents.</sub></p>
    </td>
  </tr>
</table>

## Why Looma One

- **One place for the suite.** Install, update, roll back and open Looma Docs, Sheets, Slides and PDF from a single
  window, instead of hunting for installers on separate pages.
- **Verified by default.** Rust picks the URL, the size and the sha256 from the catalog; nothing runs if the checksum
  does not match. Downloads are limited to GitHub Releases and the Looma CDN.
- **One AI engine, shared.** Download a model once and every app uses it through a private local gateway. Apps can
  still bring their own models; Looma One does not get in the way.
- **Your keys stay yours.** Cloud provider keys live in the operating system keychain. Apps never see them, and a cloud
  call only happens if you allowed that app to make it.
- **One account.** Sign in once. Your name and photo appear in every app, without any app handling your password or
  your session.
- **Local-first.** It starts, shows your suite, runs local models and queues your installs with no connection at all.
- **Light.** A Rust core inside a Tauri v2 shell. No bundled Chromium, no Electron.
- **Open.** Apache License 2.0, with tests that gate every release.
- **Cross-platform.** Windows, macOS (Apple Silicon and Intel) and Linux. See [known gaps](#status-and-known-gaps) for
  what has been verified where.

## What's included

### Suite management

- **Catalog.** The list of apps and their installers comes from the Looma website, is cached for offline use, and is
  parsed strictly: unknown apps, dangerous file names and absurd sizes are dropped.
- **Install and update** with progress, cancel, and a **rollback** to the previous version (the last two verified
  installers per app are kept).
- **Installer choice per system:** `.exe` or `.msi` on Windows, `.dmg` on macOS, AppImage on Linux (`.deb` and `.rpm`
  need administrator rights, so they are never installed silently).
- **Always current.** Looma One never assumes which version is installed: it reads it again on start, when the window
  regains focus and after every operation, because each app can also update itself.
- **Self-update** of Looma One through the same verified pipeline.
- **Open** any installed app from its card.

### `looma://` links

Websites and apps can bring people straight to Looma One. Only two exact forms are accepted (a closed list, enforced in
Rust):

| Link | Effect |
| --- | --- |
| `looma://open` | Brings the window to the front. |
| `looma://install/<app-id>` | Shows a request to install or update that app. **It never installs anything by itself:** you press the button. |

See [`docs/DEEP-LINKS.md`](docs/DEEP-LINKS.md).

### Local AI for the whole suite

| Capability | Details |
| --- | --- |
| **One engine** | [`llama.cpp`](https://github.com/ggml-org/llama.cpp) (`llama-server`), downloaded from its GitHub Releases and installed only if the release publishes the package's sha256. |
| **Model catalog** | GGUF models from Hugging Face, with a recommendation based on your RAM, CPU threads and free disk, and warnings when a model is too heavy. Each download is verified against the size and sha256 Hugging Face announces. |
| **On demand** | The engine starts when an app asks for it and stops after **15 minutes** without use. |
| **Private gateway** | An OpenAI-compatible API on `127.0.0.1` (ports 11430-11436). Each app gets its **own token**, which you can revoke. Browsers cannot use it: requests with an `Origin` header are rejected. |
| **Reuse** | Models already downloaded by Looma Docs can be adopted without using extra disk space. |

### Cloud providers with your own keys (optional)

OpenAI, Anthropic, Google Gemini, xAI Grok, or any OpenAI-compatible endpoint (including Ollama on this machine).

- Keys are stored **only in the system keychain** (Windows Credential Manager, macOS Keychain, Secret Service on
  Linux). The interface only ever receives "there is a key" and its last four characters.
- Two permissions, both yours: the provider must be enabled with a key, **and** the app must have *Allow cloud*.
  Without both, no request leaves your computer.
- Fixed destinations per provider, no redirects, and the provider key never reaches the app.

See [`docs/PROVIDERS.md`](docs/PROVIDERS.md).

### MCP servers, shared

Add a Model Context Protocol server once and choose which apps may use it. Apps reach it through the gateway; Looma One
adds the authentication, so the apps never see your credentials. See [`docs/MCP.md`](docs/MCP.md).

### Looma account (optional)

Sign in with email and password, Google, Microsoft or GitHub, with **two-step verification (TOTP)**. The session uses
PKCE and OAuth returns on a temporary local port. Without an account everything keeps working in local mode.

**Shared identity.** Looma One tells the apps of the suite who you are: name, email, provider and photo, through the
local gateway and only with each app's token. It never shares access or refresh tokens: they rotate, so sharing them
across processes would invalidate your session. See [`docs/ACCOUNT.md`](docs/ACCOUNT.md).

### Files and the offline queue

- **Recent documents** from every app of the suite, read from the lists the apps keep on your machine. Looma One never
  uploads your documents anywhere.
- **Offline queue.** Ask for an install or update without internet and it waits in order; it is attended on its own when
  the connection returns. The queue stores only the request: the version and the installer are chosen and verified at
  that moment.

See [`docs/FILES.md`](docs/FILES.md).

### Background mode

If an AI model is running when you close the window, Looma One **stays in the system tray** and shows a notification
(Windows, macOS and Linux) so it never surprises you. It keeps serving the apps until the model stops, either because
you stop it or because it has been idle for 15 minutes, and then it exits on its own. With no active model, closing the
window closes the app completely.

### Settings and diagnostics

Self-update, `looma://` registration (optional in the portable edition), data and logs folders, clearing the installer
cache, and a **diagnostic report** you can copy into a bug report. It never includes keys, tokens or the contents of
your documents, and your home folder appears as `~`.

## Downloads

Installers are published under [**Releases**](https://github.com/Boxode/looma-one/releases/latest).

| System | File | Requirement |
| --- | --- | --- |
| **Windows** | `*-setup.exe` (recommended) or `*.msi` | Windows 10 or 11 (64-bit) |
| **macOS** | `*_universal.dmg` (Apple Silicon and Intel) | macOS 13.3 or later |
| **Linux** | `*.AppImage`, `*.deb` or `*.rpm` | 64-bit Linux |
| **Portable** (no install) | `Looma-One-portable-*` | Windows `.zip`, Linux AppImage, macOS `.zip` |

**About the portable edition.** A `portable.txt` file next to the program keeps the browser profile (your account
session) in a `LoomaData` folder beside it. It does not register `looma://` and does not update itself; you can register
the links from *Settings* if you want them. Shared suite data (models, recents, queue) still lives in the `LoomaSuite`
folder of your user profile, because the apps read it from there.

**About code signing.** This version is not signed with commercial certificates yet:

- **Windows:** SmartScreen may show a warning. Choose *More info → Run anyway*.
- **macOS:** if it says the app is damaged or from an unidentified developer, right-click → *Open*, or run
  `xattr -cr "/Applications/Looma One.app"`.
- **Linux (AppImage):** `chmod +x Looma*.AppImage && ./Looma*.AppImage`.

More information and requirements at [getlooma.one/apps/desktop](https://getlooma.one/apps/desktop).

## How the suite fits together

```text
        ┌──────────────┐  looma://open · looma://install/<app>   ┌──────────────────────────────┐
        │  Website     │ ──────────────────────────────────────► │                              │
        └──────────────┘                                         │          Looma One           │
                                                                 │                              │
        ┌──────────────┐        local gateway · 127.0.0.1        │  catalog · installer         │
        │ Looma Docs   │ ◄─────────────────────────────────────► │  account (identity only)     │
        │ Sheets       │   per-app token: AI · cloud · MCP ·     │  keychain · MCP · queue      │
        │ Slides · PDF │   shared identity                       │  local AI engine ──► model   │
        └──────────────┘                                         └──────────────┬───────────────┘
                                                                                │ verified downloads
                                                                  GitHub Releases · Looma CDN · Hugging Face
```

Looma One and each app talk through exactly two channels: `looma://` links in one direction, and the local gateway in
the other. An app that is not a Looma app can use the same gateway. The contract is documented in
[`docs/APP-INTEGRATION.md`](docs/APP-INTEGRATION.md).

## Security and privacy

Security is tested on every change, and the tests are a condition for publishing:

- **Downloads:** only HTTPS, only from allowed hosts, every redirect validated, nothing runs if the sha256 differs, and
  a tampered catalog is rejected.
- **`looma://` links:** a closed list of exact forms; a link can only ask, never act.
- **Gateway:** per-app tokens, loopback only, `Host` and `Origin` checks, request size and concurrency limits, and a
  separate permission for cloud use.
- **Secrets:** provider keys and MCP credentials live in the system keychain, never in files, logs or the interface.
- **Shared identity:** apps receive name, email, provider and a photo that Rust downloads and validates (https only,
  size and type checked, no SVG). Never session tokens.
- **Local engine:** bound to `127.0.0.1` with a random 256-bit key passed through a file, never on the command line.
- **Static audit:** content security policy (CSP), Tauri capabilities, secrets and the workflows themselves.
- **Dependencies:** `pnpm audit` and `cargo audit` on every pull request.

Looma One has **no telemetry or analytics**. The network is used only when you ask for it: fetching the catalog,
downloading an installer, engine or model, signing in, or calling a provider you configured.

**Known limit:** checksums travel in the same HTTPS catalog, so they protect against corrupted or altered files on the
CDN, not against a compromised catalog. Signed releases would close that gap.

To report a vulnerability, use the repository's
[Security Advisories](https://github.com/Boxode/looma-one/security/advisories/new) instead of opening a public issue.
See [SECURITY.md](SECURITY.md).

## Where your data lives

Looma One and the apps share one folder, `LoomaSuite`:

| System | Location |
| --- | --- |
| Windows | `%APPDATA%\LoomaSuite` |
| macOS | `~/Library/Application Support/LoomaSuite` |
| Linux | `~/.local/share/LoomaSuite` |

| Item | What it is |
| --- | --- |
| `models/`, `runtime/` | Local models and the `llama.cpp` engine |
| `tokens/` | One access token per app (revocable from the AI screen) |
| `recent/` | The recent-documents lists the apps publish |
| `gateway.json`, `engine.json` | Where the gateway and the engine are listening (never a key) |
| `ai-cloud.json`, `mcp-servers.json` | Non-secret provider and MCP settings |
| `one-queue.json` | The offline queue |

Provider keys and MCP credentials are **not** in this folder: they are in the system keychain under the service
`com.looma.one`.

## Architecture

```text
┌────────────────────────────── Desktop application (Tauri v2) ───────────────────────────────────┐
│                                                                                                 │
│  Interface · React 19 + TypeScript + Tailwind CSS 4       Core · Rust                           │
│  ───────────────────────────────────────────────          ─────────────────────────────         │
│  Home, Apps, Files, AI and MCP, Account, Settings          Catalog, downloader, installer        │
│  State with Zustand                                        Deep links, tray, notifications       │
│  Strict parsing of everything coming from Rust    ◄──►     Local gateway (127.0.0.1)             │
│  Offline queue and recovery                                Local AI engine · providers · MCP     │
│                                                            Keychain · shared identity            │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

| Layer | Technology |
| --- | --- |
| Desktop shell | Tauri v2 (tray, notifications, deep links, single instance) |
| Core | Rust |
| Interface | React 19, TypeScript, Tailwind CSS 4, Vite 8 |
| State | Zustand |
| Account | Supabase Auth (PKCE, TOTP) |
| Local AI | `llama.cpp` server, GGUF models |
| Tests | Vitest (interface), `cargo test` (Rust) |

```text
src/                  interface (React 19, Tailwind 4, zustand)
  config/             constants (version, closed list of suite apps)
  services/           access to Tauri, catalog, install, account, AI, files
  store/              state (zustand)
  styles/             design tokens shared with Looma Docs
  ui/                 shell, apps, files, ai, account, settings
src-tauri/            Rust backend (Tauri v2)
  src/commands/       deep_link, catalog, install, download, gateway, local_ai,
                      providers, mcp, files, queue, background, shared_account, ...
tests/                Vitest: catalog, install, links, account, AI, files, static audit
docs/                 design notes for each area
```

## Documentation

Design notes for each area live in [`docs/`](docs). They are written in Spanish for now; English translations are a
welcome contribution.

| Topic | Note |
| --- | --- |
| Contract between Looma One and the apps | [`DEEP-LINKS.md`](docs/DEEP-LINKS.md), [`APP-INTEGRATION.md`](docs/APP-INTEGRATION.md) |
| Local gateway | [`GATEWAY.md`](docs/GATEWAY.md) |
| Local AI engine and models | [`LOCAL-AI.md`](docs/LOCAL-AI.md) |
| Cloud providers (bring your own key) | [`PROVIDERS.md`](docs/PROVIDERS.md) |
| MCP servers | [`MCP.md`](docs/MCP.md) |
| Account and shared identity | [`ACCOUNT.md`](docs/ACCOUNT.md) |
| Files and offline queue | [`FILES.md`](docs/FILES.md) |
| Releases, portable edition and self-update | [`RELEASE.md`](docs/RELEASE.md) |

## Status and known gaps

Looma One is in **early release (0.1.0)**. Being upfront about what is not done yet:

- **Only Looma Docs is available.** Sheets, Slides and PDF appear in the catalog as *coming soon*.
  [`APP-INTEGRATION.md`](docs/APP-INTEGRATION.md) is the checklist for connecting them.
- **Verified on Windows.** Installing, updating, rollback, the portable edition, `looma://` registration, the local
  engine and background mode have been exercised on Windows. The macOS and Linux paths exist and are covered by tests
  where possible, but have **not been run on real machines yet**.
- **The interface is Spanish only.** Translations are welcome.
- **Installers are not code-signed yet** (see the signing notes above), and self-update checksums are not yet
  backed by signed releases.
- **A real sign-in against the production account service is still to be tested end to end.**
- **If Looma One is force-killed**, the local engine process can be left running until you stop it.
- It has not reached 1.0, so file formats and settings may still change.

Bug reports and contributions on any of these are very welcome.

## Development

**Requirements:** [Node.js](https://nodejs.org) 22, [pnpm](https://pnpm.io), the [Rust toolchain](https://rustup.rs) and
the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your operating system. On Linux you also need
WebKitGTK 4.1 and `libdbus-1-dev`.

```bash
pnpm install
pnpm desktop          # desktop app in development mode
pnpm dev              # interface only, in the browser (port 5174)
pnpm desktop:build    # installers for your operating system
```

> `pnpm dev` runs only the interface, so anything that needs Rust (installing, the gateway, the keychain) is
> unavailable there. Use `pnpm desktop` for the real thing, and note that it registers `looma://` for the debug
> executable in your user profile and allows only one running instance.

### Tests

```bash
pnpm test             # Vitest: catalog, install, links, account, AI, files, settings, static audit
pnpm test:rust        # Rust: links, downloads and checksums, gateway, engine, providers, MCP, queue, tray
pnpm test:all         # types + Vitest + Rust
```

`.github/workflows/ci.yml` runs all of this on every pull request. `release.yml` requires it before building: if any
test fails, nothing is built or published.

### Looma account in development

Looma One uses the same account as the website (Supabase Auth). The values are **public**, the same ones the website
uses; never use the `service_role` key.

1. Locally: copy `.env.example` to `.env.local` and fill in `VITE_SUPABASE_URL` and `VITE_SUPABASE_PUBLISHABLE_KEY`.
2. GitHub: *Settings → Secrets and variables → Actions → **Variables***: create those two variables so builds include
   them.
3. Supabase → *Authentication → URL Configuration → Redirect URLs*: add `http://127.0.0.1:*/callback`
   (signing in with Google, GitHub or Microsoft returns to a temporary local port of the app).
4. Without those variables the app works the same, only in local mode.

## Publishing releases

The [`release.yml`](.github/workflows/release.yml) workflow builds Windows, macOS (universal) and Linux, plus the
portable editions, with GitHub Actions:

- **Releasing is just bumping the version.** Set the same new version in `src-tauri/tauri.conf.json`, `package.json`
  and `src-tauri/Cargo.toml`, and push to `main`. If no `v<version>` tag exists yet, that build is a **stable release**:
  the tag is created automatically, the release is published and the website is notified. If the three files do not
  agree on the version, the workflow stops before building.
- **Every other push to `main`** publishes a `build-N` pre-release (the latest 10 are kept). The website is not notified.
- **Pushing a `v*` tag by hand** still works. The tag must be exactly `v` plus the version in `tauri.conf.json`.
- When a stable release finishes, the `notify-site` job notifies the website ([`Boxode/looma-website`](https://github.com/Boxode/looma-website)),
  which updates its download buttons, sizes, hashes and version on its own. It requires the `SITE_DISPATCH_TOKEN` secret.
- It can also be launched manually from *Actions → Build and release → Run workflow*.

Pushes that only change Markdown files, `docs/` or `.gitignore` do not trigger a build. More detail, including the
portable edition and self-update, is in [`docs/RELEASE.md`](docs/RELEASE.md).

### Release notes

The notes of every release are written automatically from your commits by
[`scripts/release-notes.mjs`](scripts/release-notes.mjs). They group the changes into *New features*, *Bug fixes*,
*Security*, *Performance* and *Documentation* (build, CI, tests and refactors are folded into a collapsed *Maintenance*
block), link every commit and pull request, credit the people who contributed (including `Co-authored-by` trailers,
with a welcome to first-time contributors), and add the download table and a full-changelog link.

- **Write good commit messages: they are the changelog.** Use
  [Conventional Commits](https://www.conventionalcommits.org/), for example `feat(gateway): add a health endpoint` or
  `fix(install): keep the previous installer`. Add `!` (`feat!: …`) or a `BREAKING CHANGE:` footer to announce a
  breaking change.
- **Add a hand-written introduction** to a release by creating `.github/release-notes/<tag>.md` (for example
  `v0.2.0.md`) before releasing. See [`v0.1.0.md`](.github/release-notes/v0.1.0.md).

One-time requirement: in *Settings → Actions → General → Workflow permissions*, choose **Read and write permissions**.

### Code signing (optional)

To sign and notarize, add the Tauri secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`) and expose them as environment variables in
the `tauri-action` step.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) first.
Need help? See [SUPPORT.md](SUPPORT.md).

## License and credits

Looma One is open source, released under the [**Apache License 2.0**](LICENSE). You may use, modify and distribute it,
including for commercial purposes, under its terms.

Copyright 2026 Looma and the Looma One contributors. Required notices are in [NOTICE](NOTICE).

- **Third-party work.** Bundled fonts and the main libraries keep their own licenses. Each one is listed with its
  author and license in [ATTRIBUTION.md](ATTRIBUTION.md). AI models you download have their own licenses too.
- **Trademarks.** The names Looma, Looma One and the Looma apps and their logos are trademarks of Looma and are **not**
  covered by the license. They may be used unmodified as part of this repository and Looma One. Forks and modified
  versions must remove them. See [TRADEMARKS.md](TRADEMARKS.md).

---

<div align="center">

**Looma One** is the home of [**the Looma Suite**](https://getlooma.one), the office suite with a shared memory.

<sub>© 2026 Looma and the Looma One contributors · Apache License 2.0 · The Looma trademarks are the property of Looma.</sub>

</div>

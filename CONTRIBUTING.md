# Contributing to Looma One

Thank you for your interest in improving Looma One. This guide explains how to report bugs, propose changes and submit
code. By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

> Issues and pull requests are written in **English**.

## Before you start

- **Security vulnerabilities:** do not open a public issue. Follow [SECURITY.md](SECURITY.md).
- **License:** Looma One is released under the [Apache License 2.0](LICENSE). Read
  [License of contributions](#license-of-contributions) before submitting code.
- **Large changes:** if you plan to touch the installer pipeline, the local gateway, the account flow or the AI
  features, open an issue first to discuss it. This avoids work that we could not merge later.
- **Looking for a first issue?** Look for the `good first issue` label.

## Reporting a bug

Open an [issue](https://github.com/Boxode/looma-one/issues/new/choose) with:

- What you expected to happen and what happened instead.
- The steps to reproduce it.
- The Looma One version (the *Diagnóstico* section of *Ajustes*, Settings, shows it), your operating system and the edition (installed or
  portable).
- Screenshots or error messages, if any. Remove any personal data, API keys or tokens first.

Search for an existing issue before opening a new one.

## Proposing an improvement

Open an issue that explains the problem you want to solve, not only the solution. Keep in mind the principles of the
project: Looma One works offline wherever it can, keeps your data on your machine, and never installs, uploads or sends
anything without the person asking for it. Proposals that break those principles will not be accepted.

## Setting up your environment

You need [Node.js](https://nodejs.org) 22, [pnpm](https://pnpm.io), the [Rust toolchain](https://rustup.rs) and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your operating system. On Linux you also need
WebKitGTK 4.1 and `libdbus-1-dev`.

```bash
git clone https://github.com/Boxode/looma-one.git
cd looma-one
pnpm install
pnpm dev            # interface only, in the browser (port 5174)
pnpm desktop        # desktop app in development mode
```

> **Heads-up:** `pnpm desktop` registers the `looma://` link for the debug executable in your user profile, and only
> one instance of the app runs at a time. Close it before starting another one.

To try signing in you need the Looma account variables. They are explained in the
[README](README.md#looma-account-in-development). Without them the app works in local mode.

## Workflow

1. Fork the repository and create a branch from `main` with a descriptive name, for example `fix/install-rollback`
   or `feat/gateway-health-page`.
2. Keep changes small and focused. One pull request, one purpose.
3. Add or update **tests** for what you change.
4. Run everything before submitting:

   ```bash
   pnpm test:all     # types + Vitest + Rust
   ```

   The Rust tests share state on disk, so they run with one thread (`--test-threads=1`); the script already does it.
5. Commit using [Conventional Commits](https://www.conventionalcommits.org/), as in the project history:

   ```text
   feat(gateway): add a health endpoint for connected apps
   fix(install): keep the previous installer when a download fails
   docs(readme): clarify the Linux requirements
   ```

   Common types: `feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`.

   Your commit messages become the release notes. `feat` and `fix` appear as *New features* and *Bug fixes*, `perf`,
   `docs` and security fixes (`fix(security): …`) get their own sections, and the rest is listed under *Maintenance*.
   Mark breaking changes with `!` or a `BREAKING CHANGE:` footer. Contributors, including `Co-authored-by` trailers,
   are credited automatically.
6. Open the pull request against `main`, explain **what** changes and **why**, and link the issue if there is one.
   Include screenshots if the interface changes.

CI runs the tests and the security audits on every pull request. **A pull request with failing tests cannot be merged.**

## Project guidelines

- **Language.** Issues, pull requests, commit messages, code comments and documentation are written in English. The
  interface is currently in Spanish: keep new visible text consistent with it and do not mix languages inside a screen.
  Translating the interface is a welcome contribution; talk to us first so we agree on how to structure it.
- **Security first.** Changes to the downloader, checksum verification, the catalog parser, the `looma://` link list,
  the gateway, key storage, MCP command validation or the Tauri configuration (capabilities and CSP) need tests and are
  reviewed more carefully. Do not widen permissions or capabilities without justifying it in the pull request.
- **Links are requests, never actions.** A `looma://` link may only ask for something; the person confirms it in the
  window. The accepted forms are a closed list in `src-tauri/src/commands/deep_link.rs`, mirrored in
  `src/config/app.ts`; a test keeps both in sync.
- **The interface never decides what is downloaded.** It only names the app and the catalog file. Rust chooses the
  URL, the size and the hash from the saved catalog.
- **Secrets stay in the system keychain.** Keys never go in files, logs, the interface state or the repository. The
  Supabase values used by the client are public; the `service_role` key must never be used here.
- **Share identity, never sessions.** The apps of the suite receive only name, email, provider and photo. Never share
  access or refresh tokens between processes.
- **Offline first.** New features must degrade gracefully without internet: say what is unavailable and why, and keep
  everything else working.
- **No telemetry or hidden data sending.** Nothing leaves the machine unless the person configures it.
- **Dependencies:** add only what is needed and justify it in the pull request. They are audited with `pnpm audit` and
  `cargo audit`.
- **Design.** Follow the existing look: sharp corners, hairlines, the Looma tokens in `src/styles/tokens.css`. Do not
  introduce new colors or fonts without discussing it.
- **Test data:** fixtures must not contain personal information or third-party copyrighted material.
- **Versions.** The version lives in three files that must match (`tauri.conf.json`, `package.json` and
  `Cargo.toml`); a test checks it. Only maintainers bump it.

## License of contributions

Looma One is released under the [Apache License 2.0](LICENSE). As section 5 of that license states, **any contribution
you intentionally submit for inclusion in the project is licensed under the same Apache 2.0 terms**, with no additional
conditions, unless you explicitly state otherwise in writing.

By contributing you declare that you are the author of the contribution, or that you have the right to submit it under
that license. You keep the copyright of what you write. Do not submit third-party code, or code under an incompatible
license, without flagging it in the pull request.

The license does not grant permission to use the Looma trademarks (see [NOTICE](NOTICE) and
[TRADEMARKS.md](TRADEMARKS.md)).

## Review

The maintainers review pull requests as soon as they can. They may ask for changes, suggest another approach or decline
a contribution that does not fit the direction of the project. That decision is not personal: we want to keep Looma One
small, fast and secure.

## Questions?

See [SUPPORT.md](SUPPORT.md), open a [discussion or issue](https://github.com/Boxode/looma-one/issues), or write from
[getlooma.one/contact](https://getlooma.one/contact).

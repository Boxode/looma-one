# Security policy

The security of Looma One is a priority. It downloads and runs installers, keeps your AI provider keys, runs a local
AI engine and exposes a local gateway to the other apps of the suite, so we take any vulnerability seriously, whether
it is in the installer pipeline, the gateway, the account system or the way secrets are stored.

## Supported versions

Looma One is at an early stage (0.x). Only vulnerabilities in the **latest stable release** published under
[Releases](https://github.com/Boxode/looma-one/releases/latest) are fixed.

| Version | Security support |
| --- | --- |
| Latest stable release | Yes |
| Previous versions | No: update to the latest |
| `build-N` pre-releases | No: they are test builds |

## How to report a vulnerability

**Do not open a public issue.** Use GitHub's private reporting:

1. Go to the repository's **Security** tab.
2. Choose **Report a vulnerability**
   ([direct link](https://github.com/Boxode/looma-one/security/advisories/new)).
3. Describe the problem with the details below.

If you cannot use GitHub, write through [getlooma.one/contact](https://getlooma.one/contact) saying only that you want
to report a security problem, **without including technical details**, and we will give you a private channel.

### What to include

- A clear description of the problem and its impact.
- The Looma One version, the operating system and the edition (installed or portable).
- The steps to reproduce it, ideally with a minimal proof of concept.
- Any suggested fix, if you have one.

Never include real API keys, tokens or personal data in a report. Use your own throwaway values.

## What you can expect

These are working targets, not contractual guarantees:

- **Acknowledgment** within about 7 days.
- **Initial assessment**, and an answer on whether we consider it a vulnerability, within about 14 days.
- **Fix and release** as soon as possible depending on severity. We will tell you before making it public.
- **Credit** in the release notes, if you wish.

We ask for **coordinated disclosure**: give us a reasonable amount of time to fix the issue before publishing the
details.

## Scope

**In scope** (examples):

- Installing, or running, a file that does not match the checksum published in the catalog, or downloading from a host
  that is not on the allow-list.
- Tampering with the app catalog, the installer cache or the self-update flow.
- Abuse of the `looma://` protocol: any link other than the closed list of accepted forms that causes an action, or any
  action that happens without the person confirming it in the window.
- Access to the local gateway without a valid per-app token, token leaks, or one app obtaining another app's access.
- Leaks of API keys, MCP credentials, session tokens or the shared identity beyond what is documented (the gateway
  shares only name, email, provider and photo, never a session).
- Command injection through MCP server configuration, or through the local engine's command line.
- Reading or writing files outside the folders Looma One manages.
- Script execution (XSS) in the interface, or unwanted loading of remote resources (see the content security policy).
- Flaws in the Looma account sign-in flow, including the OAuth return on a local port and two-step verification.
- Problems in the build and release workflows that would allow the installers to be tampered with.

**Out of scope:**

- Vulnerabilities in third-party services (AI providers, Hugging Face, Supabase, GitHub) and in their own applications.
- Attacks that require physical access to the machine, or an already compromised system or user account.
- Operating system warnings for unsigned installers (SmartScreen, Gatekeeper). We know about them.
- A catalog served by a compromised website. Checksums travel in the same HTTPS catalog, so they protect against
  corrupted or altered files on the CDN, not against a compromised catalog. This is a documented limit; signed
  releases are planned.
- Large-scale denial-of-service tests, social engineering or spam.
- Automated reports without a proof of concept or demonstrable impact.

## Good-faith research

If you research in good faith, within this scope and without accessing data that is not yours, we will not take legal
action against you for it. Use only your own accounts and files, and do not damage or expose other people's data.

## What we do

Every change runs a battery of checks before it can be published:

- Type checking, the frontend and Rust test suites, and clippy.
- Tests for the closed `looma://` link list, download hosts and checksums, catalog tampering and rollback.
- Tests for the gateway: per-app tokens, the cloud permission, MCP routing and the shared identity.
- A static audit of the content security policy, the Tauri capabilities, secrets and the workflows themselves.
- Dependency audits with `pnpm audit` and `cargo audit`.

The design of each sensitive area is documented in [`docs/`](docs): [GATEWAY](docs/GATEWAY.md),
[ACCOUNT](docs/ACCOUNT.md), [PROVIDERS](docs/PROVIDERS.md), [MCP](docs/MCP.md) and
[LOCAL-AI](docs/LOCAL-AI.md). Details are in the [README](README.md#security-and-privacy).

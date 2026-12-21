# Attribution

Looma One is released under the [Apache License 2.0](LICENSE). It bundles and depends on third-party work that keeps
its own license. This file lists the main pieces, with their authors and licenses. It does not replace the license
files that ship with each package.

## Fonts

| Font | Package | License |
| --- | --- | --- |
| Geist (variable) | `@fontsource-variable/geist` | SIL Open Font License 1.1 |
| JetBrains Mono (variable) | `@fontsource-variable/jetbrains-mono` | SIL Open Font License 1.1 |
| Instrument Serif | `@fontsource/instrument-serif` | SIL Open Font License 1.1 |

Fonts are served locally with the application. No third-party font CDN is used.

## Main libraries (interface)

| Library | License |
| --- | --- |
| [Tauri](https://tauri.app) (`@tauri-apps/api` and plugins) | Apache-2.0 OR MIT |
| [React](https://react.dev) and React DOM | MIT |
| [Zustand](https://github.com/pmndrs/zustand) | MIT |
| [`@supabase/supabase-js`](https://github.com/supabase/supabase-js) | MIT |
| [Tailwind CSS](https://tailwindcss.com) | MIT |
| [Vite](https://vite.dev) and [Vitest](https://vitest.dev) (build and tests only) | MIT |
| `clsx` | MIT |

## Main libraries (Rust)

| Crate | License |
| --- | --- |
| [`tauri`](https://github.com/tauri-apps/tauri) and its plugins (`deep-link`, `single-instance`, `notification`, `log`) | Apache-2.0 OR MIT |
| [`ureq`](https://github.com/algesten/ureq) | MIT OR Apache-2.0 |
| [`sha2`](https://github.com/RustCrypto/hashes) | MIT OR Apache-2.0 |
| [`serde`](https://serde.rs) and `serde_json` | MIT OR Apache-2.0 |
| [`keyring`](https://github.com/hwchen/keyring-rs) | MIT OR Apache-2.0 |
| [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) | MIT |
| `zip`, `flate2`, `tar`, `url`, `getrandom`, `log` | MIT and/or Apache-2.0 |

Rust dependencies are declared in [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml) and locked in `Cargo.lock`. Each crate
carries its own license. You can list them with `cargo install cargo-license && cargo license` from `src-tauri/`, and the
npm ones with `pnpm licenses list`.

## Software that Looma One downloads at your request

Looma One does not bundle these. It downloads them, verifies their checksums, and stores them in your data folder only
when you ask for local AI:

| Component | Source | License |
| --- | --- | --- |
| [`llama.cpp`](https://github.com/ggml-org/llama.cpp) (`llama-server`) | GitHub Releases | MIT |
| AI models in GGUF format | [Hugging Face](https://huggingface.co) | **Each model has its own license**, shown on its Hugging Face page. Check it before using a model commercially. |

## Trademarks

The Looma names and logos are not covered by any of the licenses above. Other product names mentioned in this
repository (OpenAI, Anthropic, Google, xAI, Hugging Face, Microsoft, GitHub and others) belong to their owners and are
used only to describe compatibility. See [TRADEMARKS.md](TRADEMARKS.md).

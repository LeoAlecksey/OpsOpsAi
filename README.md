# OpsOpsAi

**English** · [Русский](README.ru.md)

[![CI](https://github.com/LeoAlecksey/OpsOpsAi/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/LeoAlecksey/OpsOpsAi/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/LeoAlecksey/OpsOpsAi)](https://github.com/LeoAlecksey/OpsOpsAi/releases)
[![License: view-only](https://img.shields.io/badge/license-view--only-lightgrey)](LICENSE)

A free desktop app for local AI: install it once, choose a model that fits your computer, and chat
without the cloud. Deeper folder support and extensions (agents) come next.

**Current version: 0.2.3, early access.** OpsOpsAi installs local models and the llama.cpp engine,
keeps chats and history on your machine, accepts text files, folders, and images, offers skills,
updates itself through GitHub Releases, and collects diagnostics on request.
Website: <https://leoalecksey.github.io/OpsOpsAi/> · Development notes:
[`PROJECT_HANDOFF.md`](PROJECT_HANDOFF.md) (in Russian).

## Highlights

- **Models that fit.** Nine Qwen and Gemma models, all vision-capable. Models your computer cannot
  run are hidden; installation is one click with SHA-256 verification.
- **Local chat.** Streaming answers, on-disk history, and autosaved drafts that survive a crash.
- **Attachments.** Text files, folders, and images, with size and count limits.
- **Memory-aware context.** The context window is sized from available RAM and the model's trained
  limit instead of taking the maximum, so long chats do not exhaust memory.
- **Safer output.** Links in answers open in the system browser; only `http(s)` is accepted.
- **Skills.** Translator, editor, and coding assistant.
- **Self-updates.** Installed copies see new GitHub Releases and update themselves.
- **Diagnostics.** Logs and crash reports to help support.

After the model is downloaded, everything runs locally: no account and no cloud.

## Stack

Tauri 2 · Rust backend · TypeScript + Vite frontend (no framework).
MVP platforms: macOS arm64, Windows x64, Linux x64 and arm64.

## Development

Requirements: Node.js 22+, Rust (pinned in `rust-toolchain.toml`; rustup installs it), and the
Tauri system dependencies: <https://tauri.app/start/prerequisites/>.
On Ubuntu/Debian: `sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev build-essential`.

```bash
npm ci
npm run tauri dev        # app with frontend hot reload
npm run dev              # frontend only in a browser (no backend, Free plan)
```

## Checks

```bash
npx tsc --noEmit                     # types
npm test                             # vitest: pure frontend logic
npm audit --audit-level=high
cd src-tauri && cargo test --lib && cargo clippy --lib --tests -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs the same checks and builds unsigned packages for four
platforms.

## Releases

Releases are automatic (`.github/workflows/release.yml`): when `main` gets a version without a
release, CI builds every platform, signs the update files, writes `latest.json`, and publishes a
GitHub Release. Installed copies update themselves.

```bash
npm run release -- 0.2.3   # fill the generated release-notes/0.2.3.md and run again
git push                   # CI does the rest
```

One-time setup: updater signing key `npx tauri signer generate -w ~/.tauri/opsopsai.key`; the public
key goes to `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`, the private key and password to
repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

## Layout

```
src/                frontend
  main.ts           app startup and frontend module wiring
  shell.ts          window markup, panels, and dialogs
  chat-ui.ts        chat, history, streaming answers, and attachments
  models-ui.ts      model list, installation, and selection
  chatlogic.ts      message preparation, skills, and progress logic
  markdown.ts       safe rendering of model answers
  view.ts           pure frontend functions
  ipc.ts            typed calls to backend commands
  icons.ts          custom icons
  styles.css        dark theme
src-tauri/src/      backend
  lib.rs            app assembly and command registration
  catalog.rs        model catalog and computer fit checks
  models.rs         model selection and installation
  download.rs       resumable downloads and SHA-256 verification
  engine.rs         llama.cpp launch and context sizing
  chat.rs           local engine requests and streaming answers
  history.rs        chat storage
  attach.rs         attachment reading
  store.rs          JSON settings with atomic writes and backup
  diag.rs           logs, panics, UI hang watchdog
  updater.rs        update check and installation
site/               product website
scripts/            version release, latest.json generation
release-notes/      release descriptions (release text and update dialog)
tests/              unit and UI tests
```

## License

The source code is **view-only**: you may read and cite it, but copying, modifying, reusing, or
redistributing it is not allowed. See [`LICENSE`](LICENSE) for the full bilingual text (the Russian
version is authoritative).
Official OpsOpsAi builds are free. Third-party components are covered by
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

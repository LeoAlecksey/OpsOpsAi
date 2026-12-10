# Third-party notices

OpsOpsAi uses open-source components. Their licenses remain in force for those
components; the OpsOpsAi license (see `LICENSE`) does not apply to them.

Status: **current for 0.2.3.** This file summarises the components the app actually
ships or downloads. A machine-generated list with full license texts is still planned;
until then, the license of each component is the one published by its authors.

## Code from OpsDeck

Fragments of `src-tauri/src/store.rs` and `src-tauri/src/diag.rs` are adapted from
OpsDeck (https://github.com/LeoAlecksey/opsdeck), written by the same copyright holder.
No code by other OpsDeck contributors is included (checked with `git blame`).

## Rust crates (src-tauri, 512 packages in Cargo.lock)

Checked with `cargo metadata` — every package declares a license:

- Permissive (MIT, Apache-2.0, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unlicense, 0BSD, CC0)
  — the vast majority, mostly dual "MIT OR Apache-2.0".
- **MPL-2.0** (file-level copyleft): `cssparser`, `cssparser-macros`, `selectors`,
  `dtoa-short`, `option-ext` — pulled in by Tauri/WRY. Used unmodified; MPL-2.0 requires
  keeping their notices and making the source of these files available (they are published
  on crates.io). If any of these files is ever modified, the modified files must be published
  under MPL-2.0.
- **CDLA-Permissive-2.0**: `webpki-root-certs` (root certificate data, pulled in by the updater's
  HTTPS client). Permissive; requires keeping the license notice.
- Two packages are offered as "MIT OR Apache-2.0 OR LGPL-2.1-or-later"; they are used under
  MIT/Apache-2.0.

Main components: Tauri 2 (MIT OR Apache-2.0), serde (MIT OR Apache-2.0),
tauri-plugin-log and tauri-plugin-updater (MIT OR Apache-2.0), log (MIT OR Apache-2.0),
dirs (MIT OR Apache-2.0).

## npm packages (frontend)

Shipped in the app: `@tauri-apps/api` (Apache-2.0 OR MIT), `marked` (MIT) and
`dompurify` (MPL-2.0 OR Apache-2.0; used under either). Build/test only (not shipped):
vite, vitest, typescript, @tauri-apps/cli and their dependencies — MIT, Apache-2.0, ISC,
BSD-3-Clause.

## Website (site/)

The Onest typeface (© 2021 The Onest Project Authors) is distributed with the website under the
SIL Open Font License 1.1; the license text is in `site/fonts/OFL.txt`.

## System libraries (not bundled)

Linux builds link dynamically to the system WebKitGTK and GTK (LGPL-2.1+), declared as
package dependencies (`libwebkit2gtk-4.1-0`, `libgtk-3-0`). Windows uses the system
WebView2 runtime, macOS the system WKWebView.

## llama.cpp engine and AI models (downloaded on demand)

The installer does not contain the inference engine or any model. When a model is installed,
the app downloads:

- a pinned `llama-server` build from the official
  [ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) GitHub release (MIT License),
  verified against the SHA-256 in `src-tauri/catalog.json`;
- the chosen GGUF model, and its `mmproj` file for vision models, from the URL in the catalog,
  verified against its SHA-256. Each model's license is shown in the model list before
  installation and recorded in `src-tauri/catalog.json`: Apache-2.0 for the Qwen models and the
  Gemma Terms of Use for the Gemma models.

The engine and model files remain under their own licenses; the OpsOpsAi license does not apply
to them.

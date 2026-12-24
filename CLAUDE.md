# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Vela is a selection translator for Windows, macOS (Apple silicon) and Linux (x64): Tauri 2 (Rust) backend in `src-tauri/`, SolidJS + Vite frontend in `src/` (plain JSX, no TypeScript). UI strings and user-facing errors are Chinese.

## Commands

```text
npm install
npm run tauri dev        # full app with HMR (Vite on fixed port 1420)
npm run build            # frontend only, to dist/
npm run build:fast       # frontend + exe with the `fast` cargo profile (no LTO): src-tauri/target/fast/vela.exe
npm run tauri build      # installers: src-tauri/target/release/bundle/

cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml paragraph::tests          # one module
cargo test --manifest-path src-tauri/Cargo.toml format_shortcut_is_readable   # one test
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets
```

- The crate builds and tests on all three platforms, but each host only compiles its own `platform/` directory. `.github/workflows/ci.yml` runs build, tests, clippy and packaging on Windows, macOS and Linux for every pull request; it also lists the Linux system libraries.
- The default `custom-protocol` feature embeds `dist/` at compile time, so run `npm run build` before any direct `cargo build`/`cargo test`.
- There is no frontend test suite or linter. Rust tests are inline `#[cfg(test)]` modules covering pure logic; capture, clipboard, writeback and multi-window behavior need manual checks on a real desktop, listed in `docs/release-acceptance-checklist.md`.
- `npm run tauri build` creates signed updater artifacts (`createUpdaterArtifacts`), so it needs `TAURI_SIGNING_PRIVATE_KEY` and its password in the environment. Without the key, add `-- --config '{"bundle":{"createUpdaterArtifacts":false}}'`.
- Local macOS builds are ad-hoc signed, so every rebuild loses the Accessibility permission: remove the old Vela entry in System Settings and grant it again.

## Release

Pushing a `v*` tag runs `.github/workflows/release.yml`, which fails unless the tag matches the version in `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`. It builds the three platforms one after another into a single **draft** release; publishing the draft is a manual step. Installed apps check `latest.json` on GitHub Releases, only when the user clicks the update button in settings.

## Architecture

**Platform layer** (`src-tauri/src/platform/`). All OS calls live in `win/`, `macos/` and `linux/`, which export modules with the same names and signatures; shared code only uses `crate::platform::…`. `capabilities()` says what a platform supports: the frontend reads it through `get_platform_info` (`src/platform.js`) and hides the rest, and `lib.rs` skips the matching shortcuts and tray items. Pieces shared by two platforms are `plain_window.rs`, `keyring_secrets.rs` and `unsupported.rs`. Linux has no selection capture, writeback, screenshots or speech yet; macOS has no screenshots or speech. Platform config is in `tauri.<os>.conf.json`; do not put `app.windows` there, because arrays replace the base value.

Apps are identified by process name on Windows and bundle identifier on macOS; the rule tables in `capture/mod.rs` and `writeback/policy.rs` hold both. Coordinates are physical pixels on Windows and Linux but global points on macOS, so convert with `geometry::to_position` / `window_size` instead of building a position directly.

**macOS specifics.** The bar and the result card are non-activating `NSPanel`s, so Vela never becomes the active app; do not call Tauri's `set_focus` or `set_focusable` on them. The card can still hold the keyboard, so writeback takes it off screen first and `panel_window::reshow` brings it back. `replace_text` and `undo_text` run off the main thread there, because AppKit only updates the frontmost app while the main thread is free; on Windows they stay on it. The event tap thread must never wait for the main thread.

**App windows.** One frontend bundle serves every window; `src/index.jsx` picks the component from the URL hash: `bar` (small entry icon), `panel` (result card, `App.jsx`), `settings`, `overlay` (screenshot selection and result), `pinned/<id>` (created at runtime). All but pinned are declared in `tauri.conf.json`, created hidden at startup, and shown/hidden rather than recreated. Components therefore do not remount when shown: the backend must emit an event (e.g. `screenshot-ready`, `selection-captured`) to refresh them.

**IPC.** All Tauri commands, tray, global shortcuts and the main flows live in `src-tauri/src/lib.rs`. Adding a command takes three edits beyond the function: `generate_handler!` in `lib.rs`, a permission in `src-tauri/permissions/commands.toml`, and that permission in the capability file of each window that calls it (`src-tauri/capabilities/*.json`). Otherwise the call is denied at runtime.

**Selection flow.** `platform::picker` listens for input on its own thread (low-level hooks on Windows, an event tap on macOS) and detects selection gestures, then shows the non-activating bar (it must never take focus, or the source app loses its selection). Clicking it calls `bar_pick` → `capture/` → `selection-captured` event → panel. The icon always translates, and the user switches to explain/polish/speak on the card. The `Ctrl+Alt+T` hotkey skips the bar and runs the action recommended by `suggest.rs` right away.

**Capture chain** (`capture/mod.rs`). The accessibility API first (UI Automation or AX, no clipboard), then simulated copy with full clipboard backup and restore, then a short-lived selection cache. Behavior branches on the source app: Electron editors need special copy paths, terminals never auto-show the bar because Ctrl+C would interrupt the running program. Synthetic keys carry `VELA_TAG` so Vela's own hooks ignore them, except the Electron path, which is deliberately untagged. Read `docs/design-problems-and-solutions.md` before changing timing or copy methods; it records what was tried and failed.

**Translation** (`translate.rs`). The panel requests the machine-translation and AI sides as two separate `translate_text` calls (`side: "mt" | "ai"`), each with a `ticket`; progress events (`ai-chunk`, `mt-status`) and results with a stale ticket are dropped. `ai.rs` is the client for AI services: a `Profile` holds an interface (`Kind`: OpenAI-compatible, Responses, Anthropic, Gemini, Ollama), address, key and model, never a vendor. The built-in `free` profile is Bilibili's Index-Translate. Loopback and LAN addresses must go through `http::client_for`, which skips the system proxy. Target language comes only from `resolve_target` (native language setting plus manual override). A failing engine reports its error; it must not silently fall back to another service. For AI translate/polish, `writeback/protect.rs` replaces URLs, code, placeholders etc. with `⟦n⟧` tokens and restores them afterwards.

**Screenshot flow.** `screenshot.rs` (capture, in physical pixels across the virtual desktop) → `ocr.rs` (`Recognizer` trait; Windows.Media.Ocr in `platform/win`) → `paragraph.rs` (merge lines geometrically) → `screenshot_flow.rs` (translate blocks, sample background) → overlay. It shows only one engine, chosen from the display mode.

**Writeback** (`writeback/`). `target::remember()` records the source window before Vela takes focus; replacing switches back, verifies the target, then pastes or types according to the per-app rules in `policy.rs`.

**Settings.** `settings.rs` stores `settings.json` in the app config dir (`%APPDATA%\com.vela.desktop`, `~/Library/Application Support/com.vela.desktop`, `~/.config/com.vela.desktop`), and `normalize()` whitelists every enum-like value, so new engines or options must be added there. API keys are kept by `platform::secrets` (DPAPI-encrypted files, Keychain, or Secret Service; never plaintext); the frontend only sees `hasDeeplKey` and each profile's `hasKey`. AI services are in `aiProfiles`; only `save_profile` and `delete_profile` change them, and `save` always keeps the ones on disk, so a window with stale settings cannot wipe them. The settings window and the panel can both save: `App.jsx` re-reads and merges, while `Settings.jsx` `save()` sends a full object, so a new field missing from it resets to its default on every save.

## Constraints

- Source text, translations and screenshots stay in memory and are cleared on close. They must not be written to settings or logs; capture logs hold only process name, method, result and timing. (`speech.rs` uses a temporary text file to pass text to PowerShell.)
- `local_only` mode must force `offline` + an Ollama on this computer in every path that sends text to an engine. `Settings::normalize` does it for the stored engines; anything that takes an engine from the frontend must check `local_only` itself.
- Selecting text must not touch the clipboard by default (silent prefetch is an opt-in debug setting), and showing the bar icon must not send anything to an engine; only clicking it or the hotkey does.
- Colors, radii and themes come from `src/tokens.css`; themes are `system`, `light`, `dark`, `green`, `sepia`.

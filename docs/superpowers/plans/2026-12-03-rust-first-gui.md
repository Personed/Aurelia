# Interface gráfica Rust-first para Aurelia Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust-first Dioxus desktop library UI that bundles the supplied SpaceTheme source and ship a validated public Windows pre-release.

**Architecture:** Add `aurelia-gui` as a second binary in the existing Rust crate. Rust Dioxus components own the UI. A subprocess bridge invokes the sibling `aurelia.exe`, reads its JSON/NDJSON output, and reuses the existing CLI session and daemon. Ship both executables in a Windows zip.

**Tech Stack:** Rust 1.100.0, Dioxus Desktop 0.7.3, existing Aurelia CLI, bundled SpaceTheme CSS, Windows native GitHub Actions runners.

**Spec:** `docs/superpowers/specs/2026-12-03-rust-first-gui-design.md`

## Global Constraints

- Preserve all existing CLI commands and JSON/NDJSON contracts.
- Use Rust for GUI components and command integration.
- Include SpaceTheme CSS from commit `a4a32ec19c6597cb739cbf347bd33bf5451cb47a` and its complete MIT notice.
- Ship `aurelia-gui.exe` with a sibling `aurelia.exe` in a public Windows release asset.
- Keep the goal active until a public Windows release passes a Windows build/smoke check.

## Review Focus

- Missing sibling CLI binary produces a visible recovery message without crashing.
- Passwords and account tokens never appear in process arguments or UI logs.
- Login QR events emitted on stderr remain visible to the Rust GUI.
- A malformed progress line does not mark a failed install or launch as successful.
- Dioxus asset URLs and relative CSS imports continue to resolve in the packaged Windows build.

---

### Task 1: Add the Rust desktop application and SpaceTheme assets

**Files:**
- Modify: `Cargo.toml`
- Modify: `Cargo.lock`
- Create: `src/gui/main.rs`
- Create: `src/gui/mod.rs`
- Create: `assets/spacetheme/css/` from the pinned upstream source
- Create: `assets/spacetheme/LICENSE`
- Create: `assets/spacetheme/SOURCE.md`
- Create: `assets/aurelia-gui.css`
- Test: `src/gui/tests.rs`

**Interfaces:**
- Produces: a Dioxus Desktop `aurelia-gui` executable, GUI asset loader, and a testable view model.
- Consumes: the existing `aurelia` library and binaries.

- [x] Add focused failing tests for library search/filter behavior and CLI sibling-path selection.
- [x] Run those tests to confirm the expected cases fail before implementation.
- [x] Add the optional Dioxus Desktop feature, second binary, Rust UI entry point, and minimal library shell.
- [x] Vendor the upstream CSS tree from the fixed commit and retain its MIT license and source attribution.
- [x] Add a CSS adapter that consumes SpaceTheme variables while leaving upstream files unchanged.
- [x] Run the focused GUI tests and `cargo fmt --all -- --check`.

### Task 2: Bridge authentication and library data through the Aurelia CLI

**Files:**
- Create: `src/gui/cli.rs`
- Modify: `src/gui/mod.rs`
- Test: `src/gui/cli/tests.rs`

**Interfaces:**
- Consumes: CLI sibling path, `aurelia --json list`, and `aurelia --json login --qr`.
- Produces: async functions that load games, start/cancel QR login, and return parsed progress/results to Dioxus signals.

- [x] Add failing parser tests for game arrays, progress events, login challenge events, errors, and malformed lines.
- [x] Run the focused parser tests and confirm their expected failures.
- [x] Implement the async process bridge with the executable beside the GUI and a development path fallback.
- [x] Stream JSON lines from stdout and stderr without storing secrets in argv.
- [x] Run focused bridge/parser tests and validate the CLI binary build. `cargo test --bin aurelia-gui` remains for Windows CI because this local image lacks GTK/WebKit development libraries.

### Task 3: Implement the themed library and game actions

**Files:**
- Create: `src/gui/views/library.rs`
- Create: `src/gui/views/game_details.rs`
- Modify: `src/gui/mod.rs`
- Modify: `assets/aurelia-gui.css`
- Test: `src/gui/views/tests.rs`

**Interfaces:**
- Consumes: Dioxus game view models and CLI events from Task 2.
- Produces: search, installed filter, game selection, QR sign-in, install/update/play/stop actions, and visible operation progress.

- [x] Add failing tests for selected-game action labels and the install/update/play command choice.
- [x] Run the focused view-model tests and confirm they fail for the expected reason.
- [x] Implement the library layout, game detail panel, loading/empty/error states, authentication challenge UI, and progress state in Rust components.
- [x] Connect the primary actions to the command bridge and refresh library data when an operation completes.
- [ ] Run the complete Rust test suite. Focused GUI tests pass locally; the full local run exhausted the ephemeral disk while linking existing test binaries, so CI must validate the full suite.

### Task 4: Package and verify the Windows GUI

**Files:**
- Modify: `.github/workflows/ci.yml`
- Modify: `.github/workflows/release.yml`
- Modify: `README.md`
- Test: `.github/workflows/` Windows build and artifact steps

**Interfaces:**
- Consumes: `aurelia.exe`, `aurelia-gui.exe`, assets, and license files.
- Produces: `aurelia_windows_gui_x86_64.zip` and the matching Windows ARM64 zip where the native runner is available.

- [x] Add CI setup for the Linux WebView build dependencies and native GUI builds across desktop runners.
- [x] Add release staging that places the GUI binary, CLI sibling, GPL and MIT license notices, and start instructions in the Windows archive.
- [x] Add package-path and GUI process startup checks to the Windows CI and release jobs.
- [x] Update README with the Windows download and WebView2 requirement.
- [ ] Validate workflow YAML, asset paths, version metadata, and the Linux build/test suite.

### Task 5: Publish and verify the Windows pre-release

**Files:**
- Modify: `Cargo.toml`
- Modify: `Cargo.lock`
- Modify: `src/core/version.rs` only if required by the existing release tag check.

**Interfaces:**
- Consumes: green CI and Windows artifacts from Task 4.
- Produces: a public GitHub pre-release containing a validated Windows GUI archive.

- [ ] Set the first GUI distribution version to a semver prerelease and confirm the release workflow accepts its tag.
- [ ] Push the feature branch and wait for Windows build and smoke-check completion.
- [ ] Publish the prerelease using the matching tag, then verify the Windows archive asset is publicly downloadable.
- [ ] Start the packaged GUI on the Windows runner and verify its startup check, theme assets, and bundled CLI resolution.
- [ ] Keep the Codex goal active if publication, Windows startup, or the artifact is still pending.

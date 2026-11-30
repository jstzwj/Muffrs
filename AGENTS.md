# AGENTS.md

Guidelines for contributors and AI agents working on **Muffrs**.

## Goal & Parity Principle

Muffrs is a 1:1 Rust + `egui` (`eframe`) replica of `G:\github\Muffin`.
- Keep the module layout in `crates/muffrs-core` and `crates/muffrs-app` aligned with `G:\github\Muffin\src\`.
- Keep command IDs, menu structure, shortcuts, built-in theme IDs (`github`, `newsprint`, `night`, `pixyll`, `whitey`), and Markdown extensions consistent with Muffin.
- Keep `muffrs-core` strictly GUI-independent (no `egui`/`eframe` dependencies) so core logic stays fast to test and reusable by future headless CLIs (e.g. `muffrs-mmdc`).
- Update `docs/PARITY_MATRIX.md` whenever a Muffin subsystem reaches a new parity milestone.

## Build, Test & Lint

```powershell
# Build entire workspace
cargo build --workspace

# Run all unit & integration tests
cargo test --workspace

# Run Clippy lints
cargo clippy --workspace --all-targets

# Check formatting
cargo fmt --all -- --check
```

Always run `cargo test --workspace` and `cargo clippy --workspace --all-targets` before considering a change verified.

## Code Quality Rules

- `#![forbid(unsafe_code)]` is enforced workspace-wide in `Cargo.toml`.
- Keep all code warning-free under `cargo clippy --workspace --all-targets`.
- Prefer clean, idiomatic Rust (Edition 2024) and write unit tests in `muffrs-core` for every parser, edit, projection, theme, and export feature.

## Git Commit Rules

- Write concise, clear commit messages.
- Do **not** append AI `Co-Authored-By` trailers to commit messages.

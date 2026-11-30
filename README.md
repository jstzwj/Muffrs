<div align="center">

<img src="logo.svg" alt="Muffrs" width="200">

# Muffrs

**A native, lightweight, WYSIWYG Markdown editor in Rust & egui — 1:1 replica of [Muffin](https://github.com/jstzwj/Muffin).**

![Rust](https://img.shields.io/badge/Rust-Edition_2024-DEA584?logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/GUI-egui_%2F_eframe-4A90E2)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-2ea44f)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

<sup>Translations:</sup>
<a href="README.zh.md">中文</a>

</div>

## Overview

**Muffrs** is a faithful Rust + `egui` (`eframe`) port of **Muffin** (`G:\github\Muffin`, baseline `v0.7.17`). It mirrors Muffin's modular architecture, command registry, menu bar, five built-in themes (`GitHub`, `Newsprint`, `Night`, `Pixyll`, `Whitey`), custom CSS/JSON theming, WYSIWYG + synchronized Source editing, multi-tab workflow, sidebar (Outline, File Tree, Folder Search), Quick Open, Find & Replace, status bar with word statistics, and export pipeline.

## Architecture

The Cargo workspace splits the GUI-independent engine from the `egui` desktop shell, preserving a 1:1 mapping with Muffin's `src/` modules:

| Workspace Crate / Module | Responsibility | Muffin Reference (`G:\github\Muffin`) |
| --- | --- | --- |
| `muffrs-core::document` | Block/inline AST, `DocumentSession`, outline, multilingual word stats, undo/redo | `src/document/` |
| `muffrs-core::parser` | GFM + extended Markdown parser (front matter, GitHub alerts, math, highlights) | `src/parser/` |
| `muffrs-core::edit` | Heading/list/quote/inline formatting, block insertion, line movement, task toggles | `src/edit/` |
| `muffrs-core::projection` | Bidirectional byte-offset <-> `(line, column)` and block mapping | `src/projection/` |
| `muffrs-core::blocks` | Code fence languages, table grid utilities, per-block helpers | `src/blocks/` |
| `muffrs-core::theme` | 5 built-in themes (`GitHub`, `Newsprint`, `Night`, `Pixyll`, `Whitey`) + CSS/JSON themes | `src/theme/` |
| `muffrs-core::commands` | Declarative command table & `main_menu_spec()` | `src/commands/`, `src/app/CommandDeclarations.*` |
| `muffrs-core::io` | File I/O, LF/CRLF normalization, paths, preferences persistence | `src/io/` |
| `muffrs-core::export` | Native themed/plain HTML export + format definitions (PDF/PNG/Pandoc) | `src/export/` |
| `muffrs-core::math` | KaTeX-compatible math engine foundation & diagnostics | `src/math/` |
| `muffrs-core::mermaid` | Native Mermaid 11.16 engine foundation (38 diagram IDs) | `src/mermaid/` |
| `muffrs-core::html` | HTML block parsing/layout foundation | `src/html/` |
| `muffrs-core::image` | 6-mode image insertion policy | `src/image/` |
| `muffrs-core::spellcheck` | Spell-check configuration & 11 dictionary language catalog | `src/spellcheck/` |
| `muffrs-core::unicode` | Unicode grapheme & word-boundary segmentation | `src/unicode/` |
| `muffrs-core::diagnostics` | Parse timing and performance probes | `src/diagnostics/` |
| `muffrs-app` (`muffrs`) | `eframe`/`egui` MainWindow, menus, tabs, sidebar, WYSIWYG/Source/Split editor, dialogs, status bar | `src/app/`, `src/editor/`, `src/render/`, `src/icons/` |

See [docs/PARITY_MATRIX.md](docs/PARITY_MATRIX.md) for the detailed 1:1 parity matrix and phased roadmap.

## Development

Requires Rust `1.95+` (Edition 2024).

```bash
# Run tests across the workspace
cargo test --workspace

# Run Clippy lints
cargo clippy --workspace --all-targets

# Launch the desktop editor
cargo run -p muffrs-app -- example.md

# Open a folder in the file tree sidebar
cargo run -p muffrs-app -- --folder .

# Build an optimized release binary
cargo build --release -p muffrs-app
```

## License

[MIT](LICENSE)

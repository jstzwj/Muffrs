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

The current milestone also includes crash-safe recovery drafts, session restore, optional autosave, polling for external file changes, atomic writes, UTF-8/UTF-16 encoding detection, themed Markdown syntax highlighting in Source mode, syntax-highlighted code fences, local image previews with drag-and-drop insertion, and a complete 15-language UI: menus, sidebar, editor hints, find/replace, status bar, dialogs, file-dialog captions and filters, engine diagnostics, About, and the rendered Quick Start / Markdown Reference / Acknowledgements help documents are all localized.

## Architecture

The Cargo workspace splits the GUI-independent engine from the `egui` desktop shell, preserving a 1:1 mapping with Muffin's `src/` modules:

| Workspace Crate / Module | Responsibility | Muffin Reference (`G:\github\Muffin`) |
| --- | --- | --- |
| `muffrs-core::document` | Block/inline AST, `DocumentSession`, outline, multilingual word stats, undo/redo | `src/document/` |
| `muffrs-core::parser` | GFM + extended Markdown parser (front matter, GitHub alerts, math, highlights) | `src/parser/` |
| `muffrs-core::edit` | Heading/list/quote/inline formatting, block insertion, line movement, task toggles | `src/edit/` |
| `muffrs-core::projection` | Bidirectional byte-offset <-> `(line, column)` and block mapping | `src/projection/` |
| `muffrs-core::blocks` | Code fence languages, table grid utilities, per-block helpers | `src/blocks/` |
| `muffrs-core::highlight` | GUI-independent Markdown syntax highlighting runs for Source mode | `src/render/TreeSitterHighlighter.*` |
| `muffrs-core::theme` | 5 built-in themes (`GitHub`, `Newsprint`, `Night`, `Pixyll`, `Whitey`) + CSS/JSON themes | `src/theme/` |
| `muffrs-core::commands` | Declarative command table & `main_menu_spec()` | `src/commands/`, `src/app/CommandDeclarations.*` |
| `muffrs-core::io` | Encoding-aware file I/O, atomic writes, preferences, recovery drafts, file stamps | `src/io/`, `src/app/DraftRecovery.*` |
| `muffrs-core::export` | Native themed/plain HTML export + format definitions (PDF/PNG/Pandoc) | `src/export/` |
| `muffrs-core::math` | KaTeX-compatible math engine foundation & diagnostics | `src/math/` |
| `muffrs-core::mermaid` | Native Mermaid 11.16 engine foundation (38 diagram IDs) | `src/mermaid/` |
| `muffrs-core::html` | HTML block parsing/layout foundation | `src/html/` |
| `muffrs-core::image` | 6-mode image insertion policy, copy/relative-path formatting, collision-safe destinations | `src/image/` |
| `muffrs-core::spellcheck` | Spell-check configuration & 11 dictionary language catalog | `src/spellcheck/` |
| `muffrs-core::unicode` | Unicode grapheme & word-boundary segmentation | `src/unicode/` |
| `muffrs-core::diagnostics` | Parse timing and performance probes | `src/diagnostics/` |
| `muffrs-app` (`muffrs`) | `eframe`/`egui` MainWindow, menus, tabs, sidebar, WYSIWYG/Source/Split editor, dialogs, status bar, session/draft persistence | `src/app/`, `src/editor/`, `src/render/`, `src/icons/` |
| `resources/translations` | 15 UI language catalogs generated from Muffin's Qt Linguist sources, plus Muffrs-specific override strings | `translations/` |
| `resources/help` | Localized in-app help topics (Quick Start, Markdown Reference, Acknowledgements) for all 15 languages | `resources/help/` |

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

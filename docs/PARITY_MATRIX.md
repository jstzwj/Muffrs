# Muffrs ↔ Muffin 1:1 Parity Matrix

Reference baseline: `G:\github\Muffin` (`v0.7.17-2-g53b35dee`).

Status legend:
- **Foundation**: Data types, module boundaries, and initial working implementation in place.
- **Partial**: Core workflow works; advanced Muffin features are queued for subsequent phases.
- **Full**: 1:1 feature parity achieved.

| Muffin Module (`G:\github\Muffin\src`) | Muffrs Location | Status | Notes & Next Milestones |
| --- | --- | --- | --- |
| `document/` | `muffrs-core::document` | Partial | AST (`BlockType`, `InlineType`, `AlertKind`, `FrontMatterFormat`), `DocumentSession`, outline, CJK+Latin `TextStats`, undo/redo, lock-editing. Next: `PieceTable`, incremental node index, cooperative large-file parsing. |
| `parser/` | `muffrs-core::parser` | Partial | `pulldown-cmark` GFM + front matter (YAML/TOML/JSON) + GitHub alerts + math + `==highlight==`. Next: incremental text-delta reparsing, `~sub~`/`^sup^` inline parser, `\[...\]` math normalization, link-ref definitions. |
| `edit/` | `muffrs-core::edit` | Partial | Heading toggle, quote/list/task prefix toggle, inline format wrap, block insert, move line up/down, interactive task checkbox toggle. Next: rich block movement, smart punctuation on input, auto-indent, table row/col editing. |
| `projection/` | `muffrs-core::projection` | Foundation | Byte offset <-> 1-based `(line, col)` and block lookup. Next: exact inline rendered-offset <-> source-offset projection map. |
| `blocks/` | `muffrs-core::blocks` | Foundation | Code language list, table grid extraction. Next: inline editable code/table/math/HTML block runtimes. |
| `theme/` | `muffrs-core::theme`, `muffrs-app::render` | Partial | All 5 built-in themes (`github`, `newsprint`, `night`, `pixyll`, `whitey`), CSS custom property & JSON theme loader, end-to-end `egui::Visuals` theming. Next: full CSS selector/cascade engine & `@font-face` WOFF/WOFF2 decoding. |
| `commands/` + `app/CommandDeclarations` | `muffrs-core::commands`, `muffrs-app::app` | Partial | 1:1 command IDs & `main_menu_spec()` (`File`, `Edit`, `Paragraph`, `Insert`, `Format`, `View`, `Theme`, `Help`), global shortcut dispatch. Next: user-customizable keybindings & context-sensitive enable/checked predicates. |
| `app/` | `muffrs-app::app` | Partial | Multi-tab window (auto-hide tab bar for 1 tab), Sidebar (Outline / File Tree / Folder Search), Quick Open (`Ctrl+P`), Preferences dialog, Help/About, CLI args (`--folder`, files). Next: session restore, draft recovery, folder replace preview, drag-reorder tabs, pinned tabs. |
| `editor/` | `muffrs-app::editor` | Partial | Block-level WYSIWYG editing surface, Source mode (`Ctrl+/`), Split mode, Find & Replace bar (`Ctrl+F`/`Ctrl+H` with regex), Focus Mode (`F8`), Typewriter Mode (`F9`), Lock Editing. Next: direct inline WYSIWYG caret/selection/IME canvas, emoji autocomplete (`:shortcode`), syntax highlighting via tree-sitter. |
| `render/` | `muffrs-app::render` | Partial | Headings with H3–H6 badges, inline formatting, GitHub alert cards, blockquotes, lists & clickable task checkboxes, tables, code fences, math/mermaid cards, front matter, thematic breaks. Next: lazy viewport-aware layout with height estimation & anchor-corrected scrolling for 100 MiB files. |
| `io/` | `muffrs-core::io` | Partial | Cross-platform paths, LF/CRLF normalization, trailing newline, recent files, preferences JSON persistence. Next: encoding detection/reopen, external file-change watcher, draft snapshots. |
| `export/` | `muffrs-core::export` | Partial | All 13 `ExportFormat` variants, native themed HTML & plain HTML export. Next: native PDF & PNG export, Pandoc process runner, per-format export presets. |
| `math/` | `muffrs-core::math` | Foundation | Brace-balance diagnostics & math block card rendering. Next: native Rust KaTeX-compatible layout & glyph renderer (or RaTeX integration). |
| `mermaid/` | `muffrs-core::mermaid` | Foundation | All 38 Mermaid 11.16 diagram IDs cataloged + header/line diagnostics. Next: native vector layout & rendering for all 38 diagram types + `muffrs-mmdc` CLI. |
| `html/` | `muffrs-core::html` | Foundation | HTML tag inspection & block card rendering. Next: HTML parser + flexbox (Taffy) layout engine mirroring Muffin's Lexbor + Yoga stack. |
| `image/` | `muffrs-core::image` | Foundation | 6-mode `ImageInsertAction` & `ImagePolicy`. Next: drag-and-drop/paste image pipeline, local/remote preview rendering, custom-command uploader. |
| `spellcheck/` | `muffrs-core::spellcheck` | Foundation | Config & 11 bundled language codes. Next: Hunspell/Nuspell-compatible spell checker with underlines & context-menu suggestions. |
| `unicode/` | `muffrs-core::unicode` | Foundation | Grapheme cluster & word-boundary segmentation via `unicode-segmentation`. |
| `diagnostics/` | `muffrs-core::diagnostics` | Foundation | Parse timing & scoped timers displayed in status bar. Next: `MUFFRS_PERF_LOG` structured logger & memory accounting. |
| `translations/` (15 UI languages) | `muffrs-app::i18n` | Foundation | 15-language catalog (EN & 简体中文 active; remaining 13 locales wired for incremental translation). |

<div align="center">

<img src="logo.svg" alt="Muffrs" width="200">

# Muffrs

**基于 Rust 与 egui 打造的原生、轻量级所见即所得 Markdown 编辑器 —— 一比一复刻 [Muffin](https://github.com/jstzwj/Muffin)。**

![Rust](https://img.shields.io/badge/Rust-Edition_2024-DEA584?logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/GUI-egui_%2F_eframe-4A90E2)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-2ea44f)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

<sup>语言：</sup>
<a href="README.md">English</a>

</div>

## 项目简介

**Muffrs** 是 C++/Qt Markdown 编辑器 **Muffin**（参考基线 `v0.7.17`）的 Rust + `egui` (`eframe`) 一比一复刻项目。项目完整映射了 Muffin 的分层架构、命令系统与菜单布局、5 套内置主题（`GitHub`、`Newsprint`、`Night`、`Pixyll`、`Whitey`）、自定义 CSS/JSON 主题、块级 WYSIWYG 与源码同步编辑、多标签页、侧边栏（大纲 / 文件树 / 目录搜索）、快速打开（`Ctrl+P`）、查找替换、状态栏字数统计弹窗以及导出体系。

当前里程碑还实现了崩溃恢复草稿、会话还原、可选自动保存、外部文件变更轮询、原子写入、UTF-8/UTF-16 编码检测、源码模式主题化 Markdown 语法高亮、代码块语法高亮、本地图片预览与拖放插入，以及完整的 15 种界面语言：菜单、侧边栏、编辑器提示、查找替换、状态栏、对话框、文件对话框标题与过滤器、引擎诊断、关于窗口，以及渲染后的快速开始 / Markdown 参考 / 致谢帮助文档均已本地化。

## 架构映射

Cargo Workspace 将与界面解耦的核心引擎和 `egui` 桌面端分离，与 Muffin 的 `src/` 模块保持 1:1 对应：

- `crates/muffrs-core`：核心引擎（`document`、`parser`、`edit`、`projection`、`blocks`、`highlight`、`theme`、`commands`、`io`（编码/原子写入/草稿）、`export`、`math`、`mermaid`、`html`、`image`、`spellcheck`、`unicode`、`diagnostics`）
- `crates/muffrs-app`：基于 `eframe` / `egui` 的原生桌面界面（主窗口、菜单栏、多标签栏、侧边栏、WYSIWYG/源码/分屏编辑器、查找替换栏、快速打开、偏好设置、帮助与状态栏、会话/草稿持久化）
- `resources/translations`：由 Muffin Qt Linguist 源文件生成的 15 种界面语言目录，以及 Muffrs 自有覆盖词条
- `resources/help`：全部 15 种语言的内置帮助文档（快速开始、Markdown 参考、致谢）

完整功能对齐清单见 [docs/PARITY_MATRIX.md](docs/PARITY_MATRIX.md)。

## 快速开始

需要 Rust `1.95+`（Edition 2024）。

```bash
# 运行全部单元测试
cargo test --workspace

# 运行 Clippy 静态检查
cargo clippy --workspace --all-targets

# 启动编辑器并打开示例文档
cargo run -p muffrs-app -- example.md

# 指定工作区目录打开文件树
cargo run -p muffrs-app -- --folder .

# 构建 Release 版本
cargo build --release -p muffrs-app
```

## 开源协议

[MIT](LICENSE)

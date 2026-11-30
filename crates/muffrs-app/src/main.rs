//! Entry point for Muffrs — mirrors `G:\github\Muffin\src\main.cpp`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod editor;
mod i18n;
mod render;
mod session;
mod sidebar;
mod tab;

use std::path::PathBuf;

use clap::Parser;

use crate::app::{MuffrsApp, StartupArgs};

/// Muffrs — a fast, lightweight, native WYSIWYG Markdown editor in Rust & egui.
#[derive(Debug, Parser)]
#[command(name = "muffrs", version, about)]
struct Cli {
    /// Open <folder> in the sidebar file browser.
    #[arg(long)]
    folder: Option<PathBuf>,

    /// Markdown or text files (or folders) to open.
    files: Vec<PathBuf>,
}

fn load_app_icon() -> Option<egui::IconData> {
    const ICON_PNG: &[u8] = include_bytes!("../../../resources/app-icons/muffin-256.png");
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    let cli = Cli::parse();
    let startup = StartupArgs {
        files: cli.files,
        folder: cli.folder,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Muffrs")
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([640.0, 420.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Muffrs",
        options,
        Box::new(move |cc| Ok(Box::new(MuffrsApp::new(cc, startup)))),
    )
}

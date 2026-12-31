// SPDX-License-Identifier: MIT
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backdrop;
mod bizagi;
mod canvas;
mod icon;
mod io;
mod model;
mod overlays;
mod panels;
mod presentation;
mod props;
mod routing;
#[cfg(test)]
mod tests;
mod ui;
mod updater;

use eframe::egui;
use std::path::PathBuf;

/// Nome exibido na janela, no menu Iniciar e nos diálogos do sistema.
pub const APP_NAME: &str = "GutoFlow Modeler";

fn parse_arg(name: &str) -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if a == name {
            return Some(
                args.get(i + 1)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("screenshot.png")),
            );
        }
        if let Some(rest) = a.strip_prefix(&format!("{name}=")) {
            return Some(PathBuf::from(rest));
        }
        i += 1;
    }
    None
}

/// First free argument that is not an option or an option's value. The installer
/// registers `gutoflow-modeler.exe "%1"` for `.bpm` files, so double-clicking a
/// project hands its path to the running window as a positional argument.
fn positional_file_from(args: &[String]) -> Option<PathBuf> {
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let takes_value = matches!(
            arg.as_str(),
            "--screenshot"
                | "--screenshot-presentation"
                | "--export-pdf"
                | "--export-png"
                | "--export-jpg"
        );
        if takes_value {
            i += 2;
            continue;
        }
        if arg == "--" {
            return args.get(i + 1).map(PathBuf::from);
        }
        if arg.starts_with("--screenshot=")
            || arg.starts_with("--screenshot-presentation=")
            || arg.starts_with("--export-pdf=")
            || arg.starts_with("--export-png=")
            || arg.starts_with("--export-jpg=")
            || arg.starts_with('-')
        {
            i += 1;
            continue;
        }
        return Some(PathBuf::from(arg));
    }
    None
}

fn positional_file() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    positional_file_from(&args)
}

fn main() -> eframe::Result {
    let presentation_shot = parse_arg("--screenshot-presentation");
    let start_in_presentation = presentation_shot.is_some();
    let shot = parse_arg("--screenshot").or(presentation_shot);
    if let Some(path) = parse_arg("--export-pdf") {
        if let Err(error) = io::export_pdf(&path, &model::sample()) {
            eprintln!("{error}");
            std::process::exit(3);
        }
        return Ok(());
    }
    let export_image = parse_arg("--export-png")
        .map(|path| (path, app::RasterFormat::Png))
        .or_else(|| parse_arg("--export-jpg").map(|path| (path, app::RasterFormat::Jpg)));
    let unattended = shot.is_some() || export_image.is_some();
    let initial_file = if unattended { None } else { positional_file() };
    let initial_theme = io::load_config().theme;
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1500.0, 940.0])
        .with_min_inner_size([1080.0, 680.0])
        .with_icon(std::sync::Arc::new(icon::window_icon(initial_theme)));

    if unattended {
        // Screenshot / batch export modes: never steal focus and stay behind other windows on Windows.
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            viewport = viewport.with_activate_ignoring_other_apps(false);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc,
                shot,
                export_image,
                start_in_presentation,
                initial_file,
            )))
        }),
    )
}

#[cfg(test)]
mod arg_tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn positional_project_path_skips_options_and_their_values() {
        assert_eq!(
            positional_file_from(&args(&["C:\\Fluxos\\compras.bpm"])),
            Some(PathBuf::from("C:\\Fluxos\\compras.bpm"))
        );
        assert_eq!(
            positional_file_from(&args(&["--screenshot", "shot.png", "projeto.bpm"])),
            Some(PathBuf::from("projeto.bpm"))
        );
        assert_eq!(
            positional_file_from(&args(&[
                "--export-png=fora.png",
                "--screenshot-presentation"
            ])),
            None
        );
        assert_eq!(
            positional_file_from(&args(&["--", "-comeca-com-traco.bpm"])),
            Some(PathBuf::from("-comeca-com-traco.bpm"))
        );
        assert_eq!(positional_file_from(&args(&[])), None);
    }
}

// SPDX-License-Identifier: MIT
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backdrop;
mod bizagi;
mod canvas;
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

fn app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let seg_dist = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let abx = bx - ax;
        let aby = by - ay;
        let len2 = abx * abx + aby * aby;
        let t = if len2 > 0.0 {
            (((px - ax) * abx + (py - ay) * aby) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = ax + abx * t;
        let cy = ay + aby * t;
        ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
    };
    let pts = [(18.0f32, 22.0f32), (46.0, 22.0), (32.0, 46.0)];
    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let idx = ((y * size + x) * 4) as usize;
            // Rounded square mask.
            let half = 30.0f32;
            let rad = 13.0f32;
            let qx = ((px - 32.0).abs() - (half - rad)).max(0.0);
            let qy = ((py - 32.0).abs() - (half - rad)).max(0.0);
            let inside = (qx * qx + qy * qy).sqrt() - rad <= 0.0;
            if !inside {
                continue;
            }
            let t = (py / 64.0).clamp(0.0, 1.0);
            let mut col = [(35.0 + t * 13.0), (32.0 + t * 10.0), (23.0 + t * 7.0)];
            for i in 0..3 {
                for j in (i + 1)..3 {
                    let d = seg_dist(px, py, pts[i].0, pts[i].1, pts[j].0, pts[j].1);
                    if d < 1.9 {
                        col = [244.0, 198.0, 78.0];
                    }
                }
            }
            let dots = [
                (pts[0], [102.0, 207.0, 149.0]),
                (pts[1], [255.0, 214.0, 107.0]),
                (pts[2], [242.0, 189.0, 88.0]),
            ];
            for (p, c) in dots {
                let d = ((px - p.0).powi(2) + (py - p.1).powi(2)).sqrt();
                if d < 5.4 {
                    col = c;
                }
            }
            rgba[idx] = col[0].clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = col[1].clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = col[2].clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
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
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1500.0, 940.0])
        .with_min_inner_size([1080.0, 680.0])
        .with_icon(std::sync::Arc::new(app_icon()));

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

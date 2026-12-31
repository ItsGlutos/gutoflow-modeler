// SPDX-License-Identifier: MIT
//! Official GutoFlow icon assets, decoded once and selected by interface theme.

use crate::ui::Theme;
use eframe::egui::{ColorImage, Context, IconData, TextureHandle, TextureOptions};

/// Dark-theme icon: yellow mark on a dark tile.
pub const DARK_PNG: &[u8] = include_bytes!("../assets/gutoflow-escuro.png");
/// Light-theme icon: dark mark on a yellow tile.
pub const LIGHT_PNG: &[u8] = include_bytes!("../assets/gutoflow-claro.png");

pub fn png_for(theme: Theme) -> &'static [u8] {
    match theme {
        Theme::Dark => DARK_PNG,
        Theme::Light => LIGHT_PNG,
    }
}

fn decode(theme: Theme) -> (u32, u32, Vec<u8>) {
    let rgba = image::load_from_memory(png_for(theme))
        .expect("embedded GutoFlow icon PNG must be valid")
        .to_rgba8();
    let (width, height) = rgba.dimensions();
    (width, height, rgba.into_raw())
}

fn color_image(theme: Theme) -> ColorImage {
    let (width, height, rgba) = decode(theme);
    ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba)
}

/// Window/taskbar icon for the active interface theme.
pub fn window_icon(theme: Theme) -> IconData {
    let (width, height, rgba) = decode(theme);
    IconData {
        rgba,
        width,
        height,
    }
}

/// Textures loaded once per app for the top-bar logo in both themes.
pub struct IconTextures {
    dark: TextureHandle,
    light: TextureHandle,
}

pub fn load_textures(ctx: &Context) -> IconTextures {
    IconTextures {
        dark: ctx.load_texture(
            "gutoflow-icon-dark",
            color_image(Theme::Dark),
            TextureOptions::LINEAR,
        ),
        light: ctx.load_texture(
            "gutoflow-icon-light",
            color_image(Theme::Light),
            TextureOptions::LINEAR,
        ),
    }
}

impl IconTextures {
    pub fn get(&self, theme: Theme) -> &TextureHandle {
        match theme {
            Theme::Dark => &self.dark,
            Theme::Light => &self.light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Theme;

    #[test]
    fn theme_assets_are_distinct_official_pngs_and_icons_match() {
        assert_ne!(png_for(Theme::Dark), png_for(Theme::Light));
        let dark = window_icon(Theme::Dark);
        let light = window_icon(Theme::Light);
        assert_eq!((dark.width, dark.height), (256, 256));
        assert_eq!((light.width, light.height), (256, 256));
        assert_ne!(dark.rgba, light.rgba);
        let px = |icon: &eframe::egui::IconData, x: usize, y: usize| {
            let i = (y * icon.width as usize + x) * 4;
            [
                icon.rgba[i],
                icon.rgba[i + 1],
                icon.rgba[i + 2],
                icon.rgba[i + 3],
            ]
        };
        // Dark theme icon: yellow mark on a dark tile.
        let dark_center = px(&dark, 128, 128);
        assert!(dark_center[0] > 200 && dark_center[1] > 150 && dark_center[3] == 255);
        // Light theme icon: dark mark on a yellow tile.
        let light_center = px(&light, 128, 128);
        assert!(light_center[0] < 100 && light_center[1] < 100 && light_center[3] == 255);
    }
}

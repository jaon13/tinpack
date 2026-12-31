//! Visual theme, dynamic Windows font loading, and Sealed Tin Pack brand icon decoding.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use egui::{Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use tinpack_core::{Result, TinPackError};

/// Embedded official Family 2 "Sealed Tin Pack" icon (64x64 PNG).
pub const SEALED_TINPACK_64_PNG: &[u8] = include_bytes!("../assets/tinpack-64.png");
/// Embedded official Family 2 "Sealed Tin Pack" icon (256x256 PNG).
pub const SEALED_TINPACK_256_PNG: &[u8] = include_bytes!("../assets/tinpack-256.png");

/// Semantic color palette adapted for Design B (Aura Orb & Spatial Sheet).
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub surface_subtle: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_fg: Color32,
    pub disabled_fill: Color32,
    pub disabled_text: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
}

impl Palette {
    /// Construct a palette from accent color and theme mode (`"light"`, `"dark"`, or `"system"`).
    #[must_use]
    pub fn build(ctx: &egui::Context, accent: Color32, theme_mode: &str) -> Self {
        let is_dark = match theme_mode.trim().to_ascii_lowercase().as_str() {
            "dark" => true,
            "light" => false,
            _ => detect_system_dark(ctx),
        };
        if is_dark {
            Self {
                is_dark: true,
                surface: Color32::from_rgb(24, 26, 32),
                surface_elevated: Color32::from_rgb(32, 35, 43),
                surface_subtle: Color32::from_rgb(18, 20, 26),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
                border_soft: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                text: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(148, 163, 184),
                accent,
                accent_fg: Color32::WHITE,
                disabled_fill: Color32::from_rgb(51, 65, 85),
                disabled_text: Color32::from_rgb(148, 163, 184),
                success: Color32::from_rgb(16, 185, 129),
                warning: Color32::from_rgb(245, 158, 11),
                error: Color32::from_rgb(239, 68, 68),
            }
        } else {
            Self {
                is_dark: false,
                surface: Color32::from_rgb(248, 250, 252),
                surface_elevated: Color32::from_rgb(255, 255, 255),
                surface_subtle: Color32::from_rgb(241, 245, 249),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 30),
                border_soft: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                text: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(100, 116, 139),
                accent,
                accent_fg: Color32::WHITE,
                disabled_fill: Color32::from_rgb(226, 232, 240),
                disabled_text: Color32::from_rgb(100, 116, 139),
                success: Color32::from_rgb(5, 150, 105),
                warning: Color32::from_rgb(217, 119, 6),
                error: Color32::from_rgb(220, 38, 38),
            }
        }
    }

    /// Return a tinted translucent background using `color` at the given alpha (`0..=255`).
    #[must_use]
    pub fn tint(color: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }
}

fn detect_system_dark(ctx: &egui::Context) -> bool {
    ctx.system_theme()
        .is_some_and(|t| matches!(t, egui::Theme::Dark))
}

/// Parse `#RRGGBB` (or `RRGGBB`) into [`Color32`], defaulting to brand blue `#2563EB`.
#[must_use]
pub fn parse_hex_color(hex: &str) -> Color32 {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        )
    {
        return Color32::from_rgb(r, g, b);
    }
    Color32::from_rgb(0x25, 0x63, 0xEB)
}

/// Decode an image buffer (PNG or ICO) into tightly packed RGBA8 pixels.
pub fn decode_rgba_image(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes)
        .map_err(|err| TinPackError::InvalidArg(format!("failed to decode image: {err}")))?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok((rgba.into_raw(), width, height))
}

/// Decode raw RGBA pixels into an [`egui::ColorImage`].
#[must_use]
pub fn rgba_to_color_image(rgba: &[u8], width: u32, height: u32) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba)
}

/// Apply rounded Design B visual styling to the `egui` context.
#[must_use]
pub fn apply_brand_theme(ctx: &egui::Context, accent: Color32, theme_mode: &str) -> Palette {
    let palette = Palette::build(ctx, accent, theme_mode);
    let mut visuals = if palette.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = Color32::TRANSPARENT;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.bg_fill = palette.surface_subtle;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0f32, palette.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0f32, palette.border_soft);
    visuals.widgets.inactive.bg_fill = palette.surface_elevated;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0f32, palette.text);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0f32, palette.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(12);
    visuals.widgets.hovered.bg_fill = Palette::tint(palette.accent, 26);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0f32, palette.text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, Palette::tint(palette.accent, 110));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(12);
    visuals.widgets.active.bg_fill = Palette::tint(palette.accent, 48);
    visuals.widgets.active.corner_radius = CornerRadius::same(12);
    visuals.selection.bg_fill = Palette::tint(palette.accent, 72);
    visuals.selection.stroke = Stroke::new(1.0f32, palette.accent);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    ctx.set_style(style);
    palette
}

/// Dynamically load Windows Korean/Latin/Symbol/Monospace system fonts when available.
///
/// Returns `true` when at least one system font was registered. Because `eframe`/`egui`
/// `default_fonts` is disabled to keep installer stubs small, `segoeui`, `malgun`, `seguisym`
/// (covers `✓`), and `consola` provide full crisp glyph coverage on Windows.
pub fn load_system_fonts(ctx: &egui::Context) -> bool {
    let candidates = [
        ("segoeui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("malgun", r"C:\Windows\Fonts\malgun.ttf"),
        ("seguisym", r"C:\Windows\Fonts\seguisym.ttf"),
        ("consola", r"C:\Windows\Fonts\consola.ttf"),
        ("segoeuib", r"C:\Windows\Fonts\segoeuib.ttf"),
        ("malgunbd", r"C:\Windows\Fonts\malgunbd.ttf"),
    ];

    let mut defs = FontDefinitions::default();
    let mut loaded_any = false;

    for (name, path_str) in candidates {
        let path = Path::new(path_str);
        if let Ok(bytes) = fs::read(path) {
            defs.font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            loaded_any = true;
        }
    }

    if !loaded_any {
        return false;
    }

    // Prefer Segoe UI for crisp Latin glyphs, Malgun Gothic for Korean, Segoe UI Symbol for `✓`.
    if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
        for name in ["seguisym", "malgun", "segoeui"] {
            if defs.font_data.contains_key(name) {
                prop.insert(0, name.to_owned());
            }
        }
    }
    if let Some(mono) = defs.families.get_mut(&FontFamily::Monospace) {
        for name in ["seguisym", "malgun", "consola"] {
            if defs.font_data.contains_key(name) {
                mono.insert(0, name.to_owned());
            }
        }
    }

    ctx.set_fonts(defs);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors_with_fallback() {
        assert_eq!(parse_hex_color("#059669"), Color32::from_rgb(5, 150, 105));
        assert_eq!(parse_hex_color("E11D48"), Color32::from_rgb(225, 29, 72));
        assert_eq!(parse_hex_color("bad"), Color32::from_rgb(0x25, 0x63, 0xEB));
    }

    #[test]
    fn decodes_embedded_sealed_tinpack_icons() {
        let (p64, w64, h64) = decode_rgba_image(SEALED_TINPACK_64_PNG).unwrap();
        assert_eq!((w64, h64), (64, 64));
        assert_eq!(p64.len(), 64 * 64 * 4);

        let (p256, w256, h256) = decode_rgba_image(SEALED_TINPACK_256_PNG).unwrap();
        assert_eq!((w256, h256), (256, 256));
        assert_eq!(p256.len(), 256 * 256 * 4);
    }
}

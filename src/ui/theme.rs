//! Built-in and custom JSON color theme system + live typography & layout sizing for `egui`.

use egui::{Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, Visuals};
use serde::{Deserialize, Serialize};

/// Hex color palette defining a FerriVault visual theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeColors {
    pub accent_primary: String,
    pub accent_hover: String,
    pub accent_light: String,
    pub app_background: String,
    pub panel_background: String,
    pub card_background: String,
    pub border: String,
    pub text_primary: String,
    pub text_secondary: String,
    pub text_muted: String,
}

/// Customizable typography and layout geometry in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeSizing {
    pub base_font_size_px: f32,
    pub border_radius_px: f32,
    pub sidebar_width_px: f32,
    pub list_width_px: f32,
}

impl Default for ThemeSizing {
    fn default() -> Self {
        Self {
            base_font_size_px: 14.0,
            border_radius_px: 10.0,
            sidebar_width_px: 240.0,
            list_width_px: 310.0,
        }
    }
}

impl ThemeSizing {
    /// Clamps all dimensions to safe, usable UI bounds.
    pub fn clamped(self) -> Self {
        Self {
            base_font_size_px: self.base_font_size_px.clamp(12.0, 20.0),
            border_radius_px: self.border_radius_px.clamp(2.0, 20.0),
            sidebar_width_px: self.sidebar_width_px.clamp(190.0, 360.0),
            list_width_px: self.list_width_px.clamp(240.0, 460.0),
        }
    }
}

/// Complete theme definition (built-in or user-imported JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FerriVaultTheme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub is_built_in: bool,
    #[serde(default = "default_dark_scheme")]
    pub color_scheme: String,
    pub colors: ThemeColors,
    #[serde(default)]
    pub sizing: ThemeSizing,
}

fn default_dark_scheme() -> String {
    "dark".to_string()
}

/// Pre-parsed [`Color32`] palette for fast immediate-mode rendering.
#[derive(Debug, Clone, Copy)]
pub struct ResolvedPalette {
    pub is_dark: bool,
    pub accent_primary: Color32,
    pub accent_hover: Color32,
    pub accent_light: Color32,
    pub accent_subtle: Color32,
    pub app_bg: Color32,
    pub panel_bg: Color32,
    pub card_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub radius: u8,
    pub sizing: ThemeSizing,
}

impl ResolvedPalette {
    /// Unified logical height for single-line inputs, buttons, and combo boxes.
    pub fn input_height(&self) -> f32 {
        (self.sizing.base_font_size_px * 2.25)
            .round()
            .clamp(32.0, 44.0)
    }
}

/// Parses `#rrggbb` or `#rgb` hex color strings into [`Color32`].
pub fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 3 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&clean[0..1], 16).unwrap_or(0) * 17;
        let g = u8::from_str_radix(&clean[1..2], 16).unwrap_or(0) * 17;
        let b = u8::from_str_radix(&clean[2..3], 16).unwrap_or(0) * 17;
        return Color32::from_rgb(r, g, b);
    }
    if clean.len() == 6 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(0);
        return Color32::from_rgb(r, g, b);
    }
    fallback
}

/// Blends `c1` toward `c2` by `weight` (`0.0` = `c1`, `1.0` = `c2`).
pub fn blend_color(c1: Color32, c2: Color32, weight: f32) -> Color32 {
    let w = weight.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| -> u8 { ((a as f32) * (1.0 - w) + (b as f32) * w).round() as u8 };
    Color32::from_rgb(
        mix(c1.r(), c2.r()),
        mix(c1.g(), c2.g()),
        mix(c1.b(), c2.b()),
    )
}

impl FerriVaultTheme {
    /// Resolves hex colors and sizing into a fast [`ResolvedPalette`].
    pub fn resolve(&self, sizing_override: Option<ThemeSizing>) -> ResolvedPalette {
        let is_dark = self.color_scheme != "light";
        let accent_primary =
            parse_hex_color(&self.colors.accent_primary, Color32::from_rgb(23, 93, 220));
        let accent_hover =
            parse_hex_color(&self.colors.accent_hover, Color32::from_rgb(59, 130, 246));
        let accent_light =
            parse_hex_color(&self.colors.accent_light, Color32::from_rgb(96, 165, 250));
        let app_bg = parse_hex_color(&self.colors.app_background, Color32::from_rgb(2, 6, 23));
        let panel_bg =
            parse_hex_color(&self.colors.panel_background, Color32::from_rgb(15, 23, 42));
        let card_bg = parse_hex_color(&self.colors.card_background, Color32::from_rgb(30, 41, 59));
        let border = parse_hex_color(&self.colors.border, Color32::from_rgb(51, 65, 85));
        let text_primary =
            parse_hex_color(&self.colors.text_primary, Color32::from_rgb(241, 245, 249));
        let text_secondary = parse_hex_color(
            &self.colors.text_secondary,
            Color32::from_rgb(148, 163, 184),
        );
        let text_muted = parse_hex_color(&self.colors.text_muted, Color32::from_rgb(100, 116, 139));

        let accent_subtle = Color32::from_rgba_unmultiplied(
            accent_primary.r(),
            accent_primary.g(),
            accent_primary.b(),
            if is_dark { 46 } else { 30 },
        );

        let sizing = sizing_override.unwrap_or(self.sizing).clamped();

        ResolvedPalette {
            is_dark,
            accent_primary,
            accent_hover,
            accent_light,
            accent_subtle,
            app_bg,
            panel_bg,
            card_bg,
            border,
            text_primary,
            text_secondary,
            text_muted,
            success: if is_dark {
                Color32::from_rgb(52, 211, 153)
            } else {
                Color32::from_rgb(5, 150, 105)
            },
            warning: if is_dark {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(217, 119, 6)
            },
            danger: if is_dark {
                Color32::from_rgb(248, 113, 113)
            } else {
                Color32::from_rgb(220, 38, 38)
            },
            danger_bg: if is_dark {
                Color32::from_rgba_unmultiplied(127, 29, 29, 95)
            } else {
                Color32::from_rgba_unmultiplied(254, 226, 226, 220)
            },
            radius: sizing.border_radius_px.round().clamp(2.0, 20.0) as u8,
            sizing,
        }
    }

    /// Applies this theme's palette, corner roundness, and typography scale to an [`egui::Context`].
    pub fn apply_to_egui(&self, ctx: &egui::Context, sizing_override: Option<ThemeSizing>) {
        let p = self.resolve(sizing_override);
        let mut style = (*ctx.style()).clone();

        let base = p.sizing.base_font_size_px;
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new((base * 1.35).round(), FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(base, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new((base * 0.93).round(), FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new((base * 0.82).round(), FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(base, FontFamily::Monospace),
        );

        let mut visuals = if p.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        let radius_sm = CornerRadius::same(p.radius.saturating_sub(2).max(3));
        let radius_md = CornerRadius::same(p.radius);

        visuals.override_text_color = Some(p.text_primary);
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        visuals.panel_fill = p.app_bg;
        visuals.window_fill = p.panel_bg;
        visuals.extreme_bg_color = p.app_bg;
        visuals.faint_bg_color = p.card_bg;
        visuals.code_bg_color = p.card_bg;
        visuals.window_corner_radius = radius_md;
        visuals.window_stroke = Stroke::new(1.0_f32, p.border);
        visuals.window_shadow = Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(if p.is_dark { 130 } else { 45 }),
        };
        visuals.selection.bg_fill = p.accent_subtle;
        visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_primary);
        visuals.hyperlink_color = p.accent_light;

        visuals.widgets.noninteractive.bg_fill = p.panel_bg;
        visuals.widgets.noninteractive.weak_bg_fill = p.panel_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
        visuals.widgets.noninteractive.corner_radius = radius_sm;

        visuals.widgets.inactive.bg_fill = p.card_bg;
        visuals.widgets.inactive.weak_bg_fill = p.card_bg;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.inactive.corner_radius = radius_sm;

        visuals.widgets.hovered.bg_fill = blend_color(p.card_bg, p.accent_primary, 0.18);
        visuals.widgets.hovered.weak_bg_fill = blend_color(p.card_bg, p.accent_primary, 0.14);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent_hover);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.hovered.corner_radius = radius_sm;

        visuals.widgets.active.bg_fill = p.accent_primary;
        visuals.widgets.active.weak_bg_fill = p.accent_primary;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_light);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
        visuals.widgets.active.corner_radius = radius_sm;

        visuals.widgets.open.bg_fill = p.card_bg;
        visuals.widgets.open.weak_bg_fill = p.card_bg;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent_primary);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
        visuals.widgets.open.corner_radius = radius_sm;

        style.interaction.selectable_labels = false;
        style.spacing.interact_size.y = p.input_height();
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.visuals = visuals;

        ctx.set_style(style);
    }
}

/// Returns all 8 built-in FerriVault themes (7 dark + 1 light).
pub fn builtin_themes() -> Vec<FerriVaultTheme> {
    let default_sizing = ThemeSizing::default();
    vec![
        FerriVaultTheme {
            id: "ferrivault-dark".into(),
            name: "FerriVault Cobalt".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#175ddc".into(),
                accent_hover: "#3b82f6".into(),
                accent_light: "#60a5fa".into(),
                app_background: "#020617".into(),
                panel_background: "#0f172a".into(),
                card_background: "#1e293b".into(),
                border: "#334155".into(),
                text_primary: "#f1f5f9".into(),
                text_secondary: "#94a3b8".into(),
                text_muted: "#64748b".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "ferri-iron".into(),
            name: "Forged Iron".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#476685".into(),
                accent_hover: "#5b7fa3".into(),
                accent_light: "#8eb0cf".into(),
                app_background: "#121417".into(),
                panel_background: "#1b1f24".into(),
                card_background: "#262b32".into(),
                border: "#3b424c".into(),
                text_primary: "#f0f3f6".into(),
                text_secondary: "#a8b2bd".into(),
                text_muted: "#6e7782".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "rust-oxide".into(),
            name: "Rust Oxide".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#b7410e".into(),
                accent_hover: "#d9531e".into(),
                accent_light: "#f07b42".into(),
                app_background: "#140c09".into(),
                panel_background: "#1f130e".into(),
                card_background: "#2d1c15".into(),
                border: "#4a2e22".into(),
                text_primary: "#faf2ed".into(),
                text_secondary: "#d6b8a8".into(),
                text_muted: "#947262".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "emerald-vault".into(),
            name: "Emerald Vault".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#059669".into(),
                accent_hover: "#10b981".into(),
                accent_light: "#34d399".into(),
                app_background: "#02100c".into(),
                panel_background: "#061c15".into(),
                card_background: "#0d2b22".into(),
                border: "#164436".into(),
                text_primary: "#ecfdf5".into(),
                text_secondary: "#86efac".into(),
                text_muted: "#4b856d".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "catppuccin-mocha".into(),
            name: "Catppuccin Violet".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#7c3aed".into(),
                accent_hover: "#8b5cf6".into(),
                accent_light: "#c4b5fd".into(),
                app_background: "#11111b".into(),
                panel_background: "#181825".into(),
                card_background: "#1e1e2e".into(),
                border: "#313244".into(),
                text_primary: "#cdd6f4".into(),
                text_secondary: "#a6adc8".into(),
                text_muted: "#6c7086".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "nordic-frost".into(),
            name: "Nordic Frost".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#5e81ac".into(),
                accent_hover: "#81a1c1".into(),
                accent_light: "#88c0d0".into(),
                app_background: "#242933".into(),
                panel_background: "#2e3440".into(),
                card_background: "#3b4252".into(),
                border: "#4c566a".into(),
                text_primary: "#eceff4".into(),
                text_secondary: "#d8dee9".into(),
                text_muted: "#9099ab".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "amber-forge".into(),
            name: "Amber Forge".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "dark".into(),
            colors: ThemeColors {
                accent_primary: "#d97706".into(),
                accent_hover: "#f59e0b".into(),
                accent_light: "#fbbf24".into(),
                app_background: "#0c0a09".into(),
                panel_background: "#1c1917".into(),
                card_background: "#292524".into(),
                border: "#44403c".into(),
                text_primary: "#fafaf9".into(),
                text_secondary: "#a8a29e".into(),
                text_muted: "#78716c".into(),
            },
            sizing: default_sizing,
        },
        FerriVaultTheme {
            id: "daylight-clean".into(),
            name: "Daylight Clean".into(),
            author: "FerriVault".into(),
            is_built_in: true,
            color_scheme: "light".into(),
            colors: ThemeColors {
                accent_primary: "#2563eb".into(),
                accent_hover: "#1d4ed8".into(),
                accent_light: "#3b82f6".into(),
                app_background: "#f1f5f9".into(),
                panel_background: "#ffffff".into(),
                card_background: "#e2e8f0".into(),
                border: "#cbd5e1".into(),
                text_primary: "#0f172a".into(),
                text_secondary: "#334155".into(),
                text_muted: "#64748b".into(),
            },
            sizing: default_sizing,
        },
    ]
}

/// Parses a serialized JSON array of custom themes stored in [`crate::state::AppSettings::custom_themes_json`].
pub fn parse_custom_themes(raw_json: &str) -> Vec<FerriVaultTheme> {
    serde_json::from_str::<Vec<FerriVaultTheme>>(raw_json).unwrap_or_default()
}

/// Validates and imports a single custom JSON theme file string.
pub fn parse_and_validate_theme_json(raw_json: &str) -> Result<FerriVaultTheme, String> {
    let mut theme: FerriVaultTheme =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid theme JSON: {e}"))?;
    if theme.name.trim().is_empty() {
        theme.name = "Custom Theme".to_string();
    }
    if theme.id.trim().is_empty() || builtin_themes().iter().any(|b| b.id == theme.id.trim()) {
        let slug: String = theme
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        theme.id = format!("custom-{slug}-{}", uuid::Uuid::new_v4().simple());
    }
    theme.is_built_in = false;
    theme.color_scheme = if theme.color_scheme == "light" {
        "light".to_string()
    } else {
        "dark".to_string()
    };
    theme.sizing = theme.sizing.clamped();
    Ok(theme)
}

/// Generates a user-editable JSON theme template based on `base`.
pub fn generate_theme_template_json(base: &FerriVaultTheme) -> String {
    let template = serde_json::json!({
        "_comment": "FerriVault Theme Template — Edit the hex colors (#RRGGBB) or sizing values (in px) below, save this file, and import it in Settings -> Themes & Sizing.",
        "id": "my-custom-theme",
        "name": format!("{} (Custom)", base.name),
        "author": "Your Name",
        "colorScheme": base.color_scheme,
        "colors": base.colors,
        "sizing": base.sizing,
    });
    serde_json::to_string_pretty(&template).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_themes_contains_eight_themes_with_unique_ids() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 8);
        let ids: std::collections::HashSet<_> = themes.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), 8);
    }

    #[test]
    fn hex_parser_handles_3_and_6_digit_hex() {
        assert_eq!(
            parse_hex_color("#fff", Color32::BLACK),
            Color32::from_rgb(255, 255, 255)
        );
        assert_eq!(
            parse_hex_color("#175ddc", Color32::BLACK),
            Color32::from_rgb(23, 93, 220)
        );
        assert_eq!(parse_hex_color("invalid", Color32::RED), Color32::RED);
    }

    #[test]
    fn template_round_trips_through_validator() {
        let base = &builtin_themes()[0];
        let json = generate_theme_template_json(base);
        let parsed = parse_and_validate_theme_json(&json);
        assert!(parsed.is_ok());
        if let Ok(theme) = parsed {
            assert!(!theme.is_built_in);
            assert_eq!(theme.colors.accent_primary, base.colors.accent_primary);
        }
    }
}

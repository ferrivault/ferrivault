//! Reusable `egui` widgets, vector badges, formatting utilities, and confirmation dialogs.

use chrono::{DateTime, Local};
use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, PointerButton, Pos2, Rect,
    ResizeDirection, Response, RichText, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui,
    Vec2, ViewportCommand,
};

use crate::ui::theme::{blend_color, ResolvedPalette};

/// Extracts the hostname from a URI string for display and favicon lookup.
pub fn extract_hostname(raw_uri: &str) -> Option<String> {
    let trimmed = raw_uri.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    if let Ok(parsed) = url::Url::parse(&with_scheme) {
        if let Some(host) = parsed.host_str() {
            return Some(host.to_string());
        }
    }
    Some(trimmed.to_string())
}

/// Resolves the Bitwarden/Vaultwarden icon service URL for a given login URI and server base URL.
pub fn favicon_url(raw_uri: &str, server_url: &str) -> Option<String> {
    let hostname = extract_hostname(raw_uri)?.to_lowercase();
    let hostname = hostname.trim();
    if hostname.is_empty() || !hostname.contains('.') || hostname == "localhost" {
        return None;
    }
    if hostname.parse::<std::net::Ipv4Addr>().is_ok() {
        return None;
    }

    let base = server_url.trim().trim_end_matches('/').to_lowercase();
    if base.is_empty() || base.contains("bitwarden.com") {
        return Some(format!("https://icons.bitwarden.net/{hostname}/icon.png"));
    }
    if base.contains("bitwarden.eu") {
        return Some(format!("https://icons.bitwarden.eu/{hostname}/icon.png"));
    }
    let clean_server = server_url.trim().trim_end_matches('/');
    Some(format!("{clean_server}/icons/{hostname}/icon.png"))
}

/// Formats a credit card number in 4-digit groups, or masks all but the last 4 digits.
pub fn format_card_number(num: &str, masked: bool) -> String {
    let digits: String = num.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty() {
        return String::new();
    }
    if !masked {
        let mut out = String::with_capacity(digits.len() + digits.len() / 4);
        for (idx, ch) in digits.chars().enumerate() {
            if idx > 0 && idx % 4 == 0 {
                out.push(' ');
            }
            out.push(ch);
        }
        return out;
    }
    let char_count = digits.chars().count();
    if char_count <= 4 {
        return digits;
    }
    let last4: String = digits.chars().skip(char_count - 4).collect();
    format!("•••• •••• •••• {last4}")
}

/// Formats an ISO-8601 / RFC-3339 timestamp into a readable local date/time string.
pub fn format_iso_date(raw: &str) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        let local: DateTime<Local> = dt.with_timezone(&Local);
        return local.format("%Y-%m-%d %H:%M").to_string();
    }
    raw.to_string()
}

/// Returns a standard elevated card [`Frame`].
pub fn card_frame(p: &ResolvedPalette) -> Frame {
    Frame::new()
        .fill(p.panel_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius))
        .inner_margin(Margin::same(14))
}

/// Returns an inner subtle surface [`Frame`] for field rows and nested sections.
pub fn subtle_card_frame(p: &ResolvedPalette) -> Frame {
    Frame::new()
        .fill(blend_color(p.panel_bg, p.card_bg, 0.45))
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)))
        .inner_margin(Margin::symmetric(14, 10))
}

/// Creates a consistently sized, comfortably padded single-line text input matching button heights.
pub fn styled_input<'t>(text: &'t mut String, p: &ResolvedPalette) -> TextEdit<'t> {
    TextEdit::singleline(text)
        .margin(Margin::symmetric(10, 7))
        .vertical_align(Align::Center)
        .min_size(Vec2::new(0.0, p.input_height()))
}

/// Creates a comfortably padded multi-line text area.
pub fn styled_multiline(text: &mut String, rows: usize) -> TextEdit<'_> {
    TextEdit::multiline(text)
        .desired_rows(rows)
        .margin(Margin::symmetric(10, 8))
}

/// Draws a primary accent-colored action button.
pub fn primary_button(ui: &mut Ui, label: &str, p: &ResolvedPalette, enabled: bool) -> Response {
    let btn = egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
        .min_size(Vec2::new(0.0, p.input_height()))
        .fill(if enabled {
            p.accent_primary
        } else {
            blend_color(p.accent_primary, p.panel_bg, 0.5)
        })
        .stroke(Stroke::new(1.0_f32, p.accent_hover))
        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)));
    let resp = ui.add_enabled(enabled, btn);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Draws a full-width primary button with centered label (ideal for Login / Unlock / Submit).
pub fn primary_button_full(
    ui: &mut Ui,
    label: &str,
    p: &ResolvedPalette,
    enabled: bool,
) -> Response {
    let width = ui.available_width();
    let height = (p.input_height() + 4.0).max(36.0);
    let resp = ui
        .allocate_ui_with_layout(
            Vec2::new(width, height),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                let btn = egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
                    .min_size(Vec2::new(width, height))
                    .fill(if enabled {
                        p.accent_primary
                    } else {
                        blend_color(p.accent_primary, p.panel_bg, 0.5)
                    })
                    .stroke(Stroke::new(1.0_f32, p.accent_hover))
                    .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)));
                ui.add_enabled(enabled, btn)
            },
        )
        .inner;
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Draws a full-width secondary bordered button with centered label.
pub fn secondary_button_full(
    ui: &mut Ui,
    label: &str,
    p: &ResolvedPalette,
    enabled: bool,
) -> Response {
    let width = ui.available_width();
    let height = (p.input_height() + 2.0).max(34.0);
    let resp = ui
        .allocate_ui_with_layout(
            Vec2::new(width, height),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                let btn = egui::Button::new(RichText::new(label).color(p.text_secondary))
                    .min_size(Vec2::new(width, height))
                    .fill(blend_color(p.panel_bg, p.card_bg, 0.55))
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)));
                ui.add_enabled(enabled, btn)
            },
        )
        .inner;
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Paints a crisp 8-tooth vector gear icon centered at `center`.
pub fn paint_gear_icon(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let teeth = 8usize;
    let outer_r = radius;
    let ring_r = radius * 0.66;
    let hole_r = radius * 0.32;

    for i in 0..teeth {
        let angle = (i as f32) * std::f32::consts::TAU / (teeth as f32);
        let dir = Vec2::new(angle.cos(), angle.sin());
        let p1 = center + dir * (ring_r * 0.85);
        let p2 = center + dir * outer_r;
        painter.line_segment([p1, p2], Stroke::new((radius * 0.34).max(2.0), color));
    }
    painter.circle_stroke(center, ring_r, Stroke::new((radius * 0.28).max(1.8), color));
    painter.circle_stroke(center, hole_r, Stroke::new((radius * 0.16).max(1.2), color));
}

/// Renders a crisp rounded square Settings button with a vector gear icon.
pub fn settings_icon_button(ui: &mut Ui, tooltip: &str, p: &ResolvedPalette) -> Response {
    let size = Vec2::splat(p.input_height().min(34.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip);

    let bg = if resp.hovered() {
        blend_color(p.card_bg, p.accent_primary, 0.22)
    } else {
        p.card_bg
    };
    let stroke_color = if resp.hovered() {
        p.accent_hover
    } else {
        p.border
    };
    let icon_color = if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };

    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same(p.radius.saturating_sub(2).max(6)),
        bg,
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(p.radius.saturating_sub(2).max(6)),
        Stroke::new(1.0_f32, stroke_color),
        StrokeKind::Inside,
    );
    paint_gear_icon(painter, rect.center(), size.x * 0.27, icon_color);
    resp
}

/// Paints a circular accent-tinted padlock badge for the Vault Lock screen.
pub fn paint_lock_badge(ui: &mut Ui, size: f32, p: &ResolvedPalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    let center = rect.center();

    // Soft circular background + subtle accent ring
    painter.circle_filled(center, size * 0.5, p.accent_subtle);
    painter.circle_stroke(
        center,
        size * 0.5 - 0.8,
        Stroke::new(
            1.2_f32,
            Color32::from_rgba_unmultiplied(
                p.accent_light.r(),
                p.accent_light.g(),
                p.accent_light.b(),
                110,
            ),
        ),
    );

    // Padlock shackle (top arch)
    let shackle_w = size * 0.22;
    let shackle_top = center.y - size * 0.24;
    let shackle_mid = center.y - size * 0.04;
    let mut arch_pts = Vec::with_capacity(13);
    arch_pts.push(Pos2::new(center.x - shackle_w, shackle_mid));
    for i in 0..=10 {
        let t = std::f32::consts::PI * (1.0 - (i as f32) / 10.0);
        arch_pts.push(Pos2::new(
            center.x + shackle_w * t.cos(),
            shackle_top + shackle_w * (1.0 - t.sin()),
        ));
    }
    arch_pts.push(Pos2::new(center.x + shackle_w, shackle_mid));
    painter.add(egui::Shape::line(
        arch_pts,
        Stroke::new((size * 0.055).max(2.2), p.accent_light),
    ));

    // Padlock body
    let body_rect = Rect::from_min_max(
        Pos2::new(center.x - size * 0.22, center.y - size * 0.04),
        Pos2::new(center.x + size * 0.22, center.y + size * 0.24),
    );
    painter.rect_filled(body_rect, CornerRadius::same(5), p.accent_primary);
    painter.rect_stroke(
        body_rect,
        CornerRadius::same(5),
        Stroke::new(1.2_f32, p.accent_light),
        StrokeKind::Inside,
    );

    // Keyhole dot + stem
    let kh_center = Pos2::new(center.x, body_rect.center().y - size * 0.02);
    painter.circle_filled(kh_center, (size * 0.04).max(2.0), Color32::WHITE);
    painter.line_segment(
        [kh_center, Pos2::new(center.x, kh_center.y + size * 0.085)],
        Stroke::new((size * 0.036).max(1.8), Color32::WHITE),
    );
}

/// Actions emitted by [`show_custom_titlebar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarAction {
    None,
    CloseRequested,
}

/// Renders the custom frameless application title bar with drag-to-move,
/// double-click to maximize/restore, and custom minimize/maximize/close controls.
pub fn show_custom_titlebar(
    ctx: &egui::Context,
    title: &str,
    p: &ResolvedPalette,
) -> TitlebarAction {
    let mut action = TitlebarAction::None;
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    egui::TopBottomPanel::top("ferrivault_custom_titlebar")
        .exact_height(36.0)
        .frame(
            Frame::new()
                .fill(blend_color(p.app_bg, p.panel_bg, 0.55))
                .inner_margin(Margin::symmetric(10, 0)),
        )
        .show_separator_line(true)
        .show(ctx, |ui| {
            let full_rect = ui.max_rect();
            let controls_w = 114.0;
            let drag_rect = Rect::from_min_max(
                full_rect.min,
                Pos2::new(
                    (full_rect.max.x - controls_w).max(full_rect.min.x),
                    full_rect.max.y,
                ),
            );

            // Drag & double-click interaction across the title area
            let drag_resp = ui.interact(
                drag_rect,
                egui::Id::new("custom_titlebar_drag_area"),
                Sense::click_and_drag(),
            );
            if drag_resp.double_clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
            } else if drag_resp.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            ui.horizontal_centered(|ui| {
                // Left: compact shield emblem + app title
                paint_shield_badge(ui, 20.0, p);
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(RichText::new(title).small().strong().color(p.text_primary))
                        .selectable(false),
                );

                // Right: Minimize, Maximize/Restore, Close buttons
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    // Close (X)
                    if titlebar_control_button(ui, TitlebarControl::Close, p).clicked() {
                        action = TitlebarAction::CloseRequested;
                    }

                    // Maximize / Restore
                    let max_ctrl = if is_maximized {
                        TitlebarControl::Restore
                    } else {
                        TitlebarControl::Maximize
                    };
                    if titlebar_control_button(ui, max_ctrl, p).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                    }

                    // Minimize
                    if titlebar_control_button(ui, TitlebarControl::Minimize, p).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    }
                });
            });
        });

    action
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TitlebarControl {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn titlebar_control_button(ui: &mut Ui, kind: TitlebarControl, p: &ResolvedPalette) -> Response {
    let size = Vec2::new(34.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let bg = if resp.hovered() {
        if kind == TitlebarControl::Close {
            Color32::from_rgb(220, 38, 38)
        } else {
            p.card_bg
        }
    } else {
        Color32::TRANSPARENT
    };

    let fg = if resp.hovered() && kind == TitlebarControl::Close {
        Color32::WHITE
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(5), bg);
    }

    let c = rect.center();
    let stroke = Stroke::new(1.4_f32, fg);
    match kind {
        TitlebarControl::Minimize => {
            painter.line_segment(
                [
                    Pos2::new(c.x - 5.0, c.y + 1.0),
                    Pos2::new(c.x + 5.0, c.y + 1.0),
                ],
                stroke,
            );
        }
        TitlebarControl::Maximize => {
            let sq = Rect::from_center_size(c, Vec2::splat(9.5));
            painter.rect_stroke(sq, CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        TitlebarControl::Restore => {
            let front = Rect::from_center_size(Pos2::new(c.x - 1.2, c.y + 1.2), Vec2::splat(7.5));
            let back = Rect::from_center_size(Pos2::new(c.x + 1.5, c.y - 1.5), Vec2::splat(7.5));
            painter.rect_stroke(back, CornerRadius::same(1), stroke, StrokeKind::Inside);
            painter.rect_filled(
                front,
                CornerRadius::same(1),
                blend_color(p.app_bg, p.panel_bg, 0.55),
            );
            painter.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        TitlebarControl::Close => {
            let d = 4.6;
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                stroke,
            );
        }
    }

    resp
}

/// Enables smooth edge & corner dragging to resize a frameless window when not maximized.
pub fn handle_window_resize_borders(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.screen_rect();
    let edge = 6.0;

    let left = pos.x <= rect.left() + edge;
    let right = pos.x >= rect.right() - edge;
    let top = pos.y <= rect.top() + edge;
    let bottom = pos.y >= rect.bottom() - edge;

    let (dir, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        (true, _, _, _) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (_, true, _, _) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
        _ => return,
    };

    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

/// Draws a secondary bordered button.
pub fn secondary_button(ui: &mut Ui, label: &str, p: &ResolvedPalette) -> Response {
    let btn = egui::Button::new(RichText::new(label).color(p.text_primary))
        .min_size(Vec2::new(0.0, p.input_height()))
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)));
    ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws a destructive red-tinted button.
pub fn danger_button(ui: &mut Ui, label: &str, p: &ResolvedPalette, enabled: bool) -> Response {
    let btn = egui::Button::new(RichText::new(label).color(p.danger).strong())
        .min_size(Vec2::new(0.0, p.input_height()))
        .fill(p.danger_bg)
        .stroke(Stroke::new(1.0_f32, p.danger))
        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)));
    let resp = ui.add_enabled(enabled, btn);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Draws an uppercase section heading label.
pub fn section_heading(ui: &mut Ui, text: &str, p: &ResolvedPalette) {
    ui.label(
        RichText::new(text.to_uppercase())
            .small()
            .strong()
            .color(p.text_muted),
    );
}

/// Renders an inline red error alert box.
pub fn error_banner(ui: &mut Ui, message: &str, p: &ResolvedPalette) {
    Frame::new()
        .fill(p.danger_bg)
        .stroke(Stroke::new(1.0_f32, p.danger))
        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(4)))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("!").strong().color(p.danger));
                ui.label(RichText::new(message).small().color(p.text_primary));
            });
        });
}

/// Paints a crisp vector FerriVault shield emblem inside a rounded accent square.
pub fn paint_shield_badge(ui: &mut Ui, size: f32, p: &ResolvedPalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same((size * 0.24).round() as u8),
        p.accent_primary,
    );

    let cx = rect.center().x;
    let cy = rect.center().y;
    let w = size * 0.30;
    let h = size * 0.34;
    let shield_pts = vec![
        Pos2::new(cx, cy - h),
        Pos2::new(cx + w, cy - h * 0.55),
        Pos2::new(cx + w * 0.85, cy + h * 0.25),
        Pos2::new(cx, cy + h),
        Pos2::new(cx - w * 0.85, cy + h * 0.25),
        Pos2::new(cx - w, cy - h * 0.55),
    ];
    painter.add(egui::Shape::convex_polygon(
        shield_pts,
        Color32::from_white_alpha(38),
        Stroke::new(1.6_f32, Color32::WHITE),
    ));

    // Checkmark inside shield
    let check_pts = vec![
        Pos2::new(cx - w * 0.35, cy + h * 0.02),
        Pos2::new(cx - w * 0.05, cy + h * 0.32),
        Pos2::new(cx + w * 0.42, cy - h * 0.28),
    ];
    painter.add(egui::Shape::line(
        check_pts,
        Stroke::new(1.8_f32, Color32::WHITE),
    ));
}

/// Paints a crisp vector US flag badge.
pub fn paint_us_flag(ui: &mut Ui, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(178, 34, 52));
    let stripe_h = rect.height() / 7.0;
    for i in [1, 3, 5] {
        let y = rect.top() + stripe_h * (i as f32);
        let r = Rect::from_min_max(
            Pos2::new(rect.left(), y),
            Pos2::new(rect.right(), (y + stripe_h).min(rect.bottom())),
        );
        painter.rect_filled(r, CornerRadius::ZERO, Color32::WHITE);
    }
    let canton = Rect::from_min_max(
        rect.min,
        Pos2::new(
            rect.left() + rect.width() * 0.45,
            rect.top() + rect.height() * 0.56,
        ),
    );
    painter.rect_filled(
        canton,
        CornerRadius {
            nw: 3,
            ne: 0,
            sw: 0,
            se: 0,
        },
        Color32::from_rgb(60, 59, 110),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(0.8_f32, Color32::from_white_alpha(40)),
        StrokeKind::Inside,
    );
}

/// Paints a crisp vector EU flag badge.
pub fn paint_eu_flag(ui: &mut Ui, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0, 51, 153));
    let c = rect.center();
    let rad = rect.height() * 0.30;
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::TAU / 8.0;
        let pt = Pos2::new(c.x + rad * angle.cos(), c.y + rad * angle.sin());
        painter.circle_filled(pt, 1.1, Color32::from_rgb(255, 204, 0));
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(0.8_f32, Color32::from_white_alpha(40)),
        StrokeKind::Inside,
    );
}

/// Paints a rounded icon badge for a cipher type (or its fetched favicon texture if available).
pub fn paint_cipher_icon(
    ui: &mut Ui,
    cipher_type: u8,
    favicon: Option<&TextureHandle>,
    size: f32,
    p: &ResolvedPalette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), p.card_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    if let Some(tex) = favicon {
        let img_rect = rect.shrink(size * 0.20);
        painter.image(
            tex.id(),
            img_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }

    let (glyph, color) = match cipher_type {
        1 => ("@".to_string(), p.accent_light),
        2 => ("N".to_string(), p.success),
        3 => ("$".to_string(), Color32::from_rgb(192, 132, 252)),
        4 => ("ID".to_string(), p.warning),
        _ => ("?".to_string(), p.text_muted),
    };

    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional((size * 0.44).clamp(11.0, 20.0)),
        color,
    );
}

/// Outcome returned by [`show_confirm_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome {
    None,
    Confirmed,
    Cancelled,
}

/// Renders a modal confirmation dialog with dim backdrop, optional warning banner,
/// and Cancel / Confirm buttons.
#[allow(clippy::too_many_arguments)]
pub fn show_confirm_dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    description: &str,
    warning_text: Option<&str>,
    confirm_label: &str,
    cancel_label: &str,
    is_loading: bool,
    p: &ResolvedPalette,
) -> ConfirmOutcome {
    let mut outcome = ConfirmOutcome::None;

    // Dimmed modal backdrop
    egui::Area::new(egui::Id::new(format!("{id}_backdrop")))
        .order(egui::Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(150));
            if resp.clicked() && !is_loading {
                outcome = ConfirmOutcome::Cancelled;
            }
        });

    egui::Window::new(title)
        .id(egui::Id::new(id))
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(420.0)
        .max_width(420.0)
        .order(egui::Order::Foreground)
        .frame(
            Frame::new()
                .fill(p.panel_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(p.radius.max(10)))
                .inner_margin(Margin::same(20))
                .shadow(egui::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                }),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new(title)
                    .strong()
                    .size(16.0)
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(description).color(p.text_secondary));

            if let Some(warn) = warning_text {
                ui.add_space(10.0);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(120, 53, 15, 70))
                    .stroke(Stroke::new(1.0_f32, p.warning))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(warn).small().color(p.warning));
                    });
            }

            ui.add_space(16.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if danger_button(ui, confirm_label, p, !is_loading).clicked() {
                    outcome = ConfirmOutcome::Confirmed;
                }
                if secondary_button(ui, cancel_label, p).clicked() && !is_loading {
                    outcome = ConfirmOutcome::Cancelled;
                }
            });
        });

    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_number_masking_and_grouping_work() {
        assert_eq!(
            format_card_number("4111 1111 1111 1234", true),
            "•••• •••• •••• 1234"
        );
        assert_eq!(
            format_card_number("4111111111111234", false),
            "4111 1111 1111 1234"
        );
    }

    #[test]
    fn favicon_url_resolves_official_and_self_hosted() {
        assert_eq!(
            favicon_url(
                "https://github.com/ferrivault",
                "https://vault.bitwarden.com"
            ),
            Some("https://icons.bitwarden.net/github.com/icon.png".to_string())
        );
        assert_eq!(
            favicon_url("example.org", "https://vault.bitwarden.eu"),
            Some("https://icons.bitwarden.eu/example.org/icon.png".to_string())
        );
        assert_eq!(
            favicon_url("https://mail.corp.net", "https://bw.myserver.io"),
            Some("https://bw.myserver.io/icons/mail.corp.net/icon.png".to_string())
        );
        assert_eq!(favicon_url("http://127.0.0.1:8080", ""), None);
    }
}

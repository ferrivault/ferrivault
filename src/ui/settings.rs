//! Settings & Preferences modal dialog (Security, Themes & Sizing, Language, System & Shortcuts, About).

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Slider, Stroke, StrokeKind, Vec2,
};

use crate::i18n::{I18n, SUPPORTED_LOCALES};
use crate::services::settings::UpdateCheckResult;
use crate::state::AppSettings;
use crate::ui::theme::{
    builtin_themes, parse_hex_color, FerriVaultTheme, ResolvedPalette, ThemeSizing,
};
use crate::ui::widgets::{danger_button, primary_button, secondary_button, subtle_card_frame};

/// Active tab inside the Settings modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Security,
    Appearance,
    Language,
    System,
    About,
}

/// Persistent UI state for the Settings modal.
#[derive(Debug, Default)]
pub struct SettingsModalState {
    pub is_open: bool,
    pub active_tab: SettingsTab,
    pub is_checking_updates: bool,
    pub update_info: Option<UpdateCheckResult>,
}

/// Actions emitted by [`show_settings_modal`].
pub enum SettingsAction {
    None,
    Close,
    PersistSettings,
    ChangeLanguage(String),
    SelectTheme(String),
    DeleteCustomTheme(String),
    ExportThemeTemplate,
    ImportCustomTheme,
    SizingChanged(ThemeSizing),
    ResetSizing,
    CheckForUpdates,
    OpenUrl(String),
}

/// Renders the Settings & Preferences modal when open.
#[allow(clippy::too_many_arguments)]
pub fn show_settings_modal(
    ctx: &egui::Context,
    modal: &mut SettingsModalState,
    settings: &mut AppSettings,
    custom_themes: &[FerriVaultTheme],
    current_sizing: &mut ThemeSizing,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> SettingsAction {
    if !modal.is_open {
        return SettingsAction::None;
    }

    let mut action = SettingsAction::None;

    // Dimmed modal backdrop
    egui::Area::new(egui::Id::new("settings_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(160));
            if resp.clicked() {
                action = SettingsAction::Close;
            }
        });

    let screen = ctx.screen_rect();
    let modal_w = 780.0_f32.min(screen.width() - 48.0).max(580.0);
    let modal_h = 580.0_f32.min(screen.height() - 48.0).max(420.0);

    egui::Window::new(i18n.t("settings.title"))
        .id(egui::Id::new("settings_modal_window"))
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(modal_w, modal_h))
        .order(egui::Order::Foreground)
        .frame(
            Frame::new()
                .fill(p.panel_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(p.radius.max(12)))
                .inner_margin(Margin::ZERO)
                .shadow(egui::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(160),
                }),
        )
        .show(ctx, |ui| {
            ui.set_min_size(Vec2::new(modal_w, modal_h));
            ui.set_max_size(Vec2::new(modal_w, modal_h));

            // 1. Top Header Bar
            egui::TopBottomPanel::top("settings_modal_header")
                .frame(
                    Frame::new()
                        .fill(p.panel_bg)
                        .inner_margin(Margin::symmetric(20, 14)),
                )
                .show_separator_line(true)
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(i18n.t("settings.title"))
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(i18n.t("settings.subtitle"))
                                    .small()
                                    .color(p.text_secondary),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_button(ui, "X", p).clicked() {
                                action = SettingsAction::Close;
                            }
                        });
                    });
                });

            // 2. Left Tab Navigation Sidebar
            egui::SidePanel::left("settings_modal_tabs")
                .exact_width(190.0)
                .resizable(false)
                .frame(Frame::new().fill(p.app_bg).inner_margin(Margin::same(12)))
                .show_separator_line(true)
                .show_inside(ui, |ui| {
                    ui.vertical(|ui| {
                        for (tab, key) in [
                            (SettingsTab::Security, "settings.tabs.security"),
                            (SettingsTab::Appearance, "settings.tabs.appearance"),
                            (SettingsTab::Language, "settings.tabs.language"),
                            (SettingsTab::System, "settings.tabs.system"),
                            (SettingsTab::About, "settings.tabs.about"),
                        ] {
                            let active = modal.active_tab == tab;
                            let btn = egui::Button::new(RichText::new(i18n.t(key)).strong().color(
                                if active {
                                    p.accent_light
                                } else {
                                    p.text_secondary
                                },
                            ))
                            .min_size(Vec2::new(ui.available_width(), 34.0))
                            .fill(if active {
                                p.accent_subtle
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE);
                            if ui
                                .add(btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                modal.active_tab = tab;
                            }
                            ui.add_space(4.0);
                        }
                    });
                });

            // 3. Right Scrollable Tab Content Area
            egui::CentralPanel::default()
                .frame(Frame::new().fill(p.panel_bg).inner_margin(Margin::ZERO))
                .show_inside(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("settings_content_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            Frame::new().inner_margin(Margin::same(20)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical(|ui| match modal.active_tab {
                                    SettingsTab::Security => {
                                        render_security_tab(ui, settings, i18n, p, &mut action);
                                    }
                                    SettingsTab::Appearance => {
                                        render_appearance_tab(
                                            ui,
                                            settings,
                                            custom_themes,
                                            current_sizing,
                                            i18n,
                                            p,
                                            &mut action,
                                        );
                                    }
                                    SettingsTab::Language => {
                                        render_language_tab(ui, settings, i18n, p, &mut action);
                                    }
                                    SettingsTab::System => {
                                        render_system_tab(ui, settings, i18n, p, &mut action);
                                    }
                                    SettingsTab::About => {
                                        render_about_tab(ui, modal, i18n, p, &mut action);
                                    }
                                });
                            });
                        });
                });
        });

    action
}

fn render_security_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut SettingsAction,
) {
    // Auto-lock timeout
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.autoLockLabel"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.autoLockHelp"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                for (mins, label) in [
                    (0u64, i18n.t("settings.autoLockNever")),
                    (1, "1 min".to_string()),
                    (5, i18n.t("settings.autoLock5m")),
                    (15, i18n.t("settings.autoLock15m")),
                    (30, i18n.t("settings.autoLock30m")),
                    (60, i18n.t("settings.autoLock1h")),
                    (240, "4 h".to_string()),
                ] {
                    let active = settings.auto_lock_minutes == mins;
                    let btn = egui::Button::new(RichText::new(label).small().color(if active {
                        p.accent_light
                    } else {
                        p.text_primary
                    }))
                    .min_size(Vec2::new(0.0, 28.0))
                    .fill(if active { p.accent_subtle } else { p.panel_bg })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active { p.accent_hover } else { p.border },
                    ));
                    if ui
                        .add(btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        settings.auto_lock_minutes = mins;
                        *action = SettingsAction::PersistSettings;
                    }
                }
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}:", i18n.t("settings.autoLockCustomMinutes")))
                        .small()
                        .color(p.text_secondary),
                );
                let mut mins = settings.auto_lock_minutes as u32;
                if ui
                    .add(egui::DragValue::new(&mut mins).range(0..=1440))
                    .changed()
                {
                    settings.auto_lock_minutes = u64::from(mins);
                    *action = SettingsAction::PersistSettings;
                }
                ui.label(
                    RichText::new(i18n.t("settings.minutesUnit"))
                        .small()
                        .color(p.text_muted),
                );
            });
        });
    });

    ui.add_space(12.0);

    // Clipboard auto-clear
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.clipboardClearLabel"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            let options = [
                (0u64, i18n.t("settings.clipboardNever")),
                (10, i18n.t("settings.clipboard10s")),
                (20, i18n.t("settings.clipboard20s")),
                (30, i18n.t("settings.clipboard30s")),
                (60, i18n.t("settings.clipboard1m")),
                (120, i18n.t("settings.clipboard2m")),
            ];
            let selected_label = options
                .iter()
                .find(|(sec, _)| *sec == settings.clipboard_clear_seconds)
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| format!("{}s", settings.clipboard_clear_seconds));

            egui::ComboBox::from_id_salt("settings_clipboard_combo")
                .width(ui.available_width())
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    for (sec, lbl) in &options {
                        if ui
                            .selectable_label(settings.clipboard_clear_seconds == *sec, lbl)
                            .clicked()
                        {
                            settings.clipboard_clear_seconds = *sec;
                            *action = SettingsAction::PersistSettings;
                        }
                    }
                });
        });
    });

    ui.add_space(12.0);

    // Website favicons
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            if ui
                .checkbox(
                    &mut settings.show_favicons,
                    RichText::new(i18n.t("settings.showFaviconsLabel"))
                        .strong()
                        .color(p.text_primary),
                )
                .changed()
            {
                *action = SettingsAction::PersistSettings;
            }
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.showFaviconsDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
        });
    });
}

fn render_appearance_tab(
    ui: &mut egui::Ui,
    settings: &AppSettings,
    custom_themes: &[FerriVaultTheme],
    sizing: &mut ThemeSizing,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut SettingsAction,
) {
    let mut all_themes = builtin_themes();
    all_themes.extend(custom_themes.iter().cloned());

    // Theme Gallery
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.themesSection"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);

            for (row_idx, chunk) in all_themes.chunks(2).enumerate() {
                ui.columns(2, |cols| {
                    for (i, theme) in chunk.iter().enumerate() {
                        let col = &mut cols[i];
                        let selected = theme.id == settings.active_theme_id;
                        let card = Frame::new()
                            .fill(if selected {
                                p.accent_subtle
                            } else {
                                p.panel_bg
                            })
                            .stroke(Stroke::new(
                                if selected { 1.5_f32 } else { 1.0_f32 },
                                if selected { p.accent_hover } else { p.border },
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10));

                        let mut delete_clicked = false;
                        let card_resp = card.show(col, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        let title = if selected {
                                            format!("{} ✓", theme.name)
                                        } else {
                                            theme.name.clone()
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(title).strong().color(p.text_primary),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                        let scheme = if theme.color_scheme == "light" {
                                            i18n.t("settings.themeLight")
                                        } else {
                                            i18n.t("settings.themeDark")
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{scheme} • {}",
                                                    theme.author
                                                ))
                                                .small()
                                                .color(p.text_muted),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                    });
                                    if !theme.is_built_in {
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if danger_button(ui, "X", p, true).clicked() {
                                                    delete_clicked = true;
                                                }
                                            },
                                        );
                                    }
                                });

                                ui.add_space(8.0);
                                // Swatch strip
                                let (strip_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 14.0),
                                    Sense::hover(),
                                );
                                let swatches = [
                                    parse_hex_color(&theme.colors.app_background, Color32::BLACK),
                                    parse_hex_color(
                                        &theme.colors.panel_background,
                                        Color32::DARK_GRAY,
                                    ),
                                    parse_hex_color(&theme.colors.card_background, Color32::GRAY),
                                    parse_hex_color(&theme.colors.accent_primary, Color32::BLUE),
                                    parse_hex_color(
                                        &theme.colors.accent_light,
                                        Color32::LIGHT_BLUE,
                                    ),
                                    parse_hex_color(&theme.colors.text_primary, Color32::WHITE),
                                ];
                                let seg_w = strip_rect.width() / swatches.len() as f32;
                                for (idx, color) in swatches.iter().enumerate() {
                                    let r = Rect::from_min_max(
                                        Pos2::new(
                                            strip_rect.left() + seg_w * idx as f32,
                                            strip_rect.top(),
                                        ),
                                        Pos2::new(
                                            strip_rect.left() + seg_w * (idx + 1) as f32,
                                            strip_rect.bottom(),
                                        ),
                                    );
                                    ui.painter().rect_filled(r, CornerRadius::ZERO, *color);
                                }
                                ui.painter().rect_stroke(
                                    strip_rect,
                                    CornerRadius::same(3),
                                    Stroke::new(0.8_f32, p.border),
                                    StrokeKind::Inside,
                                );
                            });
                        });

                        if delete_clicked {
                            *action = SettingsAction::DeleteCustomTheme(theme.id.clone());
                        } else {
                            let click_id = col.make_persistent_id(("theme_card", row_idx, i));
                            let click_resp = col
                                .interact(card_resp.response.rect, click_id, Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if click_resp.clicked() && matches!(action, SettingsAction::None) {
                                *action = SettingsAction::SelectTheme(theme.id.clone());
                            }
                        }
                    }
                });
                ui.add_space(8.0);
            }
        });
    });

    ui.add_space(12.0);

    // Custom Theme JSON Export & Import
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.customThemeTitle"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.customThemeDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, &i18n.t("settings.downloadThemeTemplate"), p).clicked() {
                    *action = SettingsAction::ExportThemeTemplate;
                }
                if primary_button(ui, &i18n.t("settings.uploadCustomTheme"), p, true).clicked() {
                    *action = SettingsAction::ImportCustomTheme;
                }
            });
        });
    });

    ui.add_space(12.0);

    // Sizing Sliders
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), p.input_height()),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if secondary_button(ui, &i18n.t("settings.resetSizing"), p).clicked() {
                        *action = SettingsAction::ResetSizing;
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new(i18n.t("settings.sizingSection"))
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                },
            );
            ui.add_space(10.0);

            let mut sizing_changed = false;
            ui.columns(2, |cols| {
                cols[0].spacing_mut().slider_width = (cols[0].available_width() - 8.0).max(120.0);
                cols[0].label(
                    RichText::new(format!(
                        "{}: {}px",
                        i18n.t("settings.fontSizeLabel"),
                        sizing.base_font_size_px.round()
                    ))
                    .small()
                    .color(p.text_secondary),
                );
                if cols[0]
                    .add(
                        Slider::new(&mut sizing.base_font_size_px, 12.0..=20.0)
                            .step_by(1.0)
                            .show_value(false),
                    )
                    .changed()
                {
                    sizing_changed = true;
                }

                cols[1].spacing_mut().slider_width = (cols[1].available_width() - 8.0).max(120.0);
                cols[1].label(
                    RichText::new(format!(
                        "{}: {}px",
                        i18n.t("settings.borderRadiusLabel"),
                        sizing.border_radius_px.round()
                    ))
                    .small()
                    .color(p.text_secondary),
                );
                if cols[1]
                    .add(
                        Slider::new(&mut sizing.border_radius_px, 4.0..=20.0)
                            .step_by(1.0)
                            .show_value(false),
                    )
                    .changed()
                {
                    sizing_changed = true;
                }
            });

            ui.add_space(8.0);
            ui.columns(2, |cols| {
                cols[0].spacing_mut().slider_width = (cols[0].available_width() - 8.0).max(120.0);
                cols[0].label(
                    RichText::new(format!(
                        "{}: {}px",
                        i18n.t("settings.sidebarWidthLabel"),
                        sizing.sidebar_width_px.round()
                    ))
                    .small()
                    .color(p.text_secondary),
                );
                if cols[0]
                    .add(
                        Slider::new(&mut sizing.sidebar_width_px, 200.0..=340.0)
                            .step_by(10.0)
                            .show_value(false),
                    )
                    .changed()
                {
                    sizing_changed = true;
                }

                cols[1].spacing_mut().slider_width = (cols[1].available_width() - 8.0).max(120.0);
                cols[1].label(
                    RichText::new(format!(
                        "{}: {}px",
                        i18n.t("settings.listWidthLabel"),
                        sizing.list_width_px.round()
                    ))
                    .small()
                    .color(p.text_secondary),
                );
                if cols[1]
                    .add(
                        Slider::new(&mut sizing.list_width_px, 260.0..=440.0)
                            .step_by(10.0)
                            .show_value(false),
                    )
                    .changed()
                {
                    sizing_changed = true;
                }
            });

            if sizing_changed {
                *action = SettingsAction::SizingChanged(*sizing);
            }
        });
    });
}

fn render_language_tab(
    ui: &mut egui::Ui,
    settings: &AppSettings,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut SettingsAction,
) {
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.languageSection"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(10.0);

            for (idx, loc) in SUPPORTED_LOCALES.iter().enumerate() {
                let active = settings.locale == loc.code;
                let card = Frame::new()
                    .fill(if active { p.accent_subtle } else { p.panel_bg })
                    .stroke(Stroke::new(
                        if active { 1.5_f32 } else { 1.0_f32 },
                        if active { p.accent_hover } else { p.border },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(14, 10));

                let card_resp = card.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(loc.native_name).strong().color(
                                    if active {
                                        p.accent_light
                                    } else {
                                        p.text_primary
                                    },
                                ))
                                .selectable(false),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} ({})",
                                        loc.name,
                                        loc.code.to_uppercase()
                                    ))
                                    .small()
                                    .color(p.text_secondary),
                                )
                                .selectable(false),
                            );
                        });
                        if active {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("✓").strong().color(p.accent_light),
                                    )
                                    .selectable(false),
                                );
                            });
                        }
                    });
                });

                let click_id = ui.make_persistent_id(("lang_card", idx));
                let resp = ui
                    .interact(card_resp.response.rect, click_id, Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked() {
                    *action = SettingsAction::ChangeLanguage(loc.code.to_string());
                }
                ui.add_space(6.0);
            }

            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.languageHelp"))
                        .small()
                        .color(p.text_muted),
                )
                .wrap(),
            );
        });
    });
}

fn render_system_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut SettingsAction,
) {
    // Tray & Startup
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.traySection"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);

            if ui
                .checkbox(
                    &mut settings.close_to_tray,
                    RichText::new(i18n.t("settings.closeToTrayLabel")).color(p.text_primary),
                )
                .changed()
            {
                *action = SettingsAction::PersistSettings;
            }
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.closeToTrayDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(10.0);

            if ui
                .checkbox(
                    &mut settings.launch_at_startup,
                    RichText::new(i18n.t("settings.launchAtStartupLabel")).color(p.text_primary),
                )
                .changed()
            {
                *action = SettingsAction::PersistSettings;
            }
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.launchAtStartupDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(10.0);

            if ui
                .checkbox(
                    &mut settings.start_minimized,
                    RichText::new(i18n.t("settings.startMinimizedLabel")).color(p.text_primary),
                )
                .changed()
            {
                *action = SettingsAction::PersistSettings;
            }
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.startMinimizedDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
        });
    });

    ui.add_space(12.0);

    // Keyboard Shortcuts
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n.t("settings.shortcutsTitle"))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);

            let shortcuts = [
                ("Ctrl + F / K", i18n.t("common.searchPlaceholder")),
                ("Ctrl + N", i18n.t("vault.newItem")),
                ("Ctrl + G", i18n.t("sidebar.passwordGenerator")),
                ("Ctrl + L", i18n.t("auth.lockButton")),
                ("Ctrl + R", i18n.t("sidebar.syncVault")),
                ("Ctrl + ,", i18n.t("sidebar.settings")),
            ];
            for (keys, desc) in shortcuts {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 24.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        Frame::new()
                            .fill(p.card_bg)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(keys)
                                        .monospace()
                                        .small()
                                        .color(p.accent_light),
                                );
                            });
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(desc).small().color(p.text_secondary),
                                )
                                .truncate(),
                            );
                        });
                    },
                );
                ui.add_space(2.0);
            }
        });
    });
}

/// Metadata entry describing a direct open-source Rust crate used by FerriVault.
struct LibraryCredit {
    name: &'static str,
    license: &'static str,
    url: &'static str,
}

/// Grouped direct Rust crate credits and their SPDX licenses.
struct LibraryGroup {
    category_key: &'static str,
    crates: &'static [LibraryCredit],
}

const LIBRARY_GROUPS: &[LibraryGroup] = &[
    LibraryGroup {
        category_key: "settings.aboutCatGui",
        crates: &[
            LibraryCredit {
                name: "eframe",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/emilk/egui/tree/master/crates/eframe",
            },
            LibraryCredit {
                name: "egui",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/emilk/egui",
            },
            LibraryCredit {
                name: "image",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/image-rs/image",
            },
            LibraryCredit {
                name: "rfd",
                license: "MIT",
                url: "https://github.com/PolyMeilex/rfd",
            },
            LibraryCredit {
                name: "tray-icon",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/tauri-apps/tray-icon",
            },
            LibraryCredit {
                name: "winit",
                license: "Apache-2.0",
                url: "https://github.com/rust-windowing/winit",
            },
            LibraryCredit {
                name: "arboard",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/1Password/arboard",
            },
            LibraryCredit {
                name: "open",
                license: "MIT",
                url: "https://github.com/Byron/open-rs",
            },
        ],
    },
    LibraryGroup {
        category_key: "settings.aboutCatCrypto",
        crates: &[
            LibraryCredit {
                name: "aes",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/block-ciphers",
            },
            LibraryCredit {
                name: "cbc",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/block-modes",
            },
            LibraryCredit {
                name: "pbkdf2",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/password-hashes",
            },
            LibraryCredit {
                name: "argon2",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/password-hashes",
            },
            LibraryCredit {
                name: "hkdf",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/KDFs",
            },
            LibraryCredit {
                name: "hmac",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/MACs",
            },
            LibraryCredit {
                name: "sha1",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/hashes",
            },
            LibraryCredit {
                name: "sha2",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/RustCrypto/hashes",
            },
            LibraryCredit {
                name: "subtle",
                license: "BSD-3-Clause",
                url: "https://github.com/dalek-cryptography/subtle",
            },
            LibraryCredit {
                name: "zeroize",
                license: "Apache-2.0 OR MIT",
                url: "https://github.com/RustCrypto/utils",
            },
            LibraryCredit {
                name: "rand",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/rust-random/rand",
            },
            LibraryCredit {
                name: "num-bigint",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/rust-num/num-bigint",
            },
        ],
    },
    LibraryGroup {
        category_key: "settings.aboutCatRuntime",
        crates: &[
            LibraryCredit {
                name: "tokio",
                license: "MIT",
                url: "https://github.com/tokio-rs/tokio",
            },
            LibraryCredit {
                name: "reqwest",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/seanmonstar/reqwest",
            },
            LibraryCredit {
                name: "serde",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/serde-rs/serde",
            },
            LibraryCredit {
                name: "serde_json",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/serde-rs/json",
            },
            LibraryCredit {
                name: "thiserror",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/dtolnay/thiserror",
            },
            LibraryCredit {
                name: "url",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/servo/rust-url",
            },
            LibraryCredit {
                name: "uuid",
                license: "Apache-2.0 OR MIT",
                url: "https://github.com/uuid-rs/uuid",
            },
            LibraryCredit {
                name: "chrono",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/chronotope/chrono",
            },
            LibraryCredit {
                name: "base64",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/marshallpierce/rust-base64",
            },
            LibraryCredit {
                name: "data-encoding",
                license: "MIT",
                url: "https://github.com/ia0/data-encoding",
            },
        ],
    },
    LibraryGroup {
        category_key: "settings.aboutCatKeepass",
        crates: &[
            LibraryCredit {
                name: "flate2",
                license: "MIT OR Apache-2.0",
                url: "https://github.com/rust-lang/flate2-rs",
            },
            LibraryCredit {
                name: "quick-xml",
                license: "MIT",
                url: "https://github.com/tafia/quick-xml",
            },
        ],
    },
];

fn render_about_tab(
    ui: &mut egui::Ui,
    modal: &SettingsModalState,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut SettingsAction,
) {
    let ver = modal
        .update_info
        .as_ref()
        .map(|u| format!("v{}", u.current_version))
        .unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION")));

    // 1. Application Overview & Updates
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), p.input_height()),
                Layout::right_to_left(Align::Center),
                |ui| {
                    let lbl = if modal.is_checking_updates {
                        i18n.t("settings.checkingUpdates")
                    } else {
                        i18n.t("settings.checkForUpdates")
                    };
                    if secondary_button(ui, &lbl, p).clicked() && !modal.is_checking_updates {
                        *action = SettingsAction::CheckForUpdates;
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new(i18n.t("settings.aboutSection"))
                                .size(15.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        Frame::new()
                            .fill(p.accent_subtle)
                            .stroke(Stroke::new(1.0_f32, p.accent_hover))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&ver)
                                        .monospace()
                                        .small()
                                        .strong()
                                        .color(p.accent_light),
                                );
                            });
                    });
                },
            );

            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.aboutDescription"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{}:", i18n.t("settings.aboutAuthor")))
                        .small()
                        .color(p.text_muted),
                );
                ui.label(
                    RichText::new(env!("CARGO_PKG_AUTHORS"))
                        .small()
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(RichText::new("•").small().color(p.text_muted));
                ui.label(
                    RichText::new(format!("{}:", i18n.t("settings.aboutVersion")))
                        .small()
                        .color(p.text_muted),
                );
                ui.label(
                    RichText::new(&ver)
                        .small()
                        .monospace()
                        .color(p.text_primary),
                );
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, &i18n.t("settings.aboutRepository"), p).clicked() {
                    *action =
                        SettingsAction::OpenUrl("https://github.com/ferrivault/ferrivault".into());
                }
                if secondary_button(ui, &i18n.t("settings.aboutViewLicense"), p).clicked() {
                    *action = SettingsAction::OpenUrl(
                        "https://github.com/ferrivault/ferrivault/blob/main/LICENSE".into(),
                    );
                }
            });

            if let Some(info) = &modal.update_info {
                if info.update_available {
                    ui.add_space(10.0);
                    Frame::new()
                        .fill(p.accent_subtle)
                        .stroke(Stroke::new(1.0_f32, p.accent_hover))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), p.input_height()),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    if primary_button(
                                        ui,
                                        &i18n.t("settings.downloadUpdate"),
                                        p,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        *action = SettingsAction::OpenUrl(info.release_url.clone());
                                    }
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(i18n.t_args(
                                                "settings.updateAvailableLabel",
                                                &[("version", &info.latest_version)],
                                            ))
                                            .small()
                                            .strong()
                                            .color(p.accent_light),
                                        );
                                    });
                                },
                            );
                        });
                }
            }
        });
    });

    ui.add_space(12.0);

    // 2. Application License
    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 24.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    Frame::new()
                        .fill(p.card_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(env!("CARGO_PKG_LICENSE"))
                                    .monospace()
                                    .small()
                                    .strong()
                                    .color(p.success),
                            );
                        });
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new(i18n.t("settings.aboutLicenseTitle"))
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                },
            );
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.aboutLicenseDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
        });
    });

    ui.add_space(12.0);

    // 3. Open-Source Libraries & Licenses
    let total_crates: usize = LIBRARY_GROUPS.iter().map(|g| g.crates.len()).sum();
    let count_str = total_crates.to_string();

    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 24.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    Frame::new()
                        .fill(p.card_bg)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(i18n.t_args(
                                    "settings.aboutLibrariesCount",
                                    &[("count", &count_str)],
                                ))
                                .small()
                                .color(p.text_secondary),
                            );
                        });
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new(i18n.t("settings.aboutLibrariesTitle"))
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                },
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.t("settings.aboutLibrariesDesc"))
                        .small()
                        .color(p.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(10.0);

            for (group_idx, group) in LIBRARY_GROUPS.iter().enumerate() {
                if group_idx > 0 {
                    ui.add_space(10.0);
                }
                ui.label(
                    RichText::new(i18n.t(group.category_key).to_uppercase())
                        .size(10.5)
                        .strong()
                        .color(p.text_muted),
                );
                ui.add_space(4.0);

                for (item_idx, lib) in group.crates.iter().enumerate() {
                    let row_id = ui.make_persistent_id(("about_lib_row", group_idx, item_idx));
                    let row_frame = Frame::new()
                        .fill(p.panel_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 6));

                    let inner = row_frame.show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 20.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                Frame::new()
                                    .fill(p.card_bg)
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(lib.license)
                                                    .monospace()
                                                    .small()
                                                    .color(p.accent_light),
                                            )
                                            .selectable(false),
                                        );
                                    });
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(lib.name)
                                                .monospace()
                                                .strong()
                                                .color(p.text_primary),
                                        )
                                        .selectable(false),
                                    );
                                });
                            },
                        );
                    });

                    let resp = ui
                        .interact(inner.response.rect, row_id, Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "{}: {}",
                            i18n.t("settings.aboutOpenRepo"),
                            lib.url
                        ));
                    if resp.hovered() {
                        ui.painter().rect_stroke(
                            inner.response.rect,
                            CornerRadius::same(6),
                            Stroke::new(1.0_f32, p.accent_hover),
                            StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() {
                        *action = SettingsAction::OpenUrl(lib.url.to_string());
                    }
                    ui.add_space(4.0);
                }
            }
        });
    });
}

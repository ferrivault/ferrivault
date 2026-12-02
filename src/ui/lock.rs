//! Vault Lock Screen view for unlocking an active Bitwarden or KeePass session.

use egui::{Align, CornerRadius, Frame, Key, Layout, Margin, RichText, Stroke, Ui, Vec2};

use crate::i18n::I18n;
use crate::state::VaultProvider;
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{
    error_banner, paint_lock_badge, primary_button_full, secondary_button, secondary_button_full,
    settings_icon_button, styled_input,
};

/// Ephemeral state for the Lock screen.
#[derive(Debug, Default)]
pub struct LockFormState {
    pub master_password: String,
    pub show_password: bool,
    pub error_text: Option<String>,
    pub is_loading: bool,
}

/// Actions emitted by [`show_lock_view`].
pub enum LockAction {
    None,
    Unlock,
    Logout,
    OpenSettings,
}

/// Renders the Lock screen when the user is signed in (or has a KeePass DB) and the vault is locked.
#[allow(clippy::too_many_arguments)]
pub fn show_lock_view(
    ui: &mut Ui,
    state: &mut LockFormState,
    provider: VaultProvider,
    email: Option<&str>,
    kdbx_path: Option<&str>,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> LockAction {
    let mut action = LockAction::None;

    egui::TopBottomPanel::top("lock_top_bar")
        .frame(
            Frame::new()
                .fill(p.app_bg)
                .inner_margin(Margin::symmetric(24, 14)),
        )
        .show_separator_line(false)
        .show_inside(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if settings_icon_button(ui, &i18n.t("sidebar.settings"), p).clicked() {
                    action = LockAction::OpenSettings;
                }
            });
        });

    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.app_bg))
        .show_inside(ui, |ui| {
            let avail_w = ui.available_width();
            let avail_h = ui.available_height();
            let card_outer_w = 430.0_f32.min(avail_w - 32.0).max(320.0);
            let card_inner_w = (card_outer_w - 64.0).max(260.0);
            let side_pad = ((avail_w - card_outer_w) * 0.5).max(16.0);
            let top_pad = ((avail_h - 410.0) * 0.36).max(20.0);

            ui.add_space(top_pad);

            ui.horizontal(|ui| {
                ui.add_space(side_pad);
                Frame::new()
                    .fill(p.panel_bg)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(p.radius.max(14)))
                    .inner_margin(Margin::same(32))
                    .shadow(egui::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(if p.is_dark { 110 } else { 30 }),
                    })
                    .show(ui, |ui| {
                        ui.set_width(card_inner_w);
                        ui.vertical(|ui| {
                            // Centered circular padlock icon badge
                            let badge_size = 56.0;
                            ui.horizontal(|ui| {
                                ui.add_space(((card_inner_w - badge_size) * 0.5).max(0.0));
                                paint_lock_badge(ui, badge_size, p);
                            });

                            ui.add_space(16.0);

                            // Centered title & subtitle
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(i18n.t("auth.lockedTitle"))
                                        .size(21.0)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(i18n.t("auth.lockedSubtitle"))
                                            .small()
                                            .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });

                            // Compact centered account/database pill (sized to text, not full-width)
                            let identity_badge = match provider {
                                VaultProvider::KeePass => kdbx_path.or(email).map(|path| {
                                    i18n.t_args("auth.keepassLockedDb", &[("path", path)])
                                }),
                                VaultProvider::Bitwarden => {
                                    email.map(|em| i18n.t_args("auth.loggedInAs", &[("email", em)]))
                                }
                            };

                            if let Some(badge) = identity_badge {
                                ui.add_space(12.0);
                                let font_id = egui::FontId::proportional(
                                    (p.sizing.base_font_size_px * 0.82).round(),
                                );
                                let galley = ui.painter().layout_no_wrap(
                                    badge.clone(),
                                    font_id,
                                    p.text_secondary,
                                );
                                let pill_w = (galley.size().x + 28.0).min(card_inner_w);
                                let pill_pad = ((card_inner_w - pill_w) * 0.5).max(0.0);

                                ui.horizontal(|ui| {
                                    ui.add_space(pill_pad);
                                    Frame::new()
                                        .fill(p.card_bg)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(14))
                                        .inner_margin(Margin::symmetric(12, 5))
                                        .show(ui, |ui| {
                                            ui.set_max_width(card_inner_w - 24.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(badge)
                                                        .small()
                                                        .color(p.text_secondary),
                                                )
                                                .truncate(),
                                            );
                                        });
                                });
                            }

                            ui.add_space(20.0);
                            ui.separator();
                            ui.add_space(16.0);

                            if let Some(err) = state.error_text.as_deref() {
                                error_banner(ui, err, p);
                                ui.add_space(12.0);
                            }

                            ui.label(
                                RichText::new(i18n.t("auth.masterPassword"))
                                    .small()
                                    .strong()
                                    .color(p.text_secondary),
                            );
                            ui.add_space(4.0);

                            let mut submit_enter = false;
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), p.input_height()),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    let toggle_label = if state.show_password {
                                        i18n.t("common.hide")
                                    } else {
                                        i18n.t("common.show")
                                    };
                                    if secondary_button(ui, &toggle_label, p).clicked() {
                                        state.show_password = !state.show_password;
                                    }
                                    let pw_resp = ui.add(
                                        styled_input(&mut state.master_password, p)
                                            .password(!state.show_password)
                                            .desired_width(f32::INFINITY)
                                            .hint_text(i18n.t("auth.masterPasswordPlaceholder")),
                                    );
                                    if pw_resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        submit_enter = true;
                                    }
                                },
                            );

                            ui.add_space(18.0);
                            let unlock_label = if state.is_loading {
                                i18n.t("auth.unlocking")
                            } else {
                                i18n.t("auth.unlockButton")
                            };
                            if (primary_button_full(ui, &unlock_label, p, !state.is_loading)
                                .clicked()
                                || submit_enter)
                                && !state.is_loading
                            {
                                action = LockAction::Unlock;
                            }

                            ui.add_space(8.0);
                            if secondary_button_full(
                                ui,
                                &i18n.t("auth.logoutButton"),
                                p,
                                !state.is_loading,
                            )
                            .clicked()
                            {
                                action = LockAction::Logout;
                            }
                        });
                    });
            });
        });

    action
}

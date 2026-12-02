//! Login & KeePass database opening/creation screen.

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Key, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, Ui, Vec2,
};

use crate::api::endpoints::ServerRegion;
use crate::i18n::{I18n, SUPPORTED_LOCALES};
use crate::state::VaultProvider;
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{
    error_banner, paint_eu_flag, paint_shield_badge, paint_us_flag, primary_button_full,
    secondary_button, secondary_button_full, settings_icon_button, styled_input,
};

/// Current step in the Bitwarden authentication flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoginStep {
    #[default]
    Credentials,
    TwoFactor,
    NewDevice,
}

/// Mode for the KeePass tab (open an existing `.kdbx` or create a new one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeePassMode {
    #[default]
    Open,
    Create,
}

/// Persistent form state for the Login view.
#[derive(Debug, Default)]
pub struct LoginFormState {
    pub provider: VaultProvider,
    pub keepass_mode: KeePassMode,
    pub kdbx_path: String,
    pub kdbx_keyfile_path: String,
    pub step: LoginStep,
    pub region: ServerRegion,
    pub custom_server_url: String,
    pub email: String,
    pub master_password: String,
    pub verification_code: String,
    pub show_password: bool,
    pub error_text: Option<String>,
    pub is_loading: bool,
}

/// Actions emitted by [`show_login_view`].
pub enum LoginAction {
    None,
    SubmitBitwarden,
    SubmitVerification,
    SubmitKeePass,
    BrowseKdbx { save_mode: bool },
    BrowseKeyfile,
    ChangeLanguage(String),
    OpenSettings,
}

/// Renders the full Login / KeePass screen.
pub fn show_login_view(
    ui: &mut Ui,
    state: &mut LoginFormState,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> LoginAction {
    let mut action = LoginAction::None;

    egui::TopBottomPanel::top("login_top_bar")
        .frame(
            Frame::new()
                .fill(p.app_bg)
                .inner_margin(Margin::symmetric(24, 16)),
        )
        .show_separator_line(false)
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                paint_shield_badge(ui, 34.0, p);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(i18n.t("app.name"))
                        .size(18.0)
                        .strong()
                        .color(p.text_primary),
                );
                Frame::new()
                    .fill(p.card_bg)
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .small()
                                .color(p.text_secondary),
                        );
                    });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if settings_icon_button(ui, &i18n.t("sidebar.settings"), p).clicked() {
                        action = LoginAction::OpenSettings;
                    }
                    ui.add_space(6.0);

                    let current_loc = SUPPORTED_LOCALES
                        .iter()
                        .find(|l| l.code == i18n.locale())
                        .map(|l| format!("{} ({})", l.native_name, l.code.to_uppercase()))
                        .unwrap_or_else(|| i18n.locale().to_uppercase());

                    egui::ComboBox::from_id_salt("login_locale_combo")
                        .selected_text(current_loc)
                        .show_ui(ui, |ui| {
                            for loc in SUPPORTED_LOCALES {
                                let label =
                                    format!("{} ({})", loc.native_name, loc.code.to_uppercase());
                                if ui
                                    .selectable_label(i18n.locale() == loc.code, label)
                                    .clicked()
                                {
                                    action = LoginAction::ChangeLanguage(loc.code.to_string());
                                }
                            }
                        });
                });
            });
        });

    egui::TopBottomPanel::bottom("login_footer")
        .frame(
            Frame::new()
                .fill(p.app_bg)
                .inner_margin(Margin::symmetric(24, 14)),
        )
        .show_separator_line(false)
        .show_inside(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(i18n.t("app.tagline"))
                        .small()
                        .color(p.text_muted),
                );
            });
        });

    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.app_bg))
        .show_inside(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                let avail_w = ui.available_width();
                let avail_h = ui.available_height();
                let card_outer_w = 480.0_f32.min(avail_w - 32.0).max(340.0);
                let card_inner_w = (card_outer_w - 52.0).max(280.0);
                let side_pad = ((avail_w - card_outer_w) * 0.5).max(16.0);
                let top_pad = ((avail_h - 520.0) * 0.35).max(16.0);

                ui.add_space(top_pad);

                ui.horizontal(|ui| {
                    ui.add_space(side_pad);
                    Frame::new()
                        .fill(p.panel_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(p.radius.max(12)))
                        .inner_margin(Margin::same(26))
                        .show(ui, |ui| {
                            ui.set_width(card_inner_w);
                            ui.vertical(|ui| match state.step {
                                LoginStep::Credentials => {
                                    render_credentials_card(ui, state, i18n, p, &mut action);
                                }
                                LoginStep::TwoFactor | LoginStep::NewDevice => {
                                    render_verification_card(ui, state, i18n, p, &mut action);
                                }
                            });
                        });
                });

                ui.add_space(24.0);
            });
        });

    action
}

fn render_credentials_card(
    ui: &mut Ui,
    state: &mut LoginFormState,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut LoginAction,
) {
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(i18n.t("auth.signInTitle"))
                .size(20.0)
                .strong()
                .color(p.text_primary),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(i18n.t("auth.signInSubtitle"))
                .small()
                .color(p.text_secondary),
        );
    });
    ui.add_space(16.0);

    if let Some(err) = state.error_text.as_deref() {
        error_banner(ui, err, p);
        ui.add_space(12.0);
    }

    // Provider segmented switcher: Bitwarden / Vaultwarden vs KeePass (.kdbx)
    Frame::new()
        .fill(p.app_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(6)))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                for (idx, (prov, key)) in [
                    (VaultProvider::Bitwarden, "auth.providerBitwarden"),
                    (VaultProvider::KeePass, "auth.providerKeePass"),
                ]
                .into_iter()
                .enumerate()
                {
                    let active = state.provider == prov;
                    let btn =
                        egui::Button::new(RichText::new(i18n.t(key)).strong().color(if active {
                            Color32::WHITE
                        } else {
                            p.text_secondary
                        }))
                        .min_size(Vec2::new(cols[idx].available_width(), 30.0))
                        .fill(if active {
                            p.accent_primary
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE);
                    if cols[idx]
                        .add(btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        state.provider = prov;
                        state.error_text = None;
                    }
                }
            });
        });

    ui.add_space(14.0);

    match state.provider {
        VaultProvider::Bitwarden => render_bitwarden_form(ui, state, i18n, p, action),
        VaultProvider::KeePass => render_keepass_form(ui, state, i18n, p, action),
    }
}

fn render_bitwarden_form(
    ui: &mut Ui,
    state: &mut LoginFormState,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut LoginAction,
) {
    ui.label(
        RichText::new(i18n.t("auth.serverRegion"))
            .small()
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(4.0);

    let regions = [
        (
            ServerRegion::OfficialUs,
            i18n.t("auth.serverUsShort"),
            "bitwarden.com",
        ),
        (
            ServerRegion::OfficialEu,
            i18n.t("auth.serverEuShort"),
            "bitwarden.eu",
        ),
        (
            ServerRegion::SelfHosted,
            i18n.t("auth.serverSelfHostedShort"),
            "Vaultwarden",
        ),
    ];

    ui.columns(3, |cols| {
        for (idx, (region, title, subtitle)) in regions.into_iter().enumerate() {
            let col = &mut cols[idx];
            let active = state.region == region;
            let frame = Frame::new()
                .fill(if active { p.accent_subtle } else { p.app_bg })
                .stroke(Stroke::new(
                    if active { 1.5_f32 } else { 1.0_f32 },
                    if active { p.accent_hover } else { p.border },
                ))
                .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(6)))
                .inner_margin(Margin::same(10));

            let card_resp = frame.show(col, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(64.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        match region {
                            ServerRegion::OfficialUs => paint_us_flag(ui, Vec2::new(24.0, 16.0)),
                            ServerRegion::OfficialEu => paint_eu_flag(ui, Vec2::new(24.0, 16.0)),
                            ServerRegion::SelfHosted => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("SRV").small().strong().color(p.accent_light),
                                    )
                                    .selectable(false),
                                );
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                            ui.painter().circle_stroke(
                                dot_rect.center(),
                                5.5,
                                Stroke::new(
                                    1.2_f32,
                                    if active { p.accent_light } else { p.border },
                                ),
                            );
                            if active {
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 3.0, p.accent_light);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&title).small().strong().color(p.text_primary),
                        )
                        .truncate()
                        .selectable(false),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(subtitle).small().color(p.text_muted))
                            .truncate()
                            .selectable(false),
                    );
                });
            });

            let click_id = col.make_persistent_id(("bw_region_card", idx));
            let click_resp = col
                .interact(card_resp.response.rect, click_id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if click_resp.clicked() {
                state.region = region;
            }
        }
    });

    ui.add_space(12.0);

    if state.region == ServerRegion::SelfHosted {
        ui.label(
            RichText::new(i18n.t("auth.customServerUrl"))
                .small()
                .strong()
                .color(p.text_secondary),
        );
        ui.add_space(3.0);
        ui.add(
            styled_input(&mut state.custom_server_url, p)
                .desired_width(f32::INFINITY)
                .hint_text(i18n.t("auth.customServerPlaceholder")),
        );
        ui.add_space(10.0);
    }

    ui.label(
        RichText::new(i18n.t("auth.email"))
            .small()
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(3.0);
    let email_resp = ui.add(
        styled_input(&mut state.email, p)
            .desired_width(f32::INFINITY)
            .hint_text(i18n.t("auth.emailPlaceholder")),
    );
    ui.add_space(10.0);

    ui.label(
        RichText::new(i18n.t("auth.masterPassword"))
            .small()
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(3.0);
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
            if (pw_resp.lost_focus() || email_resp.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Enter))
            {
                submit_enter = true;
            }
        },
    );

    ui.add_space(16.0);
    let btn_label = if state.is_loading {
        i18n.t("auth.loggingIn")
    } else {
        i18n.t("auth.loginButton")
    };
    if (primary_button_full(ui, &btn_label, p, !state.is_loading).clicked() || submit_enter)
        && !state.is_loading
    {
        *action = LoginAction::SubmitBitwarden;
    }
}

fn render_keepass_form(
    ui: &mut Ui,
    state: &mut LoginFormState,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut LoginAction,
) {
    ui.columns(2, |cols| {
        for (idx, (mode, label_key)) in [
            (KeePassMode::Open, "auth.keepassOpenMode"),
            (KeePassMode::Create, "auth.keepassCreateMode"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = state.keepass_mode == mode;
            let btn = egui::Button::new(RichText::new(i18n.t(label_key)).small().strong().color(
                if active {
                    p.text_primary
                } else {
                    p.text_secondary
                },
            ))
            .min_size(Vec2::new(cols[idx].available_width(), 28.0))
            .fill(if active { p.accent_subtle } else { p.app_bg })
            .stroke(Stroke::new(
                1.0_f32,
                if active { p.accent_hover } else { p.border },
            ));
            if cols[idx]
                .add(btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                state.keepass_mode = mode;
            }
        }
    });

    ui.add_space(12.0);
    ui.label(
        RichText::new(i18n.t("auth.keepassDbPath"))
            .small()
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(3.0);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), p.input_height()),
        Layout::right_to_left(Align::Center),
        |ui| {
            if secondary_button(ui, &i18n.t("auth.keepassBrowse"), p).clicked() {
                *action = LoginAction::BrowseKdbx {
                    save_mode: state.keepass_mode == KeePassMode::Create,
                };
            }
            ui.add(
                styled_input(&mut state.kdbx_path, p)
                    .desired_width(f32::INFINITY)
                    .hint_text(i18n.t("auth.keepassDbPathPlaceholder")),
            );
        },
    );

    ui.add_space(10.0);
    ui.label(
        RichText::new(i18n.t("auth.keepassKeyfilePath"))
            .small()
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(3.0);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), p.input_height()),
        Layout::right_to_left(Align::Center),
        |ui| {
            if secondary_button(ui, &i18n.t("auth.keepassBrowse"), p).clicked() {
                *action = LoginAction::BrowseKeyfile;
            }
            ui.add(
                styled_input(&mut state.kdbx_keyfile_path, p)
                    .desired_width(f32::INFINITY)
                    .hint_text(i18n.t("auth.keepassKeyfilePlaceholder")),
            );
        },
    );

    ui.add_space(10.0);
    ui.label(
        RichText::new(i18n.t("auth.masterPassword"))
            .small()
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(3.0);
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
            if pw_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit_enter = true;
            }
        },
    );

    ui.add_space(16.0);
    let btn_label = if state.is_loading {
        i18n.t("auth.unlocking")
    } else if state.keepass_mode == KeePassMode::Create {
        i18n.t("auth.keepassCreateButton")
    } else {
        i18n.t("auth.keepassOpenButton")
    };
    if (primary_button_full(ui, &btn_label, p, !state.is_loading).clicked() || submit_enter)
        && !state.is_loading
    {
        *action = LoginAction::SubmitKeePass;
    }
}

fn render_verification_card(
    ui: &mut Ui,
    state: &mut LoginFormState,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut LoginAction,
) {
    let is_new_device = state.step == LoginStep::NewDevice;

    ui.vertical_centered(|ui| {
        Frame::new()
            .fill(p.accent_subtle)
            .corner_radius(CornerRadius::same(24))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(if is_new_device { "OTP" } else { "2FA" })
                        .strong()
                        .color(p.accent_light),
                );
            });
        ui.add_space(10.0);
        ui.label(
            RichText::new(if is_new_device {
                i18n.t("auth.newDeviceStepTitle")
            } else {
                i18n.t("auth.twoFactorStepTitle")
            })
            .size(19.0)
            .strong()
            .color(p.text_primary),
        );
        ui.add_space(4.0);
        let subtitle = if is_new_device {
            i18n.t_args(
                "auth.newDeviceStepSubtitle",
                &[("email", state.email.trim())],
            )
        } else {
            i18n.t("auth.twoFactorStepSubtitle")
        };
        ui.label(RichText::new(subtitle).small().color(p.text_secondary));
    });

    ui.add_space(14.0);

    if let Some(err) = state.error_text.as_deref() {
        error_banner(ui, err, p);
        ui.add_space(12.0);
    }

    ui.label(
        RichText::new(if is_new_device {
            i18n.t("auth.newDeviceCodeLabel")
        } else {
            i18n.t("auth.twoFactorCode")
        })
        .small()
        .strong()
        .color(p.text_secondary),
    );
    ui.add_space(4.0);

    let code_resp = ui.add(
        styled_input(&mut state.verification_code, p)
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .hint_text(if is_new_device {
                i18n.t("auth.newDeviceCodePlaceholder")
            } else {
                i18n.t("auth.twoFactorPlaceholder")
            }),
    );

    if !is_new_device {
        ui.add_space(4.0);
        ui.label(
            RichText::new(i18n.t("auth.twoFactorHint"))
                .small()
                .color(p.text_muted),
        );
    }

    let submit_enter = code_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

    ui.add_space(16.0);
    let btn_label = if state.is_loading {
        i18n.t("auth.loggingIn")
    } else {
        i18n.t("auth.verifyAndSignInButton")
    };
    if (primary_button_full(ui, &btn_label, p, !state.is_loading).clicked() || submit_enter)
        && !state.is_loading
    {
        *action = LoginAction::SubmitVerification;
    }

    ui.add_space(8.0);
    if secondary_button_full(ui, &i18n.t("auth.backToLoginButton"), p, !state.is_loading).clicked()
    {
        state.step = LoginStep::Credentials;
        state.verification_code.clear();
        state.error_text = None;
    }
}

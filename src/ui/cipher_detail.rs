//! Right-hand cipher details view with secret reveal toggles, copy-to-clipboard buttons,
//! live RFC 6238 TOTP code display with countdown progress bar, external URI launcher,
//! custom fields, collapsible password history, and Trash actions.

use std::collections::{HashMap, HashSet};

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke,
    TextureHandle, Ui, Vec2,
};

use crate::crypto::totp::generate_current_totp;
use crate::i18n::I18n;
use crate::models::{cipher::CipherView, folder::FolderView};
use crate::state::{CollectionView, OrganizationView};
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{
    danger_button, favicon_url, format_card_number, format_iso_date, paint_cipher_icon,
    primary_button, secondary_button, section_heading, subtle_card_frame,
};

/// Ephemeral UI state for the currently inspected cipher (revealed fields, history accordion).
#[derive(Debug, Default)]
pub struct CipherDetailState {
    pub last_cipher_id: Option<String>,
    pub revealed_keys: HashSet<String>,
    pub history_open: bool,
    pub confirming_soft_delete: bool,
    pub confirming_perm_delete: bool,
}

impl CipherDetailState {
    /// Resets per-cipher reveal toggles whenever the user switches to a different item.
    pub fn sync_selected(&mut self, selected_id: Option<&str>) {
        if self.last_cipher_id.as_deref() != selected_id {
            self.last_cipher_id = selected_id.map(ToString::to_string);
            self.revealed_keys.clear();
            self.history_open = false;
            self.confirming_soft_delete = false;
            self.confirming_perm_delete = false;
        }
    }
}

/// Actions emitted by [`show_cipher_detail`].
pub enum CipherDetailAction {
    None,
    StartEdit(Box<CipherView>),
    RequestSoftDelete,
    Restore(String),
    RequestPermanentDelete,
    CopyField { label: String, value: String },
    OpenExternalUrl(String),
}

#[allow(clippy::too_many_arguments)]
fn render_field_row(
    ui: &mut Ui,
    state: &mut CipherDetailState,
    field_key: &str,
    label: &str,
    value: Option<&str>,
    secret: bool,
    monospace: bool,
    external_uri: bool,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut CipherDetailAction,
) {
    let Some(val) = value.filter(|v| !v.is_empty()) else {
        return;
    };

    let revealed = !secret || state.revealed_keys.contains(field_key);

    subtle_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            // Place right-side action buttons first so remaining width is strictly reserved for wrapped text.
            if secondary_button(ui, &i18n.t("common.copy"), p).clicked() {
                *action = CipherDetailAction::CopyField {
                    label: label.to_string(),
                    value: val.to_string(),
                };
            }
            if external_uri && secondary_button(ui, &i18n.t("common.launch"), p).clicked() {
                *action = CipherDetailAction::OpenExternalUrl(val.to_string());
            }
            if secret {
                let toggle_lbl = if revealed {
                    i18n.t("common.hide")
                } else {
                    i18n.t("common.show")
                };
                if secondary_button(ui, &toggle_lbl, p).clicked() {
                    if revealed {
                        state.revealed_keys.remove(field_key);
                    } else {
                        state.revealed_keys.insert(field_key.to_string());
                    }
                }
            }

            ui.add_space(12.0);
            let text_w = ui.available_width().max(80.0);
            ui.allocate_ui_with_layout(
                Vec2::new(text_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_max_width(text_w);
                    ui.label(RichText::new(label).small().color(p.text_secondary));
                    let display = if secret && !revealed {
                        "••••••••••••".to_string()
                    } else {
                        val.to_string()
                    };
                    let mut rt = RichText::new(display).color(p.text_primary);
                    if monospace || secret {
                        rt = rt.monospace();
                    }
                    ui.add(egui::Label::new(rt).wrap());
                },
            );
        });
    });
    ui.add_space(6.0);
}

fn render_totp_card(
    ui: &mut Ui,
    secret_or_uri: &str,
    i18n: &I18n,
    p: &ResolvedPalette,
    action: &mut CipherDetailAction,
) {
    // Request repaint every second while a live TOTP badge is visible.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));

    match generate_current_totp(secret_or_uri) {
        Ok(totp) => {
            let formatted = if totp.code.len() == 6 {
                format!("{} {}", &totp.code[0..3], &totp.code[3..6])
            } else {
                totp.code.clone()
            };
            let expiring_soon = totp.remaining_seconds <= 5;
            let code_color = if expiring_soon {
                p.warning
            } else {
                p.accent_light
            };
            let progress = if totp.period > 0 {
                (totp.remaining_seconds as f32 / totp.period as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };

            subtle_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(i18n.t("vault.login.totpCode").to_uppercase())
                                .small()
                                .strong()
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(formatted)
                                .monospace()
                                .size(24.0)
                                .strong()
                                .color(code_color),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if secondary_button(ui, &i18n.t("common.copy"), p).clicked() {
                            *action = CipherDetailAction::CopyField {
                                label: i18n.t("vault.login.totpCode"),
                                value: totp.code.clone(),
                            };
                        }
                        ui.add_space(8.0);
                        let secs = totp.remaining_seconds.to_string();
                        ui.label(
                            RichText::new(
                                i18n.t_args("vault.login.totpExpiresIn", &[("seconds", &secs)]),
                            )
                            .small()
                            .color(if expiring_soon {
                                p.warning
                            } else {
                                p.text_secondary
                            }),
                        );
                    });
                });

                ui.add_space(6.0);
                let (bar_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 4.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::same(2), p.card_bg);
                let mut fill_rect = bar_rect;
                fill_rect.max.x = bar_rect.left() + bar_rect.width() * progress;
                ui.painter()
                    .rect_filled(fill_rect, CornerRadius::same(2), code_color);
            });
            ui.add_space(6.0);
        }
        Err(_) => {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(120, 53, 15, 65))
                .stroke(Stroke::new(1.0_f32, p.warning))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(i18n.t("errors.cryptoError"))
                            .small()
                            .color(p.warning),
                    );
                });
            ui.add_space(6.0);
        }
    }
}

/// Renders the right-hand cipher detail panel.
#[allow(clippy::too_many_arguments)]
pub fn show_cipher_detail(
    ui: &mut Ui,
    state: &mut CipherDetailState,
    cipher: Option<&CipherView>,
    folders: &[FolderView],
    organizations: &[OrganizationView],
    collections: &[CollectionView],
    show_favicons: bool,
    server_url: &str,
    favicons: &HashMap<String, TextureHandle>,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> CipherDetailAction {
    let mut action = CipherDetailAction::None;

    let Some(cipher) = cipher else {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            Frame::new()
                .fill(p.panel_bg)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(i18n.t("app.name"))
                            .strong()
                            .color(p.text_muted),
                    );
                });
            ui.add_space(12.0);
            ui.label(
                RichText::new(i18n.t("vault.selectItemTitle"))
                    .strong()
                    .color(p.text_secondary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n.t("vault.selectItemSubtitle"))
                    .small()
                    .color(p.text_muted),
            );
        });
        return action;
    };

    state.sync_selected(Some(&cipher.id));

    let folder_name = cipher
        .folder_id
        .as_deref()
        .and_then(|fid| folders.iter().find(|f| f.id == fid))
        .map(|f| f.name.clone())
        .unwrap_or_else(|| i18n.t("sidebar.noFolder"));

    let org_name = cipher.organization_id.as_deref().and_then(|oid| {
        if oid.is_empty() {
            return None;
        }
        Some(
            organizations
                .iter()
                .find(|o| o.id == oid)
                .map(|o| o.name.as_str())
                .unwrap_or(oid),
        )
    });

    let item_collections: Vec<&CollectionView> = collections
        .iter()
        .filter(|col| cipher.collection_ids.contains(&col.id))
        .collect();

    let is_trashed = cipher
        .deleted_date
        .as_deref()
        .is_some_and(|d| !d.is_empty());

    let fav_tex = if show_favicons && cipher.r#type == 1 {
        cipher
            .login
            .as_ref()
            .and_then(|l| l.uris.first())
            .and_then(|u| favicon_url(&u.uri, server_url))
            .and_then(|url| favicons.get(&url))
    } else {
        None
    };

    ScrollArea::vertical()
        .id_salt("cipher_detail_scroll")
        .show(ui, |ui| {
            Frame::new().inner_margin(Margin::same(22)).show(ui, |ui| {
                if is_trashed {
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(120, 53, 15, 70))
                        .stroke(Stroke::new(1.0_f32, p.warning))
                        .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(6)))
                        .inner_margin(Margin::symmetric(14, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(i18n.t("vault.inTrashBanner"))
                                    .small()
                                    .color(p.warning),
                            );
                        });
                    ui.add_space(14.0);
                }

                // Header: Icon, Title, Metadata, Action Buttons
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if !is_trashed {
                        if danger_button(ui, &i18n.t("common.delete"), p, true).clicked() {
                            action = CipherDetailAction::RequestSoftDelete;
                        }
                        if secondary_button(ui, &i18n.t("common.edit"), p).clicked() {
                            action = CipherDetailAction::StartEdit(Box::new(cipher.clone()));
                        }
                    } else {
                        if danger_button(ui, &i18n.t("vault.permanentDelete"), p, true).clicked() {
                            action = CipherDetailAction::RequestPermanentDelete;
                        }
                        if primary_button(ui, &i18n.t("vault.restoreItem"), p, true).clicked() {
                            action = CipherDetailAction::Restore(cipher.id.clone());
                        }
                    }

                    ui.add_space(12.0);
                    let left_w = ui.available_width().max(120.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            paint_cipher_icon(ui, cipher.r#type, fav_tex, 44.0, p);
                            ui.add_space(8.0);
                            let meta_w = ui.available_width().max(80.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(meta_w, 0.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_max_width(meta_w);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&cipher.name)
                                                    .size(20.0)
                                                    .strong()
                                                    .color(p.text_primary),
                                            )
                                            .wrap(),
                                        );
                                        if cipher.favorite {
                                            ui.label(
                                                RichText::new("★").size(16.0).color(p.warning),
                                            );
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        if let Some(oname) = org_name {
                                            ui.label(RichText::new(oname).small().color(p.warning));
                                        } else {
                                            ui.label(
                                                RichText::new(i18n.t("sidebar.myVault"))
                                                    .small()
                                                    .color(p.success),
                                            );
                                        }
                                        ui.label(RichText::new("•").small().color(p.text_muted));
                                        ui.label(
                                            RichText::new(&folder_name)
                                                .small()
                                                .color(p.text_secondary),
                                        );
                                        for col in &item_collections {
                                            Frame::new()
                                                .fill(Color32::from_rgba_unmultiplied(
                                                    217, 119, 6, 35,
                                                ))
                                                .stroke(Stroke::new(0.8_f32, p.warning))
                                                .corner_radius(CornerRadius::same(4))
                                                .inner_margin(Margin::symmetric(6, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(&col.name)
                                                            .small()
                                                            .color(p.warning),
                                                    );
                                                });
                                        }
                                    });
                                },
                            );
                        },
                    );
                });

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(14.0);

                // 1: LOGIN
                if cipher.r#type == 1 {
                    if let Some(login) = &cipher.login {
                        section_heading(ui, &i18n.t("vault.login.sectionTitle"), p);
                        ui.add_space(6.0);

                        render_field_row(
                            ui,
                            state,
                            "login_username",
                            &i18n.t("vault.login.username"),
                            login.username.as_deref(),
                            false,
                            false,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );

                        render_field_row(
                            ui,
                            state,
                            "login_password",
                            &i18n.t("vault.login.password"),
                            login.password.as_deref(),
                            true,
                            true,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );

                        if let Some(totp_secret) =
                            login.totp.as_deref().filter(|s| !s.trim().is_empty())
                        {
                            render_totp_card(ui, totp_secret, i18n, p, &mut action);
                        }

                        if !login.uris.is_empty() {
                            ui.add_space(8.0);
                            section_heading(ui, &i18n.t("vault.login.uris"), p);
                            ui.add_space(6.0);
                            for (idx, u) in login.uris.iter().enumerate() {
                                let lbl = format!("{} #{}", i18n.t("vault.login.uris"), idx + 1);
                                render_field_row(
                                    ui,
                                    state,
                                    &format!("uri_{idx}"),
                                    &lbl,
                                    Some(u.uri.as_str()),
                                    false,
                                    false,
                                    true,
                                    i18n,
                                    p,
                                    &mut action,
                                );
                            }
                        }
                    }
                }

                // 3: CARD
                if cipher.r#type == 3 {
                    if let Some(card) = &cipher.card {
                        section_heading(ui, &i18n.t("vault.card.sectionTitle"), p);
                        ui.add_space(6.0);

                        render_field_row(
                            ui,
                            state,
                            "card_holder",
                            &i18n.t("vault.card.cardholderName"),
                            card.cardholder_name.as_deref(),
                            false,
                            false,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );

                        render_field_row(
                            ui,
                            state,
                            "card_brand",
                            &i18n.t("vault.card.brand"),
                            card.brand.as_deref(),
                            false,
                            false,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );

                        if let Some(raw_num) =
                            card.number.as_deref().filter(|s| !s.trim().is_empty())
                        {
                            let revealed = state.revealed_keys.contains("card_number");
                            let formatted = format_card_number(raw_num, !revealed);
                            subtle_card_frame(p).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                    if secondary_button(ui, &i18n.t("common.copy"), p).clicked() {
                                        let clean: String = raw_num
                                            .chars()
                                            .filter(|c| !c.is_whitespace())
                                            .collect();
                                        action = CipherDetailAction::CopyField {
                                            label: i18n.t("vault.card.number"),
                                            value: clean,
                                        };
                                    }
                                    let toggle_lbl = if revealed {
                                        i18n.t("common.hide")
                                    } else {
                                        i18n.t("common.show")
                                    };
                                    if secondary_button(ui, &toggle_lbl, p).clicked() {
                                        if revealed {
                                            state.revealed_keys.remove("card_number");
                                        } else {
                                            state.revealed_keys.insert("card_number".to_string());
                                        }
                                    }
                                    ui.add_space(12.0);
                                    let text_w = ui.available_width().max(80.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, 0.0),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.set_max_width(text_w);
                                            ui.label(
                                                RichText::new(i18n.t("vault.card.number"))
                                                    .small()
                                                    .color(p.text_secondary),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(formatted)
                                                        .monospace()
                                                        .color(p.text_primary),
                                                )
                                                .wrap(),
                                            );
                                        },
                                    );
                                });
                            });
                            ui.add_space(6.0);
                        }

                        if card.exp_month.as_deref().is_some_and(|s| !s.is_empty())
                            || card.exp_year.as_deref().is_some_and(|s| !s.is_empty())
                        {
                            let exp = format!(
                                "{} / {}",
                                card.exp_month.as_deref().unwrap_or("--"),
                                card.exp_year.as_deref().unwrap_or("----")
                            );
                            render_field_row(
                                ui,
                                state,
                                "card_exp",
                                &i18n.t("vault.card.expiration"),
                                Some(&exp),
                                false,
                                true,
                                false,
                                i18n,
                                p,
                                &mut action,
                            );
                        }

                        render_field_row(
                            ui,
                            state,
                            "card_code",
                            &i18n.t("vault.card.securityCode"),
                            card.code.as_deref(),
                            true,
                            true,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );
                    }
                }

                // 4: IDENTITY
                if cipher.r#type == 4 {
                    if let Some(id) = &cipher.identity {
                        section_heading(ui, &i18n.t("vault.identity.sectionTitle"), p);
                        ui.add_space(6.0);

                        let full_name: Vec<&str> = [
                            id.title.as_deref(),
                            id.first_name.as_deref(),
                            id.middle_name.as_deref(),
                            id.last_name.as_deref(),
                        ]
                        .into_iter()
                        .flatten()
                        .filter(|s| !s.trim().is_empty())
                        .collect();
                        let full_name_str = full_name.join(" ");
                        render_field_row(
                            ui,
                            state,
                            "id_fullname",
                            &i18n.t("vault.identity.firstName"),
                            Some(&full_name_str),
                            false,
                            false,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );

                        for (key, lbl_key, val, secret) in [
                            (
                                "id_user",
                                "vault.identity.username",
                                id.username.as_deref(),
                                false,
                            ),
                            (
                                "id_company",
                                "vault.identity.company",
                                id.company.as_deref(),
                                false,
                            ),
                            (
                                "id_email",
                                "vault.identity.email",
                                id.email.as_deref(),
                                false,
                            ),
                            (
                                "id_phone",
                                "vault.identity.phone",
                                id.phone.as_deref(),
                                false,
                            ),
                            ("id_ssn", "vault.identity.ssn", id.ssn.as_deref(), true),
                            (
                                "id_passport",
                                "vault.identity.passportNumber",
                                id.passport_number.as_deref(),
                                true,
                            ),
                            (
                                "id_license",
                                "vault.identity.licenseNumber",
                                id.license_number.as_deref(),
                                false,
                            ),
                        ] {
                            render_field_row(
                                ui,
                                state,
                                key,
                                &i18n.t(lbl_key),
                                val,
                                secret,
                                false,
                                false,
                                i18n,
                                p,
                                &mut action,
                            );
                        }

                        let addr_parts: Vec<&str> = [
                            id.address1.as_deref(),
                            id.address2.as_deref(),
                            id.city.as_deref(),
                            id.state.as_deref(),
                            id.postal_code.as_deref(),
                            id.country.as_deref(),
                        ]
                        .into_iter()
                        .flatten()
                        .filter(|s| !s.trim().is_empty())
                        .collect();
                        let addr_str = addr_parts.join(", ");
                        render_field_row(
                            ui,
                            state,
                            "id_address",
                            &i18n.t("vault.identity.address1"),
                            Some(&addr_str),
                            false,
                            false,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );
                    }
                }

                // Notes
                if let Some(notes) = cipher.notes.as_deref().filter(|s| !s.is_empty()) {
                    ui.add_space(10.0);
                    section_heading(ui, &i18n.t("vault.notes"), p);
                    ui.add_space(6.0);
                    subtle_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(RichText::new(notes).color(p.text_primary)).wrap());
                    });
                }

                // Custom Fields
                if !cipher.fields.is_empty() {
                    ui.add_space(12.0);
                    section_heading(ui, &i18n.t("vault.customFields"), p);
                    ui.add_space(6.0);
                    for (idx, field) in cipher.fields.iter().enumerate() {
                        render_field_row(
                            ui,
                            state,
                            &format!("custom_{idx}"),
                            &field.name,
                            Some(field.value.as_str()),
                            field.r#type == 1,
                            false,
                            false,
                            i18n,
                            p,
                            &mut action,
                        );
                    }
                }

                // Password History
                if !cipher.password_history.is_empty() {
                    ui.add_space(12.0);
                    let count_str = cipher.password_history.len().to_string();
                    let arrow = if state.history_open { "v" } else { ">" };
                    let title = format!(
                        "{arrow} {}",
                        i18n.t_args("vault.passwordHistory.title", &[("count", &count_str)])
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(title)
                                    .small()
                                    .strong()
                                    .color(p.text_secondary),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        state.history_open = !state.history_open;
                    }
                    if state.history_open {
                        ui.add_space(6.0);
                        for (idx, entry) in cipher.password_history.iter().enumerate() {
                            let lbl = if entry.last_used_date.is_empty() {
                                format!("#{}", idx + 1)
                            } else {
                                format_iso_date(&entry.last_used_date)
                            };
                            render_field_row(
                                ui,
                                state,
                                &format!("hist_{idx}"),
                                &lbl,
                                Some(entry.password.as_str()),
                                true,
                                true,
                                false,
                                i18n,
                                p,
                                &mut action,
                            );
                        }
                    }
                }

                // Revision timestamp
                if let Some(rev) = cipher.revision_date.as_deref().filter(|s| !s.is_empty()) {
                    ui.add_space(16.0);
                    ui.separator();
                    ui.add_space(8.0);
                    let formatted_date = format_iso_date(rev);
                    ui.label(
                        RichText::new(
                            i18n.t_args("vault.timestamps.updated", &[("date", &formatted_date)]),
                        )
                        .small()
                        .color(p.text_muted),
                    );
                }
            });
        });

    action
}

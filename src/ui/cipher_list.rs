//! Middle vault column: real-time search bar, New Item button, and scrollable cipher list.

use std::collections::HashMap;

use egui::{
    Align, Color32, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextureHandle, Ui, Vec2,
};

use crate::i18n::I18n;
use crate::models::cipher::CipherView;
use crate::state::OrganizationView;
use crate::ui::sidebar::{is_cipher_in_scope, VaultFilter, VaultScope};
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{
    extract_hostname, favicon_url, paint_cipher_icon, primary_button, secondary_button,
    styled_input,
};

/// Actions emitted by [`show_cipher_list`].
pub enum CipherListAction {
    None,
    SelectCipher(String),
    StartCreateCipher,
}

fn secondary_text(cipher: &CipherView) -> String {
    match cipher.r#type {
        1 => {
            if let Some(login) = &cipher.login {
                if let Some(user) = login.username.as_deref().filter(|s| !s.is_empty()) {
                    return user.to_string();
                }
                if let Some(first_uri) = login.uris.first().map(|u| u.uri.as_str()) {
                    if let Some(host) = extract_hostname(first_uri) {
                        return host;
                    }
                }
            }
            String::new()
        }
        3 => {
            if let Some(card) = &cipher.card {
                let brand = card.brand.as_deref().unwrap_or("");
                let digits: String = card
                    .number
                    .as_deref()
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let count = digits.chars().count();
                if count >= 4 {
                    let last4: String = digits.chars().skip(count - 4).collect();
                    return format!("{brand} •••• {last4}").trim().to_string();
                }
                return brand.to_string();
            }
            String::new()
        }
        4 => {
            if let Some(id) = &cipher.identity {
                let parts: Vec<&str> = [id.first_name.as_deref(), id.last_name.as_deref()]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                if !parts.is_empty() {
                    return parts.join(" ");
                }
                return id.email.clone().unwrap_or_default();
            }
            String::new()
        }
        _ => cipher
            .notes
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(48)
            .collect(),
    }
}

/// Renders the searchable list of ciphers matching the active scope, filter, and search query.
#[allow(clippy::too_many_arguments)]
pub fn show_cipher_list(
    ui: &mut Ui,
    ciphers: &[CipherView],
    organizations: &[OrganizationView],
    vault_scope: &VaultScope,
    filter: &VaultFilter,
    search_query: &mut String,
    focus_search: &mut bool,
    selected_cipher_id: Option<&str>,
    show_favicons: bool,
    server_url: &str,
    favicons: &HashMap<String, TextureHandle>,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> CipherListAction {
    let mut action = CipherListAction::None;

    // Top search bar + New Item button
    Frame::new()
        .fill(p.app_bg)
        .inner_margin(Margin::symmetric(10, 10))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), p.input_height()),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if primary_button(ui, "+", p, true)
                        .on_hover_text(i18n.t("vault.newItem"))
                        .clicked()
                    {
                        action = CipherListAction::StartCreateCipher;
                    }

                    if !search_query.is_empty() && secondary_button(ui, "x", p).clicked() {
                        search_query.clear();
                    }

                    let search_id = Id::new("vault_search_input");
                    let resp = ui.add(
                        styled_input(search_query, p)
                            .id(search_id)
                            .desired_width(f32::INFINITY)
                            .hint_text(i18n.t("common.searchPlaceholder")),
                    );
                    if *focus_search {
                        resp.request_focus();
                        *focus_search = false;
                    }
                },
            );
        });

    ui.separator();

    let query = search_query.trim().to_lowercase();
    let filtered: Vec<&CipherView> = ciphers
        .iter()
        .filter(|cipher| {
            if !is_cipher_in_scope(cipher, vault_scope) {
                return false;
            }
            let is_trashed = cipher
                .deleted_date
                .as_deref()
                .is_some_and(|d| !d.is_empty());

            match filter {
                VaultFilter::Trash => {
                    if !is_trashed {
                        return false;
                    }
                }
                other => {
                    if is_trashed {
                        return false;
                    }
                    match other {
                        VaultFilter::All => {}
                        VaultFilter::Favorites => {
                            if !cipher.favorite {
                                return false;
                            }
                        }
                        VaultFilter::Type(t) => {
                            if cipher.r#type != *t {
                                return false;
                            }
                        }
                        VaultFilter::Folder(fid) => {
                            let normalized = cipher.folder_id.as_deref().filter(|s| !s.is_empty());
                            if normalized != fid.as_deref() {
                                return false;
                            }
                        }
                        VaultFilter::Collection(col_id) => {
                            if !cipher.collection_ids.contains(col_id) {
                                return false;
                            }
                        }
                        VaultFilter::Trash => {}
                    }
                }
            }

            if query.is_empty() {
                return true;
            }

            let name_match = cipher.name.to_lowercase().contains(&query);
            let user_match = cipher
                .login
                .as_ref()
                .and_then(|l| l.username.as_deref())
                .is_some_and(|u| u.to_lowercase().contains(&query));
            let uri_match = cipher
                .login
                .as_ref()
                .is_some_and(|l| l.uris.iter().any(|u| u.uri.to_lowercase().contains(&query)));
            let card_match = cipher
                .card
                .as_ref()
                .and_then(|c| c.cardholder_name.as_deref())
                .is_some_and(|n| n.to_lowercase().contains(&query));
            let notes_match = cipher
                .notes
                .as_deref()
                .is_some_and(|n| n.to_lowercase().contains(&query));

            name_match || user_match || uri_match || card_match || notes_match
        })
        .collect();

    if filtered.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(
                RichText::new(i18n.t("vault.emptyListTitle"))
                    .strong()
                    .color(p.text_secondary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n.t("vault.emptyListSubtitle"))
                    .small()
                    .color(p.text_muted),
            );
        });
        return action;
    }

    ScrollArea::vertical()
        .id_salt("cipher_list_scroll")
        .show(ui, |ui| {
            for cipher in filtered {
                let selected = selected_cipher_id == Some(cipher.id.as_str());
                let subtitle = secondary_text(cipher);
                let org_name = cipher.organization_id.as_deref().and_then(|oid| {
                    organizations
                        .iter()
                        .find(|o| o.id == oid)
                        .map(|o| o.name.as_str())
                });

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

                let row_width = ui.available_width();
                let row_height = 60.0;
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(row_width, row_height), Sense::hover());
                let hovered = ui.rect_contains_pointer(rect);

                if selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::ZERO, p.accent_subtle);
                    let indicator =
                        Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 3.0, rect.max.y));
                    ui.painter()
                        .rect_filled(indicator, CornerRadius::ZERO, p.accent_hover);
                } else if hovered {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(
                            p.panel_bg.r(),
                            p.panel_bg.g(),
                            p.panel_bg.b(),
                            180,
                        ),
                    );
                }

                // Bottom divider
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left() + 12.0, rect.bottom()),
                        Pos2::new(rect.right() - 12.0, rect.bottom()),
                    ],
                    Stroke::new(
                        0.6_f32,
                        Color32::from_rgba_unmultiplied(
                            p.border.r(),
                            p.border.g(),
                            p.border.b(),
                            90,
                        ),
                    ),
                );

                // Row content inside allocated rect (tight text spacing so both lines center cleanly)
                let inner = rect.shrink2(Vec2::new(12.0, 10.0));
                let mut child_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                paint_cipher_icon(&mut child_ui, cipher.r#type, fav_tex, 36.0, p);
                child_ui.add_space(8.0);

                // Center the 1-line or 2-line text block vertically alongside the 36px icon
                let text_rect = Rect::from_min_max(
                    Pos2::new(child_ui.cursor().left(), inner.top()),
                    Pos2::new(inner.right(), inner.bottom()),
                );
                let mut text_ui = child_ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                text_ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                text_ui.spacing_mut().interact_size.y = 18.0;

                if subtitle.is_empty() {
                    text_ui.add_space(9.0);
                } else {
                    text_ui.add_space(2.0);
                }

                text_ui.allocate_ui_with_layout(
                    Vec2::new(text_ui.available_width(), 20.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if let Some(oname) = org_name {
                            Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(217, 119, 6, 45))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.set_max_width(96.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(oname).small().color(p.warning),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    );
                                });
                        }
                        if cipher.favorite {
                            ui.add(
                                egui::Label::new(RichText::new("★").small().color(p.warning))
                                    .selectable(false),
                            );
                        }
                        let title_w = ui.available_width().max(24.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(title_w, 20.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_max_width(title_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&cipher.name).strong().color(p.text_primary),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            },
                        );
                    },
                );
                if !subtitle.is_empty() {
                    text_ui.add(
                        egui::Label::new(RichText::new(subtitle).small().color(p.text_secondary))
                            .truncate()
                            .selectable(false),
                    );
                }

                let row_id = ui.make_persistent_id(("cipher_list_row", &cipher.id));
                let resp = ui
                    .interact(rect, row_id, Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    action = CipherListAction::SelectCipher(cipher.id.clone());
                }
            }
        });

    action
}

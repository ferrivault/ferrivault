//! Create / Edit Cipher form supporting Login, Secure Note, Card, Identity,
//! Organizations/Collections, URIs, and Custom Fields.

use egui::{Align, Layout, Margin, RichText, ScrollArea, Ui, Vec2};

use crate::i18n::I18n;
use crate::models::{
    cipher::{CardView, CipherView, CustomFieldView, IdentityView, LoginUriView, LoginView},
    folder::FolderView,
};
use crate::state::{CollectionView, OrganizationView};
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{
    danger_button, primary_button, secondary_button, section_heading, styled_input,
    styled_multiline, subtle_card_frame,
};

/// Creates a blank [`CipherView`] pre-populated with default sub-struct for `cipher_type`.
pub fn create_blank_cipher(
    cipher_type: u8,
    folder_id: Option<String>,
    organization_id: Option<String>,
    collection_ids: Vec<String>,
) -> CipherView {
    CipherView {
        id: String::new(),
        organization_id,
        folder_id,
        collection_ids,
        r#type: cipher_type,
        name: String::new(),
        notes: Some(String::new()),
        favorite: false,
        login: if cipher_type == 1 {
            Some(LoginView {
                username: Some(String::new()),
                password: Some(String::new()),
                totp: Some(String::new()),
                uris: vec![LoginUriView {
                    uri: String::new(),
                    r#match: None,
                }],
            })
        } else {
            None
        },
        card: if cipher_type == 3 {
            Some(CardView {
                cardholder_name: Some(String::new()),
                brand: Some("Visa".to_string()),
                number: Some(String::new()),
                exp_month: Some(String::new()),
                exp_year: Some(String::new()),
                code: Some(String::new()),
            })
        } else {
            None
        },
        identity: if cipher_type == 4 {
            Some(IdentityView {
                title: Some(String::new()),
                first_name: Some(String::new()),
                middle_name: Some(String::new()),
                last_name: Some(String::new()),
                username: Some(String::new()),
                company: Some(String::new()),
                email: Some(String::new()),
                phone: Some(String::new()),
                ssn: Some(String::new()),
                passport_number: Some(String::new()),
                license_number: Some(String::new()),
                address1: Some(String::new()),
                address2: Some(String::new()),
                city: Some(String::new()),
                state: Some(String::new()),
                postal_code: Some(String::new()),
                country: Some(String::new()),
            })
        } else {
            None
        },
        fields: Vec::new(),
        password_history: Vec::new(),
        creation_date: None,
        revision_date: None,
        deleted_date: None,
    }
}

/// Active state of the Cipher create/edit form.
#[derive(Debug, Clone)]
pub struct CipherFormState {
    pub cipher: CipherView,
    pub is_creating: bool,
    pub show_password: bool,
    pub show_cvv: bool,
    pub is_saving: bool,
}

/// Actions emitted by [`show_cipher_form`].
pub enum CipherFormAction {
    None,
    Cancel,
    Save,
    OpenGeneratorForPassword,
}

fn ensure_opt(opt: &mut Option<String>) -> &mut String {
    opt.get_or_insert_with(String::new)
}

/// Renders the create/edit cipher form in the right panel.
#[allow(clippy::too_many_arguments)]
pub fn show_cipher_form(
    ui: &mut Ui,
    form: &mut CipherFormState,
    folders: &[FolderView],
    organizations: &[OrganizationView],
    collections: &[CollectionView],
    i18n: &I18n,
    p: &ResolvedPalette,
) -> CipherFormAction {
    let mut action = CipherFormAction::None;

    ScrollArea::vertical()
        .id_salt("cipher_form_scroll")
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    // Header
                    ui.horizontal(|ui| {
                        let title = if form.is_creating {
                            i18n.t("vault.newItem")
                        } else {
                            i18n.t("vault.editItem")
                        };
                        ui.label(
                            RichText::new(title)
                                .size(19.0)
                                .strong()
                                .color(p.text_primary),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, &i18n.t("common.save"), p, !form.is_saving)
                                .clicked()
                            {
                                action = CipherFormAction::Save;
                            }
                            if secondary_button(ui, &i18n.t("common.cancel"), p).clicked()
                                && !form.is_saving
                            {
                                action = CipherFormAction::Cancel;
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(14.0);

                    // Item Type (creating only) + Folder
                    ui.columns(if form.is_creating { 2 } else { 1 }, |cols| {
                        let mut col_idx = 0;
                        if form.is_creating {
                            cols[col_idx].label(
                                RichText::new(i18n.t("vault.itemType"))
                                    .small()
                                    .strong()
                                    .color(p.text_secondary),
                            );
                            let type_label = match form.cipher.r#type {
                                1 => i18n.t("sidebar.typeLogin"),
                                2 => i18n.t("sidebar.typeNote"),
                                3 => i18n.t("sidebar.typeCard"),
                                4 => i18n.t("sidebar.typeIdentity"),
                                _ => i18n.t("sidebar.typeLogin"),
                            };
                            let mut next_type = form.cipher.r#type;
                            egui::ComboBox::from_id_salt("form_item_type")
                                .width(cols[col_idx].available_width() - 8.0)
                                .selected_text(type_label)
                                .show_ui(&mut cols[col_idx], |ui| {
                                    for (t_val, key) in [
                                        (1u8, "sidebar.typeLogin"),
                                        (2u8, "sidebar.typeNote"),
                                        (3u8, "sidebar.typeCard"),
                                        (4u8, "sidebar.typeIdentity"),
                                    ] {
                                        ui.selectable_value(&mut next_type, t_val, i18n.t(key));
                                    }
                                });
                            if next_type != form.cipher.r#type {
                                let mut fresh = create_blank_cipher(
                                    next_type,
                                    form.cipher.folder_id.clone(),
                                    form.cipher.organization_id.clone(),
                                    form.cipher.collection_ids.clone(),
                                );
                                fresh.id = form.cipher.id.clone();
                                fresh.name = form.cipher.name.clone();
                                fresh.notes = form.cipher.notes.clone();
                                fresh.favorite = form.cipher.favorite;
                                fresh.fields = form.cipher.fields.clone();
                                fresh.password_history = form.cipher.password_history.clone();
                                form.cipher = fresh;
                            }
                            col_idx += 1;
                        }

                        cols[col_idx].label(
                            RichText::new(i18n.t("vault.folder"))
                                .small()
                                .strong()
                                .color(p.text_secondary),
                        );
                        let current_folder_name = form
                            .cipher
                            .folder_id
                            .as_deref()
                            .and_then(|fid| folders.iter().find(|f| f.id == fid))
                            .map(|f| f.name.clone())
                            .unwrap_or_else(|| i18n.t("sidebar.noFolder"));
                        egui::ComboBox::from_id_salt("form_folder")
                            .width(cols[col_idx].available_width() - 8.0)
                            .selected_text(current_folder_name)
                            .show_ui(&mut cols[col_idx], |ui| {
                                if ui
                                    .selectable_label(
                                        form.cipher.folder_id.is_none(),
                                        i18n.t("sidebar.noFolder"),
                                    )
                                    .clicked()
                                {
                                    form.cipher.folder_id = None;
                                }
                                for folder in folders {
                                    let selected = form.cipher.folder_id.as_deref()
                                        == Some(folder.id.as_str());
                                    if ui.selectable_label(selected, &folder.name).clicked() {
                                        form.cipher.folder_id = Some(folder.id.clone());
                                    }
                                }
                            });
                    });

                    ui.add_space(10.0);

                    // Organization & Collections (when creating with organizations)
                    if form.is_creating && !organizations.is_empty() {
                        ui.label(
                            RichText::new(i18n.t("vault.ownerLabel"))
                                .small()
                                .strong()
                                .color(p.text_secondary),
                        );
                        let owner_name = form
                            .cipher
                            .organization_id
                            .as_deref()
                            .and_then(|oid| organizations.iter().find(|o| o.id == oid))
                            .map(|o| o.name.clone())
                            .unwrap_or_else(|| i18n.t("sidebar.myVault"));
                        egui::ComboBox::from_id_salt("form_owner")
                            .width(ui.available_width() - 8.0)
                            .selected_text(owner_name)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        form.cipher.organization_id.is_none(),
                                        i18n.t("sidebar.myVault"),
                                    )
                                    .clicked()
                                {
                                    form.cipher.organization_id = None;
                                    form.cipher.collection_ids.clear();
                                }
                                for org in organizations {
                                    let selected = form.cipher.organization_id.as_deref()
                                        == Some(org.id.as_str());
                                    if ui.selectable_label(selected, &org.name).clicked() {
                                        form.cipher.organization_id = Some(org.id.clone());
                                        form.cipher.collection_ids = collections
                                            .iter()
                                            .find(|c| c.organization_id == org.id)
                                            .map(|c| vec![c.id.clone()])
                                            .unwrap_or_default();
                                    }
                                }
                            });
                        ui.add_space(10.0);
                    }

                    if let Some(org_id) = form.cipher.organization_id.as_deref() {
                        let org_cols: Vec<&CollectionView> = collections
                            .iter()
                            .filter(|c| c.organization_id == org_id)
                            .collect();
                        if !org_cols.is_empty() {
                            subtle_card_frame(p).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                section_heading(ui, &i18n.t("sidebar.collectionsHeader"), p);
                                ui.add_space(6.0);
                                for col in org_cols {
                                    let mut checked = form.cipher.collection_ids.contains(&col.id);
                                    if ui.checkbox(&mut checked, &col.name).changed() {
                                        if checked {
                                            if !form.cipher.collection_ids.contains(&col.id) {
                                                form.cipher.collection_ids.push(col.id.clone());
                                            }
                                        } else {
                                            form.cipher.collection_ids.retain(|id| id != &col.id);
                                        }
                                    }
                                }
                            });
                            ui.add_space(10.0);
                        }
                    }

                    // Name & Favorite
                    ui.label(
                        RichText::new(format!("{} *", i18n.t("vault.itemName")))
                            .small()
                            .strong()
                            .color(p.text_secondary),
                    );
                    ui.add_space(3.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), p.input_height()),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.checkbox(&mut form.cipher.favorite, i18n.t("vault.markFavorite"));
                            ui.add_space(8.0);
                            ui.add(
                                styled_input(&mut form.cipher.name, p)
                                    .desired_width(f32::INFINITY)
                                    .hint_text(i18n.t("vault.itemNamePlaceholder")),
                            );
                        },
                    );

                    ui.add_space(14.0);

                    // TYPE 1: LOGIN
                    if form.cipher.r#type == 1 {
                        let login = form.cipher.login.get_or_insert_with(LoginView::default);
                        subtle_card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            section_heading(ui, &i18n.t("vault.login.sectionTitle"), p);
                            ui.add_space(8.0);

                            ui.label(
                                RichText::new(i18n.t("vault.login.username"))
                                    .small()
                                    .color(p.text_secondary),
                            );
                            ui.add(
                                styled_input(ensure_opt(&mut login.username), p)
                                    .desired_width(f32::INFINITY)
                                    .hint_text(i18n.t("vault.login.usernamePlaceholder")),
                            );
                            ui.add_space(8.0);

                            ui.label(
                                RichText::new(i18n.t("vault.login.password"))
                                    .small()
                                    .color(p.text_secondary),
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), p.input_height()),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    if secondary_button(ui, &i18n.t("common.generate"), p).clicked()
                                    {
                                        action = CipherFormAction::OpenGeneratorForPassword;
                                    }
                                    let toggle_lbl = if form.show_password {
                                        i18n.t("common.hide")
                                    } else {
                                        i18n.t("common.show")
                                    };
                                    if secondary_button(ui, &toggle_lbl, p).clicked() {
                                        form.show_password = !form.show_password;
                                    }
                                    ui.add(
                                        styled_input(ensure_opt(&mut login.password), p)
                                            .password(!form.show_password)
                                            .font(egui::TextStyle::Monospace)
                                            .desired_width(f32::INFINITY)
                                            .hint_text(i18n.t("vault.login.passwordPlaceholder")),
                                    );
                                },
                            );
                            ui.add_space(8.0);

                            ui.label(
                                RichText::new(i18n.t("vault.login.totpSecret"))
                                    .small()
                                    .color(p.text_secondary),
                            );
                            ui.add(
                                styled_input(ensure_opt(&mut login.totp), p)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .hint_text(i18n.t("vault.login.totpPlaceholder")),
                            );
                            ui.add_space(10.0);

                            // Website URIs
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(i18n.t("vault.login.uris"))
                                        .small()
                                        .strong()
                                        .color(p.text_secondary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .button(
                                            RichText::new(format!(
                                                "+ {}",
                                                i18n.t("vault.login.addUri")
                                            ))
                                            .small()
                                            .color(p.accent_light),
                                        )
                                        .clicked()
                                    {
                                        login.uris.push(LoginUriView {
                                            uri: String::new(),
                                            r#match: None,
                                        });
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            let mut remove_uri_idx = None;
                            for (idx, u) in login.uris.iter_mut().enumerate() {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(ui.available_width(), p.input_height()),
                                    Layout::right_to_left(Align::Center),
                                    |ui| {
                                        if danger_button(ui, "X", p, true).clicked() {
                                            remove_uri_idx = Some(idx);
                                        }
                                        ui.add(
                                            styled_input(&mut u.uri, p)
                                                .desired_width(f32::INFINITY)
                                                .hint_text(i18n.t("vault.login.uriPlaceholder")),
                                        );
                                    },
                                );
                                ui.add_space(4.0);
                            }
                            if let Some(idx) = remove_uri_idx {
                                login.uris.remove(idx);
                            }
                        });
                        ui.add_space(12.0);
                    }

                    // TYPE 3: CARD
                    if form.cipher.r#type == 3 {
                        let card = form.cipher.card.get_or_insert_with(CardView::default);
                        subtle_card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            section_heading(ui, &i18n.t("vault.card.sectionTitle"), p);
                            ui.add_space(8.0);

                            ui.columns(2, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.card.cardholderName"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut card.cardholder_name), p)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(i18n.t("vault.card.cardholderPlaceholder")),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.card.brand"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                let brand_ref = ensure_opt(&mut card.brand);
                                if brand_ref.is_empty() {
                                    *brand_ref = "Visa".to_string();
                                }
                                let current_brand = brand_ref.clone();
                                egui::ComboBox::from_id_salt("form_card_brand")
                                    .width(cols[1].available_width() - 8.0)
                                    .selected_text(current_brand)
                                    .show_ui(&mut cols[1], |ui| {
                                        for brand in
                                            ["Visa", "Mastercard", "Amex", "Discover", "Other"]
                                        {
                                            ui.selectable_value(
                                                brand_ref,
                                                brand.to_string(),
                                                brand,
                                            );
                                        }
                                    });
                            });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(i18n.t("vault.card.number"))
                                    .small()
                                    .color(p.text_secondary),
                            );
                            ui.add(
                                styled_input(ensure_opt(&mut card.number), p)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY),
                            );

                            ui.add_space(8.0);
                            ui.columns(3, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.card.expMonth"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut card.exp_month), p)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("MM"),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.card.expYear"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut card.exp_year), p)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("YYYY"),
                                );

                                cols[2].label(
                                    RichText::new(i18n.t("vault.card.securityCode"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[2].allocate_ui_with_layout(
                                    Vec2::new(cols[2].available_width(), p.input_height()),
                                    Layout::right_to_left(Align::Center),
                                    |ui| {
                                        let lbl = if form.show_cvv {
                                            i18n.t("common.hide")
                                        } else {
                                            i18n.t("common.show")
                                        };
                                        if secondary_button(ui, &lbl, p).clicked() {
                                            form.show_cvv = !form.show_cvv;
                                        }
                                        ui.add(
                                            styled_input(ensure_opt(&mut card.code), p)
                                                .password(!form.show_cvv)
                                                .font(egui::TextStyle::Monospace)
                                                .desired_width(f32::INFINITY),
                                        );
                                    },
                                );
                            });
                        });
                        ui.add_space(12.0);
                    }

                    // TYPE 4: IDENTITY
                    if form.cipher.r#type == 4 {
                        let id = form
                            .cipher
                            .identity
                            .get_or_insert_with(IdentityView::default);
                        subtle_card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            section_heading(ui, &i18n.t("vault.identity.sectionTitle"), p);
                            ui.add_space(8.0);

                            ui.columns(3, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.identity.firstName"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut id.first_name), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.identity.middleName"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut id.middle_name), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[2].label(
                                    RichText::new(i18n.t("vault.identity.lastName"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[2].add(
                                    styled_input(ensure_opt(&mut id.last_name), p)
                                        .desired_width(f32::INFINITY),
                                );
                            });

                            ui.add_space(6.0);
                            ui.columns(2, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.identity.username"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut id.username), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.identity.company"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut id.company), p)
                                        .desired_width(f32::INFINITY),
                                );
                            });

                            ui.add_space(6.0);
                            ui.columns(2, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.identity.email"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut id.email), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.identity.phone"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut id.phone), p)
                                        .desired_width(f32::INFINITY),
                                );
                            });

                            ui.add_space(6.0);
                            ui.columns(2, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.identity.ssn"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut id.ssn), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.identity.passportNumber"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut id.passport_number), p)
                                        .desired_width(f32::INFINITY),
                                );
                            });

                            ui.add_space(6.0);
                            ui.columns(2, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.identity.address1"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut id.address1), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.identity.city"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut id.city), p)
                                        .desired_width(f32::INFINITY),
                                );
                            });

                            ui.add_space(6.0);
                            ui.columns(3, |cols| {
                                cols[0].label(
                                    RichText::new(i18n.t("vault.identity.state"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[0].add(
                                    styled_input(ensure_opt(&mut id.state), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[1].label(
                                    RichText::new(i18n.t("vault.identity.postalCode"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[1].add(
                                    styled_input(ensure_opt(&mut id.postal_code), p)
                                        .desired_width(f32::INFINITY),
                                );

                                cols[2].label(
                                    RichText::new(i18n.t("vault.identity.country"))
                                        .small()
                                        .color(p.text_secondary),
                                );
                                cols[2].add(
                                    styled_input(ensure_opt(&mut id.country), p)
                                        .desired_width(f32::INFINITY),
                                );
                            });
                        });
                        ui.add_space(12.0);
                    }

                    // Notes
                    ui.label(
                        RichText::new(i18n.t("vault.notes"))
                            .small()
                            .strong()
                            .color(p.text_secondary),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        styled_multiline(ensure_opt(&mut form.cipher.notes), 4)
                            .desired_width(f32::INFINITY)
                            .hint_text(i18n.t("vault.notesPlaceholder")),
                    );

                    ui.add_space(14.0);

                    // Custom Fields
                    subtle_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            section_heading(ui, &i18n.t("vault.customFields"), p);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .button(
                                        RichText::new(format!(
                                            "+ {}",
                                            i18n.t("vault.addCustomField")
                                        ))
                                        .small()
                                        .color(p.accent_light),
                                    )
                                    .clicked()
                                {
                                    form.cipher.fields.push(CustomFieldView {
                                        name: String::new(),
                                        value: String::new(),
                                        r#type: 0,
                                    });
                                }
                            });
                        });
                        ui.add_space(6.0);

                        let mut remove_field_idx = None;
                        for (idx, field) in form.cipher.fields.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let type_lbl = if field.r#type == 1 {
                                    i18n.t("vault.fieldTypeHidden")
                                } else {
                                    i18n.t("vault.fieldTypeText")
                                };
                                egui::ComboBox::from_id_salt(format!("cf_type_{idx}"))
                                    .width(86.0)
                                    .selected_text(type_lbl)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut field.r#type,
                                            0,
                                            i18n.t("vault.fieldTypeText"),
                                        );
                                        ui.selectable_value(
                                            &mut field.r#type,
                                            1,
                                            i18n.t("vault.fieldTypeHidden"),
                                        );
                                    });

                                let avail = (ui.available_width() - 48.0).max(160.0);
                                let half = (avail - 8.0) * 0.5;
                                ui.add(
                                    styled_input(&mut field.name, p)
                                        .desired_width(half)
                                        .hint_text(i18n.t("vault.fieldName")),
                                );
                                ui.add(
                                    styled_input(&mut field.value, p)
                                        .password(field.r#type == 1)
                                        .desired_width(half)
                                        .hint_text(i18n.t("vault.fieldValue")),
                                );
                                if danger_button(ui, "X", p, true).clicked() {
                                    remove_field_idx = Some(idx);
                                }
                            });
                        }
                        if let Some(idx) = remove_field_idx {
                            form.cipher.fields.remove(idx);
                        }
                    });
                });
        });

    action
}

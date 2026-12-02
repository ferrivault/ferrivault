//! Left navigation sidebar: Vaults tree (All Vaults, My Vault, Organizations),
//! primary views (All Items, Favorites, Trash), cipher type filters, collections,
//! folders (with inline creation & delete), tools, and Lock/Logout footer.

use egui::{
    Align, Color32, CornerRadius, Frame, Key, Layout, Margin, RichText, ScrollArea, Sense, Ui, Vec2,
};

use crate::i18n::I18n;
use crate::models::{cipher::CipherView, folder::FolderView};
use crate::state::{CollectionView, OrganizationView};
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{paint_shield_badge, section_heading, settings_icon_button, styled_input};

/// Active vault scope (all vaults, personal vault, or a specific organization).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VaultScope {
    #[default]
    All,
    MyVault,
    Organization(String),
}

/// Active sidebar item filter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VaultFilter {
    #[default]
    All,
    Favorites,
    Trash,
    Type(u8),
    Folder(Option<String>),
    Collection(String),
}

/// Returns whether a [`CipherView`] belongs to the selected [`VaultScope`].
pub fn is_cipher_in_scope(cipher: &CipherView, scope: &VaultScope) -> bool {
    match scope {
        VaultScope::All => true,
        VaultScope::MyVault => cipher.organization_id.as_deref().is_none_or(str::is_empty),
        VaultScope::Organization(org_id) => {
            cipher.organization_id.as_deref() == Some(org_id.as_str())
        }
    }
}

/// Ephemeral UI state for the sidebar (collapsible tree & inline folder input).
#[derive(Debug)]
pub struct SidebarState {
    pub vault_tree_open: bool,
    pub adding_folder: bool,
    pub new_folder_name: String,
    pub pending_delete_folder: Option<FolderView>,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self {
            vault_tree_open: true,
            adding_folder: false,
            new_folder_name: String::new(),
            pending_delete_folder: None,
        }
    }
}

/// Actions emitted by [`show_sidebar`].
pub enum SidebarAction {
    None,
    SelectScope(VaultScope),
    SelectFilter(VaultFilter),
    CreateFolder(String),
    RequestDeleteFolder(FolderView),
    OpenGenerator,
    SyncVault,
    OpenSettings,
    LockVault,
    Logout,
}

#[allow(clippy::too_many_arguments)]
fn nav_row(
    ui: &mut Ui,
    label: &str,
    count: Option<usize>,
    selected: bool,
    accent_color: Option<Color32>,
    p: &ResolvedPalette,
) -> egui::Response {
    let width = ui.available_width();
    let height = 28.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let bg = if selected {
        accent_color
            .map(|c| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 44))
            .unwrap_or(p.accent_subtle)
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(p.card_bg.r(), p.card_bg.g(), p.card_bg.b(), 175)
    } else {
        Color32::TRANSPARENT
    };

    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(p.radius.saturating_sub(3).max(4)),
            bg,
        );
    }

    let text_color = if selected {
        accent_color.unwrap_or(p.accent_light)
    } else {
        p.text_primary
    };

    let mut content_rect = rect.shrink2(Vec2::new(10.0, 0.0));
    if let Some(cnt) = count {
        let count_galley = ui.painter().layout_no_wrap(
            cnt.to_string(),
            egui::FontId::proportional((p.sizing.base_font_size_px * 0.78).round()),
            p.text_muted,
        );
        let cw = count_galley.size().x;
        let cpos = egui::Pos2::new(
            content_rect.right() - cw,
            rect.center().y - count_galley.size().y * 0.5,
        );
        ui.painter().galley(cpos, count_galley, p.text_muted);
        content_rect.max.x -= cw + 8.0;
    }

    let galley = ui.painter().layout(
        label.to_string(),
        egui::FontId::proportional((p.sizing.base_font_size_px * 0.90).round()),
        text_color,
        content_rect.width().max(16.0),
    );
    let pos = egui::Pos2::new(content_rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter()
        .with_clip_rect(content_rect)
        .galley(pos, galley, text_color);

    resp
}

/// Renders the left sidebar panel.
#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut Ui,
    state: &mut SidebarState,
    email: &str,
    ciphers: &[CipherView],
    folders: &[FolderView],
    organizations: &[OrganizationView],
    collections: &[CollectionView],
    vault_scope: &VaultScope,
    filter: &VaultFilter,
    is_syncing: bool,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> SidebarAction {
    let mut action = SidebarAction::None;

    let all_active: Vec<&CipherView> = ciphers
        .iter()
        .filter(|c| c.deleted_date.as_deref().is_none_or(str::is_empty))
        .collect();
    let scoped_ciphers: Vec<&CipherView> = ciphers
        .iter()
        .filter(|c| is_cipher_in_scope(c, vault_scope))
        .collect();
    let active_ciphers: Vec<&CipherView> = scoped_ciphers
        .iter()
        .copied()
        .filter(|c| c.deleted_date.as_deref().is_none_or(str::is_empty))
        .collect();
    let trash_count = scoped_ciphers
        .iter()
        .filter(|c| c.deleted_date.as_deref().is_some_and(|d| !d.is_empty()))
        .count();
    let fav_count = active_ciphers.iter().filter(|c| c.favorite).count();

    // Brand Header
    Frame::new()
        .fill(p.panel_bg)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 34.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if settings_icon_button(ui, &i18n.t("sidebar.settings"), p).clicked() {
                        action = SidebarAction::OpenSettings;
                    }
                    ui.add_space(6.0);
                    let left_w = ui.available_width().max(40.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            paint_shield_badge(ui, 30.0, p);
                            ui.add_space(6.0);
                            let text_w = ui.available_width().max(24.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_w, 34.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_max_width(text_w);
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(i18n.t("app.name"))
                                                .strong()
                                                .color(p.text_primary),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(email).small().color(p.text_muted),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    )
                                    .on_hover_text(email);
                                },
                            );
                        },
                    );
                },
            );
        });

    ui.separator();

    // Footer Lock & Logout pinned at bottom
    egui::TopBottomPanel::bottom("sidebar_footer")
        .frame(
            Frame::new()
                .fill(p.panel_bg)
                .inner_margin(Margin::symmetric(12, 10)),
        )
        .show_separator_line(true)
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button(
                        RichText::new(i18n.t("auth.lockButton"))
                            .small()
                            .color(p.warning),
                    )
                    .clicked()
                {
                    action = SidebarAction::LockVault;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button(
                            RichText::new(i18n.t("auth.logoutButton"))
                                .small()
                                .color(p.danger),
                        )
                        .clicked()
                    {
                        action = SidebarAction::Logout;
                    }
                });
            });
        });

    // Scrollable Navigation Content
    ScrollArea::vertical()
        .id_salt("sidebar_nav_scroll")
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(10, 10))
                .show(ui, |ui| {
                    // 1. Vaults Tree
                    section_heading(ui, &i18n.t("sidebar.vaultsHeader"), p);
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        let arrow = if state.vault_tree_open { "v" } else { ">" };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(arrow).small().color(p.text_muted))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            state.vault_tree_open = !state.vault_tree_open;
                        }
                        if nav_row(
                            ui,
                            &i18n.t("sidebar.allVaults"),
                            Some(all_active.len()),
                            *vault_scope == VaultScope::All,
                            None,
                            p,
                        )
                        .clicked()
                        {
                            action = SidebarAction::SelectScope(VaultScope::All);
                        }
                    });

                    if state.vault_tree_open {
                        ui.indent("vaults_tree_children", |ui| {
                            let my_count = all_active
                                .iter()
                                .filter(|c| c.organization_id.as_deref().is_none_or(str::is_empty))
                                .count();
                            if nav_row(
                                ui,
                                &i18n.t("sidebar.myVault"),
                                Some(my_count),
                                *vault_scope == VaultScope::MyVault,
                                Some(p.success),
                                p,
                            )
                            .clicked()
                            {
                                action = SidebarAction::SelectScope(VaultScope::MyVault);
                            }

                            for org in organizations {
                                let org_count = all_active
                                    .iter()
                                    .filter(|c| {
                                        c.organization_id.as_deref() == Some(org.id.as_str())
                                    })
                                    .count();
                                let candidate = VaultScope::Organization(org.id.clone());
                                if nav_row(
                                    ui,
                                    &org.name,
                                    Some(org_count),
                                    *vault_scope == candidate,
                                    Some(p.warning),
                                    p,
                                )
                                .clicked()
                                {
                                    action = SidebarAction::SelectScope(candidate);
                                }
                            }
                        });
                    }

                    ui.add_space(12.0);

                    // 2. Primary Views
                    if nav_row(
                        ui,
                        &i18n.t("sidebar.allItems"),
                        Some(active_ciphers.len()),
                        *filter == VaultFilter::All,
                        None,
                        p,
                    )
                    .clicked()
                    {
                        action = SidebarAction::SelectFilter(VaultFilter::All);
                    }
                    if nav_row(
                        ui,
                        &i18n.t("sidebar.favorites"),
                        Some(fav_count),
                        *filter == VaultFilter::Favorites,
                        Some(p.warning),
                        p,
                    )
                    .clicked()
                    {
                        action = SidebarAction::SelectFilter(VaultFilter::Favorites);
                    }
                    if nav_row(
                        ui,
                        &i18n.t("sidebar.trash"),
                        Some(trash_count),
                        *filter == VaultFilter::Trash,
                        Some(p.danger),
                        p,
                    )
                    .clicked()
                    {
                        action = SidebarAction::SelectFilter(VaultFilter::Trash);
                    }

                    ui.add_space(12.0);

                    // 3. Cipher Types
                    section_heading(ui, &i18n.t("sidebar.typesHeader"), p);
                    ui.add_space(4.0);
                    for (ctype, key) in [
                        (1u8, "sidebar.typeLogin"),
                        (2u8, "sidebar.typeNote"),
                        (3u8, "sidebar.typeCard"),
                        (4u8, "sidebar.typeIdentity"),
                    ] {
                        let count = active_ciphers.iter().filter(|c| c.r#type == ctype).count();
                        if nav_row(
                            ui,
                            &i18n.t(key),
                            Some(count),
                            *filter == VaultFilter::Type(ctype),
                            None,
                            p,
                        )
                        .clicked()
                        {
                            action = SidebarAction::SelectFilter(VaultFilter::Type(ctype));
                        }
                    }

                    // 4. Organization Collections
                    let visible_collections: Vec<&CollectionView> = collections
                        .iter()
                        .filter(|col| match vault_scope {
                            VaultScope::All => true,
                            VaultScope::Organization(org_id) => col.organization_id == *org_id,
                            VaultScope::MyVault => false,
                        })
                        .collect();

                    if !visible_collections.is_empty() {
                        ui.add_space(12.0);
                        section_heading(ui, &i18n.t("sidebar.collectionsHeader"), p);
                        ui.add_space(4.0);
                        for col in visible_collections {
                            let count = active_ciphers
                                .iter()
                                .filter(|c| c.collection_ids.contains(&col.id))
                                .count();
                            let candidate = VaultFilter::Collection(col.id.clone());
                            if nav_row(
                                ui,
                                &col.name,
                                Some(count),
                                *filter == candidate,
                                Some(p.warning),
                                p,
                            )
                            .clicked()
                            {
                                action = SidebarAction::SelectFilter(candidate);
                            }
                        }
                    }

                    // 5. Folders
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        section_heading(ui, &i18n.t("sidebar.foldersHeader"), p);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+").strong().color(p.text_secondary),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text(i18n.t("sidebar.addFolder"))
                                .clicked()
                            {
                                state.adding_folder = !state.adding_folder;
                            }
                        });
                    });
                    ui.add_space(4.0);

                    if state.adding_folder {
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), p.input_height()),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                if ui.button("X").clicked() {
                                    state.adding_folder = false;
                                    state.new_folder_name.clear();
                                }
                                let ok_clicked = ui.button("OK").clicked();
                                let resp = ui.add(
                                    styled_input(&mut state.new_folder_name, p)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(i18n.t("sidebar.folderNamePlaceholder")),
                                );
                                let enter =
                                    resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                                if (ok_clicked || enter) && !state.new_folder_name.trim().is_empty()
                                {
                                    let name = state.new_folder_name.trim().to_string();
                                    state.new_folder_name.clear();
                                    state.adding_folder = false;
                                    action = SidebarAction::CreateFolder(name);
                                }
                            },
                        );
                        ui.add_space(4.0);
                    }

                    for folder in folders {
                        let count_in_scope = active_ciphers
                            .iter()
                            .filter(|c| c.folder_id.as_deref() == Some(folder.id.as_str()))
                            .count();
                        let visible = match vault_scope {
                            VaultScope::All => true,
                            VaultScope::MyVault => {
                                count_in_scope > 0
                                    || all_active
                                        .iter()
                                        .all(|c| c.folder_id.as_deref() != Some(folder.id.as_str()))
                            }
                            VaultScope::Organization(_) => count_in_scope > 0,
                        };
                        if !visible {
                            continue;
                        }

                        ui.horizontal(|ui| {
                            let row_w = (ui.available_width() - 24.0).max(80.0);
                            ui.allocate_ui(Vec2::new(row_w, 28.0), |ui| {
                                let candidate = VaultFilter::Folder(Some(folder.id.clone()));
                                if nav_row(
                                    ui,
                                    &folder.name,
                                    Some(count_in_scope),
                                    *filter == candidate,
                                    None,
                                    p,
                                )
                                .clicked()
                                {
                                    action = SidebarAction::SelectFilter(candidate);
                                }
                            });
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("x").small().color(p.text_muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text(i18n.t("sidebar.deleteFolder"))
                                .clicked()
                            {
                                action = SidebarAction::RequestDeleteFolder(folder.clone());
                            }
                        });
                    }

                    let no_folder_count = active_ciphers
                        .iter()
                        .filter(|c| c.folder_id.as_deref().is_none_or(str::is_empty))
                        .count();
                    if nav_row(
                        ui,
                        &i18n.t("sidebar.noFolder"),
                        Some(no_folder_count),
                        *filter == VaultFilter::Folder(None),
                        None,
                        p,
                    )
                    .clicked()
                    {
                        action = SidebarAction::SelectFilter(VaultFilter::Folder(None));
                    }

                    // 6. Tools
                    ui.add_space(14.0);
                    section_heading(ui, &i18n.t("sidebar.toolsHeader"), p);
                    ui.add_space(4.0);

                    if nav_row(
                        ui,
                        &i18n.t("sidebar.passwordGenerator"),
                        None,
                        false,
                        None,
                        p,
                    )
                    .clicked()
                    {
                        action = SidebarAction::OpenGenerator;
                    }

                    let sync_label = if is_syncing {
                        i18n.t("sidebar.syncing")
                    } else {
                        i18n.t("sidebar.syncVault")
                    };
                    if nav_row(ui, &sync_label, None, false, None, p).clicked() && !is_syncing {
                        action = SidebarAction::SyncVault;
                    }

                    if nav_row(ui, &i18n.t("sidebar.settings"), None, false, None, p).clicked() {
                        action = SidebarAction::OpenSettings;
                    }
                });
        });

    action
}

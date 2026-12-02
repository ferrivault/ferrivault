//! Pure-Rust native desktop GUI built with `eframe` / `egui`.

pub mod cipher_detail;
pub mod cipher_form;
pub mod cipher_list;
pub mod generator;
pub mod lock;
pub mod login;
pub mod settings;
pub mod sidebar;
pub mod theme;
pub mod widgets;

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, ColorImage, CornerRadius, Frame, Key, Margin, RichText, Stroke, TextureHandle,
    TextureOptions, Vec2, ViewportCommand,
};

use crate::error::AppError;
use crate::i18n::I18n;
use crate::models::{cipher::CipherView, folder::FolderView};
use crate::services::{
    auth::{
        create_kdbx, get_auth_status, lock_vault, login, logout, open_kdbx, pick_kdbx_file,
        unlock_vault, KeePassPayload, LoginPayload,
    },
    settings::{check_for_updates, get_settings, update_settings, UpdateCheckResult},
    tools::{copy_to_clipboard, open_external_url},
    vault::{
        delete_cipher, delete_folder, permanent_delete_cipher, restore_cipher, save_cipher,
        save_folder, sync_vault,
    },
};
use crate::state::{
    AppSettings, AppState, AuthStatus, CollectionView, OrganizationView, VaultProvider,
    VaultSnapshot,
};
use crate::tray::{SystemTray, TrayAction, TrayMenuLabels};
use crate::ui::{
    cipher_detail::{show_cipher_detail, CipherDetailAction, CipherDetailState},
    cipher_form::{create_blank_cipher, show_cipher_form, CipherFormAction, CipherFormState},
    cipher_list::{show_cipher_list, CipherListAction},
    generator::{show_generator_modal, GeneratorAction, GeneratorModalState},
    lock::{show_lock_view, LockAction, LockFormState},
    login::{show_login_view, KeePassMode, LoginAction, LoginFormState, LoginStep},
    settings::{show_settings_modal, SettingsAction, SettingsModalState},
    sidebar::{
        is_cipher_in_scope, show_sidebar, SidebarAction, SidebarState, VaultFilter, VaultScope,
    },
    theme::{
        builtin_themes, generate_theme_template_json, parse_and_validate_theme_json,
        parse_custom_themes, FerriVaultTheme, ResolvedPalette, ThemeSizing,
    },
    widgets::{
        favicon_url, handle_window_resize_borders, show_confirm_dialog, show_custom_titlebar,
        ConfirmOutcome, TitlebarAction,
    },
};

/// Visual severity of a toast notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToastVariant {
    Info,
    Success,
    Error,
}

struct ToastMessage {
    text: String,
    variant: ToastVariant,
    expires_at: Instant,
}

/// Messages sent from background Tokio tasks back to the `egui` UI thread.
enum AppEvent {
    LoginFinished(Result<VaultSnapshot, AppError>),
    KeePassFinished(Result<VaultSnapshot, AppError>),
    UnlockFinished(Result<VaultSnapshot, AppError>),
    SyncFinished(Result<VaultSnapshot, AppError>),
    SaveCipherFinished(Box<Result<CipherView, AppError>>),
    DeleteCipherFinished(Result<VaultSnapshot, AppError>),
    RestoreCipherFinished(Result<VaultSnapshot, AppError>),
    PermanentDeleteFinished(Result<String, AppError>),
    SaveFolderFinished(Result<FolderView, AppError>),
    DeleteFolderFinished(Result<String, AppError>),
    ClipboardCleared,
    UpdateChecked {
        silent: bool,
        result: Result<UpdateCheckResult, AppError>,
    },
    FaviconLoaded {
        url: String,
        image: ColorImage,
    },
}

/// Main `eframe::App` state for the FerriVault desktop application.
pub struct FerriVaultApp {
    state: Arc<AppState>,
    runtime: tokio::runtime::Handle,
    event_tx: Sender<AppEvent>,
    event_rx: Receiver<AppEvent>,
    tray_rx: Receiver<TrayAction>,
    tray: Option<SystemTray>,

    i18n: I18n,
    settings: AppSettings,
    custom_themes: Vec<FerriVaultTheme>,
    active_sizing: ThemeSizing,
    theme_dirty: bool,

    auth_status: AuthStatus,
    login_form: LoginFormState,
    lock_form: LockFormState,

    // Decrypted vault state (wiped immediately on lock/logout)
    ciphers: Vec<CipherView>,
    folders: Vec<FolderView>,
    organizations: Vec<OrganizationView>,
    collections: Vec<CollectionView>,
    server_url: String,
    vault_scope: VaultScope,
    filter: VaultFilter,
    search_query: String,
    focus_search: bool,
    selected_cipher_id: Option<String>,
    is_syncing: bool,

    // Sub-view & modal states
    sidebar_state: SidebarState,
    detail_state: CipherDetailState,
    editing_form: Option<CipherFormState>,
    generator_modal: GeneratorModalState,
    settings_modal: SettingsModalState,
    is_deleting: bool,

    // Toasts, activity auto-lock, update check & favicons
    toasts: Vec<ToastMessage>,
    last_activity: Instant,
    startup_time: Instant,
    initial_update_check_done: bool,
    last_update_check: Instant,
    favicons: HashMap<String, TextureHandle>,
    favicon_requested: HashSet<String>,

    // Window visibility & close-to-tray lifecycle
    start_minimized: bool,
    applied_initial_visibility: bool,
    window_visible: bool,
    allow_quit: bool,
}

impl FerriVaultApp {
    /// Initializes the `eframe` application from persisted settings and session metadata.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        state: Arc<AppState>,
        runtime: tokio::runtime::Handle,
        start_minimized_arg: bool,
    ) -> Self {
        let settings = runtime.block_on(get_settings(&state));
        let auth_status = runtime.block_on(get_auth_status(&state));

        let i18n = I18n::new(&settings.locale);
        let custom_themes = parse_custom_themes(&settings.custom_themes_json);

        let (event_tx, event_rx) = mpsc::channel();
        let (tray_tx, tray_rx) = mpsc::channel();

        let tray_labels = TrayMenuLabels::from_i18n(&i18n);
        let tray = SystemTray::init(&tray_labels, tray_tx, cc.egui_ctx.clone()).ok();

        let start_minimized = start_minimized_arg || settings.start_minimized;

        let mut login_form = LoginFormState::default();
        if let Some(em) = &auth_status.email {
            login_form.email = em.clone();
        }
        if let Some(kp) = &auth_status.kdbx_path {
            login_form.kdbx_path = kp.clone();
        }
        login_form.provider = auth_status.provider;

        let active_theme = Self::resolve_theme_static(&settings.active_theme_id, &custom_themes);
        let active_sizing = active_theme.sizing;
        active_theme.apply_to_egui(&cc.egui_ctx, Some(active_sizing));

        let now = Instant::now();
        Self {
            state,
            runtime,
            event_tx,
            event_rx,
            tray_rx,
            tray,
            i18n,
            settings,
            custom_themes,
            active_sizing,
            theme_dirty: false,
            auth_status,
            login_form,
            lock_form: LockFormState::default(),
            ciphers: Vec::new(),
            folders: Vec::new(),
            organizations: Vec::new(),
            collections: Vec::new(),
            server_url: String::new(),
            vault_scope: VaultScope::All,
            filter: VaultFilter::All,
            search_query: String::new(),
            focus_search: false,
            selected_cipher_id: None,
            is_syncing: false,
            sidebar_state: SidebarState::default(),
            detail_state: CipherDetailState::default(),
            editing_form: None,
            generator_modal: GeneratorModalState::default(),
            settings_modal: SettingsModalState::default(),
            is_deleting: false,
            toasts: Vec::new(),
            last_activity: now,
            startup_time: now,
            initial_update_check_done: false,
            last_update_check: now,
            favicons: HashMap::new(),
            favicon_requested: HashSet::new(),
            start_minimized,
            applied_initial_visibility: false,
            window_visible: !start_minimized,
            allow_quit: false,
        }
    }

    fn resolve_theme_static(active_id: &str, custom: &[FerriVaultTheme]) -> FerriVaultTheme {
        let builtins = builtin_themes();
        builtins
            .iter()
            .chain(custom.iter())
            .find(|t| t.id == active_id)
            .cloned()
            .unwrap_or_else(|| builtins[0].clone())
    }

    fn current_theme(&self) -> FerriVaultTheme {
        Self::resolve_theme_static(&self.settings.active_theme_id, &self.custom_themes)
    }

    fn current_palette(&self) -> ResolvedPalette {
        self.current_theme().resolve(Some(self.active_sizing))
    }

    fn push_toast(&mut self, text: impl Into<String>, variant: ToastVariant) {
        self.toasts.push(ToastMessage {
            text: text.into(),
            variant,
            expires_at: Instant::now() + Duration::from_secs(3),
        });
    }

    fn clear_vault_memory(&mut self) {
        self.ciphers.clear();
        self.folders.clear();
        self.organizations.clear();
        self.collections.clear();
        self.vault_scope = VaultScope::All;
        self.filter = VaultFilter::All;
        self.search_query.clear();
        self.selected_cipher_id = None;
        self.editing_form = None;
        self.detail_state = CipherDetailState::default();
        self.sidebar_state.pending_delete_folder = None;
    }

    fn apply_snapshot(&mut self, snapshot: VaultSnapshot, ctx: &egui::Context) {
        self.server_url = snapshot.server_url;
        self.ciphers = snapshot.ciphers;
        self.folders = snapshot.folders;
        self.organizations = snapshot.organizations;
        self.collections = snapshot.collections;

        let still_exists = self
            .selected_cipher_id
            .as_deref()
            .is_some_and(|id| self.ciphers.iter().any(|c| c.id == id));
        if !still_exists {
            self.selected_cipher_id = self
                .ciphers
                .iter()
                .find(|c| c.deleted_date.as_deref().is_none_or(str::is_empty))
                .map(|c| c.id.clone());
        }

        self.refresh_auth_status();
        self.maybe_queue_favicons(ctx);
    }

    fn refresh_auth_status(&mut self) {
        self.auth_status = self.runtime.block_on(get_auth_status(&self.state));
    }

    fn persist_settings_async(&self) {
        let state = Arc::clone(&self.state);
        let next = self.settings.clone();
        self.runtime.spawn(async move {
            let _ = update_settings(next, &state).await;
        });
    }

    fn change_language(&mut self, code: &str) {
        self.i18n.set_locale(code);
        self.settings.locale = self.i18n.locale().to_string();
        if let Some(tray) = &self.tray {
            let labels = TrayMenuLabels::from_i18n(&self.i18n);
            let _ = tray.update_labels(&labels);
        }
        self.persist_settings_async();
    }

    fn trigger_lock(&mut self, toast_key: &str) {
        self.clear_vault_memory();
        self.runtime.block_on(lock_vault(&self.state));
        self.refresh_auth_status();
        self.lock_form.master_password.clear();
        self.lock_form.error_text = None;
        self.push_toast(self.i18n.t(toast_key), ToastVariant::Info);
    }

    fn trigger_logout(&mut self) {
        self.clear_vault_memory();
        self.runtime.block_on(logout(&self.state));
        self.refresh_auth_status();
        self.login_form.master_password.clear();
        self.login_form.verification_code.clear();
        self.login_form.step = LoginStep::Credentials;
        self.login_form.error_text = None;
        self.lock_form.master_password.clear();
        self.lock_form.error_text = None;
    }

    fn trigger_sync(&mut self, ctx: &egui::Context) {
        if self.is_syncing || !self.auth_status.is_logged_in || self.auth_status.is_locked {
            return;
        }
        self.is_syncing = true;
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let ctx_clone = ctx.clone();
        self.runtime.spawn(async move {
            let res = sync_vault(&state).await;
            let _ = tx.send(AppEvent::SyncFinished(res));
            ctx_clone.request_repaint();
        });
    }

    fn trigger_update_check(&mut self, silent: bool, ctx: &egui::Context) {
        if self.settings_modal.is_checking_updates {
            return;
        }
        self.settings_modal.is_checking_updates = true;
        self.last_update_check = Instant::now();
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let ctx_clone = ctx.clone();
        self.runtime.spawn(async move {
            let result = check_for_updates(&state).await;
            let _ = tx.send(AppEvent::UpdateChecked { silent, result });
            ctx_clone.request_repaint();
        });
    }

    fn trigger_copy(&mut self, label: String, value: String, ctx: &egui::Context) {
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let ctx_clone = ctx.clone();
        self.runtime.spawn(async move {
            let _ = copy_to_clipboard(
                value,
                &state,
                Some(move || {
                    let _ = tx.send(AppEvent::ClipboardCleared);
                    ctx_clone.request_repaint();
                }),
            )
            .await;
        });
        self.push_toast(
            self.i18n
                .t_args("notifications.copied", &[("field", &label)]),
            ToastVariant::Success,
        );
    }

    fn start_create_cipher(&mut self) {
        let inferred_type = match self.filter {
            VaultFilter::Type(t) => t,
            _ => 1,
        };
        let inferred_folder = match &self.filter {
            VaultFilter::Folder(fid) => fid.clone(),
            _ => None,
        };
        let mut inferred_org = match &self.vault_scope {
            VaultScope::Organization(oid) => Some(oid.clone()),
            _ => None,
        };
        let mut inferred_cols = Vec::new();
        if let VaultFilter::Collection(col_id) = &self.filter {
            if let Some(col) = self.collections.iter().find(|c| &c.id == col_id) {
                inferred_org = Some(col.organization_id.clone());
                inferred_cols.push(col.id.clone());
            }
        } else if let Some(oid) = &inferred_org {
            if let Some(first_col) = self.collections.iter().find(|c| &c.organization_id == oid) {
                inferred_cols.push(first_col.id.clone());
            }
        }

        self.editing_form = Some(CipherFormState {
            cipher: create_blank_cipher(
                inferred_type,
                inferred_folder,
                inferred_org,
                inferred_cols,
            ),
            is_creating: true,
            show_password: false,
            show_cvv: false,
            is_saving: false,
        });
    }

    fn maybe_queue_favicons(&mut self, ctx: &egui::Context) {
        if !self.settings.show_favicons {
            return;
        }
        let mut urls_to_fetch = Vec::new();
        for cipher in &self.ciphers {
            if cipher.r#type != 1 {
                continue;
            }
            if let Some(uri) = cipher
                .login
                .as_ref()
                .and_then(|l| l.uris.first())
                .map(|u| u.uri.as_str())
            {
                if let Some(url) = favicon_url(uri, &self.server_url) {
                    if !self.favicon_requested.contains(&url) {
                        self.favicon_requested.insert(url.clone());
                        urls_to_fetch.push(url);
                    }
                }
            }
        }
        for url in urls_to_fetch {
            let client = self.state.http_client.clone();
            let tx = self.event_tx.clone();
            let ctx_clone = ctx.clone();
            self.runtime.spawn(async move {
                let Ok(resp) = client.get(&url).send().await else {
                    return;
                };
                if !resp.status().is_success() {
                    return;
                }
                let Ok(bytes) = resp.bytes().await else {
                    return;
                };
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let rgba = img.into_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let _ = tx.send(AppEvent::FaviconLoaded {
                        url,
                        image: color_img,
                    });
                    ctx_clone.request_repaint();
                }
            });
        }
    }

    fn process_background_events(&mut self, ctx: &egui::Context) {
        while let Ok(evt) = self.event_rx.try_recv() {
            match evt {
                AppEvent::LoginFinished(result) => {
                    self.login_form.is_loading = false;
                    match result {
                        Ok(snapshot) => {
                            self.login_form.master_password.clear();
                            self.login_form.verification_code.clear();
                            self.login_form.step = LoginStep::Credentials;
                            self.login_form.error_text = None;
                            self.apply_snapshot(snapshot, ctx);
                        }
                        Err(AppError::NewDeviceVerificationRequired) => {
                            self.login_form.verification_code.clear();
                            self.login_form.error_text = None;
                            self.login_form.step = LoginStep::NewDevice;
                        }
                        Err(AppError::TwoFactorRequired) => {
                            self.login_form.verification_code.clear();
                            self.login_form.error_text = None;
                            self.login_form.step = LoginStep::TwoFactor;
                        }
                        Err(err) => {
                            self.login_form.error_text = Some(self.i18n.t_error(&err));
                        }
                    }
                }
                AppEvent::KeePassFinished(result) => {
                    self.login_form.is_loading = false;
                    match result {
                        Ok(snapshot) => {
                            self.login_form.master_password.clear();
                            self.login_form.error_text = None;
                            self.apply_snapshot(snapshot, ctx);
                        }
                        Err(err) => {
                            self.login_form.error_text = Some(self.i18n.t_error(&err));
                        }
                    }
                }
                AppEvent::UnlockFinished(result) => {
                    self.lock_form.is_loading = false;
                    match result {
                        Ok(snapshot) => {
                            self.lock_form.master_password.clear();
                            self.lock_form.error_text = None;
                            self.apply_snapshot(snapshot, ctx);
                        }
                        Err(err) => {
                            self.lock_form.error_text = Some(self.i18n.t_error(&err));
                        }
                    }
                }
                AppEvent::SyncFinished(result) => {
                    self.is_syncing = false;
                    match result {
                        Ok(snapshot) => {
                            self.apply_snapshot(snapshot, ctx);
                            self.push_toast(
                                self.i18n.t("notifications.syncSuccess"),
                                ToastVariant::Success,
                            );
                        }
                        Err(err) => {
                            self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                        }
                    }
                }
                AppEvent::SaveCipherFinished(boxed_result) => match *boxed_result {
                    Ok(saved) => {
                        if let Some(existing) = self.ciphers.iter_mut().find(|c| c.id == saved.id) {
                            *existing = saved.clone();
                        } else {
                            self.ciphers.push(saved.clone());
                        }
                        self.ciphers.sort_by_key(|c| c.name.to_lowercase());
                        self.selected_cipher_id = Some(saved.id);
                        self.editing_form = None;
                        self.push_toast(
                            self.i18n.t("notifications.itemSaved"),
                            ToastVariant::Success,
                        );
                        self.maybe_queue_favicons(ctx);
                    }
                    Err(err) => {
                        if let Some(form) = self.editing_form.as_mut() {
                            form.is_saving = false;
                        }
                        self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                    }
                },
                AppEvent::DeleteCipherFinished(result) => {
                    self.is_deleting = false;
                    self.detail_state.confirming_soft_delete = false;
                    match result {
                        Ok(snapshot) => {
                            self.apply_snapshot(snapshot, ctx);
                            self.editing_form = None;
                            self.push_toast(
                                self.i18n.t("notifications.itemDeleted"),
                                ToastVariant::Info,
                            );
                        }
                        Err(err) => {
                            self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                        }
                    }
                }
                AppEvent::RestoreCipherFinished(result) => match result {
                    Ok(snapshot) => {
                        self.apply_snapshot(snapshot, ctx);
                        self.push_toast(
                            self.i18n.t("notifications.itemRestored"),
                            ToastVariant::Success,
                        );
                    }
                    Err(err) => {
                        self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                    }
                },
                AppEvent::PermanentDeleteFinished(result) => {
                    self.is_deleting = false;
                    self.detail_state.confirming_perm_delete = false;
                    match result {
                        Ok(deleted_id) => {
                            self.ciphers.retain(|c| c.id != deleted_id);
                            if self.selected_cipher_id.as_deref() == Some(deleted_id.as_str()) {
                                self.selected_cipher_id =
                                    self.ciphers.first().map(|c| c.id.clone());
                            }
                            self.push_toast(
                                self.i18n.t("notifications.itemPermanentlyDeleted"),
                                ToastVariant::Info,
                            );
                        }
                        Err(err) => {
                            self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                        }
                    }
                }
                AppEvent::SaveFolderFinished(result) => match result {
                    Ok(folder) => {
                        if let Some(existing) = self.folders.iter_mut().find(|f| f.id == folder.id)
                        {
                            *existing = folder;
                        } else {
                            self.folders.push(folder);
                        }
                        self.folders.sort_by_key(|f| f.name.to_lowercase());
                        self.push_toast(
                            self.i18n.t("notifications.folderSaved"),
                            ToastVariant::Success,
                        );
                    }
                    Err(err) => {
                        self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                    }
                },
                AppEvent::DeleteFolderFinished(result) => {
                    self.is_deleting = false;
                    self.sidebar_state.pending_delete_folder = None;
                    match result {
                        Ok(folder_id) => {
                            self.folders.retain(|f| f.id != folder_id);
                            for c in &mut self.ciphers {
                                if c.folder_id.as_deref() == Some(folder_id.as_str()) {
                                    c.folder_id = None;
                                }
                            }
                            if self.filter == VaultFilter::Folder(Some(folder_id)) {
                                self.filter = VaultFilter::All;
                            }
                            self.push_toast(
                                self.i18n.t("notifications.folderDeleted"),
                                ToastVariant::Info,
                            );
                        }
                        Err(err) => {
                            self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                        }
                    }
                }
                AppEvent::ClipboardCleared => {
                    self.push_toast(
                        self.i18n.t("notifications.clipboardCleared"),
                        ToastVariant::Info,
                    );
                }
                AppEvent::UpdateChecked { silent, result } => {
                    self.settings_modal.is_checking_updates = false;
                    match result {
                        Ok(info) => {
                            let available = info.update_available;
                            let latest = info.latest_version.clone();
                            self.settings_modal.update_info = Some(info);
                            if available {
                                self.push_toast(
                                    self.i18n.t_args(
                                        "notifications.updateAvailable",
                                        &[("version", &latest)],
                                    ),
                                    ToastVariant::Info,
                                );
                            } else if !silent {
                                self.push_toast(
                                    self.i18n.t("notifications.upToDate"),
                                    ToastVariant::Success,
                                );
                            }
                        }
                        Err(_) if !silent => {
                            self.push_toast(
                                self.i18n.t("errors.networkError"),
                                ToastVariant::Error,
                            );
                        }
                        Err(_) => {}
                    }
                }
                AppEvent::FaviconLoaded { url, image } => {
                    let handle = ctx.load_texture(&url, image, TextureOptions::LINEAR);
                    self.favicons.insert(url, handle);
                }
            }
        }
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        #[cfg(target_os = "linux")]
        {
            let has_x11 = std::env::var("DISPLAY")
                .ok()
                .is_some_and(|d| !d.trim().is_empty());
            if !has_x11 {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        }
        self.window_visible = false;
    }

    fn show_from_tray(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.window_visible = true;
    }

    fn process_tray_actions(&mut self, ctx: &egui::Context) {
        while let Ok(action) = self.tray_rx.try_recv() {
            match action {
                TrayAction::ToggleWindow => {
                    if self.window_visible {
                        self.hide_to_tray(ctx);
                    } else {
                        self.show_from_tray(ctx);
                    }
                }
                TrayAction::OpenGenerator => {
                    self.show_from_tray(ctx);
                    self.generator_modal.open(false);
                }
                TrayAction::SyncVault => {
                    self.trigger_sync(ctx);
                }
                TrayAction::LockVault => {
                    if self.auth_status.is_logged_in && !self.auth_status.is_locked {
                        self.trigger_lock("notifications.vaultLocked");
                    }
                }
                TrayAction::Quit => {
                    self.allow_quit = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut esc = false;
        let mut cmd_comma = false;
        let mut cmd_search = false;
        let mut cmd_lock = false;
        let mut cmd_gen = false;
        let mut cmd_new = false;
        let mut cmd_sync = false;

        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                esc = true;
            }
            if i.modifiers.command {
                if i.key_pressed(Key::Comma) {
                    cmd_comma = true;
                }
                if i.key_pressed(Key::F) || i.key_pressed(Key::K) {
                    cmd_search = true;
                }
                if i.key_pressed(Key::L) {
                    cmd_lock = true;
                }
                if i.key_pressed(Key::G) {
                    cmd_gen = true;
                }
                if i.key_pressed(Key::N) {
                    cmd_new = true;
                }
                if i.key_pressed(Key::R) {
                    cmd_sync = true;
                }
            }
        });

        if esc {
            if self.generator_modal.is_open {
                self.generator_modal.is_open = false;
                return;
            }
            if self.settings_modal.is_open {
                self.settings_modal.is_open = false;
                return;
            }
            if self.detail_state.confirming_soft_delete {
                self.detail_state.confirming_soft_delete = false;
                return;
            }
            if self.detail_state.confirming_perm_delete {
                self.detail_state.confirming_perm_delete = false;
                return;
            }
            if self.sidebar_state.pending_delete_folder.is_some() {
                self.sidebar_state.pending_delete_folder = None;
                return;
            }
        }

        if cmd_comma {
            self.settings_modal.is_open = true;
            return;
        }

        if !self.auth_status.is_logged_in || self.auth_status.is_locked {
            return;
        }

        if cmd_search {
            self.focus_search = true;
        } else if cmd_lock {
            self.trigger_lock("notifications.vaultLocked");
        } else if cmd_gen {
            self.generator_modal.open(false);
        } else if cmd_new {
            self.start_create_cipher();
        } else if cmd_sync {
            self.trigger_sync(ctx);
        }
    }

    fn handle_inactivity_and_timers(&mut self, ctx: &egui::Context) {
        // Track user input for inactivity auto-lock
        let had_input = ctx.input(|i| {
            !i.events.is_empty() || i.pointer.any_down() || i.pointer.delta().length_sq() > 0.0
        });
        if had_input {
            self.last_activity = Instant::now();
        }

        if self.auth_status.is_logged_in
            && !self.auth_status.is_locked
            && self.settings.auto_lock_minutes > 0
        {
            let timeout = Duration::from_secs(self.settings.auto_lock_minutes * 60);
            if self.last_activity.elapsed() >= timeout {
                self.trigger_lock("notifications.vaultAutoLocked");
            } else {
                ctx.request_repaint_after(Duration::from_secs(5));
            }
        }

        // Periodic GitHub release check (3s after launch, then every 6 hours)
        if !self.initial_update_check_done && self.startup_time.elapsed() >= Duration::from_secs(3)
        {
            self.initial_update_check_done = true;
            self.trigger_update_check(true, ctx);
        } else if self.initial_update_check_done
            && self.last_update_check.elapsed() >= Duration::from_secs(6 * 60 * 60)
        {
            self.trigger_update_check(true, ctx);
        }

        // Expire toasts
        let now = Instant::now();
        self.toasts.retain(|t| t.expires_at > now);
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
    }

    fn render_toasts(&self, ctx: &egui::Context, p: &ResolvedPalette) {
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::new("toast_notifications"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -16.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    for toast in &self.toasts {
                        let (dot, dot_color) = match toast.variant {
                            ToastVariant::Success => ("✓", p.success),
                            ToastVariant::Error => ("!", p.danger),
                            ToastVariant::Info => ("i", p.accent_light),
                        };
                        Frame::new()
                            .fill(p.panel_bg)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 9))
                            .shadow(egui::Shadow {
                                offset: [0, 6],
                                blur: 18,
                                spread: 0,
                                color: Color32::from_black_alpha(120),
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(dot).strong().color(dot_color));
                                    ui.label(
                                        RichText::new(&toast.text).small().color(p.text_primary),
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
            });
    }
}

impl eframe::App for FerriVaultApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply --minimized / start_minimized once on startup
        if !self.applied_initial_visibility {
            self.applied_initial_visibility = true;
            if self.start_minimized {
                self.hide_to_tray(ctx);
            }
        }

        // Intercept OS close requests (Alt+F4, taskbar close) when close_to_tray is enabled
        if ctx.input(|i| i.viewport().close_requested())
            && self.settings.close_to_tray
            && !self.allow_quit
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        }

        self.process_tray_actions(ctx);
        self.process_background_events(ctx);
        self.handle_shortcuts(ctx);
        self.handle_inactivity_and_timers(ctx);

        if self.theme_dirty {
            self.current_theme()
                .apply_to_egui(ctx, Some(self.active_sizing));
            self.theme_dirty = false;
        }

        let palette = self.current_palette();

        // Frameless resize edges + Custom application titlebar
        handle_window_resize_borders(ctx);
        if show_custom_titlebar(ctx, &self.i18n.t("app.name"), &palette)
            == TitlebarAction::CloseRequested
        {
            if self.settings.close_to_tray {
                self.hide_to_tray(ctx);
            } else {
                self.allow_quit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }

        // Main screen routing: Login -> Lock -> Unlocked Vault
        if !self.auth_status.is_logged_in {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(palette.app_bg))
                .show(ctx, |ui| {
                    match show_login_view(ui, &mut self.login_form, &self.i18n, &palette) {
                        LoginAction::None => {}
                        LoginAction::OpenSettings => self.settings_modal.is_open = true,
                        LoginAction::ChangeLanguage(code) => self.change_language(&code),
                        LoginAction::BrowseKdbx { save_mode } => {
                            if let Some(path) = pick_kdbx_file(save_mode, false) {
                                self.login_form.kdbx_path = path;
                            }
                        }
                        LoginAction::BrowseKeyfile => {
                            if let Some(path) = pick_kdbx_file(false, true) {
                                self.login_form.kdbx_keyfile_path = path;
                            }
                        }
                        LoginAction::SubmitBitwarden => {
                            if self.login_form.email.trim().is_empty()
                                || self.login_form.master_password.is_empty()
                                || (self.login_form.region
                                    == crate::api::endpoints::ServerRegion::SelfHosted
                                    && self.login_form.custom_server_url.trim().is_empty())
                            {
                                self.login_form.error_text =
                                    Some(self.i18n.t("errors.validationRequired"));
                            } else {
                                self.login_form.error_text = None;
                                self.login_form.is_loading = true;
                                let payload = LoginPayload {
                                    email: self.login_form.email.trim().to_string(),
                                    master_password: self.login_form.master_password.clone(),
                                    region: self.login_form.region.clone(),
                                    custom_server_url: (self.login_form.region
                                        == crate::api::endpoints::ServerRegion::SelfHosted)
                                        .then(|| {
                                            self.login_form.custom_server_url.trim().to_string()
                                        }),
                                    two_factor_code: None,
                                    new_device_otp: None,
                                };
                                let state = Arc::clone(&self.state);
                                let tx = self.event_tx.clone();
                                let ctx_c = ctx.clone();
                                self.runtime.spawn(async move {
                                    let res = login(payload, &state).await;
                                    let _ = tx.send(AppEvent::LoginFinished(res));
                                    ctx_c.request_repaint();
                                });
                            }
                        }
                        LoginAction::SubmitVerification => {
                            let code = self.login_form.verification_code.trim().to_string();
                            if code.is_empty() {
                                self.login_form.error_text =
                                    Some(self.i18n.t("errors.validationRequired"));
                            } else {
                                self.login_form.error_text = None;
                                self.login_form.is_loading = true;
                                let step = self.login_form.step;
                                let payload = LoginPayload {
                                    email: self.login_form.email.trim().to_string(),
                                    master_password: self.login_form.master_password.clone(),
                                    region: self.login_form.region.clone(),
                                    custom_server_url: (self.login_form.region
                                        == crate::api::endpoints::ServerRegion::SelfHosted)
                                        .then(|| {
                                            self.login_form.custom_server_url.trim().to_string()
                                        }),
                                    two_factor_code: (step == LoginStep::TwoFactor)
                                        .then_some(code.clone()),
                                    new_device_otp: (step == LoginStep::NewDevice).then_some(code),
                                };
                                let state = Arc::clone(&self.state);
                                let tx = self.event_tx.clone();
                                let ctx_c = ctx.clone();
                                self.runtime.spawn(async move {
                                    let res = login(payload, &state).await;
                                    let _ = tx.send(AppEvent::LoginFinished(res));
                                    ctx_c.request_repaint();
                                });
                            }
                        }
                        LoginAction::SubmitKeePass => {
                            if self.login_form.kdbx_path.trim().is_empty()
                                || (self.login_form.master_password.is_empty()
                                    && self.login_form.kdbx_keyfile_path.trim().is_empty())
                            {
                                self.login_form.error_text =
                                    Some(self.i18n.t("errors.validationRequired"));
                            } else {
                                self.login_form.error_text = None;
                                self.login_form.is_loading = true;
                                let create = self.login_form.keepass_mode == KeePassMode::Create;
                                let payload = KeePassPayload {
                                    path: self.login_form.kdbx_path.trim().to_string(),
                                    master_password: self.login_form.master_password.clone(),
                                    keyfile_path: (!self
                                        .login_form
                                        .kdbx_keyfile_path
                                        .trim()
                                        .is_empty())
                                    .then(|| self.login_form.kdbx_keyfile_path.trim().to_string()),
                                };
                                let state = Arc::clone(&self.state);
                                let tx = self.event_tx.clone();
                                let ctx_c = ctx.clone();
                                self.runtime.spawn(async move {
                                    let res = if create {
                                        create_kdbx(payload, &state).await
                                    } else {
                                        open_kdbx(payload, &state).await
                                    };
                                    let _ = tx.send(AppEvent::KeePassFinished(res));
                                    ctx_c.request_repaint();
                                });
                            }
                        }
                    }
                });
        } else if self.auth_status.is_locked {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(palette.app_bg))
                .show(ctx, |ui| {
                    match show_lock_view(
                        ui,
                        &mut self.lock_form,
                        self.auth_status.provider,
                        self.auth_status.email.as_deref(),
                        self.auth_status.kdbx_path.as_deref(),
                        &self.i18n,
                        &palette,
                    ) {
                        LockAction::None => {}
                        LockAction::OpenSettings => self.settings_modal.is_open = true,
                        LockAction::Logout => self.trigger_logout(),
                        LockAction::Unlock => {
                            if self.lock_form.master_password.is_empty()
                                && self.auth_status.provider != VaultProvider::KeePass
                            {
                                self.lock_form.error_text =
                                    Some(self.i18n.t("errors.validationRequired"));
                            } else {
                                self.lock_form.error_text = None;
                                self.lock_form.is_loading = true;
                                let pw = self.lock_form.master_password.clone();
                                let state = Arc::clone(&self.state);
                                let tx = self.event_tx.clone();
                                let ctx_c = ctx.clone();
                                self.runtime.spawn(async move {
                                    let res = unlock_vault(pw, &state).await;
                                    let _ = tx.send(AppEvent::UnlockFinished(res));
                                    ctx_c.request_repaint();
                                });
                            }
                        }
                    }
                });
        } else {
            // 3-column Vault Layout: Sidebar | CipherList | CipherDetail / CipherForm
            let email_display = self
                .auth_status
                .email
                .clone()
                .unwrap_or_else(|| "FerriVault".to_string());

            egui::SidePanel::left("vault_sidebar")
                .exact_width(palette.sizing.sidebar_width_px)
                .resizable(false)
                .frame(Frame::new().fill(palette.panel_bg))
                .show(ctx, |ui| {
                    match show_sidebar(
                        ui,
                        &mut self.sidebar_state,
                        &email_display,
                        &self.ciphers,
                        &self.folders,
                        &self.organizations,
                        &self.collections,
                        &self.vault_scope,
                        &self.filter,
                        self.is_syncing,
                        &self.i18n,
                        &palette,
                    ) {
                        SidebarAction::None => {}
                        SidebarAction::SelectScope(scope) => {
                            self.vault_scope = scope;
                            let scoped: Vec<&CipherView> = self
                                .ciphers
                                .iter()
                                .filter(|c| is_cipher_in_scope(c, &self.vault_scope))
                                .collect();
                            if !scoped
                                .iter()
                                .any(|c| Some(c.id.as_str()) == self.selected_cipher_id.as_deref())
                            {
                                self.selected_cipher_id = scoped
                                    .iter()
                                    .find(|c| c.deleted_date.as_deref().is_none_or(str::is_empty))
                                    .map(|c| c.id.clone());
                            }
                            self.editing_form = None;
                        }
                        SidebarAction::SelectFilter(f) => {
                            self.filter = f;
                            self.editing_form = None;
                        }
                        SidebarAction::CreateFolder(name) => {
                            let state = Arc::clone(&self.state);
                            let tx = self.event_tx.clone();
                            let ctx_c = ctx.clone();
                            self.runtime.spawn(async move {
                                let res = save_folder(None, &name, &state).await;
                                let _ = tx.send(AppEvent::SaveFolderFinished(res));
                                ctx_c.request_repaint();
                            });
                        }
                        SidebarAction::RequestDeleteFolder(folder) => {
                            self.sidebar_state.pending_delete_folder = Some(folder);
                        }
                        SidebarAction::OpenGenerator => self.generator_modal.open(false),
                        SidebarAction::SyncVault => self.trigger_sync(ctx),
                        SidebarAction::OpenSettings => self.settings_modal.is_open = true,
                        SidebarAction::LockVault => self.trigger_lock("notifications.vaultLocked"),
                        SidebarAction::Logout => self.trigger_logout(),
                    }
                });

            egui::SidePanel::left("vault_cipher_list")
                .exact_width(palette.sizing.list_width_px)
                .resizable(false)
                .frame(Frame::new().fill(palette.app_bg))
                .show(ctx, |ui| {
                    match show_cipher_list(
                        ui,
                        &self.ciphers,
                        &self.organizations,
                        &self.vault_scope,
                        &self.filter,
                        &mut self.search_query,
                        &mut self.focus_search,
                        self.selected_cipher_id.as_deref(),
                        self.settings.show_favicons,
                        &self.server_url,
                        &self.favicons,
                        &self.i18n,
                        &palette,
                    ) {
                        CipherListAction::None => {}
                        CipherListAction::SelectCipher(id) => {
                            self.selected_cipher_id = Some(id);
                            self.editing_form = None;
                        }
                        CipherListAction::StartCreateCipher => self.start_create_cipher(),
                    }
                });

            egui::CentralPanel::default()
                .frame(Frame::new().fill(palette.app_bg))
                .show(ctx, |ui| {
                    if let Some(mut form) = self.editing_form.take() {
                        let form_action = show_cipher_form(
                            ui,
                            &mut form,
                            &self.folders,
                            &self.organizations,
                            &self.collections,
                            &self.i18n,
                            &palette,
                        );
                        match form_action {
                            CipherFormAction::None => {
                                self.editing_form = Some(form);
                            }
                            CipherFormAction::Cancel => {
                                // Discards draft
                            }
                            CipherFormAction::OpenGeneratorForPassword => {
                                self.editing_form = Some(form);
                                self.generator_modal.open(true);
                            }
                            CipherFormAction::Save => {
                                if form.cipher.name.trim().is_empty() {
                                    self.editing_form = Some(form);
                                    self.push_toast(
                                        self.i18n.t("errors.validationRequired"),
                                        ToastVariant::Error,
                                    );
                                } else {
                                    form.is_saving = true;
                                    let cipher_to_save = form.cipher.clone();
                                    self.editing_form = Some(form);
                                    let state = Arc::clone(&self.state);
                                    let tx = self.event_tx.clone();
                                    let ctx_c = ctx.clone();
                                    self.runtime.spawn(async move {
                                        let res = save_cipher(cipher_to_save, &state).await;
                                        let _ =
                                            tx.send(AppEvent::SaveCipherFinished(Box::new(res)));
                                        ctx_c.request_repaint();
                                    });
                                }
                            }
                        }
                    } else {
                        let selected_cipher = self
                            .selected_cipher_id
                            .as_deref()
                            .and_then(|id| self.ciphers.iter().find(|c| c.id == id))
                            .cloned();

                        match show_cipher_detail(
                            ui,
                            &mut self.detail_state,
                            selected_cipher.as_ref(),
                            &self.folders,
                            &self.organizations,
                            &self.collections,
                            self.settings.show_favicons,
                            &self.server_url,
                            &self.favicons,
                            &self.i18n,
                            &palette,
                        ) {
                            CipherDetailAction::None => {}
                            CipherDetailAction::StartEdit(cipher) => {
                                self.editing_form = Some(CipherFormState {
                                    cipher: *cipher,
                                    is_creating: false,
                                    show_password: false,
                                    show_cvv: false,
                                    is_saving: false,
                                });
                            }
                            CipherDetailAction::RequestSoftDelete => {
                                self.detail_state.confirming_soft_delete = true;
                            }
                            CipherDetailAction::RequestPermanentDelete => {
                                self.detail_state.confirming_perm_delete = true;
                            }
                            CipherDetailAction::Restore(id) => {
                                let state = Arc::clone(&self.state);
                                let tx = self.event_tx.clone();
                                let ctx_c = ctx.clone();
                                self.runtime.spawn(async move {
                                    let res = restore_cipher(&id, &state).await;
                                    let _ = tx.send(AppEvent::RestoreCipherFinished(res));
                                    ctx_c.request_repaint();
                                });
                            }
                            CipherDetailAction::CopyField { label, value } => {
                                self.trigger_copy(label, value, ctx);
                            }
                            CipherDetailAction::OpenExternalUrl(url) => {
                                if let Err(err) = open_external_url(&url) {
                                    self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                                }
                            }
                        }
                    }
                });

            // Confirmation Dialogs: Soft Delete / Permanent Delete / Delete Folder
            if self.detail_state.confirming_soft_delete {
                if let Some(cipher) = self
                    .selected_cipher_id
                    .as_deref()
                    .and_then(|id| self.ciphers.iter().find(|c| c.id == id))
                    .cloned()
                {
                    let desc = self
                        .i18n
                        .t_args("vault.confirmMoveToTrash", &[("name", &cipher.name)]);
                    match show_confirm_dialog(
                        ctx,
                        "confirm_soft_delete",
                        &self.i18n.t("vault.deleteItemTitle"),
                        &desc,
                        None,
                        &self.i18n.t("vault.moveToTrash"),
                        &self.i18n.t("common.cancel"),
                        self.is_deleting,
                        &palette,
                    ) {
                        ConfirmOutcome::Confirmed => {
                            self.is_deleting = true;
                            let id = cipher.id;
                            let state = Arc::clone(&self.state);
                            let tx = self.event_tx.clone();
                            let ctx_c = ctx.clone();
                            self.runtime.spawn(async move {
                                let res = delete_cipher(&id, &state).await;
                                let _ = tx.send(AppEvent::DeleteCipherFinished(res));
                                ctx_c.request_repaint();
                            });
                        }
                        ConfirmOutcome::Cancelled => {
                            self.detail_state.confirming_soft_delete = false;
                        }
                        ConfirmOutcome::None => {}
                    }
                }
            }

            if self.detail_state.confirming_perm_delete {
                if let Some(cipher) = self
                    .selected_cipher_id
                    .as_deref()
                    .and_then(|id| self.ciphers.iter().find(|c| c.id == id))
                    .cloned()
                {
                    let desc = self.i18n.t_args(
                        "vault.confirmPermanentDeleteNamed",
                        &[("name", &cipher.name)],
                    );
                    match show_confirm_dialog(
                        ctx,
                        "confirm_perm_delete",
                        &self.i18n.t("vault.permanentDeleteTitle"),
                        &desc,
                        None,
                        &self.i18n.t("vault.permanentDelete"),
                        &self.i18n.t("common.cancel"),
                        self.is_deleting,
                        &palette,
                    ) {
                        ConfirmOutcome::Confirmed => {
                            self.is_deleting = true;
                            let id = cipher.id;
                            let state = Arc::clone(&self.state);
                            let tx = self.event_tx.clone();
                            let ctx_c = ctx.clone();
                            self.runtime.spawn(async move {
                                let res = permanent_delete_cipher(&id, &state).await.map(|()| id);
                                let _ = tx.send(AppEvent::PermanentDeleteFinished(res));
                                ctx_c.request_repaint();
                            });
                        }
                        ConfirmOutcome::Cancelled => {
                            self.detail_state.confirming_perm_delete = false;
                        }
                        ConfirmOutcome::None => {}
                    }
                }
            }

            if let Some(folder) = self.sidebar_state.pending_delete_folder.clone() {
                let count = self
                    .ciphers
                    .iter()
                    .filter(|c| {
                        c.deleted_date.as_deref().is_none_or(str::is_empty)
                            && c.folder_id.as_deref() == Some(folder.id.as_str())
                    })
                    .count();
                let warn = if count > 0 {
                    let count_str = count.to_string();
                    Some(self.i18n.t_args(
                        "sidebar.deleteFolderNonEmptyWarning",
                        &[("count", &count_str)],
                    ))
                } else {
                    None
                };
                let desc = self
                    .i18n
                    .t_args("sidebar.deleteFolderConfirm", &[("name", &folder.name)]);
                match show_confirm_dialog(
                    ctx,
                    "confirm_delete_folder",
                    &self.i18n.t("sidebar.deleteFolderTitle"),
                    &desc,
                    warn.as_deref(),
                    &self.i18n.t("common.delete"),
                    &self.i18n.t("common.cancel"),
                    self.is_deleting,
                    &palette,
                ) {
                    ConfirmOutcome::Confirmed => {
                        self.is_deleting = true;
                        let id = folder.id;
                        let state = Arc::clone(&self.state);
                        let tx = self.event_tx.clone();
                        let ctx_c = ctx.clone();
                        self.runtime.spawn(async move {
                            let res = delete_folder(&id, &state).await.map(|()| id);
                            let _ = tx.send(AppEvent::DeleteFolderFinished(res));
                            ctx_c.request_repaint();
                        });
                    }
                    ConfirmOutcome::Cancelled => {
                        self.sidebar_state.pending_delete_folder = None;
                    }
                    ConfirmOutcome::None => {}
                }
            }
        }

        // Global Modals: Password Generator & Settings
        match show_generator_modal(ctx, &mut self.generator_modal, &self.i18n, &palette) {
            GeneratorAction::None => {}
            GeneratorAction::Close => {
                self.generator_modal.is_open = false;
            }
            GeneratorAction::CopyValue(val) => {
                let label = self.i18n.t("generator.typePassword");
                self.trigger_copy(label, val, ctx);
            }
            GeneratorAction::UsePassword(val) => {
                if let Some(form) = self.editing_form.as_mut() {
                    if let Some(login) = form.cipher.login.as_mut() {
                        login.password = Some(val);
                    }
                }
                self.generator_modal.is_open = false;
            }
        }

        match show_settings_modal(
            ctx,
            &mut self.settings_modal,
            &mut self.settings,
            &self.custom_themes,
            &mut self.active_sizing,
            &self.i18n,
            &palette,
        ) {
            SettingsAction::None => {}
            SettingsAction::Close => {
                self.settings_modal.is_open = false;
            }
            SettingsAction::PersistSettings => {
                self.persist_settings_async();
                if self.settings.show_favicons {
                    self.maybe_queue_favicons(ctx);
                }
            }
            SettingsAction::ChangeLanguage(code) => {
                self.change_language(&code);
            }
            SettingsAction::SelectTheme(theme_id) => {
                self.settings.active_theme_id = theme_id;
                let selected = self.current_theme();
                self.active_sizing = selected.sizing;
                self.theme_dirty = true;
                self.persist_settings_async();
            }
            SettingsAction::DeleteCustomTheme(theme_id) => {
                self.custom_themes.retain(|t| t.id != theme_id);
                if self.settings.active_theme_id == theme_id {
                    self.settings.active_theme_id = "ferrivault-dark".to_string();
                }
                self.settings.custom_themes_json =
                    serde_json::to_string(&self.custom_themes).unwrap_or_else(|_| "[]".into());
                self.theme_dirty = true;
                self.persist_settings_async();
            }
            SettingsAction::ExportThemeTemplate => {
                let mut base = self.current_theme();
                base.sizing = self.active_sizing;
                let json = generate_theme_template_json(&base);
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Save Theme Template (.json)")
                    .set_file_name("ferrivault-theme-template.json")
                    .add_filter("JSON theme", &["json"])
                    .save_file()
                {
                    if std::fs::write(&path, json).is_ok() {
                        self.push_toast(
                            self.i18n.t("settings.themeTemplateDownloaded"),
                            ToastVariant::Info,
                        );
                    }
                }
            }
            SettingsAction::ImportCustomTheme => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Import Custom Theme (.json)")
                    .add_filter("JSON theme", &["json"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path)
                        .ok()
                        .and_then(|raw| parse_and_validate_theme_json(&raw).ok())
                    {
                        Some(imported) => {
                            let name = imported.name.clone();
                            self.settings.active_theme_id = imported.id.clone();
                            self.active_sizing = imported.sizing;
                            self.custom_themes.retain(|t| t.id != imported.id);
                            self.custom_themes.push(imported);
                            self.settings.custom_themes_json =
                                serde_json::to_string(&self.custom_themes)
                                    .unwrap_or_else(|_| "[]".into());
                            self.theme_dirty = true;
                            self.persist_settings_async();
                            self.push_toast(
                                self.i18n
                                    .t_args("settings.themeImportSuccess", &[("name", &name)]),
                                ToastVariant::Success,
                            );
                        }
                        None => {
                            self.push_toast(
                                self.i18n.t("settings.themeImportError"),
                                ToastVariant::Error,
                            );
                        }
                    }
                }
            }
            SettingsAction::SizingChanged(sizing) => {
                self.active_sizing = sizing.clamped();
                self.theme_dirty = true;
            }
            SettingsAction::ResetSizing => {
                self.active_sizing = ThemeSizing::default();
                self.theme_dirty = true;
            }
            SettingsAction::CheckForUpdates => {
                self.trigger_update_check(false, ctx);
            }
            SettingsAction::OpenUrl(url) => {
                if let Err(err) = open_external_url(&url) {
                    self.push_toast(self.i18n.t_error(&err), ToastVariant::Error);
                }
            }
        }

        self.render_toasts(ctx, &palette);
    }
}

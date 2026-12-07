//! Native OS system tray integration powered by `tray-icon` (pure Rust KSNI/D-Bus on Linux,
//! Win32 on Windows, Cocoa on macOS) with live localized menu updates.

use std::sync::mpsc::Sender;

use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::error::AppError;
use crate::i18n::I18n;

/// Events emitted by the OS system tray icon or context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleWindow,
    OpenGenerator,
    SyncVault,
    LockVault,
    Quit,
}

/// Localized labels used to construct the native OS system tray menu.
#[derive(Debug, Clone)]
pub struct TrayMenuLabels {
    pub show_window: String,
    pub open_generator: String,
    pub sync_vault: String,
    pub lock_vault: String,
    pub quit: String,
}

impl TrayMenuLabels {
    /// Builds tray labels from the active [`I18n`] translation dictionary.
    pub fn from_i18n(i18n: &I18n) -> Self {
        Self {
            show_window: i18n.t("tray.showWindow"),
            open_generator: i18n.t("tray.openGenerator"),
            sync_vault: i18n.t("tray.syncVault"),
            lock_vault: i18n.t("tray.lockVault"),
            quit: i18n.t("tray.quit"),
        }
    }
}

/// Manages the live [`TrayIcon`] handle and supports dynamic relocalization.
pub struct SystemTray {
    tray_icon: TrayIcon,
}

fn load_tray_icon() -> Result<Icon, AppError> {
    let png_bytes = include_bytes!("../assets/icons/32x32.png");
    let decoded = image::load_from_memory(png_bytes)
        .map_err(|e| AppError::Internal(format!("Failed to decode tray icon PNG: {e}")))?
        .into_rgba8();
    let (width, height) = decoded.dimensions();
    Icon::from_rgba(decoded.into_raw(), width, height)
        .map_err(|e| AppError::Internal(format!("Failed to create tray icon buffer: {e}")))
}

fn build_menu(labels: &TrayMenuLabels) -> Result<Menu, AppError> {
    let menu = Menu::new();

    let show_item = MenuItem::with_id("tray_show_hide", &labels.show_window, true, None);
    let sep1 = PredefinedMenuItem::separator();
    let gen_item = MenuItem::with_id("tray_generator", &labels.open_generator, true, None);
    let sync_item = MenuItem::with_id("tray_sync", &labels.sync_vault, true, None);
    let lock_item = MenuItem::with_id("tray_lock", &labels.lock_vault, true, None);
    let sep2 = PredefinedMenuItem::separator();
    let quit_item = MenuItem::with_id("tray_quit", &labels.quit, true, None);

    menu.append_items(&[
        &show_item, &sep1, &gen_item, &sync_item, &lock_item, &sep2, &quit_item,
    ])
    .map_err(|e| AppError::Internal(format!("Failed to assemble tray menu: {e}")))?;

    Ok(menu)
}

impl SystemTray {
    /// Initializes the OS system tray icon and registers event handlers that forward
    /// actions to `tx` and wake up the `egui` event loop via `ctx`.
    pub fn init(
        labels: &TrayMenuLabels,
        tx: Sender<TrayAction>,
        ctx: egui::Context,
    ) -> Result<Self, AppError> {
        let icon = load_tray_icon()?;
        let menu = build_menu(labels)?;

        let tx_icon = tx.clone();
        let ctx_icon = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = tx_icon.send(TrayAction::ToggleWindow);
                ctx_icon.request_repaint();
            }
        }));

        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = match event.id.as_ref() {
                "tray_show_hide" => Some(TrayAction::ToggleWindow),
                "tray_generator" => Some(TrayAction::OpenGenerator),
                "tray_sync" => Some(TrayAction::SyncVault),
                "tray_lock" => Some(TrayAction::LockVault),
                "tray_quit" => Some(TrayAction::Quit),
                _ => None,
            };
            if let Some(act) = action {
                let _ = tx.send(act);
                ctx.request_repaint();
            }
        }));

        let builder = TrayIconBuilder::new()
            .with_id("ferrivault")
            .with_tooltip("FerriVault — Bitwarden, Vaultwarden & KeePass")
            .with_menu(Box::new(menu))
            .with_icon(icon);

        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_title("FerriVault");

        let tray_icon = builder
            .build()
            .map_err(|e| AppError::Internal(format!("Failed to build system tray icon: {e}")))?;

        Ok(Self { tray_icon })
    }

    /// Rebuilds the system tray context menu with newly localized labels.
    pub fn update_labels(&self, labels: &TrayMenuLabels) -> Result<(), AppError> {
        let menu = build_menu(labels)?;
        self.tray_icon.set_menu(Some(Box::new(menu)));
        Ok(())
    }
}

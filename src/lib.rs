//! FerriVault pure-Rust desktop & CLI library entrypoint.
//!
//! Supports Bitwarden (Official US/EU), self-hosted Vaultwarden, and local KeePass (`.kdbx`)
//! databases with a native `eframe`/`egui` GUI, system tray integration, and fast CLI mode.

pub mod api;
pub mod autostart;
pub mod cli;
pub mod crypto;
pub mod error;
pub mod i18n;
pub mod keepass;
pub mod models;
pub mod services;
pub mod state;
pub mod tray;
pub mod ui;

use std::sync::Arc;

use crate::state::AppState;
use crate::ui::FerriVaultApp;

/// Ensures that on Linux (especially Wayland compositors such as KDE KWin and GNOME Mutter,
/// which resolve taskbar icons from `.desktop` entries matching the Wayland `app_id`),
/// `~/.local/share` has the FerriVault icon and `.desktop` metadata installed.
#[cfg(target_os = "linux")]
fn ensure_linux_desktop_icon() {
    use std::path::PathBuf;

    let data_home = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|h| PathBuf::from(h).join(".local").join("share"))
        });

    let Some(base_dir) = data_home else {
        return;
    };

    let icon_dir = base_dir
        .join("icons")
        .join("hicolor")
        .join("128x128")
        .join("apps");
    let apps_dir = base_dir.join("applications");

    let _ = std::fs::create_dir_all(&icon_dir);
    let _ = std::fs::create_dir_all(&apps_dir);

    let icon_bytes = include_bytes!("../assets/icons/128x128.png");
    let icon_path = icon_dir.join("ferrivault.png");
    let _ = std::fs::write(&icon_path, icon_bytes);
    let _ = std::fs::write(icon_dir.join("app.ferrivault.desktop.png"), icon_bytes);

    let icon_path_str = icon_path.to_string_lossy();
    let exec_path = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ferrivault".to_string());

    let desktop_contents = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=FerriVault\n\
         Comment=Secure Pure-Rust Client for Bitwarden, Vaultwarden & KeePass\n\
         Exec=\"{exec_path}\"\n\
         Icon={icon_path_str}\n\
         Terminal=false\n\
         Categories=Utility;Security;\n\
         StartupWMClass=ferrivault\n"
    );

    let _ = std::fs::write(apps_dir.join("ferrivault.desktop"), &desktop_contents);
    let _ = std::fs::write(
        apps_dir.join("app.ferrivault.desktop.desktop"),
        &desktop_contents,
    );
}

fn load_window_icon() -> Option<egui::IconData> {
    let png_bytes = include_bytes!("../assets/icons/128x128.png");
    let decoded = image::load_from_memory(png_bytes).ok()?.into_rgba8();
    let (width, height) = decoded.dimensions();
    Some(egui::IconData {
        rgba: decoded.into_raw(),
        width,
        height,
    })
}

/// Runs FerriVault in CLI mode if a CLI subcommand was supplied, or launches the
/// pure-Rust `eframe`/`egui` desktop GUI.
pub fn run() {
    if let Some(exit_code) = crate::cli::maybe_run_cli() {
        std::process::exit(exit_code);
    }

    #[cfg(target_os = "linux")]
    ensure_linux_desktop_icon();

    let start_minimized_arg = std::env::args().any(|arg| arg == "--minimized");

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Failed to initialize async runtime: {err}");
            std::process::exit(1);
        }
    };

    let rt_handle = runtime.handle().clone();
    let app_state = Arc::new(AppState::new());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FerriVault")
        .with_app_id("ferrivault")
        .with_decorations(false)
        .with_inner_size([1160.0, 760.0])
        .with_min_inner_size([880.0, 580.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    // Prefer X11/XWayland on Linux when `DISPLAY` is available so hiding/restoring the window
    // to/from the system tray (`Visible(false)`/`Visible(true)`) and frameless window controls
    // work reliably on compositors like KDE Plasma and GNOME.
    #[cfg(target_os = "linux")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = {
        let has_x11_display = std::env::var("DISPLAY")
            .ok()
            .is_some_and(|d| !d.trim().is_empty());
        if has_x11_display {
            Some(Box::new(|builder| {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }))
        } else {
            None
        }
    };

    #[cfg(not(target_os = "linux"))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let native_options = eframe::NativeOptions {
        viewport,
        event_loop_builder,
        ..Default::default()
    };

    let result = eframe::run_native(
        "FerriVault",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(FerriVaultApp::new(
                cc,
                Arc::clone(&app_state),
                rt_handle.clone(),
                start_minimized_arg,
            )))
        }),
    );

    if let Err(err) = result {
        eprintln!("Error while running FerriVault GUI: {err}");
        std::process::exit(1);
    }
}

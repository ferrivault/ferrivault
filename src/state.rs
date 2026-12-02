//! Thread-safe application state holding active session metadata, zeroizable
//! cryptographic keys, encrypted vault cache, and user preferences.

use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::api::{endpoints::ServerEndpoints, sync::SyncResponse};
use crate::crypto::{kdf::KdfParams, keys::SymmetricCryptoKey};
use crate::models::{cipher::CipherView, folder::FolderView};

fn default_true() -> bool {
    true
}

fn default_theme_id() -> String {
    "ferrivault-dark".to_string()
}

/// User preferences managed in backend state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// Active UI language code (`"en"`, `"es"`, `"ca"`, etc.).
    pub locale: String,
    /// Seconds before automatically clearing copied secrets from the OS clipboard (`0` = never).
    pub clipboard_clear_seconds: u64,
    /// Minutes of inactivity before locking the vault (`0` = never).
    pub auto_lock_minutes: u64,
    /// Whether closing the main window minimizes FerriVault to the system tray instead of quitting.
    pub close_to_tray: bool,
    /// Whether to display website favicons for Login items in the vault list and detail view.
    #[serde(default = "default_true")]
    pub show_favicons: bool,
    /// Active UI theme identifier (built-in or custom uploaded theme).
    #[serde(default = "default_theme_id")]
    pub active_theme_id: String,
    /// Serialized JSON array of user-uploaded custom themes persisted on disk.
    #[serde(default)]
    pub custom_themes_json: String,
    /// Whether FerriVault should automatically launch on OS startup.
    #[serde(default)]
    pub launch_at_startup: bool,
    /// Whether FerriVault should start minimized in the system tray.
    #[serde(default)]
    pub start_minimized: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            locale: "en".to_string(),
            clipboard_clear_seconds: 30,
            auto_lock_minutes: 15,
            close_to_tray: true,
            show_favicons: true,
            active_theme_id: default_theme_id(),
            custom_themes_json: "[]".to_string(),
            launch_at_startup: false,
            start_minimized: false,
        }
    }
}

/// Organization vault summary exposed to the React frontend.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationView {
    pub id: String,
    pub name: String,
}

/// Decrypted organization collection DTO exposed to the React frontend.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionView {
    pub id: String,
    pub organization_id: String,
    pub name: String,
}

/// Complete decrypted vault snapshot sent to the React frontend.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSnapshot {
    pub email: String,
    pub server_url: String,
    pub ciphers: Vec<CipherView>,
    pub folders: Vec<FolderView>,
    pub organizations: Vec<OrganizationView>,
    pub collections: Vec<CollectionView>,
}

/// Active vault backend provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum VaultProvider {
    #[default]
    Bitwarden,
    KeePass,
}

/// Session state that survives locking (encrypted tokens & KDF params or KeePass file path),
/// while `vault_key`, `kdbx_password`, `kdbx_db`, and `decrypted_snapshot` are wiped (`None`) whenever locked.
pub struct SessionData {
    pub provider: VaultProvider,
    pub email: String,
    pub endpoints: ServerEndpoints,
    pub kdf_params: KdfParams,
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Encrypted user symmetric key (`EncString`), retained while locked so the user can
    /// unlock offline with their Master Password without re-authenticating unless needed.
    pub protected_symmetric_key: String,
    /// Last synced encrypted response so unlocking can re-decrypt immediately.
    pub last_encrypted_sync: Option<SyncResponse>,
    /// Active 64-byte vault `SymmetricCryptoKey` (wiped via `ZeroizeOnDrop` when locked).
    pub vault_key: Option<SymmetricCryptoKey>,
    /// Path to the active KeePass `.kdbx` file (when `provider == VaultProvider::KeePass`).
    pub kdbx_path: Option<PathBuf>,
    /// Optional path to a KeePass keyfile.
    pub kdbx_keyfile_path: Option<PathBuf>,
    /// Active KeePass master password in memory (wiped via `Zeroize` when locked).
    pub kdbx_password: Option<zeroize::Zeroizing<String>>,
    /// Decrypted KeePass database in memory (cleared when locked).
    pub kdbx_db: Option<crate::keepass::KeePassDatabase>,
    /// Cached decrypted vault items (cleared when locked).
    pub decrypted_snapshot: Option<VaultSnapshot>,
}

impl SessionData {
    /// Returns whether the active session is currently unlocked.
    pub fn is_unlocked(&self) -> bool {
        match self.provider {
            VaultProvider::Bitwarden => self.vault_key.is_some(),
            VaultProvider::KeePass => self.kdbx_db.is_some(),
        }
    }

    /// Locks the session by dropping keys/passwords/databases (zeroizing sensitive memory)
    /// and clearing the decrypted vault snapshot from RAM.
    pub fn lock(&mut self) {
        self.vault_key = None;
        self.kdbx_password = None;
        self.kdbx_db = None;
        self.decrypted_snapshot = None;
    }
}

/// Authentication status summary returned to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub is_logged_in: bool,
    pub is_locked: bool,
    pub provider: VaultProvider,
    pub email: Option<String>,
    pub server_url: Option<String>,
    pub kdbx_path: Option<String>,
}

/// Encrypted session metadata persisted on disk so the device stays registered
/// and a locked session survives application restarts (plaintext keys are NEVER stored).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedSession {
    #[serde(default)]
    pub provider: VaultProvider,
    pub email: String,
    pub endpoints: ServerEndpoints,
    pub kdf_params: KdfParams,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub protected_symmetric_key: String,
    #[serde(default)]
    pub kdbx_path: Option<PathBuf>,
    #[serde(default)]
    pub kdbx_keyfile_path: Option<PathBuf>,
}

/// On-disk state persisted in `~/.config/ferrivault/state.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedAppState {
    pub device_id: String,
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub session: Option<PersistedSession>,
    #[serde(default)]
    pub two_factor_tokens: HashMap<String, String>,
}

fn state_file_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("ferrivault").join("state.json");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".config")
                .join("ferrivault")
                .join("state.json");
        }
    }
    PathBuf::from("/tmp/ferrivault-state.json")
}

fn load_or_init_persisted_state() -> PersistedAppState {
    let path = state_file_path();
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<PersistedAppState>(&raw) {
            if !parsed.device_id.trim().is_empty() {
                return parsed;
            }
        }
    }

    let fresh = PersistedAppState {
        device_id: Uuid::new_v4().to_string(),
        settings: AppSettings::default(),
        session: None,
        two_factor_tokens: HashMap::new(),
    };
    write_persisted_state(&fresh);
    fresh
}

fn write_persisted_state(state: &PersistedAppState) {
    let path = state_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write(&path, json);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
}

/// Shared application state accessed by the desktop GUI, system tray, and CLI.
pub struct AppState {
    pub http_client: Client,
    pub device_id: String,
    pub session: RwLock<Option<SessionData>>,
    pub settings: RwLock<AppSettings>,
    pub two_factor_tokens: RwLock<HashMap<String, String>>,
    /// Atomic flag mirrored from `settings.close_to_tray` for synchronous window close interception.
    pub close_to_tray_enabled: AtomicBool,
}

impl AppState {
    /// Initializes `AppState`, restoring the persistent `device_id`, settings, and locked session.
    pub fn new() -> Self {
        let persisted = load_or_init_persisted_state();

        let mut default_headers = reqwest::header::HeaderMap::new();
        default_headers.insert(
            "Bitwarden-Client-Name",
            reqwest::header::HeaderValue::from_static("desktop"),
        );
        default_headers.insert(
            "Bitwarden-Client-Version",
            reqwest::header::HeaderValue::from_static("2026.10.0"),
        );
        default_headers.insert(
            "Device-Type",
            reqwest::header::HeaderValue::from_static("8"),
        );

        let http_client = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) Bitwarden/2026.10.0")
            .default_headers(default_headers)
            .build()
            .unwrap_or_else(|_| Client::new());

        let initial_session = persisted.session.map(|ps| SessionData {
            provider: ps.provider,
            email: ps.email,
            endpoints: ps.endpoints,
            kdf_params: ps.kdf_params,
            access_token: ps.access_token,
            refresh_token: ps.refresh_token,
            protected_symmetric_key: ps.protected_symmetric_key,
            last_encrypted_sync: None,
            vault_key: None,
            kdbx_path: ps.kdbx_path,
            kdbx_keyfile_path: ps.kdbx_keyfile_path,
            kdbx_password: None,
            kdbx_db: None,
            decrypted_snapshot: None,
        });

        let close_to_tray = persisted.settings.close_to_tray;

        Self {
            http_client,
            device_id: persisted.device_id,
            session: RwLock::new(initial_session),
            settings: RwLock::new(persisted.settings),
            two_factor_tokens: RwLock::new(persisted.two_factor_tokens),
            close_to_tray_enabled: AtomicBool::new(close_to_tray),
        }
    }

    /// Saves the current `device_id`, `settings`, `two_factor_tokens`, and locked session metadata to disk.
    pub async fn persist(&self) {
        let session_guard = self.session.read().await;
        let settings_guard = self.settings.read().await;
        let tf_guard = self.two_factor_tokens.read().await;

        let persisted_session = session_guard.as_ref().map(|s| PersistedSession {
            provider: s.provider,
            email: s.email.clone(),
            endpoints: s.endpoints.clone(),
            kdf_params: s.kdf_params.clone(),
            access_token: s.access_token.clone(),
            refresh_token: s.refresh_token.clone(),
            protected_symmetric_key: s.protected_symmetric_key.clone(),
            kdbx_path: s.kdbx_path.clone(),
            kdbx_keyfile_path: s.kdbx_keyfile_path.clone(),
        });

        let disk_state = PersistedAppState {
            device_id: self.device_id.clone(),
            settings: settings_guard.clone(),
            session: persisted_session,
            two_factor_tokens: tf_guard.clone(),
        };
        write_persisted_state(&disk_state);
    }

    /// Returns whether close-to-tray is currently enabled.
    pub fn should_close_to_tray(&self) -> bool {
        self.close_to_tray_enabled.load(Ordering::Relaxed)
    }

    /// Updates the atomic close-to-tray flag.
    pub fn set_close_to_tray(&self, enabled: bool) {
        self.close_to_tray_enabled.store(enabled, Ordering::Relaxed);
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

# Architecture Overview

FerriVault is a **single-binary, 100% pure-Rust** desktop and CLI password manager. Both the GPU-rendered native GUI (`eframe`/`egui`) and the terminal CLI share the exact same domain services, state management, and RustCrypto engine—with no embedded browser engine or JavaScript runtime.

---

## 1. High-Level Component Diagram

```text
+-----------------------------------------------------------------------+
|                       FerriVault Single Binary                        |
|                                                                       |
|  +-------------------------------+   +-----------------------------+  |
|  |   Desktop GUI (src/ui/*.rs)   |   |   Terminal CLI (src/cli.rs) |  |
|  |  eframe / egui + Frameless    |   |   clap subcommands + JSON   |  |
|  |  Titlebar + 8 Live Themes     |   |   scripting & TOTP output   |  |
|  +---------------+---------------+   +--------------+--------------+  |
|                  |                                  |                 |
|                  +----------------+-----------------+                 |
|                                   |                                   |
|  +--------------------------------v--------------------------------+  |
|  |              Shared Services Layer (src/services/)              |  |
|  |           auth.rs   |   vault.rs   |   tools.rs   | settings.rs |  |
|  +-------+------------------------+------------------------+-------+  |
|          |                        |                        |          |
|  +-------v--------+      +--------v--------+      +--------v-------+  |
|  |   AppState     |      | Crypto & KeePass|      |   API Client   |  |
|  | (Zeroize Keys, |      | (KDF, EncString,|      | (reqwest +     |  |
|  |  Vault Cache)  |      |  KDBX3/4, TOTP) |      |  rustls-tls)   |  |
|  +----------------+      +-----------------+      +----------------+  |
+-----------------------------------------------------------------------+
```

---

## 2. Desktop UI Layer (`src/ui/`)

- **Root App (`src/ui/mod.rs`)**:
  - Hosts `FerriVaultApp`, renders the custom frameless titlebar (drag, double-click maximize/restore, minimize, close-to-tray, 6px edge resize handles), polls background async results, handles global keyboard shortcuts (`Ctrl+K`, `Ctrl+N`, `Ctrl+G`, `Ctrl+R`, `Ctrl+L`, `Ctrl+,`), and routes between:
    1. Not signed in → `login.rs` (Bitwarden US/EU/Self-Hosted & local KeePass `.kdbx`)
    2. Signed in & locked → `lock.rs`
    3. Signed in & unlocked → 3-pane vault workspace (`sidebar.rs`, `cipher_list.rs`, `cipher_detail.rs`) plus modal dialogs (`cipher_form.rs`, `generator.rs`, `settings.rs`).
- **Theming (`src/ui/theme.rs`)**:
  - Provides 8 built-in dark and light themes, custom JSON theme import/export validation, and live layout sizing sliders (font size, border radius, sidebar width, list width).

---

## 3. Core & Services Layer (`src/`)

- **`state.rs` (`AppState` & `SessionData`)**:
  - Shared across GUI, tray, and CLI via `Arc<AppState>` and protected by `tokio::sync::RwLock`.
  - Retains encrypted session metadata (`access_token`, `protected_symmetric_key`, `last_encrypted_sync`) when locked so the user can unlock offline/locally without re-authenticating against `/identity/connect/token`.
  - Immediately drops and zeroizes `vault_key` (`SymmetricCryptoKey`) and clears `decrypted_snapshot` when locking.
- **`api/`**:
  - `endpoints.rs`: Normalizes URLs for Bitwarden Official US (`vault.bitwarden.com`), Official EU (`vault.bitwarden.eu`), and custom self-hosted Vaultwarden servers.
  - `auth.rs`, `sync.rs`, `ciphers.rs`: Implements HTTP communication with Bitwarden/Vaultwarden REST endpoints using `reqwest` with `rustls-tls`.
- **`keepass/`**:
  - Full native reader/writer for local KeePass `KDBX 3.1` and `4.x` databases (`kdbx.rs`, `stream_cipher.rs`, `xml.rs`).
- **`tray.rs`**:
  - Registers the native OS system tray icon (`tray-icon`, using KSNI on Linux) and updates localized menu labels dynamically whenever the user switches language.

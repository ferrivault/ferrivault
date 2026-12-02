# AGENTS.md — FerriVault Architecture & Engineering Guidelines

## 1. Project Overview

**FerriVault** is a fast, secure, cross-platform desktop and CLI password manager for **Bitwarden**, **Vaultwarden** (self-hosted), and local **KeePass (`.kdbx`)** databases, built in **100% pure Rust** (`eframe` / `egui`).

### Core Objectives
- **Security First**: All cryptographic operations, master key derivation, vault decryption/encryption, KeePass KDBX 3.1/4.x handling, TOTP generation, and clipboard clearing occur strictly inside compiled Rust memory with zero browser engine or JavaScript runtime. Sensitive key material is zeroized on drop (`zeroize::ZeroizeOnDrop`).
- **Multi-Provider Support**:
  - Official Bitwarden servers (`bitwarden.com`, `bitwarden.eu`) and self-hosted instances (Vaultwarden / custom URLs).
  - Local offline **KeePass (`.kdbx`)** databases (`KDBX 3.1` and `4.x`, Argon2id/Argon2d, AES-256/ChaCha20, optional keyfile).
- **Complete Vault Capabilities**:
  - Cipher types: **Login** (username, password, URIs, TOTP), **Secure Note**, **Card**, and **Identity**.
  - Organization: **Personal & Organization Vaults**, **Folders**, **Favorites**, **Trash** (soft delete / restore / permanent delete), custom fields, password history, and instant search/filtering.
  - Tools: **Password & Passphrase Generator** (OS CSPRNG + EFF Diceware), built-in **TOTP (2FA)** live code generator with countdown progress bar, and **Clipboard Auto-Clear**.
- **Native Desktop UX & System Tray**: Custom frameless window titlebar (drag, double-click maximize/restore, edge resize), native OS file pickers (`rfd`), native OS system tray icon (`tray-icon` + KSNI on Linux) with localized context menu, configurable close-to-tray, OS autostart, 8 built-in themes + custom JSON themes, and live typography/layout sizing sliders.
- **Same-Binary CLI Mode**: Full terminal subcommands (`login`, `unlock`, `lock`, `sync`, `list`, `get`, `totp`, `generate`, etc.) without initializing the GUI.
- **Extensible Internationalization (i18n)**: Built-in support for **English (`en`)**, **Spanish (`es`)**, and **Catalan (`ca`)**, embedded at compile time with automated key-parity tests in `cargo test`.

---

## 2. Language & Localization Policy

> **CRITICAL RULE**:
> - **All code, identifiers, types, git commit messages, documentation, and inline comments (`//`, `///`, `/** */`) MUST be written in English.**
> - **Never hardcode user-facing strings in UI views or error messages shown directly to users.** All user-facing text must go through `src/i18n.rs` using structured translation keys in `locales/*.json`.

### Supported Locales
- `en`: English (Fallback & reference locale)
- `es`: Español (Castilian Spanish)
- `ca`: Català (Catalan)

### Adding a New Language
1. Copy `locales/en.json` to `locales/<locale_code>.json`.
2. Translate all string values in the new JSON file (preserving `{{placeholder}}` tokens).
3. Embed and register the locale in `src/i18n.rs` (`SUPPORTED_LOCALES`).
4. Run `cargo test` to verify 100% key parity against `locales/en.json`.

---

## 3. Technology Stack

- **Language**: 100% Pure Rust (Edition 2021, MSRV `1.90`)
- **Desktop GUI**: `eframe` / `egui` (`0.31`, glow/OpenGL GPU renderer, custom frameless titlebar)
- **Async Runtime & HTTP**: `tokio`, `reqwest` (`rustls-tls`, `json`)
- **Cryptography**:
  - KDF: `pbkdf2`, `argon2`, `sha2`, `hmac`, `hkdf`
  - Symmetric Encryption: `aes`, `cbc`, `chacha20`, `salsa20`, `twofish`, `flate2` (Bitwarden `EncString` Type `2` and KeePass KDBX 3.1/4.x)
  - Asymmetric Encryption: `rsa` (account & organization keypairs)
  - CSPRNG & Memory Safety: `rand`, `zeroize`, `subtle`
- **TOTP**: Custom RFC 6238 / RFC 4226 implementation (`hmac` + `sha1`/`sha2`)
- **Desktop Integration**: `tray-icon` (with KSNI on Linux), `arboard` (clipboard), `rfd` (native file dialogs), `open` (launch URIs), `clap` (CLI)
- **Error Handling**: `thiserror` for structured domain errors (`AppError`)

---

## 4. Directory Structure

```text
ferrivault/
├── AGENTS.md                   # AI Agent & developer guidelines (this file)
├── Cargo.toml                  # Single pure-Rust crate manifest
├── Makefile                    # Common build, lint, test, and benchmark targets
├── README.md                   # Project documentation (in English)
├── assets/icons/               # Application and tray icons
├── doc/                        # Technical documentation
├── landing/                    # Static project landing page (HTML/CSS/JS)
├── locales/                    # Embedded JSON translation dictionaries
│   ├── en.json                 # English (source of truth)
│   ├── es.json                 # Spanish (Castellano)
│   └── ca.json                 # Catalan (Català)
├── scripts/                    # Utility & memory benchmark scripts
└── src/                        # 100% Pure-Rust application source
    ├── main.rs                 # Entry point (CLI vs Desktop GUI dispatch)
    ├── lib.rs                  # Public crate exports & desktop bootstrap
    ├── cli.rs                  # Clap-based terminal CLI commands
    ├── error.rs                # Unified AppError enum using thiserror
    ├── state.rs                # Thread-safe AppState (session, keys, settings, cache)
    ├── i18n.rs                 # Compile-time embedded JSON localization engine
    ├── tray.rs                 # Native system tray icon & localized context menu
    ├── autostart.rs            # Cross-platform OS autostart (XDG, Windows, macOS)
    ├── api/                    # Bitwarden / Vaultwarden REST API client
    │   ├── endpoints.rs        # Server URL resolution (Official US/EU & Self-Hosted)
    │   ├── auth.rs             # /identity/accounts/prelogin & /identity/connect/token
    │   ├── sync.rs             # /api/sync full vault synchronization
    │   └── ciphers.rs          # /api/ciphers & /api/folders CRUD endpoints
    ├── crypto/                 # Bitwarden & shared cryptographic primitives
    │   ├── kdf.rs              # PBKDF2-SHA256 & Argon2id derivation + HKDF stretching
    │   ├── enc_string.rs       # Bitwarden EncString parser & AES-256-CBC-HMAC-SHA256
    │   ├── keys.rs             # MasterKey & SymmetricCryptoKey Zeroize wrappers
    │   ├── totp.rs             # RFC 6238 TOTP generator & otpauth:// parser
    │   └── generator.rs        # CSPRNG password & EFF Diceware passphrase generator
    ├── keepass/                # Native KeePass KDBX 3.1 / 4.x engine
    │   ├── kdbx.rs             # Binary KDBX container reader/writer
    │   ├── stream_cipher.rs    # Inner Salsa20 & ChaCha20 protected value cipher
    │   └── xml.rs              # KeePass XML payload parser & serializer
    ├── models/                 # Domain & API data structures
    │   ├── cipher.rs           # Encrypted & decrypted Cipher models
    │   └── folder.rs           # Encrypted & decrypted Folder models
    ├── services/               # Business logic layer shared by GUI and CLI
    │   ├── auth.rs             # Login, unlock, lock, logout, KeePass open/create
    │   ├── vault.rs            # Sync, CRUD, folders, trash, favorites
    │   ├── tools.rs            # TOTP, generator, clipboard auto-clear
    │   └── settings.rs         # Preferences, themes, autostart, update checker
    └── ui/                     # Native egui / eframe desktop views
        ├── mod.rs              # Root FerriVaultApp, frameless titlebar, tray/events
        ├── theme.rs            # 8 built-in themes, custom JSON validation & sizing
        ├── widgets.rs          # Shared inputs, icons, favicons, masked fields
        ├── login.rs            # Bitwarden / Vaultwarden & KeePass login view
        ├── lock.rs             # Vault lock screen
        ├── sidebar.rs          # Vault tree, types, folders, lock/logout footer
        ├── cipher_list.rs      # Instant search bar & virtualized item list
        ├── cipher_detail.rs    # Decrypted item details, live TOTP, copy actions
        ├── cipher_form.rs      # Create/edit modal for Login/Note/Card/Identity
        ├── generator.rs        # Password & Diceware passphrase generator modal
        └── settings.rs         # Multi-tab preferences modal
```

---

## 5. Engineering & Coding Standards

1. **No Panics in Production**: Never use `.unwrap()` or `.expect()` in services, UI, crypto modules, or API clients. Always return `Result<T, AppError>` or handle missing values safely.
2. **Memory Hygiene**: Any struct holding raw cryptographic keys (`MasterKey`, `SymmetricCryptoKey`) must derive or implement `zeroize::Zeroize` and `zeroize::ZeroizeOnDrop`. Locking the vault must explicitly clear in-memory keys and decrypted vault snapshots.
3. **Borrowing over Cloning**: Prefer `&str` and `&[u8]` in function signatures over owned `String` or `Vec<u8>`.
4. **Zero Hardcoded UI Text**: Every label, button, placeholder, tooltip, and status message in `src/ui/` must go through `i18n::t(...)`.
5. **Security in UI**:
   - Password, CVV, and secret fields must be masked by default with an explicit toggle to reveal.
   - Copying sensitive fields must invoke `services::tools::copy_to_clipboard`, which schedules an automatic clipboard wipe after the configured timeout if the clipboard contents still match.
6. **Clippy & Formatting**: Keep code clean under `cargo fmt -- --check` and `cargo clippy --lib --bins -- -D warnings`.
7. **Documentation**: Document public modules, structs, and functions with `///` doc comments in English.

---

## 6. Verification Checklist Before Committing
- [ ] `cargo fmt -- --check` passes cleanly.
- [ ] `cargo clippy --lib --bins -- -D warnings` passes with zero warnings.
- [ ] `cargo test` passes (including `en.json`, `es.json`, and `ca.json` 100% key parity).
- [ ] `cargo build` succeeds with zero warnings.
- [ ] All comments, docstrings, and documentation are in English.

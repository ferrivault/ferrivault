# FerriVault

**FerriVault** is a fast, memory-safe, cross-platform **pure-Rust** desktop & CLI client for **Bitwarden** (`bitwarden.com`, `bitwarden.eu`), self-hosted **Vaultwarden** servers, and local **KeePass (`.kdbx`)** databases, built with **eframe / egui** and **RustCrypto** — with zero WebView, Electron, or Node.js overhead.

---

## Key Features

- **100% Pure Rust GUI & Cryptographic Engine (`egui` + `RustCrypto`)**:
  - Native GPU-accelerated desktop interface with minimal RAM footprint and fast startup.
  - Master Key derivation via **PBKDF2-HMAC-SHA256** (`kdf = 0`) and **Argon2id** (`kdf = 1`).
  - Key stretching via **HKDF-Expand (SHA-256)** (`"enc"` + `"mac"`).
  - Full Bitwarden `EncString` (`Type 2`: **AES-256-CBC** + constant-time **HMAC-SHA256** verification) and RSA organization key decryption.
  - Automatic memory wiping (`zeroize::ZeroizeOnDrop`) when locking the vault.
- **Bitwarden, Vaultwarden & KeePass (`.kdbx`) Support**:
  - Connect to Bitwarden Official US, Bitwarden Official EU, or any self-hosted **Vaultwarden** / Bitwarden instance (including 2FA and New Device OTP verification).
  - Open, edit, and create local **KeePass KDBX 3.1 / 4.x** databases with master password and optional keyfile.
- **Complete Vault Capabilities**:
  - **Cipher Types**: Login (Username, Password, multiple URIs, TOTP), Secure Note, Card, and Identity, plus Custom Fields (Text & Hidden) and Password History.
  - **Organization**: Personal Vault, Organization Vaults, Collections, Folders, Favorites, Trash (soft delete, restore, permanent delete), and real-time search.
- **Built-in Security Tools & CLI Mode**:
  - Live **TOTP (RFC 6238)** 2FA code generator with visual countdown bar.
  - **CSPRNG Password & Diceware Passphrase Generator** with configurable character sets and word lists.
  - **Clipboard Auto-Clear**: Automatically wipes copied secrets from the OS clipboard after a configurable timeout (default: 30 seconds).
  - **CLI Mode**: Run `ferrivault status`, `login`, `sync`, `list`, `get`, `totp`, `generate`, `lock`, or `logout` directly in your terminal without launching the GUI.
- **Themes, Native System Tray & Multi-Language (i18n)**:
  - 8 built-in color themes (7 dark + 1 light), custom JSON theme import/export, and live typography/layout sizing sliders.
  - Persistent native OS system tray icon (`ksni`/D-Bus on Linux, native on Windows & macOS) with localized menu, close-to-tray, and OS startup launch.
  - Ships with complete translations for **English (`en`)**, **Spanish (`es`)**, and **Catalan (`ca`)** in `locales/`.

---

## Adding a New Translation (Community Guide)

All user-facing text is stored in JSON dictionaries located in `locales/`.

1. Copy `locales/en.json` to `locales/<locale_code>.json` (for example, `fr.json` or `de.json`).
2. Translate all values while preserving keys and `{{interpolation}}` placeholders.
3. Register the locale metadata and `include_str!` entry in `src/i18n.rs`.
4. Verify 100% key parity with:
   ```bash
   cargo test
   ```

---

## Development & Building

### Prerequisites
- **Rust** (`1.81+`) and Cargo

### Commands (via `Makefile`)

```bash
# Show all available Make targets
make help

# Launch the pure-Rust desktop application in debug mode
make dev

# Run all checks (formatting, Clippy, and all unit + i18n parity tests)
make check

# Build optimized release binary (target/release/ferrivault)
make build
```

---

## License

Copyright (C) 2026 Victor Guardiola

This program is free software: you can redistribute it and/or modify it under the terms of the **GNU General Public License v3.0** as published by the Free Software Foundation. See the [`LICENSE`](./LICENSE) file for the full license text.

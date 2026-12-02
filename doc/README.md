# FerriVault Documentation

Welcome to the technical documentation for **FerriVault**, a cross-platform desktop and CLI password manager for Bitwarden, Vaultwarden, and local KeePass (`.kdbx`) databases built in 100% pure Rust.

## Documentation Index

1. **[Architecture Overview](./architecture.md)**
   - Overview of the single-binary pure-Rust architecture (`eframe`/`egui` desktop UI, shared `services/` layer, `AppState` lifecycle, system tray, and CLI mode).
2. **[Cryptography & Security Model](./cryptography.md)**
   - Detailed specification of Bitwarden key derivation (`PBKDF2-HMAC-SHA256`, `Argon2id`), `HKDF-Expand` key stretching, `EncString` (`AES-256-CBC` + `HMAC-SHA256`), KeePass KDBX 3.1/4.x encryption, memory zeroization (`zeroize`), and automatic clipboard clearing.
3. **[Internationalization & Localization Guide (i18n)](./i18n.md)**
   - How the embedded multi-language system works (`en`, `es`, `ca`), how the native OS system tray menu stays synchronized with the active language, and step-by-step instructions for adding new languages.
4. **[Development & Build Guide](./development.md)**
   - System prerequisites, `Makefile` commands reference, testing workflows, and linting standards.

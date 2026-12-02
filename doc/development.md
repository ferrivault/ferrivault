# Development & Build Guide

This document describes the prerequisites, `Makefile` targets, and verification workflows for developing and packaging **FerriVault**.

---

## 1. System Prerequisites

- **Rust Toolchain**: `rustc` and `cargo` (`1.90+`, Edition 2021)
- **Linux System Libraries** (for OpenGL/X11/Wayland rendering & D-Bus tray — no WebKitGTK or Node.js required):
  - Debian / Ubuntu:
    ```bash
    sudo apt update
    sudo apt install -y build-essential pkg-config libssl-dev \
      libxkbcommon-dev libwayland-dev libx11-dev libxcb-shape0-dev libxcb-xfixes0-dev
    ```
  - Fedora:
    ```bash
    sudo dnf install gcc pkgconf-pkg-config openssl-devel \
      libxkbcommon-devel wayland-devel libX11-devel libxcb-devel
    ```
  - Arch Linux:
    ```bash
    sudo pacman -S --needed base-devel pkgconf openssl \
      libxkbcommon wayland libx11 libxcb
    ```

---

## 2. Makefile Workflow Reference

All common operations are available through the root `Makefile`:

| Command | Description |
| :--- | :--- |
| `make help` | Show all available Make targets and descriptions |
| `make setup` | Prefetch Rust crate dependencies (`cargo fetch`) |
| `make dev` | Run the pure-Rust desktop app in debug mode (`cargo run`) |
| `make build` | Build optimized release binary (`target/release/ferrivault`) |
| `make build-debug` | Build debug binary (`target/debug/ferrivault`) |
| `make test` | Run all Rust unit tests (crypto, KeePass, themes, and i18n key parity) |
| `make lint` | Run `cargo clippy --lib --bins -- -D warnings` |
| `make fmt` | Format all Rust code using `cargo fmt` |
| `make fmt-check` | Verify formatting without modifying files |
| `make check` | Full pre-commit verification (`fmt-check` + `lint` + `test`) |
| `make memory` | Measure RAM (USS/PSS/RSS) of running FerriVault vs Bitwarden |
| `make clean` | Clean Cargo build artifacts (`target/`) |

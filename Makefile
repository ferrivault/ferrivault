# ==============================================================================
# FerriVault — Pure-Rust Project Makefile
# ==============================================================================

.DEFAULT_GOAL := help

CARGO := cargo

.PHONY: help setup dev run build build-debug test lint fmt fmt-check check memory clean

## Display all available Make targets
help:
	@echo ""
	@echo "FerriVault (Pure Rust) — Available Commands:"
	@echo "----------------------------------------------------------------------"
	@echo "  make setup           Prefetch Rust crate dependencies"
	@echo "  make dev             Run the pure-Rust desktop app in debug mode"
	@echo "  make build           Build optimized release binary (target/release/ferrivault)"
	@echo "  make build-debug     Build debug binary (target/debug/ferrivault)"
	@echo "  make test            Run all unit tests (crypto, KeePass, themes, i18n parity)"
	@echo "  make lint            Run Clippy with warnings denied"
	@echo "  make fmt             Format Rust code with rustfmt"
	@echo "  make fmt-check       Check Rust formatting without modifying files"
	@echo "  make check           Run full verification suite (fmt-check + lint + test)"
	@echo "  make memory          Measure RAM (USS/PSS/RSS) of FerriVault vs Bitwarden"
	@echo "  make clean           Remove Cargo build artifacts (target/)"
	@echo ""

## Prefetch Rust crates
setup:
	$(CARGO) fetch

## Launch the pure-Rust desktop application in debug mode
dev: run

run:
	$(CARGO) run

## Build optimized release desktop & CLI binary
build:
	$(CARGO) build --release

## Build debug binary
build-debug:
	$(CARGO) build

## Run all automated Rust tests (including i18n locale parity tests)
test:
	$(CARGO) test

## Run Clippy with warnings denied
lint:
	$(CARGO) clippy --lib --bins -- -D warnings

## Format Rust source files
fmt:
	$(CARGO) fmt

## Verify Rust code formatting
fmt-check:
	$(CARGO) fmt -- --check

## Run the complete pre-commit verification suite
check: fmt-check lint test

## Measure RAM consumption (USS, PSS, RSS) of running FerriVault and Bitwarden processes
memory:
	@./scripts/bench-memory.sh

## Clean Rust build outputs
clean:
	$(CARGO) clean

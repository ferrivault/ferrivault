## Summary

<!-- Describe what this PR does and why it is needed. -->

## Related Issue

<!-- Link the issue this PR addresses, e.g. Closes #123 -->

## Type of Change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Breaking change (fix or feature that would cause existing functionality to change)
- [ ] UI / Theme / Localization update
- [ ] Documentation / CI / Refactor

## Testing & Verification

<!-- Describe how you tested these changes (e.g. Bitwarden US/EU, self-hosted Vaultwarden, KeePass .kdbx, Linux, Windows, macOS). -->

## Checklist

- [ ] `cargo fmt -- --check` passes
- [ ] `cargo clippy --lib --bins -- -D warnings` passes
- [ ] `cargo test` passes (including i18n locale parity tests for `en.json`, `es.json`, and `ca.json`)
- [ ] No `.unwrap()` / `.expect()` introduced in production Rust code
- [ ] No hardcoded user-facing strings in UI views (all text uses `i18n::t(...)`)
- [ ] All code, comments, and docstrings are written in English

## Screenshots (if applicable)

<!-- Add before/after screenshots for UI changes. -->

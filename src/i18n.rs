//! Embedded internationalization (i18n) engine supporting English (`en`), Spanish (`es`),
//! and Catalan (`ca`) with dot-path lookup, `{{placeholder}}` interpolation, and automatic
//! English fallback.

use std::collections::HashMap;

use serde_json::Value;

/// Static metadata describing a supported UI language.
#[derive(Debug, Clone, Copy)]
pub struct LocaleInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub native_name: &'static str,
}

/// All languages bundled with FerriVault.
pub const SUPPORTED_LOCALES: &[LocaleInfo] = &[
    LocaleInfo {
        code: "en",
        name: "English",
        native_name: "English",
    },
    LocaleInfo {
        code: "es",
        name: "Spanish",
        native_name: "Español",
    },
    LocaleInfo {
        code: "ca",
        name: "Catalan",
        native_name: "Català",
    },
];

const EN_JSON: &str = include_str!("../locales/en.json");
const ES_JSON: &str = include_str!("../locales/es.json");
const CA_JSON: &str = include_str!("../locales/ca.json");

fn flatten_json(value: &Value, prefix: &str, out: &mut HashMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let next_key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json(v, &next_key, out);
            }
        }
        Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        _ => {}
    }
}

fn parse_locale_map(raw_json: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(val) = serde_json::from_str::<Value>(raw_json) {
        flatten_json(&val, "", &mut map);
    }
    map
}

/// Runtime translation store with active locale and English fallback.
#[derive(Debug, Clone)]
pub struct I18n {
    active_locale: String,
    catalogs: HashMap<&'static str, HashMap<String, String>>,
}

impl I18n {
    /// Loads all bundled locale JSON dictionaries and selects `initial_locale` (falling back to `"en"`).
    pub fn new(initial_locale: &str) -> Self {
        let mut catalogs = HashMap::new();
        catalogs.insert("en", parse_locale_map(EN_JSON));
        catalogs.insert("es", parse_locale_map(ES_JSON));
        catalogs.insert("ca", parse_locale_map(CA_JSON));

        let active_locale = if catalogs.contains_key(initial_locale) {
            initial_locale.to_string()
        } else {
            "en".to_string()
        };

        Self {
            active_locale,
            catalogs,
        }
    }

    /// Returns the active locale code (`"en"`, `"es"`, `"ca"`).
    pub fn locale(&self) -> &str {
        &self.active_locale
    }

    /// Switches the active locale if supported, otherwise falls back to `"en"`.
    pub fn set_locale(&mut self, code: &str) {
        if self.catalogs.contains_key(code) {
            self.active_locale = code.to_string();
        } else {
            self.active_locale = "en".to_string();
        }
    }

    /// Looks up a translation key in the active locale, falling back to `"en"` and finally the key itself.
    pub fn t(&self, key: &str) -> String {
        if let Some(catalog) = self.catalogs.get(self.active_locale.as_str()) {
            if let Some(val) = catalog.get(key) {
                return val.clone();
            }
        }
        if let Some(en) = self.catalogs.get("en") {
            if let Some(val) = en.get(key) {
                return val.clone();
            }
        }
        key.to_string()
    }

    /// Looks up a translation key and replaces `{{name}}` placeholders with provided values.
    pub fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut text = self.t(key);
        for (name, val) in args {
            let token = format!("{{{{{name}}}}}");
            text = text.replace(&token, val);
        }
        text
    }

    /// Formats a backend [`crate::error::AppError`] using its `i18n_key()` and technical message.
    pub fn t_error(&self, err: &crate::error::AppError) -> String {
        let msg = err.to_string();
        self.t_args(err.i18n_key(), &[("message", &msg)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn collect_keys(raw_json: &str) -> BTreeSet<String> {
        parse_locale_map(raw_json).into_keys().collect()
    }

    #[test]
    fn all_locales_have_exact_key_parity_with_english() {
        let en_keys = collect_keys(EN_JSON);
        assert!(!en_keys.is_empty(), "English locale must not be empty");

        for (code, raw) in [("es", ES_JSON), ("ca", CA_JSON)] {
            let keys = collect_keys(raw);
            let missing: Vec<_> = en_keys.difference(&keys).cloned().collect();
            let extra: Vec<_> = keys.difference(&en_keys).cloned().collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "Locale '{code}' mismatch: missing={missing:?}, extra={extra:?}"
            );
        }
    }

    #[test]
    fn interpolation_replaces_placeholders() {
        let i18n = I18n::new("en");
        let rendered = i18n.t_args("notifications.copied", &[("field", "Password")]);
        assert_eq!(rendered, "Password copied to clipboard");
    }

    #[test]
    fn switches_language_and_falls_back_gracefully() {
        let mut i18n = I18n::new("es");
        assert_eq!(i18n.locale(), "es");
        assert_eq!(i18n.t("common.save"), "Guardar");

        i18n.set_locale("ca");
        assert_eq!(i18n.t("common.save"), "Desa");

        i18n.set_locale("unknown");
        assert_eq!(i18n.locale(), "en");
        assert_eq!(i18n.t("common.save"), "Save");
    }
}

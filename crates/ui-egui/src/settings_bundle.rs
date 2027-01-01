//! Tinta Office: export and import of the app's settings, to restore them after a reinstall.
//!
//! The file is the suite's settings bundle (`format: craft-settings`, the same envelope the
//! craft-libs `craft-settings` crate writes): `{"format","version","app","settings":{"ui","prefs"}}`.
//! `ui` is [`crate::UiState`] (appearance, language, keyboard shortcuts) and `prefs` the engine's
//! [`gridcraft_engine::Prefs`]. GridCraft keeps no passwords, sign-in tokens or keychain entries;
//! what is still left out is listed in [`EXCLUDED_UI`] and [`EXCLUDED_PREFS`]: file paths and
//! names of the person and the device's error-report id.

use gridcraft_engine::Prefs;
use serde_json::{Map, Value};

use crate::UiState;

pub const FORMAT: &str = "craft-settings";
pub const VERSION: u64 = 1;
pub const APP: &str = "gridcraft";
/// Largest bundle that is read.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

/// `UiState` keys that stay on this machine: the list of recently opened files.
pub const EXCLUDED_UI: &[&str] = &["recent"];
/// `Prefs` keys that stay on this machine: the person's name and this install's error-report id.
pub const EXCLUDED_PREFS: &[&str] = &["userName", "tintaReports"];

/// Why a file could not be imported.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NotSettings,
    OtherApp(String),
    Newer(u64),
    TooLarge,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotSettings => write!(f, "This is not a settings file."),
            Error::OtherApp(app) => write!(f, "This settings file is from another app ({app})."),
            Error::Newer(v) => write!(f, "This settings file is from a newer version of the app (format {v})."),
            Error::TooLarge => write!(f, "This file is too large to be a settings file."),
        }
    }
}

fn without(mut value: Value, excluded: &[&str]) -> Value {
    if let Some(map) = value.as_object_mut() {
        for key in excluded {
            map.remove(*key);
        }
    }
    value
}

/// The settings as a bundle file's text.
pub fn export(ui: &UiState, prefs: &Prefs) -> Result<String, serde_json::Error> {
    let settings = serde_json::json!({
        "ui": without(serde_json::to_value(ui)?, EXCLUDED_UI),
        "prefs": without(serde_json::to_value(prefs)?, EXCLUDED_PREFS),
    });
    let bundle = serde_json::json!({ "format": FORMAT, "version": VERSION, "app": APP, "settings": settings });
    serde_json::to_string_pretty(&bundle)
}

/// Lays the imported keys over `current`, one key at a time: a key the file lacks keeps its value,
/// and a key whose value does not fit (a file from an older or newer version, or edited by hand)
/// keeps its current value too, so one bad value never costs the rest. Returns how many keys were
/// not applied.
fn overlay<T: serde::Serialize + serde::de::DeserializeOwned + Clone>(current: &T, incoming: &Value, excluded: &[&str]) -> (T, usize) {
    let mut merged = serde_json::to_value(current).unwrap_or(Value::Null);
    let (Some(target), Some(source)) = (merged.as_object_mut(), incoming.as_object()) else { return (current.clone(), 0) };
    let mut skipped = 0;
    for (key, value) in source {
        if excluded.contains(&key.as_str()) || !target.contains_key(key) {
            continue;
        }
        let before = target.insert(key.clone(), value.clone());
        let fits = serde_json::from_value::<T>(Value::Object(target.clone())).is_ok();
        if !fits {
            skipped += 1;
            match before {
                Some(old) => target.insert(key.clone(), old),
                None => target.remove(key),
            };
        }
    }
    (serde_json::from_value(Value::Object(Map::from_iter(target.clone()))).unwrap_or_else(|_| current.clone()), skipped)
}

/// What an import changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Values in the file that did not fit and were left as they are.
    pub skipped: usize,
}

/// Reads a bundle and returns the settings with its values laid over the current ones.
pub fn import(current_ui: &UiState, current_prefs: &Prefs, text: &str) -> Result<(UiState, Prefs, Report), Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let bundle: Value = serde_json::from_str(text).map_err(|_| Error::NotSettings)?;
    if bundle.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(Error::NotSettings);
    }
    let app = bundle.get("app").and_then(Value::as_str).unwrap_or_default();
    if app != APP {
        return Err(Error::OtherApp(app.to_string()));
    }
    let version = bundle.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version > VERSION {
        return Err(Error::Newer(version));
    }
    let settings = bundle.get("settings").cloned().unwrap_or(Value::Null);
    let (ui, a) = overlay(current_ui, settings.get("ui").unwrap_or(&Value::Null), EXCLUDED_UI);
    let (prefs, b) = overlay(current_prefs, settings.get("prefs").unwrap_or(&Value::Null), EXCLUDED_PREFS);
    Ok((ui, prefs, Report { skipped: a + b }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(value: &Value, of: &str) -> Vec<String> {
        let mut k: Vec<String> = value["settings"][of].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
        k.sort();
        k
    }

    /// The file holds exactly these settings. A new `UiState` or `Prefs` field fails this test until
    /// somebody decides whether it may travel: nothing secret (a password, a sign-in token, a
    /// path, a name) may ever be added to the lists below.
    #[test]
    fn the_file_holds_the_reviewed_settings_and_nothing_personal() {
        let ui = UiState { recent: vec!["/home/ana/payroll-secret.xlsx".into()], ..Default::default() };
        let mut prefs = Prefs { user_name: "Ana Pérez".into(), ..Default::default() };
        prefs.tinta_reports.install_id = "0f0f0f0f-0f0f-0f0f-0f0f-0f0f0f0f0f0f".into();
        let text = export(&ui, &prefs).unwrap();
        for private in ["payroll-secret", "Ana", "0f0f0f0f"] {
            assert!(!text.contains(private), "{private} must not be exported");
        }
        let bundle: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(bundle["format"], FORMAT);
        assert_eq!(bundle["app"], APP);
        let reviewed_ui = [
            "animations",
            "autocomplete",
            "autosave",
            "dark",
            "editDirectlyInCells",
            "englishFunctionNames",
            "formulaBarExpanded",
            "formulaBarLines",
            "highlightActiveRow",
            "interfaceScale",
            "language",
            "ribbonCollapsed",
            "ribbonTab",
            "shortcuts",
            "statusBar",
            "systemTheme",
            "tintaLook",
            "useGetPivotData",
        ];
        let reviewed_prefs = [
            "accountingSymbolPosition",
            "autocomplete",
            "defaultAccountingCurrency",
            "defaultColumnWidth",
            "defaultFont",
            "defaultFontSize",
            "defaultZoom",
            "enterDirection",
            "formulaBar",
            "numberRegion",
            "r1c1",
            "recentFunctions",
            "sheetsInNewWorkbook",
            "statusBar",
            "tintaUpdates",
            "userDictionary",
        ];
        assert_eq!(keys(&bundle, "ui"), reviewed_ui);
        assert_eq!(keys(&bundle, "prefs"), reviewed_prefs);
    }

    #[test]
    fn a_roundtrip_restores_the_choices_and_keeps_what_stays_on_the_machine() {
        let mut ui = UiState { dark: !UiState::default().dark, ..Default::default() };
        ui.shortcuts.insert("home.bold".into(), "Mod+Shift+B".into());
        let prefs = Prefs { default_zoom: 130, ..Default::default() };
        let text = export(&ui, &prefs).unwrap();
        let fresh_ui = UiState { recent: vec!["/kept.xlsx".into()], ..Default::default() };
        let fresh_prefs = Prefs { user_name: "Kept".into(), ..Default::default() };
        let (got_ui, got_prefs, report) = import(&fresh_ui, &fresh_prefs, &text).unwrap();
        assert_eq!(got_ui.shortcuts.get("home.bold").map(String::as_str), Some("Mod+Shift+B"));
        assert_ne!(got_ui.dark, fresh_ui.dark);
        assert_eq!(got_prefs.default_zoom, 130);
        assert_eq!(got_ui.recent, fresh_ui.recent);
        assert_eq!(got_prefs.user_name, "Kept");
        assert_eq!(report.skipped, 0);
    }

    #[test]
    fn a_value_that_does_not_fit_costs_only_itself() {
        let text = r#"{"format":"craft-settings","version":1,"app":"gridcraft","settings":{"ui":{"statusBar":"banana","animations":false},"prefs":{"defaultZoom":150,"somethingNew":1}}}"#;
        let (ui, prefs, report) = import(&UiState::default(), &Prefs::default(), text).unwrap();
        assert!(ui.status_bar, "the bad value keeps the current one");
        assert!(!ui.animations, "its neighbour is applied");
        assert_eq!(prefs.default_zoom, 150);
        assert_eq!(report.skipped, 1);
    }

    #[test]
    fn files_that_are_not_for_this_app_are_refused() {
        let (ui, prefs) = (UiState::default(), Prefs::default());
        assert_eq!(import(&ui, &prefs, "not json").unwrap_err(), Error::NotSettings);
        assert_eq!(import(&ui, &prefs, r#"{"format":"other"}"#).unwrap_err(), Error::NotSettings);
        let other = r#"{"format":"craft-settings","version":1,"app":"wordcraft","settings":{}}"#;
        assert!(matches!(import(&ui, &prefs, other).unwrap_err(), Error::OtherApp(_)));
        let newer = r#"{"format":"craft-settings","version":99,"app":"gridcraft","settings":{}}"#;
        assert_eq!(import(&ui, &prefs, newer).unwrap_err(), Error::Newer(99));
    }

    /// A file written by version 1 of the format keeps loading: this text is frozen. If a change makes it fail, keep reading
    /// the old shape (or raise the version) instead of editing the text.
    #[test]
    fn a_file_written_by_version_one_still_loads() {
        let frozen =
            r#"{"format":"craft-settings","version":1,"app":"gridcraft","settings":{"ui":{"shortcuts":{"home.bold":"Mod+Shift+B"}},"prefs":{}}}"#;
        let (got, _, report) = import(&UiState::default(), &Prefs::default(), frozen).unwrap();
        assert_eq!(got.shortcuts.get("home.bold").map(String::as_str), Some("Mod+Shift+B"));
        assert_eq!(report.skipped, 0);
    }
}

//! File ▸ Options ▸ Keyboard shortcuts: change, remove and reset every shortcut, and export or
//! import the app's settings. The logic is in [`crate::user_keys`] and [`crate::settings_bundle`].

use egui::{Key, RichText, Ui};

use crate::user_keys::{self as keys, ACTIONS, Chord, FIXED};
use crate::{SheetApp, settings_bundle};

/// What the page remembers between frames.
#[derive(Default)]
pub(crate) struct State {
    /// The action waiting for a key press.
    recording: Option<&'static str>,
    /// A chord another action already has: (action being changed, chord, current owner).
    clash: Option<(&'static str, String, &'static str)>,
    filter: String,
    /// The last export or import result, shown under the buttons.
    status: Option<String>,
}

fn chord_of(app: &SheetApp, action: &keys::Action, mac: bool) -> String {
    keys::current(&app.ui.shortcuts, action, mac)
}

/// The key press this frame that can be a shortcut, as chord text.
fn pressed(ui: &Ui, mac: bool) -> Option<String> {
    let _ = mac;
    ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, physical_key, pressed: true, modifiers, repeat: false } => {
                Chord::of_press(*key, *physical_key, *modifiers).map(|c| (c, *key))
            }
            _ => None,
        })
    })
    .and_then(|(c, key)| if key == Key::Escape { Some(String::new()) } else { c.usable().then(|| c.text()) })
}

pub(crate) fn page(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    ui.label(RichText::new(lang.tr("Keyboard shortcuts")).strong().size(15.0));
    ui.add_space(6.0);
    ui.label(lang.tr("Click Change, then press the keys you want. Esc cancels."));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(lang.tr("Change keyboard shortcuts")).id_salt("gridcraft_keys_page").show(ui, |ui| {
        recording(app, ui, mac);
        ui.horizontal(|ui| {
            ui.label(lang.tr("Search"));
            ui.text_edit_singleline(&mut app.keys_ui.filter);
            if ui.add_enabled(!app.ui.shortcuts.is_empty(), egui::Button::new(lang.tr("Reset all"))).clicked() {
                app.ui.shortcuts.clear();
                app.keys_ui.clash = None;
            }
        });
        clash(app, ui, mac);
        let needle = app.keys_ui.filter.to_lowercase();
        let mut group = "";
        egui::Grid::new("gridcraft_keys_grid").num_columns(3).spacing([18.0, 6.0]).striped(true).show(ui, |ui| {
            for action in ACTIONS {
                let label = lang.tr(action.label);
                if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                    continue;
                }
                if action.group != group {
                    group = action.group;
                    ui.label(RichText::new(lang.tr(group)).strong());
                    ui.end_row();
                }
                row(app, ui, action, label, mac);
            }
            for (chords, what, why) in FIXED {
                ui.label(lang.tr(what));
                ui.label(keys::show(chords, mac));
                ui.label(RichText::new(lang.tr(why)).weak());
                ui.end_row();
            }
        });
    });
    ui.add_space(14.0);
    settings_files(app, ui);
}

fn recording(app: &mut SheetApp, ui: &Ui, mac: bool) {
    let Some(id) = app.keys_ui.recording else { return };
    let Some(chord) = pressed(ui, mac) else { return };
    app.keys_ui.recording = None;
    if chord.is_empty() {
        return;
    }
    match keys::owner(&app.ui.shortcuts, &chord, id, mac) {
        Some(other) => app.keys_ui.clash = Some((id, chord, other.id)),
        None => apply(app, id, &chord, mac),
    }
}

fn apply(app: &mut SheetApp, id: &str, chord: &str, mac: bool) {
    if let Err(e) = keys::set(&mut app.ui.shortcuts, id, chord, mac) {
        app.keys_ui.status = Some(e);
    }
}

fn clash(app: &mut SheetApp, ui: &mut Ui, mac: bool) {
    let lang = app.ui.language;
    let Some((id, chord, other)) = app.keys_ui.clash.clone() else { return };
    let name = |id: &str| keys::find(id).map(|a| lang.tr(a.label)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "⚠ {}",
                lang.tr("{key} already belongs to {action}.").replace("{key}", &keys::show(&chord, mac)).replace("{action}", name(other))
            ),
        );
        if ui.button(lang.tr("Use it here")).clicked() {
            apply(app, other, "", mac);
            apply(app, id, &chord, mac);
            app.keys_ui.clash = None;
        }
        if ui.button(lang.tr("Cancel")).clicked() {
            app.keys_ui.clash = None;
        }
    });
}

fn row(app: &mut SheetApp, ui: &mut Ui, action: &'static keys::Action, label: &str, mac: bool) {
    let lang = app.ui.language;
    let current = chord_of(app, action, mac);
    ui.label(label);
    let waiting = app.keys_ui.recording == Some(action.id);
    let text = if waiting {
        lang.tr("Press the new keys…").to_string()
    } else if current.is_empty() {
        lang.tr("No key").to_string()
    } else {
        keys::show(&current, mac)
    };
    ui.label(RichText::new(text).monospace());
    ui.horizontal(|ui| {
        let change = ui.button(lang.tr("Change"));
        change.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {label}", lang.tr("Change"))));
        if change.clicked() {
            app.keys_ui.recording = Some(action.id);
            app.keys_ui.clash = None;
        }
        if ui.add_enabled(!current.is_empty(), egui::Button::new(lang.tr("Remove"))).clicked() {
            apply(app, action.id, "", mac);
        }
        if ui.add_enabled(app.ui.shortcuts.contains_key(action.id), egui::Button::new(lang.tr("Reset"))).clicked() {
            app.ui.shortcuts.remove(action.id);
        }
    });
    ui.end_row();
}

/// Export and import of all settings.
fn settings_files(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    ui.label(RichText::new(lang.tr("Export and import settings")).strong().size(15.0));
    ui.add_space(4.0);
    ui.label(lang.tr(
        "Save your settings, including keyboard shortcuts, to a file and load them after reinstalling. Passwords and sign-in data are never saved.",
    ));
    ui.add_space(6.0);
    #[cfg(not(target_arch = "wasm32"))]
    ui.horizontal(|ui| {
        if app.services.pick_settings_save.is_some() && ui.button(lang.tr("Export settings…")).clicked() {
            export_to_file(app);
        }
        if app.services.pick_settings_open.is_some() && ui.button(lang.tr("Import settings…")).clicked() {
            import_from_file(app);
        }
    });
    if let Some(status) = &app.keys_ui.status {
        ui.label(status.as_str());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn export_to_file(app: &mut SheetApp) {
    let lang = app.ui.language;
    let Some(pick) = app.services.pick_settings_save.as_ref() else { return };
    let Some(path) = pick("gridcraft-settings.json") else { return };
    let result = settings_bundle::export(&app.ui, &app.session.prefs)
        .map_err(|e| e.to_string())
        .and_then(|text| std::fs::write(&path, text).map_err(|e| e.to_string()));
    app.keys_ui.status = Some(match result {
        Ok(()) => lang.tr("Settings saved to {file}.").replace("{file}", &path),
        Err(e) => lang.tr("The settings could not be saved: {error}").replace("{error}", &e),
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn import_from_file(app: &mut SheetApp) {
    let lang = app.ui.language;
    let Some(pick) = app.services.pick_settings_open.as_ref() else { return };
    let Some(path) = pick() else { return };
    let outcome = match std::fs::metadata(&path) {
        Ok(m) if m.len() > settings_bundle::MAX_BYTES as u64 => Err(settings_bundle::Error::TooLarge.to_string()),
        Ok(_) => std::fs::read_to_string(&path).map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    app.keys_ui.status = Some(match outcome.and_then(|text| import_text(app, &text)) {
        Ok(0) => lang.tr("Settings loaded.").to_string(),
        Ok(n) => lang.tr("Settings loaded; {n} values did not fit and were left as they were.").replace("{n}", &n.to_string()),
        Err(e) => lang.tr("The settings were not loaded: {error}").replace("{error}", &e),
    });
}

/// Applies a settings file's text; the number of values left as they were.
pub(crate) fn import_text(app: &mut SheetApp, text: &str) -> Result<usize, String> {
    let (ui, prefs, report) = settings_bundle::import(&app.ui, &app.session.prefs, text).map_err(|e| e.to_string())?;
    let recent = app.ui.recent.clone();
    app.ui = ui;
    app.ui.recent = recent;
    app.session.prefs = prefs;
    Ok(report.skipped)
}

//! Tinta Office: keyboard shortcuts the user can change (File ▸ Options ▸ Keyboard shortcuts).
//!
//! The grid's built-in shortcuts stay where they are (`ribbon::shortcut`, `keymap`). This layer
//! sits in front of them: [`UiState::shortcuts`](crate::UiState) holds only the user's changes,
//! action id → chord (`""` = no key). A press that matches a changed action's new chord runs that
//! action; a press that matches the old default chord of a changed action is swallowed. With no
//! changes the layer does nothing, so syncing with upstream stays easy.
//!
//! Chords are written `Mod+Shift+B`: `Mod` is Ctrl (Command on a Mac).

use std::collections::BTreeMap;

use egui::{Key, Modifiers};
use serde_json::{Value as Json, json};

use crate::SheetApp;

/// What an action does when its chord is pressed.
#[derive(Clone, Copy)]
enum Do {
    Cmd(&'static str),
    Params(&'static str, &'static str),
    Dialog(&'static str, &'static str),
    /// The legacy Ctrl+key handler, for the few that need its logic (insert/delete cells, print).
    Legacy(Key, bool),
}

/// One changeable action: id, label (English, translated through the catalogues), group, default
/// chord (`None` when Mac has a different one) and what it does.
pub(crate) struct Action {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    default: &'static str,
    mac_default: Option<&'static str>,
    run: Do,
}

const fn a(id: &'static str, label: &'static str, group: &'static str, default: &'static str, run: Do) -> Action {
    Action { id, label, group, default, mac_default: None, run }
}

/// The actions whose keys can be changed. Copy, Cut and Paste are not here: they come from the
/// system's clipboard events and the text fields share them (see [`FIXED`]).
pub(crate) const ACTIONS: &[Action] = &[
    a("file.new", "New workbook", "File", "Mod+N", Do::Cmd("file.new")),
    a("file.open", "Open", "File", "Mod+O", Do::Cmd("file.open")),
    a("file.save", "Save", "File", "Mod+S", Do::Cmd("file.save")),
    a("file.saveAs", "Save As", "File", "Mod+Shift+S", Do::Cmd("file.saveAs")),
    a("file.saveAsF12", "Save As (alternate)", "File", "F12", Do::Cmd("file.saveAs")),
    a("file.close", "Close workbook", "File", "Mod+W", Do::Cmd("file.close")),
    a("file.print", "Print", "File", "Mod+P", Do::Legacy(Key::P, false)),
    a("edit.undo", "Undo", "Edit", "Mod+Z", Do::Cmd("edit.undo")),
    a("edit.redo", "Redo", "Edit", "Mod+Y", Do::Cmd("edit.redo")),
    a("edit.selectAll", "Select all", "Edit", "Mod+A", Do::Cmd("edit.selectAll")),
    a("edit.fillDown", "Fill down", "Edit", "Mod+D", Do::Cmd("edit.fillDown")),
    a("edit.fillRight", "Fill right", "Edit", "Mod+R", Do::Cmd("edit.fillRight")),
    a("edit.flashFill", "Flash Fill", "Edit", "Mod+E", Do::Cmd("edit.flashFill")),
    a("edit.find", "Find", "Edit", "Mod+F", Do::Dialog("find", "{}")),
    a("edit.replace", "Replace", "Edit", "Mod+H", Do::Dialog("find", r#"{"replace":true}"#)),
    a("edit.goTo", "Go To", "Edit", "Mod+G", Do::Dialog("goTo", "{}")),
    a("edit.goToF5", "Go To (alternate)", "Edit", "F5", Do::Dialog("goTo", "{}")),
    a("edit.spelling", "Spelling", "Edit", "F7", Do::Dialog("spelling", "{}")),
    a("selection.column", "Select column", "Edit", "Mod+Space", Do::Cmd("selection.column")),
    a("selection.row", "Select row", "Edit", "Shift+Space", Do::Cmd("selection.row")),
    a("selection.region", "Select current region", "Edit", "Mod+Shift+8", Do::Cmd("selection.currentRegion")),
    a("home.bold", "Bold", "Format", "Mod+B", Do::Cmd("home.bold")),
    a("home.italic", "Italic", "Format", "Mod+I", Do::Cmd("home.italic")),
    a("home.underline", "Underline", "Format", "Mod+U", Do::Cmd("home.underline")),
    a("home.strikethrough", "Strikethrough", "Format", "Mod+5", Do::Cmd("home.strikethrough")),
    a("format.cells", "Format cells", "Format", "Mod+1", Do::Dialog("formatCells", "{}")),
    a("format.font", "Format cells: Font", "Format", "Mod+Shift+F", Do::Dialog("formatCells", r#"{"tab":"Font"}"#)),
    a("format.general", "General number format", "Format", "Mod+Shift+`", Do::Params("home.numberFormat", r#"{"format":"General"}"#)),
    a("format.number", "Number format", "Format", "Mod+Shift+1", Do::Params("home.numberFormat", r##"{"code":"#,##0.00"}"##)),
    a("format.time", "Time format", "Format", "Mod+Shift+2", Do::Params("home.numberFormat", r#"{"code":"h:mm AM/PM"}"#)),
    a("format.date", "Date format", "Format", "Mod+Shift+3", Do::Params("home.numberFormat", r#"{"code":"d-mmm-yy"}"#)),
    a("format.percent", "Percent format", "Format", "Mod+Shift+5", Do::Params("home.numberFormat", r#"{"code":"0%"}"#)),
    a("format.scientific", "Scientific format", "Format", "Mod+Shift+6", Do::Params("home.numberFormat", r#"{"code":"0.00E+00"}"#)),
    a("format.borderOutside", "Outside border", "Format", "Mod+Shift+7", Do::Params("home.borders", r#"{"preset":"outside"}"#)),
    a("format.borderNone", "Remove borders", "Format", "Mod+Shift+-", Do::Params("home.borders", r#"{"preset":"none"}"#)),
    a("insert.link", "Insert link", "Insert", "Mod+K", Do::Dialog("insertLink", "{}")),
    a("insert.table", "Insert table", "Insert", "Mod+T", Do::Cmd("insert.table")),
    a("insert.cells", "Insert cells", "Insert", "Mod+Shift+=", Do::Legacy(Key::Equals, true)),
    a("delete.cells", "Delete cells", "Insert", "Mod+-", Do::Legacy(Key::Minus, false)),
    a("insert.function", "Insert function", "Insert", "Shift+F3", Do::Dialog("insertFunction", "{}")),
    a("formulas.autoSum", "AutoSum", "Formulas", "Alt+=", Do::Cmd("formulas.autoSum")),
    a("formulas.showFormulas", "Show formulas", "Formulas", "Mod+`", Do::Cmd("formulas.showFormulas")),
    a("formulas.calculateNow", "Calculate now", "Formulas", "F9", Do::Cmd("formulas.calculateNow")),
    a("formulas.calculateSheet", "Calculate sheet", "Formulas", "Shift+F9", Do::Cmd("formulas.calculateSheet")),
    a("names.manager", "Name Manager", "Formulas", "Mod+F3", Do::Dialog("nameManager", "{}")),
    a("data.filter", "Filter", "Data", "Mod+Shift+L", Do::Cmd("data.filter")),
    a("data.group", "Group", "Data", "Alt+Shift+ArrowRight", Do::Cmd("data.group")),
    a("data.ungroup", "Ungroup", "Data", "Alt+Shift+ArrowLeft", Do::Cmd("data.ungroup")),
    a("home.hideRows", "Hide rows", "Data", "Mod+9", Do::Cmd("home.hideRows")),
    a("home.unhideRows", "Unhide rows", "Data", "Mod+Shift+9", Do::Cmd("home.unhideRows")),
    a("home.hideColumns", "Hide columns", "Data", "Mod+0", Do::Cmd("home.hideColumns")),
    a("home.unhideColumns", "Unhide columns", "Data", "Mod+Shift+0", Do::Cmd("home.unhideColumns")),
    Action { mac_default: Some("Ctrl+Tab"), ..a("sheet.next", "Next sheet", "Sheets", "Mod+Tab", Do::Cmd("sheet.next")) },
    Action { mac_default: Some("Ctrl+Shift+Tab"), ..a("sheet.previous", "Previous sheet", "Sheets", "Mod+Shift+Tab", Do::Cmd("sheet.previous")) },
    a("sheet.nextPage", "Next sheet (alternate)", "Sheets", "Mod+PageDown", Do::Cmd("sheet.next")),
    a("sheet.previousPage", "Previous sheet (alternate)", "Sheets", "Mod+PageUp", Do::Cmd("sheet.previous")),
    a("home.insertSheet", "Insert sheet", "Sheets", "Shift+F11", Do::Cmd("home.insertSheet")),
    a("view.collapseRibbon", "Collapse the ribbon", "View", "Mod+F1", Do::Cmd("view.collapseRibbon")),
    a("view.expandFormulaBar", "Expand the formula bar", "View", "Mod+Shift+U", Do::Cmd("view.expandFormulaBar")),
    a("assistant.toggle", "Assistant", "View", "Mod+Shift+I", Do::Cmd("ui.assistant")),
];

/// Keys that cannot change, with the reason shown in the window.
pub(crate) const FIXED: &[(&str, &str, &str)] = &[
    ("Mod+C / Mod+X / Mod+V", "Copy, Cut, Paste", "The system's clipboard sends these, and text fields use them too."),
    ("Arrows, Tab, Enter, Esc", "Move and confirm", "Moving in the grid and editing a cell need them."),
    ("F2, F4, Delete, Backspace", "Edit a cell, cycle references (repeat the last change outside editing), clear", "Editing a cell needs them."),
];

/// A key combination: Command (Ctrl) held, Control on a Mac, Alt, Shift and the key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Chord {
    cmd: bool,
    mac_ctrl: bool,
    alt: bool,
    shift: bool,
    key: Key,
}

impl Chord {
    pub(crate) fn parse(text: &str) -> Option<Chord> {
        let mut c = Chord { cmd: false, mac_ctrl: false, alt: false, shift: false, key: Key::A };
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            match part {
                "Mod" => c.cmd = true,
                "Ctrl" => c.mac_ctrl = true,
                "Alt" => c.alt = true,
                "Shift" => c.shift = true,
                "" => {}
                name => key = Key::from_name(name).or_else(|| symbol(name)),
            }
        }
        // A trailing `+` ("Mod++") names the plus key.
        if text.ends_with("++") || text == "+" {
            key = Some(Key::Plus);
        }
        c.key = key?;
        Some(c)
    }

    /// The chord a key press stands for. `None` for modifier-only presses.
    pub(crate) fn of_press(key: Key, physical: Option<Key>, m: Modifiers) -> Option<Chord> {
        let (key, shift) = crate::keymap::us_key(key, physical, m.shift).unwrap_or((key, m.shift));
        Some(Chord { cmd: m.command, mac_ctrl: m.ctrl && !m.command, alt: m.alt, shift, key })
    }

    pub(crate) fn text(&self) -> String {
        let mut s = String::new();
        for (on, name) in [(self.cmd, "Mod+"), (self.mac_ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                s.push_str(name);
            }
        }
        s + &key_text(self.key)
    }

    /// A chord worth recording: it holds Mod, Control or Alt, or is a function key. Plain letters
    /// type into cells, so they are never shortcuts.
    pub(crate) fn usable(&self) -> bool {
        self.cmd || self.mac_ctrl || self.alt || is_function_key(self.key)
    }
}

fn is_function_key(key: Key) -> bool {
    use Key::*;
    matches!(key, F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12)
}

fn symbol(name: &str) -> Option<Key> {
    Some(match name {
        "`" => Key::Backtick,
        "-" => Key::Minus,
        "=" => Key::Equals,
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        "\\" => Key::Backslash,
        ";" => Key::Semicolon,
        "'" => Key::Quote,
        "," => Key::Comma,
        "." => Key::Period,
        "/" => Key::Slash,
        _ => return None,
    })
}

fn key_text(key: Key) -> String {
    match key {
        Key::Backtick => "`".into(),
        Key::Minus => "-".into(),
        Key::Equals => "=".into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        Key::Backslash => "\\".into(),
        Key::Semicolon => ";".into(),
        Key::Quote => "'".into(),
        Key::Comma => ",".into(),
        Key::Period => ".".into(),
        Key::Slash => "/".into(),
        Key::Plus => "+".into(),
        other => other.name().to_string(),
    }
}

/// How a chord reads in the window: Ctrl on Windows and Linux, ⌘ on a Mac.
pub(crate) fn show(chord: &str, mac: bool) -> String {
    if chord.is_empty() {
        return String::new();
    }
    chord.replace("Mod", if mac { "⌘" } else { "Ctrl" }).replace("Ctrl+", if mac { "⌃" } else { "Ctrl+" })
}

pub(crate) fn find(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// The built-in chord of an action on this platform.
pub(crate) fn default_chord(action: &Action, mac: bool) -> &'static str {
    if mac { action.mac_default.unwrap_or(action.default) } else { action.default }
}

/// The chord an action has now: the user's change, else its default. `""` when unbound.
pub(crate) fn current(changes: &BTreeMap<String, String>, action: &Action, mac: bool) -> String {
    changes.get(action.id).cloned().unwrap_or_else(|| default_chord(action, mac).to_string())
}

/// The action that has `chord` now, other than `except`.
pub(crate) fn owner(changes: &BTreeMap<String, String>, chord: &str, except: &str, mac: bool) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.id != except && current(changes, a, mac) == chord)
}

/// Binds `chord` to `id`; `""` removes the key. Returns an error text for an unknown action or a
/// chord that cannot be a shortcut. A chord equal to the default is stored as no change.
pub(crate) fn set(changes: &mut BTreeMap<String, String>, id: &str, chord: &str, mac: bool) -> Result<(), String> {
    let action = find(id).ok_or_else(|| format!("unknown shortcut action {id}"))?;
    let chord = if chord.is_empty() {
        String::new()
    } else {
        let parsed = Chord::parse(chord).filter(Chord::usable).ok_or_else(|| format!("{chord} cannot be a shortcut"))?;
        parsed.text()
    };
    if chord == default_chord(action, mac) {
        changes.remove(id);
    } else {
        changes.insert(id.to_string(), chord);
    }
    Ok(())
}

/// Called before the built-in shortcuts: runs a changed action, or swallows the old chord of one.
/// Returns whether the press was handled.
pub(crate) fn intercept(app: &mut SheetApp, ctx: &egui::Context, key: Key, physical: Option<Key>, m: Modifiers) -> bool {
    let mac = ctx.os() == egui::os::OperatingSystem::Mac;
    if app.ui.shortcuts.is_empty() {
        return false;
    }
    let Some(pressed) = Chord::of_press(key, physical, m) else { return false };
    let text = pressed.text();
    let changes = &app.ui.shortcuts;
    let changed_to = changes.iter().find(|(_, chord)| **chord == text).and_then(|(id, _)| find(id));
    if let Some(action) = changed_to {
        run(app, action, m);
        return true;
    }
    // The old default of an action that moved or lost its key: nothing happens any more.
    ACTIONS.iter().any(|a| default_chord(a, mac) == text && changes.contains_key(a.id))
}

fn run(app: &mut SheetApp, action: &Action, m: Modifiers) {
    match action.run {
        Do::Cmd(id) => app.run_or_alert(id, json!({})),
        Do::Params(id, p) => app.run_or_alert(id, serde_json::from_str::<Json>(p).unwrap_or_default()),
        Do::Dialog(name, p) => app.open_dialog(name, serde_json::from_str::<Json>(p).unwrap_or_default()),
        Do::Legacy(key, shift) => {
            if action.id == "file.print" {
                app.print_now(json!({}));
            } else {
                crate::ribbon::shortcut(app, key, Modifiers { shift, ..m });
            }
        }
    }
    app.grid.ensure_visible = true;
}

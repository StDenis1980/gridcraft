//! Keyboard shortcuts the user changed (File ▸ Options ▸ Keyboard shortcuts).

use egui::{Event, Key, Modifiers};
use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };
const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..CTRL };

fn harness() -> Harness {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("range.setValues", json!({"range": "A1", "values": [[1, 2]]})).unwrap();
    s.execute("selection.set", json!({"range": "A1"})).unwrap();
    crate::support::harness(s, 4)
}

fn key(h: &mut Harness, k: Key, m: Modifiers) {
    h.input_mut().events.push(Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: m });
    h.input_mut().events.push(Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: m });
    h.run_steps(2);
}

fn bold(h: &Harness) -> bool {
    let d = h.state().session.active().unwrap();
    let sh = d.wb.active().unwrap();
    d.wb.styles.get(sh.style_id(CellRef::parse("A1").unwrap())).font.bold
}

#[test]
fn a_changed_shortcut_runs_the_action_and_frees_the_old_key() {
    let mut h = harness();
    h.state_mut().ui.shortcuts.insert("home.bold".into(), "Mod+Shift+B".into());
    key(&mut h, Key::B, CTRL);
    assert!(!bold(&h), "the old key no longer bolds");
    key(&mut h, Key::B, CTRL_SHIFT);
    assert!(bold(&h), "the new key bolds");
}

#[test]
fn a_removed_shortcut_does_nothing() {
    let mut h = harness();
    h.state_mut().ui.shortcuts.insert("home.bold".into(), String::new());
    key(&mut h, Key::B, CTRL);
    assert!(!bold(&h));
}

#[test]
fn an_unchanged_shortcut_still_works_beside_a_changed_one() {
    let mut h = harness();
    h.state_mut().ui.shortcuts.insert("home.bold".into(), "Mod+Shift+B".into());
    key(&mut h, Key::I, CTRL);
    let d = h.state().session.active().unwrap();
    let sh = d.wb.active().unwrap();
    assert!(d.wb.styles.get(sh.style_id(CellRef::parse("A1").unwrap())).font.italic);
}

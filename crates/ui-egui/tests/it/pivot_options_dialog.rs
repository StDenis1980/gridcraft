//! PivotTable Options: the command opens a dialog with the report's settings, and OK applies them.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

#[test]
fn the_pivot_options_dialog_shows_the_settings_and_ok_applies_them() {
    let mut h = crate::support::blank_harness(6);
    let rows = json!([["Region", "Product", "Sales"], ["East", "Apples", 10], ["West", "Apples", 5], ["East", "Pears", 8]]);
    h.state_mut().run("range.setValues", json!({"range": "A1", "values": rows})).unwrap();
    h.state_mut().run("selection.set", json!({"range": "A1"})).unwrap();
    h.state_mut().run("insert.pivotTable", json!({"rows": ["Region"], "columns": ["Product"], "values": ["Sales"]})).unwrap();
    let totals = |h: &egui_kittest::Harness<'static, gridcraft_ui_egui::SheetApp>| {
        let wb = &h.state().session.active().unwrap().wb;
        let pt = wb.sheets.iter().flat_map(|s| s.pivots.iter()).next().unwrap();
        (pt.grand_totals_rows, pt.grand_totals_cols)
    };
    assert_eq!(totals(&h), (true, true));

    h.state_mut().run("pivot.options", json!({})).unwrap();
    h.run_steps(6);
    assert!(h.state().dialog.as_ref().is_some_and(|d| d.name == "pivotOptions"), "the command opens the dialog");
    // The boxes show what the report has now.
    for label in ["Show grand totals for rows", "Show grand totals for columns"] {
        assert_eq!(h.get_by_role_and_label(Role::CheckBox, label).accesskit_node().toggled(), Some(egui::accesskit::Toggled::True), "{label}");
    }
    h.get_by_role_and_label(Role::CheckBox, "Show grand totals for rows").click();
    h.run_steps(4);
    h.get_by_label("   OK   ").click();
    h.run_steps(6);

    assert!(h.state().dialog.is_none() && h.state().message.is_none());
    assert_eq!(totals(&h), (false, true), "only the unticked option changed");
}

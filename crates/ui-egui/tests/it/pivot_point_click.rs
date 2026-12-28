//! Clicking a PivotTable's value cell while a formula is typed inserts the GETPIVOTDATA call
//! that reads it; any other cell is inserted as a plain reference.

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::{SheetApp, grid::Geo};
use serde_json::json;

type H = egui_kittest::Harness<'static, SheetApp>;

fn harness() -> H {
    let mut s = Session::new();
    s.new_workbook();
    s.execute(
        "range.setValues",
        json!({"range": "A1", "values": [["Region", "Product", "Sales"], ["East", "Apples", 10], ["East", "Pears", 20], ["West", "Apples", 5], ["West", "Pears", 7]]}),
    )
    .unwrap();
    s.execute("insert.pivotTable", json!({"rows": ["Region"], "values": ["Sales"], "at": "F1"})).unwrap();
    let mut h = crate::common::builder().with_size(vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(s),
    );
    h.run_steps(4);
    h
}

fn click(h: &mut H, cell: &str) {
    let app = h.state();
    let sheet = app.session.active().unwrap().wb.active().unwrap();
    let geo = Geo::new(sheet, app.grid.rect.unwrap(), app.view().scroll);
    let pos: Pos2 = geo.cell_rect(sheet, CellRef::parse(cell).unwrap()).center();
    for pressed in [true, false] {
        h.input_mut()
            .events
            .extend([Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        h.run_steps(2);
    }
}

fn typed(h: &H) -> String {
    h.state().editor.as_ref().map(|e| e.text.clone()).unwrap_or_default()
}

#[test]
fn clicking_a_pivot_value_inserts_getpivotdata_and_a_plain_cell_a_reference() {
    let mut h = harness();
    let report = h.state().session.active().unwrap().wb.active().unwrap().pivots[0].last_range.unwrap();
    // The first value cell of the report: one column right of the row labels, first item row.
    let value = CellRef::new(report.start.row + 1, report.start.col + 1).a1();
    h.state_mut().begin_edit(Some("=".into()), false);
    h.run_steps(2);
    click(&mut h, &value);
    let t = typed(&h);
    assert!(t.starts_with("=GETPIVOTDATA(") && t.contains("\"Region\""), "{t}");

    let mut h = harness();
    h.state_mut().begin_edit(Some("=".into()), false);
    h.run_steps(2);
    click(&mut h, "B3");
    assert_eq!(typed(&h), "=B3", "a cell outside the report stays a reference");
}

#[test]
fn the_option_turns_the_pivot_formula_off_and_is_in_the_settings_export() {
    let mut h = harness();
    let report = h.state().session.active().unwrap().wb.active().unwrap().pivots[0].last_range.unwrap();
    let value_cell = CellRef::new(report.start.row + 1, report.start.col + 1);
    h.state_mut().run_or_alert("options.getPivotData", json!({"on": false}));
    h.state_mut().begin_edit(Some("=".into()), false);
    h.run_steps(2);
    click(&mut h, &value_cell.a1());
    assert_eq!(typed(&h), format!("={}", value_cell.a1()), "off: the cell's address");
    let bundle = gridcraft_ui_egui::settings_bundle::export(&h.state().ui, &h.state().session.prefs).unwrap();
    assert!(bundle.contains("\"useGetPivotData\": false"), "the choice travels with the exported settings");
}

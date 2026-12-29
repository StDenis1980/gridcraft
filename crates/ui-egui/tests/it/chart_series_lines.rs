use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_engine::model::{LineDash, ObjKind, ObjRef};
use serde_json::json;

#[test]
fn format_chart_pane_switches_chart_lines_and_styles_a_series_line() {
    let mut session = Session::new();
    session.new_workbook();
    session
        .execute("range.setValues", json!({"range": "A1", "values": [["Quarter", "North", "South"], ["Q1", 10, 30], ["Q2", 30, 10], ["Q3", 20, 25]]}))
        .unwrap();
    let id = session.execute("insert.chart", json!({"range": "A1:C4", "type": "line", "at": "E3"})).unwrap()["chart"].as_u64().unwrap() as u32;
    let mut h = crate::support::harness(session, 4);
    h.state_mut().selected_object = Some(ObjRef::new(ObjKind::Chart, id));
    h.state_mut().grid.pane = Some("formatChart".into());
    h.run_steps(2);
    let chart = |h: &crate::common::Harness| h.state().session.active().unwrap().wb.active().unwrap().charts[0].clone();

    h.get_by_role_and_label(Role::DisclosureTriangle, "Lines").click();
    h.run_steps(2);
    h.get_by_label("Drop Lines").click();
    h.run_steps(2);
    assert!(chart(&h).chart_lines.drop);
    assert!(h.query_by_label("Series Lines").is_none(), "series lines only fit stacked columns");

    h.get_by_role_and_label(Role::DisclosureTriangle, "Series Line").click();
    h.run_steps(2);
    h.get_by_label("Long Dash").click();
    h.run_steps(2);
    assert_eq!(chart(&h).series[0].line.dash, LineDash::LgDash);
    h.get_by_label("Diamond").click();
    h.run_steps(2);
    assert_eq!(chart(&h).series[0].marker.symbol, Some(gridcraft_engine::model::MarkerSymbol::Diamond));
    h.get_by_label("Automatic").click();
    h.run_steps(2);
    assert_eq!(chart(&h).series[0].marker.symbol, None, "Automatic gives the chart type's marker back");
}

#[test]
fn format_chart_pane_chooses_what_the_data_labels_say() {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Quarter", "North"], ["Q1", 10], ["Q2", 30], ["Q3", 20]]})).unwrap();
    let id = session.execute("insert.chart", json!({"range": "A1:B4", "type": "pie", "at": "E3"})).unwrap()["chart"].as_u64().unwrap() as u32;
    let mut h = crate::support::harness(session, 4);
    h.state_mut().selected_object = Some(ObjRef::new(ObjKind::Chart, id));
    h.state_mut().grid.pane = Some("formatChart".into());
    h.run_steps(2);
    let parts = |h: &crate::common::Harness| h.state().session.active().unwrap().wb.active().unwrap().charts[0].label_parts;
    h.get_by_role_and_label(Role::DisclosureTriangle, "Elements").click();
    h.run_steps(2);
    assert!(h.query_by_label("Percentage").is_none(), "the choices wait for data labels");
    h.get_by_label("Data Labels").click();
    h.run_steps(2);
    h.get_by_label("Percentage").click();
    h.run_steps(2);
    assert!(parts(&h).percent && parts(&h).value);
    h.get_by_label("Value").click();
    h.run_steps(2);
    assert!(!parts(&h).value, "value off, percentage stays");
}

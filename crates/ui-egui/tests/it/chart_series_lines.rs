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

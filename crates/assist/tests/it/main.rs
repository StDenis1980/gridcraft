//! The assistant's adapter over a real workbook: edits land on the copy, accepting is one undo
//! step, and what the assistant may not do is out of its reach.

use std::sync::Arc;

use craft_assist::provider::scripted::{ScriptedProvider, Turn};
use craft_assist::{AppInfo, Ask, Limits, Run, RunConfig, Status, Workspace};
use craft_mcp_server::Tools;
use gridcraft_assist::{Open, policy};
use gridcraft_engine::Session;
use serde_json::json;

fn session() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("cell.set", json!({"cell": "A1", "input": "10"})).unwrap();
    s.execute("cell.set", json!({"cell": "A2", "input": "32"})).unwrap();
    s
}

fn text_of(result: &serde_json::Value) -> String {
    result["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

#[test]
fn edits_stay_on_the_copy_until_accepted_as_one_undo_step() {
    let mut s = session();
    let mut ws = Open(&mut s);
    let mut draft = ws.draft().unwrap();
    draft.call("write_range", &json!({"range": "B1", "values": [["=SUM(A1:A2)"]]}));
    draft.call("write_range", &json!({"range": "B2", "values": [["=A1*2"]]}));

    let changes = ws.changes(&mut draft);
    assert!(!changes.is_empty(), "a change is described");
    assert!(changes[0].location.as_deref().is_some_and(|l| l.ends_with("!B1")), "{changes:?}");
    let before = ws.0.doc().unwrap().undo.len();
    assert!(ws.0.doc().unwrap().wb.active().unwrap().cell(gridcraft_engine::core::CellRef::new(0, 1)).is_none(), "the open workbook is untouched");

    ws.accept(draft, "Assistant: totals").unwrap();
    let doc = s.doc().unwrap();
    assert_eq!(doc.undo.len(), before + 1, "two edits, one undo step");
    assert_eq!(doc.undo.last().unwrap().label, "Assistant: totals");
    assert!(doc.wb.active().unwrap().cell(gridcraft_engine::core::CellRef::new(0, 1)).is_some());

    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.doc().unwrap().wb.active().unwrap().cell(gridcraft_engine::core::CellRef::new(0, 1)).is_none(), "one undo takes both edits back");
}

#[test]
fn a_workbook_the_person_changed_meanwhile_is_not_overwritten() {
    let mut s = session();
    let draft = Open(&mut s).draft().unwrap();
    s.execute("cell.set", json!({"cell": "C1", "input": "mine"})).unwrap();
    let err = Open(&mut s).accept(draft, "Assistant").unwrap_err();
    assert!(err.contains("changed"), "{err}");
}

#[test]
fn files_scripts_and_the_open_workbook_are_out_of_reach() {
    let mut s = session();
    let mut draft = Open(&mut s).draft().unwrap();
    let dir = std::env::temp_dir().join("gridcraft-assist-test-out.xlsx");
    let saved = draft.call("execute_command", &json!({"command": "file.saveAs", "params": {"path": dir.to_string_lossy()}}));
    assert_eq!(saved["isError"], json!(true), "{saved}");
    assert!(text_of(&saved).contains("allowed") || text_of(&saved).contains("not on"), "refused by the command list: {saved}");
    assert!(!dir.exists(), "no file was written");
    let hidden = draft.call("open_workbook", &json!({"path": "/etc/passwd"}));
    assert_eq!(hidden["isError"], json!(true));
}

#[test]
fn without_whole_document_only_the_selection_can_be_read() {
    let mut s = session();
    let mut draft = Open(&mut s).draft().unwrap();
    draft.call("select", &json!({"range": "A1:A2"}));
    let selected = draft.call("read_selection", &json!({}));
    let text = text_of(&selected);
    assert!(text.contains("10") && text.contains("32"), "{text}");

    let policy = policy();
    let names: Vec<String> =
        draft.list().iter().filter_map(craft_assist::tools::tool_info).filter(|t| policy.offers(t, false)).map(|t| t.spec.name).collect();
    assert!(names.contains(&"read_selection".to_string()));
    assert!(!names.contains(&"read_range".to_string()), "reading beyond the selection needs 'whole document'");
    assert!(!names.contains(&"open_workbook".to_string()));
    assert!(names.contains(&"write_range".to_string()), "editing tools stay offered");
}

#[test]
fn a_scripted_request_proposes_a_formula_and_accepting_applies_it() {
    let mut s = session();
    let mut ws = Open(&mut s);
    let mut draft = ws.draft().unwrap();
    let provider = Arc::new(ScriptedProvider::new(vec![
        Turn::calls(&[("write_range", r#"{"range":"B1","values":[["=SUM(A1:A2)"]]}"#)]),
        Turn::text("Added the total in B1."),
    ]));
    let config = RunConfig {
        provider,
        app: AppInfo { name: "Tinta Calculo".into(), language: "English".into() },
        policy: policy(),
        limits: Limits::default(),
        text_only: false,
    };
    let ask = Ask { prompt: "total of column A".into(), chips: Vec::new(), whole_document: true };
    let mut run = Run::new(config, &ask, &mut draft).inline();
    let outcome = loop {
        match run.poll(&mut draft) {
            Status::Done(o) => break o,
            Status::Working { .. } => std::thread::sleep(std::time::Duration::from_millis(5)),
            other => panic!("unexpected {other:?}"),
        }
    };
    assert!(outcome.edited);
    ws.accept(draft, "Assistant: total").unwrap();
    let doc = s.doc().unwrap();
    let b1 = doc.wb.active().unwrap().value(gridcraft_engine::core::CellRef::new(0, 1));
    assert!(format!("{b1:?}").contains("42"), "{b1:?}");
}

mod window {
    use gridcraft_assist::Driver;
    use gridcraft_engine::Session;
    use gridcraft_ui_egui::SheetApp;
    use serde_json::json;

    fn app() -> SheetApp {
        let mut session = Session::new();
        session.new_workbook();
        SheetApp::new(session, Default::default())
    }

    #[test]
    fn the_panel_opens_only_where_the_app_has_an_assistant() {
        let mut without = app();
        assert!(without.run("ui.assistant", json!({})).is_err(), "no driver: the command says so");
        assert!(!without.assist.open);

        let mut with = app();
        with.assist.driver = Some(Box::new(Driver::default()));
        assert_eq!(with.run("ui.assistant", json!({})).unwrap()["open"], json!(true));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| with.ui(ui));
        out.textures_delta.clear();
        assert!(with.assist.open, "the panel survives a frame while the assistant is off");
        assert_eq!(with.run("ui.assistant", json!({})).unwrap()["open"], json!(false), "the same command closes it");
    }
}

#[test]
fn a_window_or_doc_id_from_the_model_does_not_miss_the_copy() {
    let mut s = session();
    let mut draft = Open(&mut s).draft().unwrap();
    let r = draft.call("read_range", &json!({"range": "A1:A2", "window": 0, "doc": 0}));
    assert!(r["isError"].is_null() || r["isError"] == json!(false), "{r}");
    let defs = draft.list();
    assert!(defs.iter().all(|d| d["inputSchema"]["properties"].get("window").is_none()), "the copy's ids are not offered");
}

#[test]
fn listed_commands_exist_and_unlisted_ones_stay_out() {
    // A listed id that no longer exists would be a stale decision; keep the lists current.
    let all: Vec<&str> = gridcraft_engine::command_specs().iter().map(|c| c.id).collect();
    let allowed = gridcraft_assist::allowed_command_ids();
    assert!(!allowed.is_empty());
    for id in &allowed {
        assert!(all.contains(id), "{id} is listed but is not a command");
    }
    // What reaches files, the web, scripts, the clipboard or the app is not among them.
    for id in [
        "file.saveAs",
        "data.fromWeb",
        "insert.picture",
        "python.set",
        "edit.paste",
        "review.protectSheet",
        "home.addIns",
        "document.inspect",
        "window.new",
    ] {
        assert!(!allowed.contains(&id), "{id} must stay out of the draft");
    }
}

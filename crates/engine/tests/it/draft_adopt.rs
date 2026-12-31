//! A draft of the open workbook (what the built-in assistant edits) leaves the open one alone
//! until it is adopted, and adopting it is one undo step.

use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::draft::{Adopted, diff};
use serde_json::json;

fn session() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    s.execute("cell.set", json!({"cell": "A1", "input": "10"})).unwrap();
    s
}

fn has(s: &Session, col: u32) -> bool {
    s.doc().unwrap().wb.active().unwrap().cell(CellRef::new(0, col)).is_some()
}

#[test]
fn adopting_a_draft_is_one_undo_step_and_the_draft_alone_changes_nothing() {
    let mut s = session();
    let base = s.active_workbook().unwrap();
    let mut draft = s.draft().unwrap();
    draft.execute("cell.set", json!({"cell": "B1", "input": "=A1*2"})).unwrap();
    draft.execute("cell.set", json!({"cell": "C1", "input": "=B1+1"})).unwrap();
    assert!(!has(&s, 1), "the open workbook is untouched while the draft is edited");
    assert!(!diff(&base, &draft.active_workbook().unwrap()).is_empty(), "the difference is described");

    let steps = s.doc().unwrap().undo.len();
    assert_eq!(s.adopt_draft(&base, &draft, "Assistant: doubles").unwrap(), Adopted::Applied);
    assert!(has(&s, 1) && has(&s, 2));
    assert_eq!(s.doc().unwrap().undo.len(), steps + 1, "two edits, one step");

    s.execute("edit.undo", json!({})).unwrap();
    assert!(!has(&s, 1) && !has(&s, 2), "one undo takes both back");
}

#[test]
fn a_draft_is_refused_after_the_person_edited_the_workbook() {
    let mut s = session();
    let base = s.active_workbook().unwrap();
    let mut draft = s.draft().unwrap();
    draft.execute("cell.set", json!({"cell": "B1", "input": "1"})).unwrap();
    s.execute("cell.set", json!({"cell": "D1", "input": "mine"})).unwrap();
    assert!(s.adopt_draft(&base, &draft, "Assistant").is_err());
    assert!(!has(&s, 1), "nothing of the draft was applied");
    assert!(has(&s, 3), "the person's edit is still there");
}

#[test]
fn an_untouched_draft_adds_no_undo_step() {
    let mut s = session();
    let base = s.active_workbook().unwrap();
    let draft = s.draft().unwrap();
    let steps = s.doc().unwrap().undo.len();
    assert_eq!(s.adopt_draft(&base, &draft, "Assistant").unwrap(), Adopted::Unchanged);
    assert_eq!(s.doc().unwrap().undo.len(), steps);
}

#[test]
fn recalculated_cells_are_told_apart_from_edited_ones() {
    let mut s = session();
    s.execute("cell.set", json!({"cell": "B1", "input": "=A1*2"})).unwrap();
    let base = s.active_workbook().unwrap();
    let mut draft = s.draft().unwrap();
    draft.execute("cell.set", json!({"cell": "A1", "input": "11"})).unwrap();
    let changes = diff(&base, &draft.active_workbook().unwrap());
    assert_eq!(changes.len(), 1);
    let text = &changes[0].summary;
    assert!(text.contains("1 cell(s) changed") && text.contains("recalculated"), "{text}");
}

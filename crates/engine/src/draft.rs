//! A copy of the open workbook for the built-in assistant to edit, and what accepting it does.
//!
//! The assistant works on a [`Session`] of its own that holds one copy of the active workbook
//! ([`Session::draft`]); a workbook is shared copy-on-write, so the copy costs nothing until the
//! first edit. Rejecting a proposal drops that session. Accepting it ([`Session::adopt_draft`])
//! puts the copy's workbook into the open one as a single undo step.

use std::sync::Arc;

use gridcraft_model::Workbook;

use crate::{DocState, EngineError, Result, Session, push_entry};

/// One line of the proposal bar: what the assistant changed and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftChange {
    /// "Sheet1: 12 cells changed (B2:D5)".
    pub summary: String,
    /// The first changed cell with its sheet, `Sheet1!B2`; `None` for a change with no place.
    pub location: Option<String>,
}

/// What [`Session::adopt_draft`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adopted {
    /// The copy's workbook is now the open one, with one new undo step.
    Applied,
    /// The assistant changed nothing.
    Unchanged,
}

impl Session {
    /// A session holding a copy of the active workbook with its selection, and nothing else of
    /// this one's windows, history, macros or clipboard. The copy's region and preferences are
    /// this session's, so formulas and number formats behave as in the open workbook.
    pub fn draft(&self) -> Result<Session> {
        let doc = self.doc()?;
        let mut copy = Session {
            prefs: self.prefs.clone(),
            region_override: self.region_override,
            system_region: self.system_region,
            text_width: self.text_width.clone(),
            ..Session::default()
        };
        let mut d = DocState { undo: Vec::new(), redo: Vec::new(), ..doc.clone() };
        d.touched = None;
        d.edits = None;
        copy.add_document(d);
        Ok(copy)
    }

    /// Makes the active workbook of `draft` (made by [`Session::draft`] from this session while
    /// `base` was the open workbook) the open one, as one undo step called `label`.
    ///
    /// Refuses, changing nothing, when the open workbook is no longer `base`: the person edited
    /// it while the assistant worked, and the two cannot be merged cell by cell here.
    pub fn adopt_draft(&mut self, base: &Arc<Workbook>, draft: &Session, label: &str) -> Result<Adopted> {
        let theirs = draft.doc()?;
        let uid = theirs.uid;
        let Some(i) = self.document_index(uid) else {
            return Err(EngineError::Other("the workbook was closed while the assistant worked".into()));
        };
        let d = &mut self.docs[i];
        if !Arc::ptr_eq(&d.wb, base) {
            return Err(EngineError::Other("the workbook changed while the assistant worked; ask again".into()));
        }
        if Arc::ptr_eq(&theirs.wb, base) {
            return Ok(Adopted::Unchanged);
        }
        let before = d.wb.clone();
        let selection = d.selection.clone();
        d.wb = theirs.wb.clone();
        d.calc = theirs.calc.clone();
        d.selection = theirs.selection.clone();
        d.sheet_selections = theirs.sheet_selections.clone();
        push_entry(&mut d.undo, label.to_string(), before, &d.wb, selection);
        d.redo.clear();
        d.revision += 1;
        self.trim_history();
        Ok(Adopted::Applied)
    }

    /// The workbook of the active document, for [`Session::adopt_draft`]'s `base`.
    pub fn active_workbook(&self) -> Result<Arc<Workbook>> {
        Ok(self.doc()?.wb.clone())
    }
}

/// The difference between two versions of a workbook, sheet by sheet, for the proposal bar.
pub fn diff(before: &Workbook, after: &Workbook) -> Vec<DraftChange> {
    let mut out = Vec::new();
    for sheet in &after.sheets {
        match before.sheets.iter().find(|s| s.name == sheet.name) {
            None => out.push(DraftChange { summary: format!("{}: new sheet", sheet.name), location: Some(format!("{}!A1", sheet.name)) }),
            Some(old) if Arc::ptr_eq(old, sheet) => {}
            Some(old) => {
                // A cell that holds the same formula and only shows a new result was recalculated,
                // not edited: say so, so a change in a column the assistant never wrote is
                // explained instead of looking hidden.
                let mut edited = Vec::new();
                let mut recalculated = 0usize;
                for at in old.cells.diff(&sheet.cells) {
                    match (old.cell(at), sheet.cell(at)) {
                        (Some(a), Some(b)) if a.formula.is_some() && a.formula == b.formula && a.style == b.style && a.py == b.py => {
                            recalculated += 1
                        }
                        (a, b) if a.is_none_or(|c| c.is_blank()) && b.is_none_or(|c| c.is_blank()) => {}
                        _ => edited.push(at),
                    }
                }
                if let Some(first) = edited.iter().min_by_key(|c| (c.row, c.col)) {
                    let (r0, r1) = (edited.iter().map(|c| c.row).min().unwrap_or(first.row), edited.iter().map(|c| c.row).max().unwrap_or(first.row));
                    let (c0, c1) = (edited.iter().map(|c| c.col).min().unwrap_or(first.col), edited.iter().map(|c| c.col).max().unwrap_or(first.col));
                    let span = gridcraft_core::RangeRef::new(gridcraft_core::CellRef::new(r0, c0), gridcraft_core::CellRef::new(r1, c1)).a1();
                    let tail = if recalculated > 0 { format!(", {recalculated} recalculated") } else { String::new() };
                    out.push(DraftChange {
                        summary: format!("{}: {} cell(s) changed ({span}){tail}", sheet.name, edited.len()),
                        location: Some(format!("{}!{}", sheet.name, gridcraft_core::CellRef::new(r0, c0).a1())),
                    });
                } else if recalculated > 0 {
                    out.push(DraftChange { summary: format!("{}: {recalculated} cell(s) recalculated", sheet.name), location: None });
                }
                if old.charts.len() != sheet.charts.len() {
                    out.push(DraftChange {
                        summary: format!("{}: charts {} → {}", sheet.name, old.charts.len(), sheet.charts.len()),
                        location: Some(sheet.name.clone()),
                    });
                }
                if old.tables.len() != sheet.tables.len() {
                    out.push(DraftChange {
                        summary: format!("{}: tables {} → {}", sheet.name, old.tables.len(), sheet.tables.len()),
                        location: Some(sheet.name.clone()),
                    });
                }
            }
        }
    }
    for sheet in &before.sheets {
        if !after.sheets.iter().any(|s| s.name == sheet.name) {
            out.push(DraftChange { summary: format!("{}: sheet removed", sheet.name), location: None });
        }
    }
    if out.is_empty() && before != after {
        out.push(DraftChange { summary: "Formatting or workbook settings changed".into(), location: None });
    }
    out
}

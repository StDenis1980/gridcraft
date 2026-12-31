//! The built-in assistant's adapter for GridCraft (Tinta Calculo).
//!
//! [`craft_assist`] runs a request: the model calls tools, and the tools edit a copy of the
//! document. This crate supplies the three app-specific parts:
//!
//! - [`Draft`]: a copy of the open workbook in a session of its own, with GridCraft's own MCP
//!   tool table over it (the tools `gridcraft-cli mcp` serves), plus `read_selection`. Files and
//!   scripts are out of reach of the copy: its commands are held to a list without them, and its
//!   file roots are an empty folder.
//! - [`Open`]: the person's open workbook as a [`Workspace`]: it makes the copy, describes what
//!   changed, and accepts the copy as one undo step ([`gridcraft_engine::Session::adopt_draft`]).
//! - [`policy`]: which tools are never offered, and which reads see only the selection.
//!
//! Nothing here draws or talks to a provider; the panel is `craft-assist-ui` in the app.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

use std::sync::Arc;

use craft_assist::{AssistError, Change, Policy, Workspace};
use craft_mcp_server::{Effect, Tools, object, text_result, tool};
use gridcraft_engine::automation::{Automation, CommandAllowlist};
use gridcraft_engine::draft::{Adopted, diff};
use gridcraft_engine::model::Workbook;
use gridcraft_engine::{Session, command_specs};
use gridcraft_mcp::{Headless, call_tool, tool_definitions};
use gridcraft_ui_egui::assist::AssistDriver;
use serde_json::{Value, json};

/// Most cells `read_selection` returns; a bigger selection asks the model to read in parts.
pub const MAX_SELECTION_CELLS: u64 = 2_000;

/// What the assistant never gets: the open workbook is the person's, and so are files, windows
/// and history.
const HIDDEN_TOOLS: &[&str] = &["open_workbook", "save_workbook", "new_workbook", "undo", "redo", "screenshot", "list_windows"];

/// Reads that see only the selection, so a request without "whole document" shows the model no
/// more than the context chips say.
const SELECTION_READS: &[&str] = &["read_selection", "evaluate_formula", "list_functions"];

/// Command families a draft may run, each read through and found to touch only the workbook.
/// A command in no list here is refused, so a command added later stays out until someone reads
/// it and decides: the safe default is "no".
const ALLOWED_PREFIXES: &[&str] = &[
    "cell.",
    "range.",
    "selection.",
    "home.",
    "formulas.",
    "pivot.",
    "table.",
    "chart.",
    "sheet.",
    "slicer.",
    "arrange.",
    "object.",
    "analysis.",
    "wordArt.",
    "shape.",
    "equation.",
    "history.",
];

/// Single commands of families that are only partly safe: no clipboard (it is the person's),
/// no files or web data, no pictures, no macros or scripts, no protection that could lock the
/// person out, no ink, no app settings.
const ALLOWED_IDS: &[&str] = &[
    // data: sort, filter, outline, validation, what-if tools that work on cells
    "data.sortAscending",
    "data.sortDescending",
    "data.sort",
    "data.filter",
    "data.filterBy",
    "data.clearFilter",
    "data.reapply",
    "data.removeDuplicates",
    "data.textToColumns",
    "data.validation",
    "data.validate",
    "data.validationList",
    "data.circleInvalid",
    "data.group",
    "data.ungroup",
    "data.hideDetail",
    "data.showDetail",
    "data.showLevels",
    "data.outlineSettings",
    "data.subtotal",
    "data.flashFill",
    "data.fromTableRange",
    "data.goalSeek",
    "data.advancedFilter",
    "data.consolidate",
    "data.dataTable",
    // edit: selection, clearing and filling, find and replace
    "edit.selectAll",
    "edit.goTo",
    "edit.goToSpecial",
    "edit.clearAll",
    "edit.clearFormats",
    "edit.clearContents",
    "edit.clearComments",
    "edit.clearHyperlinks",
    "edit.fillDown",
    "edit.fillRight",
    "edit.fillUp",
    "edit.fillLeft",
    "edit.autoFill",
    "edit.fillSeries",
    "edit.flashFill",
    "edit.find",
    "edit.replace",
    // review: notes and comments only
    "review.newNote",
    "review.newComment",
    "review.replyComment",
    "review.resolveComment",
    "review.deleteComment",
    "review.convertToComments",
    // insert: objects built from cells or drawn in the sheet
    "insert.table",
    "insert.chart",
    "insert.recommendedCharts",
    "insert.chartRecommendations",
    "insert.sparkline",
    "insert.shape",
    "insert.textBox",
    "insert.symbol",
    "insert.equation",
    "insert.wordArt",
    "insert.checkbox",
    "insert.pivotTable",
    "insert.recommendedPivotTables",
    "insert.pivotChart",
    "insert.slicer",
    // page layout: print setup, themes
    "pageLayout.orientation",
    "pageLayout.size",
    "pageLayout.margins",
    "pageLayout.printArea",
    "pageLayout.printTitles",
    "pageLayout.scaleToFit",
    "pageLayout.printGridlines",
    "pageLayout.printHeadings",
    "pageLayout.breaks",
    "pageLayout.headerFooter",
    "pageLayout.theme",
    "pageLayout.themeColors",
    "pageLayout.themeFonts",
    "pageLayout.themeEffects",
    "pageLayout.pageSetup",
];

/// Commands of an allowed family that are still kept out. `document.inspect` is not allowed
/// because it returns the open file's path, which can hold the person's name.
const DENIED_IDS: &[&str] = &["home.addIns", "document.inspect"];

/// Whether a draft may run the command `id`.
fn is_allowed(id: &str) -> bool {
    !DENIED_IDS.contains(&id) && (ALLOWED_IDS.contains(&id) || ALLOWED_PREFIXES.iter().any(|p| id.starts_with(p)))
}

/// The tools policy: what is hidden, and what a request without "whole document" may read.
pub fn policy() -> Policy {
    Policy {
        hidden: HIDDEN_TOOLS.iter().map(|s| s.to_string()).collect(),
        always_ask: Default::default(),
        selection_reads: SELECTION_READS.iter().map(|s| s.to_string()).collect(),
    }
}

/// The commands a draft may run: the ones listed above, and no other.
fn allowed_commands() -> Option<CommandAllowlist> {
    let ids: Vec<&str> = command_specs().iter().map(|c| c.id).filter(|id| is_allowed(id)).collect();
    CommandAllowlist::parse(&ids.join(" ")).ok()
}

/// An empty folder to hold the draft's file access to: with it as both roots, every file a
/// command still manages to ask for is outside them.
fn sandbox_dir() -> Result<std::path::PathBuf, String> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    // `create_dir` (not `create_all`) refuses a folder someone else already made at that name.
    let mut last = String::new();
    for _ in 0..8 {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("gridcraft-assist-{}-{n}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("no scratch folder for the assistant: {last}"))
}

/// A copy of the open workbook, with the tools the assistant edits it by.
pub struct Draft {
    backend: Headless,
    base: Arc<Workbook>,
    sandbox: std::path::PathBuf,
}

impl Drop for Draft {
    fn drop(&mut self) {
        // The folder is empty by design; removal failing leaves nothing of value behind.
        std::fs::remove_dir(&self.sandbox).ok();
    }
}

impl Draft {
    fn new(source: &Session) -> Result<Self, String> {
        let base = source.active_workbook().map_err(|e| e.to_string())?;
        let copy = source.draft().map_err(|e| e.to_string())?;
        let allow = allowed_commands().ok_or("the assistant's command list could not be built")?;
        let dir = sandbox_dir()?;
        let automation = Automation::with_roots(&[dir.as_path()], &[dir.as_path()], Some(allow))?;
        Ok(Self { backend: Headless::with_session(copy).with_automation(automation.map(Arc::new)), base, sandbox: dir })
    }

    /// The session holding the copy.
    pub fn session(&self) -> &Session {
        &self.backend.session
    }

    fn read_selection(&mut self) -> Value {
        let Ok(doc) = self.backend.session.doc() else { return text_result("no workbook is open", true) };
        let range = doc.selection.bounds();
        let cells = u64::from(range.end.row - range.start.row + 1) * u64::from(range.end.col - range.start.col + 1);
        if cells > MAX_SELECTION_CELLS {
            return text_result(
                format!(
                    "The selection {} has {cells} cells, more than the {MAX_SELECTION_CELLS} this tool returns. Read it in parts with read_range, or ask the person to narrow it.",
                    range.a1()
                ),
                true,
            );
        }
        let sheet = doc.wb.active().map(|s| s.name.clone());
        let mut args = json!({"range": range.a1(), "formulas": true});
        if let Some(s) = sheet {
            args["sheet"] = json!(s);
        }
        call_tool(&mut self.backend, "read_range", &args).to_value()
    }
}

impl Tools for Draft {
    fn instructions(&self) -> String {
        let mut text = "You are editing a copy of the person's workbook; they see your changes as a proposal and accept or reject them. \
            `read_selection` returns the cells they selected, with formulas. Write formulas with English function names and `,` between \
            arguments. Prefer formulas over typed results when the person asks for a calculation. Never overwrite cells outside what \
            the request is about."
            .to_string();
        if let Ok(doc) = self.backend.session.doc() {
            text.push_str(&format!(" The selection is {}.", doc.selection.a1()));
        }
        text
    }

    fn list(&mut self) -> Vec<Value> {
        let mut defs = tool_definitions();
        // One workbook, one window: the copy's ids are not the open window's, so the model is not
        // offered them (and a `window`/`doc` it sends anyway is dropped in `call`).
        for d in &mut defs {
            if let Some(props) = d["inputSchema"]["properties"].as_object_mut() {
                props.remove("window");
                props.remove("doc");
            }
        }
        defs.push(tool(
            "read_selection",
            "Read selection",
            "The cells the person selected: their values, or the formula text of formula cells, as rows, with the selection's address.",
            object(json!({}), &[]),
            Effect::ReadOnly,
        ));
        defs
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        match name {
            "read_selection" => self.read_selection(),
            n if HIDDEN_TOOLS.contains(&n) => text_result("This action is not available to the assistant.", true),
            n => {
                let mut args = args.clone();
                if let Some(o) = args.as_object_mut() {
                    o.remove("window");
                    o.remove("doc");
                }
                call_tool(&mut self.backend, n, &args).to_value()
            }
        }
    }
}

craft_assist::mcp_tools!(Draft, craft_mcp_server);

/// The open workbook of an app, as the assistant's workspace. Make one for a request from the
/// app's session (`Open(&mut session)`); it holds no state of its own.
pub struct Open<'a>(pub &'a mut Session);

impl Workspace for Open<'_> {
    type Draft = Draft;

    fn draft(&mut self) -> Result<Draft, String> {
        Draft::new(self.0)
    }

    fn changes(&mut self, draft: &mut Draft) -> Vec<Change> {
        let Ok(now) = draft.backend.session.active_workbook() else { return Vec::new() };
        diff(&draft.base, &now).into_iter().map(|c| Change { summary: c.summary, location: c.location }).collect()
    }

    fn accept(&mut self, draft: Draft, label: &str) -> Result<(), String> {
        match self.0.adopt_draft(&draft.base, &draft.backend.session, label) {
            Ok(Adopted::Applied | Adopted::Unchanged) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// The window's [`AssistDriver`]: one request at a time, over the open workbook.
#[derive(Default)]
pub struct Driver {
    session: Option<craft_assist::Session<Draft>>,
}

impl AssistDriver for Driver {
    fn start(
        &mut self,
        session: &mut Session,
        assistant: &craft_assist::Assistant,
        ask: &craft_assist::Ask,
        undo_prefix: &str,
    ) -> Result<(), AssistError> {
        let app = craft_assist::AppInfo { name: gridcraft_engine::brand::NAME.to_string(), language: "the interface language".to_string() };
        self.session = Some(craft_assist::Session::start(assistant, &mut Open(session), app, policy(), ask, undo_prefix)?);
        Ok(())
    }

    fn poll(&mut self, session: &mut Session) -> craft_assist::Update {
        match self.session.as_mut() {
            Some(s) => s.poll(&mut Open(session), &|changes| changes.len() <= 1),
            None => craft_assist::Update::Working,
        }
    }

    fn status(&self) -> Option<&craft_assist::Status> {
        self.session.as_ref().map(|s| s.status())
    }

    fn proposal(&self) -> Option<(&str, &[Change])> {
        self.session.as_ref().and_then(|s| s.proposal()).map(|p| (p.reply.as_str(), p.changes.as_slice()))
    }

    fn answer(&mut self, allow: bool) {
        if let Some(s) = self.session.as_mut() {
            s.answer(allow);
        }
    }

    fn stop(&mut self) {
        if let Some(s) = self.session.as_mut() {
            s.stop();
        }
    }

    fn accept(&mut self, session: &mut Session) -> Result<(), AssistError> {
        match self.session.as_mut() {
            Some(s) => s.accept(&mut Open(session)),
            None => Ok(()),
        }
    }

    fn reject(&mut self) {
        if let Some(s) = self.session.as_mut() {
            s.reject();
        }
    }

    fn refine(&mut self, prompt: &str) -> bool {
        self.session.as_mut().is_some_and(|s| s.refine(prompt))
    }
}

/// The ids of the commands a draft may run (for tests).
pub fn allowed_command_ids() -> Vec<&'static str> {
    command_specs().iter().map(|c| c.id).filter(|id| is_allowed(id)).collect()
}

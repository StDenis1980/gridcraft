//! The built-in assistant in the window: the side panel (Ctrl+Shift+I), the request, the
//! proposal bar, and the "Built-in assistant" section of File › Options.
//!
//! The logic is [`craft_assist`]; the parts a person sees are `craft-assist-ui`. What the
//! assistant edits is a copy of the open workbook (`gridcraft-assist`, which sits above this
//! crate: the app hands its [`AssistDriver`] in through [`AssistUi::driver`]). A build without a
//! driver (the web build, tests) shows none of this.

use std::sync::Arc;

use craft_assist::settings::OsKeyring;
use craft_assist::{Ask, AssistError, AssistSettings, Assistant, Change, ErrorKind, Status, Update};
use craft_assist_ui::{
    AssistPanel, ConsentAction, Destination, Look, Palette, PanelAction, PanelView, ProposalAction, SettingsSection, consent_card,
};
use gridcraft_engine::Session;

use crate::{SheetApp, i18n, theme};

/// One request from start to proposal, over the open workbook. Implemented by the adapter crate.
pub trait AssistDriver {
    /// Copies the open workbook and starts `ask` on the copy.
    fn start(&mut self, session: &mut Session, assistant: &Assistant, ask: &Ask, undo_prefix: &str) -> Result<(), AssistError>;
    /// Polls the running request; applied small edits land in `session`.
    fn poll(&mut self, session: &mut Session) -> Update;
    /// The request's status, if there is one.
    fn status(&self) -> Option<&Status>;
    /// The proposal waiting for the person: the model's words and the changes.
    fn proposal(&self) -> Option<(&str, &[Change])>;
    /// Answers "Allow this step?".
    fn answer(&mut self, allow: bool);
    /// Stops the running request.
    fn stop(&mut self);
    /// Applies the proposal to `session` as one undo step.
    fn accept(&mut self, session: &mut Session) -> Result<(), AssistError>;
    /// Drops the proposal.
    fn reject(&mut self);
    /// A follow-up on the same copy; false when there is nothing to refine.
    fn refine(&mut self, prompt: &str) -> bool;
}

/// The assistant's state in the window.
#[derive(Default)]
pub struct AssistUi {
    /// The adapter; `None` hides the feature.
    pub driver: Option<Box<dyn AssistDriver>>,
    /// The panel is open.
    pub open: bool,
    assistant: Option<Assistant>,
    panel: AssistPanel,
    settings_section: SettingsSection,
    /// A request waiting for the person's agreement to send text to a provider.
    consent_for: Option<Ask>,
    /// Focus the prompt on the next frame.
    focus: bool,
    /// Whether the prompt had the keyboard when the last frame ended, so the grid leaves the
    /// Enter that sends a request alone (the field gives up focus on it).
    pub(crate) typing: bool,
    /// The selection the prompt's chip was made for.
    chip_for: String,
}

impl AssistUi {
    /// Whether this build has the assistant.
    pub fn available(&self) -> bool {
        self.driver.is_some()
    }

    /// The assistant, made on first use from the settings file shared by the Tinta apps.
    pub fn assistant(&mut self) -> &mut Assistant {
        self.assistant.get_or_insert_with(|| {
            let settings = craft_assist::settings::default_path().and_then(|p| AssistSettings::load(&p).ok()).unwrap_or_default();
            make_assistant(settings)
        })
    }

    fn save(&mut self) {
        if let (Some(path), Some(a)) = (craft_assist::settings::default_path(), self.assistant.as_ref())
            && let Err(e) = a.settings.save(&path)
        {
            log::warn!("assistant settings not saved: {}", e.message);
        }
    }
}

fn make_assistant(settings: AssistSettings) -> Assistant {
    Assistant::with_https(settings, Arc::new(OsKeyring::default()))
}

fn look<'a>(tr: &'a dyn Fn(&str) -> String, t: &theme::Tokens) -> Look<'a> {
    Look {
        tr,
        palette: Palette {
            surface: t.ribbon,
            border: t.ribbon_border,
            text: t.text,
            weak_text: t.text_dim,
            accent: t.accent,
            warning: t.warning,
            error: t.danger,
        },
    }
}

/// Toggles the panel (`ui.assistant`). False when this build has no assistant.
pub fn toggle(app: &mut SheetApp) -> bool {
    if !app.assist.available() {
        return false;
    }
    app.assist.open = !app.assist.open;
    app.assist.focus = app.assist.open;
    if app.assist.open {
        app.assist.panel.prompt.focus();
    }
    true
}

/// The side panel. Call each frame beside the other panes.
pub fn show(app: &mut SheetApp, ui: &mut egui::Ui) {
    if !app.assist.available() || !app.assist.open {
        app.assist.typing = false;
        return;
    }
    let ctx = ui.ctx().clone();
    let t = theme::Tokens::get(&ctx);
    let lang = i18n::current(&ctx);
    let tr = move |s: &str| lang.tr(s).to_string();
    let look = look(&tr, &t);

    // The selection is the context chip: what the person sees is what is sent (the cells
    // themselves are read by the assistant's tools).
    if let Some(d) = app.session.active() {
        let sheet = d.wb.active().map(|s| s.name.clone()).unwrap_or_default();
        let place = format!("{sheet}!{}", d.selection.a1());
        if place != app.assist.chip_for {
            let label = look.t1("Selection: {}", &place);
            app.assist.panel.prompt.chips = vec![craft_assist::Chip { label, text: format!("The selected cells are {place}.") }];
            app.assist.chip_for = place;
        }
    }

    // Poll the running request; small edits the person chose to apply at once land here.
    let mut update = None;
    if let Some(driver) = app.assist.driver.as_mut() {
        update = Some(driver.poll(&mut app.session));
    }
    if let Some(u) = update {
        after_update(app, &look, u);
    }

    let (destination, enabled) = {
        let a = app.assist.assistant();
        let dest = a
            .settings
            .active_connection()
            .map(|c| Destination { label: c.label.clone(), local: c.is_local() })
            .unwrap_or(Destination { label: look.t("not set up"), local: true });
        (dest, a.settings.enabled)
    };

    let mut action = None;
    let mut consent = None;
    let panel = egui::Panel::right("assist_panel").default_size(360.0).resizable(true).frame(egui::Frame::NONE.fill(t.ribbon).inner_margin(10)).show(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(look.t("Assistant")).font(theme::ui_bold(15.0)));
                ui.label(egui::RichText::new(look.t("experimental")).small().color(t.text_dim));
            });
            if !enabled {
                ui.label(look.t("The assistant is off. Open the options to turn it on and choose a connection."));
                if ui.button(look.t("Open options")).clicked() {
                    app.open_backstage(crate::backstage::Page::Options);
                }
                return;
            }
            if let Some(ask) = app.assist.consent_for.clone() {
                let conn = app.assist.assistant().settings.active_connection().cloned();
                if let Some(conn) = conn {
                    consent = consent_card(ui, &look, &conn.label, &conn.endpoint, None, false).map(|c| (c, ask));
                }
            }
            let (status, proposal) = match app.assist.driver.as_ref() {
                Some(d) => (d.status().cloned(), d.proposal().map(|(r, c)| (r.to_string(), c.to_vec()))),
                None => (None, None),
            };
            let view = PanelView {
                destination: &destination,
                status: status.as_ref(),
                proposal: proposal.as_ref().map(|(r, c)| (r.as_str(), c.as_slice())),
            };
            action = app.assist.panel.show(ui, &look, &view);
        },
    );
    // Whether the keyboard is in a field of this panel: kept for the next frame's grid.
    let panel_rect = panel.response.rect;
    app.assist.typing = ctx.text_edit_focused()
        && ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| panel_rect.contains(r.rect.center()));
    if app.assist.focus {
        app.assist.focus = false;
    }

    if let Some((c, ask)) = consent {
        match c {
            ConsentAction::Allow => {
                let a = app.assist.assistant();
                if let Some(conn) = a.settings.active_connection().cloned() {
                    a.settings.grant_consent(&conn);
                }
                app.assist.consent_for = None;
                app.assist.save();
                start(app, &look, ask);
            }
            ConsentAction::UseLocal | ConsentAction::Cancel => app.assist.consent_for = None,
        }
    }
    let Some(action) = action else { return };
    match action {
        PanelAction::Submit(ask) => {
            start(app, &look, ask);
            // The field gave up focus on Enter; the person types the next line here.
            app.assist.panel.prompt.focus();
        }
        PanelAction::Refine(prompt) => {
            if let Some(d) = app.assist.driver.as_mut() {
                d.refine(&prompt);
            }
        }
        PanelAction::Stop => {
            if let Some(d) = app.assist.driver.as_mut() {
                d.stop();
            }
        }
        PanelAction::Answer(allow) => {
            if let Some(d) = app.assist.driver.as_mut() {
                d.answer(allow);
            }
        }
        PanelAction::Proposal(ProposalAction::AcceptAll) => {
            let result = app.assist.driver.as_mut().map(|d| d.accept(&mut app.session));
            match result {
                Some(Ok(())) => app.assist.panel.note(look.t("Changes applied as one undo step.")),
                Some(Err(e)) => app.assist.panel.note(format!("{} {}", look.t("Not applied."), look.t(&e.message))),
                None => {}
            }
        }
        PanelAction::Proposal(ProposalAction::Reject) => {
            if let Some(d) = app.assist.driver.as_mut() {
                d.reject();
            }
            app.assist.panel.note(look.t("Changes rejected."));
        }
        PanelAction::Proposal(ProposalAction::Show(i)) => show_change(app, i),
        PanelAction::Proposal(ProposalAction::Refine) => {}
        PanelAction::Close => app.assist.open = false,
    }
}

fn start(app: &mut SheetApp, look: &Look<'_>, ask: Ask) {
    // The panel recorded the request itself; the next frame makes the selection chip again.
    app.assist.chip_for.clear();
    let prefix = look.t("Assistant");
    let Some(driver) = app.assist.driver.as_mut() else { return };
    let assistant = app.assist.assistant.get_or_insert_with(|| make_assistant(AssistSettings::default()));
    match driver.start(&mut app.session, assistant, &ask, &prefix) {
        Ok(()) => {}
        Err(e) if e.kind == ErrorKind::ConsentNeeded => app.assist.consent_for = Some(ask),
        Err(e) => app.assist.panel.note(format!("{} {}", look.t(e.summary()), look.t(&e.message))),
    }
}

fn after_update(app: &mut SheetApp, look: &Look<'_>, update: Update) {
    match update {
        Update::Working | Update::Approval => {}
        Update::Failed(_) | Update::Cancelled | Update::Proposal | Update::Applied | Update::Answered => {
            let (status, has_proposal, usage) = match app.assist.driver.as_ref() {
                Some(d) => (d.status().cloned(), d.proposal().is_some(), None::<()>),
                None => return,
            };
            let _ = usage;
            if let Some(status) = status {
                if let Status::Done(outcome) = &status {
                    let usage = outcome.usage;
                    app.assist.assistant().record_usage(usage);
                    app.assist.save();
                }
                app.assist.panel.record(look, &status, has_proposal);
            }
            if update == Update::Applied {
                app.assist.panel.note(look.t("Changes applied as one undo step."));
            }
        }
    }
}

/// Moves the selection to change `i` of the proposal (its `Sheet!Cell` location).
fn show_change(app: &mut SheetApp, i: usize) {
    let loc = app.assist.driver.as_ref().and_then(|d| d.proposal()).and_then(|(_, c)| c.get(i)).and_then(|c| c.location.clone());
    if let Some(loc) = loc {
        // The change lives in the copy; the open workbook shows it after accepting. Jumping to
        // the place is still useful for the cells that existed before.
        let _ = app.run("edit.goTo", serde_json::json!({"reference": loc}));
    }
}

/// The "Built-in assistant" section of File › Options.
pub fn options_section(app: &mut SheetApp, ui: &mut egui::Ui) {
    if !app.assist.available() {
        return;
    }
    let ctx = ui.ctx().clone();
    let t = theme::Tokens::get(&ctx);
    let lang = i18n::current(&ctx);
    let tr = move |s: &str| lang.tr(s).to_string();
    let look = look(&tr, &t);
    ui.add_space(18.0);
    let ui_state = &mut app.assist;
    let _ = ui_state.assistant();
    let changed = match ui_state.assistant.as_mut() {
        Some(a) => ui_state.settings_section.show(ui, &look, a),
        None => false,
    };
    if changed {
        ui_state.save();
    }
}

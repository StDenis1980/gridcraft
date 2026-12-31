//! Tinta Office: File › Options › Connect an AI assistant. One click adds this app's MCP server to
//! the settings of Claude or Cursor, after showing what will change; the file is copied first
//! (`craft-agent-connect`). Where that can't be done, the same entry is offered to copy.
//!
//! The server works on files in the agent folder (`Documents/ArtCraft/Agents/GridCraft`, unless
//! the saved agent settings name others). While agents may drive this window the button is off,
//! so an agent can't add itself.

use std::path::{Path, PathBuf};

use craft_agent_connect::{Change, Client, Env, Error, Os, Plan, ServerSpec};

use super::{Language, SheetApp, Ui, dim};

/// The entry name in the assistant's settings.
const SERVER_NAME: &str = "tinta-calculo";

/// The MCP server entry: `cli mcp` with the agent folder as both roots.
fn server_spec(cli: &Path, read: Option<&Path>, write: Option<&Path>) -> Option<ServerSpec> {
    let (read, write) = (read?, write?);
    Some(ServerSpec {
        name: SERVER_NAME.into(),
        command: cli.to_path_buf(),
        args: vec![
            "mcp".into(),
            "--automation-read-root".into(),
            read.to_string_lossy().into_owned(),
            "--automation-write-root".into(),
            write.to_string_lossy().into_owned(),
        ],
    })
}

/// The CLI that sits beside the running app, when there is one the assistant could start.
fn cli_beside_app() -> Option<PathBuf> {
    // A Flatpak's files are not visible to an assistant outside the sandbox.
    if std::env::var_os("FLATPAK_ID").is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let cli = exe.with_file_name(if cfg!(windows) { "gridcraft-cli.exe" } else { "gridcraft-cli" });
    cli.is_file().then_some(cli)
}

/// What the page remembers between frames.
#[derive(Clone, Default)]
struct State {
    plan: Option<(Client, Plan)>,
    note: Option<String>,
}

pub(super) fn connect_section(app: &mut SheetApp, ui: &mut Ui, lang: Language) {
    let id = egui::Id::unique("gridcraft-connect-assistant");
    let mut state = ui.data(|d| d.get_temp::<State>(id)).unwrap_or_default();
    ui.add_space(18.0);
    super::section(ui, lang, "Connect an AI assistant");
    let folder = craft_control::agents::default_folder("GridCraft").filter(|f| std::fs::create_dir_all(f).is_ok());
    let spec = cli_beside_app().and_then(|cli| server_spec(&cli, folder.as_deref(), folder.as_deref()));
    let (Some(spec), Some(env)) = (spec, Env::from_process()) else {
        dim(ui, lang.tr("This installation can't be connected from here: the assistant needs the gridcraft-cli program beside the app and an agent folder. See the guide on tintaoffice.com."));
        ui.data_mut(|d| d.insert_temp(id, state));
        return;
    };
    dim(ui, lang.tr("Calculo adds itself to the assistant's settings. The assistant then opens and saves files only in the agent folder. Restart the assistant afterwards."));
    // While agents drive this window, only the person may connect: the buttons are off.
    let agents_active = app.agents.as_ref().is_some_and(|a| a.status().port.is_some());
    ui.add_enabled_ui(!agents_active, |ui| {
        for client in Client::ALL.into_iter().filter(|c| craft_agent_connect::is_installed(*c, &env)) {
            let label = lang.tr("Connect {assistant}…").replace("{assistant}", client.name());
            if ui.button(label).clicked() {
                state.note = None;
                let path = craft_agent_connect::config_path(client, &env);
                state.plan = match craft_agent_connect::plan(&path, &spec) {
                    Ok(plan) => Some((client, plan)),
                    Err(error) => {
                        state.note = Some(failure(lang, &error));
                        None
                    }
                };
            }
        }
        if let Some((client, plan)) = state.plan.clone() {
            preview(ui, lang, client, &plan, &mut state);
        }
    });
    if let Some(note) = &state.note {
        dim(ui, note);
    }
    copy_buttons(ui, lang, &spec, env.os);
    ui.data_mut(|d| d.insert_temp(id, state));
}

fn preview(ui: &mut Ui, lang: Language, client: Client, plan: &Plan, state: &mut State) {
    let what = match &plan.change {
        Change::Add => lang.tr("Adds {server} to {file}. A copy of the file is saved first."),
        Change::Replace { .. } => lang.tr("Replaces the existing {server} in {file}. A copy of the file is saved first."),
        Change::Unchanged => lang.tr("{server} is already in {file}. Nothing to change."),
    };
    dim(ui, &what.replace("{server}", &plan.server.name).replace("{file}", &plan.path.display().to_string()));
    let unchanged = plan.change == Change::Unchanged;
    let go = ui.add_enabled(!unchanged, egui::Button::new(lang.tr("Connect"))).clicked();
    if ui.button(lang.tr("Cancel")).clicked() {
        state.plan = None;
    } else if go {
        state.note = Some(match plan.apply() {
            Ok(_) => lang.tr("Connected. Restart {assistant}, then ask it to work on a workbook.").replace("{assistant}", client.name()),
            Err(error) => failure(lang, &error),
        });
        state.plan = None;
    }
}

fn failure(lang: Language, error: &Error) -> String {
    lang.tr("Couldn't connect: {error}. Nothing was changed.").replace("{error}", &error.to_string())
}

fn copy_buttons(ui: &mut Ui, lang: Language, spec: &ServerSpec, os: Os) {
    if ui.button(lang.tr("Copy settings")).clicked() {
        ui.ctx().copy_text(spec.snippet());
    }
    if ui.button(lang.tr("Copy command for Claude Code")).clicked() {
        ui.ctx().copy_text(spec.claude_code_command(os));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_roots_are_always_given_and_a_missing_folder_gives_no_entry() {
        let (a, b) = (Path::new("/a/in"), Path::new("/a/out"));
        let spec = server_spec(Path::new("/x/gridcraft-cli"), Some(a), Some(b)).unwrap();
        assert!(spec.args.contains(&"--automation-read-root".to_string()));
        assert!(spec.args.contains(&"--automation-write-root".to_string()));
        assert!(server_spec(Path::new("/x/gridcraft-cli"), None, Some(b)).is_none());
    }
}

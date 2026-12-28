//! What is done once after a login: the command, and what the user wanted to have saved.

use gpui_kit::Context;
use mrx_core::{Command, LoginChange, SecretKind};
use secrecy::SecretString;

use super::MainWindow;
use crate::login_target::Target;
use crate::strings;

impl MainWindow {
    /// The server has let the user in. The shell has started, or there is none.
    pub(super) fn logged_in(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let Some(login) = tab.login.take() else {
            return;
        };
        if let Some(command) = &login.command {
            tab.send(&typed_line(command));
        }
        if let (Some(target), Some((kind, value))) = (login.prompt.target(), login.prompt.take()) {
            self.save_secret(target, kind, value, cx);
        }
        if login.to_tree {
            self.save_to_tree(id, cx);
        }
    }

    fn save_secret(
        &mut self,
        target: &Target,
        kind: SecretKind,
        value: SecretString,
        cx: &mut Context<Self>,
    ) {
        let Some(workspace) = self.stage.workspace() else {
            return;
        };
        let saved = workspace.update(cx, |workspace, cx| {
            let id = target.owner(kind, &value, &workspace.document)?;
            let value = Some(value);
            let set = Command::SetSecret { id, kind, value };
            Some(workspace.run(set, LoginChange::Refuse, cx))
        });
        match saved {
            Some(Ok(_)) => {}
            Some(Err(error)) => self.problem = Some(strings::command_failed(&error).into()),
            None => self.problem = Some(strings::PASSWORD_NOT_SAVED.into()),
        }
    }
}

/// As if somebody had typed it and pressed Enter. Keys such as Ctrl+C are no part of a command.
fn typed_line(command: &str) -> String {
    let lines = command.lines();
    let lines = lines.map(|line| line.replace(|c: char| c.is_control() && c != '\t', ""));
    lines.map(|line| line + "\r").collect()
}

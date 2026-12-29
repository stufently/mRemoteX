//! The questions of logins, one at a time.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_core::{SecretKind, Source};
use mrx_ssh::LoginQuestion;

use super::MainWindow;
use super::tmux::Begins;
use crate::login_dialog::{self, Answers, Field, Form, Offer};
use crate::login_target::Target;
use crate::logins::Asked;
use crate::session_tab::SessionTab;
use crate::strings;
use crate::visible::visible_text;

impl MainWindow {
    fn asking(&self, login: u64) -> Option<(usize, &SessionTab)> {
        let mut tabs = self.tabs.iter().enumerate();
        tabs.find(|(_, tab)| {
            let current = tab.login.as_ref();
            current.is_some_and(|current| current.prompt.login == login)
        })
    }

    pub(super) fn ask_login(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        self.note_refusals(cx);
        // Otherwise the tab is closed, or connects anew.
        if self.asking(asked.login).is_some() {
            self.logins.push(asked);
            self.show_questions(window, cx);
        }
    }

    /// The first question that may be shown now.
    pub(super) fn next_login(&self) -> Option<(u64, &Asked)> {
        let may_ask = |login| self.asking(login).is_some_and(|(_, tab)| self.may_ask(tab));
        self.logins.next(may_ask)
    }

    /// Brings the dialog in line with the questions. One that has lost its login stays until the
    /// user closes it. The next one waits until nothing else is open: what the user types
    /// there must not go into another field.
    pub(super) fn show_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, dialog)) = &self.login_dialog {
            if !self.logins.has(*id) {
                dialog.end(window, cx);
            }
            return;
        }
        if window.has_active_dialog(cx) {
            return;
        }
        let Some((id, form)) = self
            .next_login()
            .and_then(|(id, asked)| Some((id, self.login_form(asked, cx)?)))
        else {
            return;
        };
        let main = cx.weak_entity();
        let dialog = login_dialog::open(form, window, cx, move |answers, window, cx| {
            let _ = main.update(cx, |main, cx| {
                main.login_answered(id, answers, window, cx);
            });
        });
        self.login_dialog = Some((id, dialog));
    }

    /// None: the tab is gone.
    fn login_form(&self, asked: &Asked, cx: &Context<Self>) -> Option<Form> {
        let (index, tab) = self.asking(asked.login)?;
        let prompt = &tab.login.as_ref()?.prompt;
        let address = strings::address(tab.origin.host.as_ref()?);
        let user = visible_text(&prompt.user);
        let mut lines = vec![strings::asking_tab(index + 1, &tab.origin.name)];
        let secret = |label: &str| Field {
            label: label.to_owned(),
            echo: false,
        };
        let (title, problem, fields) = match &asked.question {
            LoginQuestion::Password { retry, .. } => (
                strings::password_title(&user, &address),
                retry.then_some(strings::WRONG_LAST_PASSWORD),
                vec![secret(strings::PASSWORD)],
            ),
            LoginQuestion::Passphrase { path, retry } => {
                lines.push(strings::key_file(&visible_text(&path.to_string_lossy())));
                (
                    strings::passphrase_title(&user, &address),
                    retry.then_some(strings::WRONG_LAST_PASSPHRASE),
                    vec![secret(strings::PASSPHRASE)],
                )
            }
            LoginQuestion::Server {
                name,
                instructions,
                prompts,
                ..
            } => {
                lines.push(strings::SERVER_WRITES.to_owned());
                let texts = [name, instructions].map(|text| visible_text(text));
                lines.extend(texts.into_iter().filter(|text| !text.trim().is_empty()));
                let fields = prompts.iter().map(|prompt| {
                    let text = visible_text(prompt.text.trim());
                    Field {
                        label: match text.is_empty() {
                            true => strings::ANSWER.to_owned(),
                            false => text,
                        },
                        echo: prompt.echo,
                    }
                });
                (
                    strings::server_asks_title(&user, &address),
                    None,
                    fields.collect(),
                )
            }
        };
        let offer = prompt.offer(&asked.question).zip(prompt.target());
        Some(Form {
            title,
            lines,
            problem,
            fields,
            may_be_empty: matches!(asked.question, LoginQuestion::Server { .. }),
            offer: offer.map(|(kind, target)| self.offer(kind, target, cx)),
            is_unexpected: tab.begins() == Begins::Alone,
        })
    }

    fn offer(&self, kind: SecretKind, target: &Target, cx: &Context<Self>) -> Offer {
        let folder = self.stage.workspace().and_then(|workspace| {
            let tree = &workspace.read(cx).document.tree;
            let settings = tree.resolve(target.server)?;
            let from = match kind {
                SecretKind::Password => settings.password.from,
                SecretKind::Passphrase => settings.key_files.from,
            };
            match from {
                Source::Folder(folder) => Some(visible_text(&tree.get(folder)?.name)),
                Source::Own | Source::Default => None,
            }
        });
        let (label, note): (_, fn(&str) -> String) = match kind {
            SecretKind::Password => (strings::SAVE_PASSWORD, strings::password_not_for_folder),
            SecretKind::Passphrase => (strings::SAVE_PASSPHRASE, strings::passphrase_for_folder),
        };
        Offer {
            label,
            note: folder.map(|folder| note(&folder)),
        }
    }

    /// None cancels this login and no other.
    fn login_answered(
        &mut self,
        id: u64,
        answers: Option<Answers>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(asked) = self.logins.take(id) {
            let tab = self.asking(asked.login);
            let login = tab.and_then(|(_, tab)| tab.login.as_ref());
            // First: the login can end as soon as the session has the answer.
            if let (Some(login), Some(answers)) = (login, &answers) {
                login.prompt.answered();
                if let Some(kind) = login.prompt.offer(&asked.question) {
                    let typed = answers.values.first().filter(|_| answers.save);
                    login.prompt.keep(typed.map(|value| (kind, value.clone())));
                }
            }
            if let (Some(login), None) = (login, &answers) {
                login.prompt.cancelled();
            }
            let _ = asked.answer.send(answers.map(|answers| answers.values));
        }
        if let Some((_, dialog)) = self.login_dialog.take_if(|(shown, _)| *shown == id) {
            dialog.close(window, cx);
        }
        self.show_questions(window, cx);
    }
}

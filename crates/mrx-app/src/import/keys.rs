//! After an import: mRemoteNG keeps its keys elsewhere, so servers can have come without any way to
//! log in. One key for their folder is enough.

mod view;

use std::path::PathBuf;

use gpui_kit::{Context, SharedString, Window};
use mrx_core::{Before, Import, NodeId, OriginSource, Tree};

use super::ImportWindow;
use super::state::Step;
use crate::changes::{self, Outcome};
use crate::choose_file::{Wanted, choose_file, find_private_key};
use crate::properties::use_key;
use crate::question::Question;
use crate::strings;
use crate::visible::visible_text;

pub(super) struct Keys {
    folders: Vec<Folder>,
    /// How many servers are in no folder of the import.
    alone: usize,
}

struct Folder {
    id: NodeId,
    /// As it was right after the import, for when it is gone. Safe to show.
    name: String,
    /// How many of the new servers have no password.
    servers: usize,
    /// Why it has not got the key.
    problem: Option<SharedString>,
}

impl Keys {
    /// None: the file has named the keys itself.
    pub(super) fn after_import(
        source: OriginSource,
        import: &Import,
        before: &Before,
        tree: &Tree,
    ) -> Option<Self> {
        if source == OriginSource::SshConfig {
            return None;
        }
        let file = import
            .nodes
            .iter()
            .map(|node| node.origin.clone())
            .collect();
        let found = before.undecided(&file, tree);
        let folders = found.folders.into_iter().filter_map(|(id, servers)| {
            Some(Folder {
                id,
                name: visible_text(&tree.get(id)?.name),
                servers,
                problem: None,
            })
        });
        Some(Self {
            folders: folders.collect(),
            alone: found.alone,
        })
    }
}

impl ImportWindow {
    fn folder(&mut self, id: NodeId) -> Option<&mut Folder> {
        let Step::Done(Some(keys)) = &mut self.step else {
            return None;
        };
        keys.folders.iter_mut().find(|folder| folder.id == id)
    }

    /// The tree has news, and the page shows the keys of now.
    pub(super) fn follow_keys(&self, cx: &mut Context<Self>) {
        if matches!(self.step, Step::Done(Some(_))) {
            cx.notify();
        }
    }

    fn choose_key(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        choose_file(
            Wanted::Key,
            window,
            cx,
            move |this, chosen, window, cx| match chosen {
                Ok(path) => find_private_key(path, window, cx, move |this, path, window, cx| {
                    this.set_key(id, path, None, window, cx);
                }),
                Err(problem) => this.set_problem(id, Some(problem.into()), cx),
            },
        );
    }

    /// `given_up`: the key that the user has agreed to lose.
    fn set_key(
        &mut self,
        id: NodeId,
        path: PathBuf,
        given_up: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The window can be closed by now.
        if self.folder(id).is_none() {
            return;
        }
        let node = self.workspace.read(cx).document.tree.get(id);
        let first = node.and_then(|node| Some((node, node.own.key_files.as_ref()?.first()?)));
        if let Some((node, old)) = first
            && *old != path
            && given_up.as_ref() != Some(old)
        {
            let old = old.clone();
            let question = Question {
                title: strings::replace_folder_key(&visible_text(&node.name)).into(),
                text: vec![strings::REPLACE_FOLDER_KEY_TEXT.into()],
                names: vec![visible_text(&old.to_string_lossy())],
                agree: ("import-key-agree", strings::REPLACE),
            };
            let this = cx.entity();
            let workspace = self.workspace.clone();
            changes::ask(&workspace, question, window, cx, move |yes, window, cx| {
                if yes {
                    this.update(cx, |this, cx| {
                        this.set_key(id, path, Some(old), window, cx);
                    });
                }
            });
            return;
        }
        let this = cx.entity();
        let change = use_key(id, path);
        changes::run(
            &self.workspace,
            change,
            window,
            cx,
            move |outcome, _, cx| {
                let problem = match outcome {
                    Outcome::Failed(error) => Some(strings::command_failed(&error).into()),
                    Outcome::Done(_) | Outcome::Refused => None,
                };
                this.update(cx, |this, cx| this.set_problem(id, problem, cx));
            },
        );
    }

    fn set_problem(&mut self, id: NodeId, problem: Option<SharedString>, cx: &mut Context<Self>) {
        if let Some(folder) = self.folder(id) {
            folder.problem = problem;
            cx.notify();
        }
    }
}

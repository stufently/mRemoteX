//! The folders that need a key, each with its button.

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, TestSupportExt as _, div, rems};
use mrx_core::{AuthKind, Resolved, Source, Tree};

use super::super::ImportWindow;
use super::{Folder, Keys};
use crate::properties::other_keys;
use crate::strings;
use crate::visible::visible_text;

/// How many folders have a button here. A file can have thousands.
const SHOWN_FOLDERS: usize = 50;

impl ImportWindow {
    pub(in crate::import) fn keys(&self, keys: &Keys, cx: &Context<Self>) -> Div {
        let more = keys.folders.len().saturating_sub(SHOWN_FOLDERS);
        let folders = keys.folders.iter().take(SHOWN_FOLDERS).enumerate();
        let folders = folders.map(|(index, folder)| self.folder_row(index, folder, cx));
        let list = (!keys.folders.is_empty()).then(|| {
            v_flex()
                .gap_2()
                .child(Label::new(strings::CHOOSE_KEYS).id("import-keys-text"))
                .child(
                    div()
                        .id("import-key-folders")
                        .test_support()
                        .w_full()
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded_md()
                        .child(
                            v_flex()
                                .max_h(rems(11.))
                                .px_2()
                                .py_1()
                                .gap_2()
                                .overflow_y_scrollbar()
                                .children(folders),
                        ),
                )
                .children(
                    (more > 0)
                        .then(|| Label::new(strings::more_key_folders(more)).id("import-key-more")),
                )
        });
        let alone = (keys.alone > 0).then(|| {
            Label::new(strings::servers_without_folder(keys.alone)).id("import-key-alone")
        });
        v_flex()
            .gap_2()
            .child(Label::new(strings::PUTTY_KEYS).id("import-putty"))
            .children(list)
            .children(alone)
    }

    fn folder_row(&self, index: usize, folder: &Folder, cx: &Context<Self>) -> Div {
        let tree = &self.workspace.read(cx).document.tree;
        let node = tree.get(folder.id);
        let name = node.map_or(folder.name.clone(), |node| visible_text(&node.name));
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let now = match tree.resolve(folder.id) {
            Some(settings) => key_of_now(&settings, tree),
            None => vec![strings::FOLDER_IS_GONE.to_owned()],
        };
        let now = now.into_iter().enumerate().map(|(line, text)| {
            let id = ("import-key-now", 2 * index + line);
            Label::new(text).id(id).text_xs().text_color(muted)
        });
        let problem = folder.problem.clone().filter(|_| node.is_some());
        let problem = problem.map(|problem| {
            let id = ("import-key-problem", index);
            Label::new(problem).id(id).text_xs().text_color(danger)
        });
        let choose = node.is_some().then(|| {
            let id = folder.id;
            Button::new(("import-key", index))
                .label(strings::CHOOSE_KEY)
                .accessibility_label(strings::choose_key_for(&name))
                .on_click(cx.listener(move |this, _, window, cx| this.choose_key(id, window, cx)))
        });
        let title = Label::new(strings::folder_without_passwords(&name, folder.servers));
        h_flex()
            .gap_2()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(title.id(("import-key-folder", index)))
                    .children(now)
                    .children(problem),
            )
            .children(choose)
    }
}

/// The key that the folder has or inherits, and whether anything logs in with it.
fn key_of_now(settings: &Resolved, tree: &Tree) -> Vec<String> {
    let keys = &settings.key_files;
    let Some(first) = keys.value.first() else {
        return Vec::new();
    };
    let mut key = strings::key_now(
        &visible_text(&first.to_string_lossy()),
        other_keys(&keys.value).len(),
    );
    if let Source::Folder(above) = keys.from
        && let Some(above) = tree.get(above)
    {
        key = strings::from_folder(&key, &visible_text(&above.name));
    }
    let unused = settings.auth.value == AuthKind::Password;
    let unused = unused.then(|| strings::KEY_IS_NOT_USED.to_owned());
    std::iter::once(key).chain(unused).collect()
}

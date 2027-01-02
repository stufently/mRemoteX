//! What is selected, open and searched for.

use gpui_kit::{Context, SharedString, Window};
use mrx_core::{NodeId, NodeKind};

use super::branches::RowId;
use super::rows::{Found, folders_of};
use super::{Selected, TreeView};

impl TreeView {
    /// The keyboard and the mouse change the selection of the list.
    pub(super) fn take_selection(&mut self, cx: &mut Context<Self>) {
        let entry = self.list.read(cx).selected_entry();
        let selected = entry.and_then(|entry| self.nodes.get(&entry.item().id).copied());
        let nodes = [self.selected, selected].map(|row| row.map(RowId::node));
        self.selected = selected;
        if nodes[0] != nodes[1] {
            cx.emit(Selected(nodes[1]));
        }
        cx.notify();
    }

    pub(super) fn set_open(&mut self, key: &SharedString, open: bool, cx: &mut Context<Self>) {
        let id = match self.nodes.get(key) {
            Some(&RowId::Node(id)) => id,
            // The agents of a session are always there.
            Some(RowId::Session(..) | RowId::Agent(..) | RowId::Tab(..)) => {
                return self.rebuild(cx);
            }
            None => return,
        };
        let node = self.workspace.read(cx).document.tree.get(id);
        if node.is_some_and(|node| node.kind != NodeKind::Folder) {
            match open {
                true => self.folded.remove(&id),
                false => self.folded.insert(id),
            };
            return self.rebuild(cx);
        }
        // A search does not change what is open without it.
        if let Some(found) = &mut self.found {
            match open {
                true => found.open.insert(id),
                false => found.open.remove(&id),
            };
            return self.rebuild(cx);
        }
        self.workspace.update(cx, |workspace, cx| {
            let mut expanded = workspace.document.session.expanded.clone();
            expanded.retain(|&other| other != id);
            if open {
                expanded.push(id);
            }
            workspace.set_expanded(expanded, cx);
        });
    }

    pub(super) fn toggle(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let key = RowId::Node(id).key();
        let list = self.list.read(cx);
        let entry = list.index_of(&key).and_then(|index| list.entry(index));
        if let Some(is_open) = entry.map(|entry| entry.is_expanded()) {
            self.set_open(&key, !is_open, cx);
        }
    }

    pub(super) fn select(&mut self, row: RowId, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            let index = list.index_of(&row.key());
            list.set_selected_index(index, cx);
        });
    }

    /// Selects a new node, even if its folder is closed or a search hides it.
    pub(super) fn reveal(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        self.end_search(window, cx);
        let document = &self.workspace.read(cx).document;
        let mut expanded = document.session.expanded.clone();
        for folder in folders_of(&document.tree, id) {
            if !expanded.contains(&folder) {
                expanded.push(folder);
            }
        }
        self.workspace
            .update(cx, |workspace, cx| workspace.set_expanded(expanded, cx));
        self.selected = Some(RowId::Node(id));
        self.rebuild(cx);
        self.list.update(cx, |list, _| {
            if let Some(index) = list.index_of(&RowId::Node(id).key()) {
                list.scroll_to_item(index, gpui_kit::ScrollStrategy::Center);
            }
        });
        cx.emit(Selected(Some(id)));
    }

    pub(super) fn search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_string();
        let tree = &self.workspace.read(cx).document.tree;
        self.found = (!query.trim().is_empty()).then(|| Found::new(tree, &query));
        self.rebuild(cx);
    }

    pub(super) fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        if self.found.take().is_some() {
            self.rebuild(cx);
        }
    }

    pub(super) fn go_to_first_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = &self.workspace.read(cx).document.tree;
        let first = tree.find(&self.search.read(cx).text().to_string());
        if let Some(&first) = first.first() {
            self.select(RowId::Node(first), cx);
            self.focus(window, cx);
        }
    }
}

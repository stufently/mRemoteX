//! The window of the system for choosing a file.

use std::path::PathBuf;

use gpui_kit::{Context, PathPromptOptions, Window};

use crate::strings;

/// `then` gets the file, or why the window could not be opened. Nothing happens if nobody chooses
/// one, or if the view has gone. Much can have changed until then.
pub fn choose_file<V: 'static>(
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, Result<PathBuf, &'static str>, &mut Window, &mut Context<V>) + 'static,
) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn_in(window, async move |this, cx| {
        let chosen = match chosen.await {
            Ok(Ok(Some(paths))) => paths.into_iter().next().map(Ok),
            Ok(Err(_)) => Some(Err(strings::NO_FILE_DIALOG)),
            // Cancelled.
            Ok(Ok(None)) | Err(_) => None,
        };
        if let Some(chosen) = chosen {
            let _ = this.update_in(cx, |this, window, cx| then(this, chosen, window, cx));
        }
    })
    .detach();
}

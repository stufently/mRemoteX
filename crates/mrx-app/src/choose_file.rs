//! The window of the system for choosing a file.

#[cfg(windows)]
pub mod windows;

use std::path::PathBuf;

use gpui_kit::{Context, PathPromptOptions, Task, Window};
use mrx_core::OriginSource;
#[cfg(windows)]
use tokio::sync::oneshot;

#[cfg(any(windows, test))]
use crate::import::Computer;
use crate::strings;

/// What the file is for. Each has a folder where the window begins, and Windows remembers for each
/// where the last file was chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wanted {
    Key,
    Import(OriginSource),
}

impl Wanted {
    /// Where such files usually are. None: nobody knows.
    #[cfg(any(windows, test))]
    fn folder(self, computer: &Computer) -> Option<PathBuf> {
        computer.usual_folder(match self {
            Self::Key => OriginSource::SshConfig,
            Self::Import(source) => source,
        })
    }
}

/// The window could not be opened.
struct NoWindow;

type Chosen = Result<Option<PathBuf>, NoWindow>;

/// `then` gets the file, or why the window could not be opened. Nothing happens if nobody chooses
/// one, or if the view has gone. Much can have changed until then.
pub fn choose_file<V: 'static>(
    wanted: Wanted,
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, Result<PathBuf, &'static str>, &mut Window, &mut Context<V>) + 'static,
) {
    let chosen = ask(wanted, window, cx);
    cx.spawn_in(window, async move |this, cx| {
        let chosen = match chosen.await {
            Ok(Some(path)) => Ok(path),
            Err(NoWindow) => Err(strings::NO_FILE_DIALOG),
            // Cancelled.
            Ok(None) => return,
        };
        let _ = this.update_in(cx, |this, window, cx| then(this, chosen, window, cx));
    })
    .detach();
}

/// `then` gets the private key if this is the public one next to it: a login needs that one, and the
/// two look the same in the window of the system. The disk can be slow, so much can have changed
/// until then, too.
pub fn find_private_key<V: 'static>(
    path: PathBuf,
    window: &Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, PathBuf, &mut Window, &mut Context<V>) + 'static,
) {
    let found = cx.background_executor().spawn(async { private_key(path) });
    cx.spawn_in(window, async move |this, cx| {
        let path = found.await;
        let _ = this.update_in(cx, |this, window, cx| then(this, path, window, cx));
    })
    .detach();
}

fn private_key(path: PathBuf) -> PathBuf {
    let is_public = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pub"));
    let private = path.with_extension("");
    match is_public && private.is_file() {
        true => private,
        false => path,
    }
}

/// The window of GPUI cannot begin in a folder.
#[cfg(windows)]
fn ask<V: 'static>(wanted: Wanted, window: &Window, cx: &mut Context<V>) -> Task<Chosen> {
    // A window of a test has no handle.
    let Some(owner) = crate::clipboard::windows::handle(window) else {
        return ask_gpui(cx);
    };
    let folder = wanted.folder(&Computer::of(cx));
    let answer: oneshot::Receiver<_> = windows::ask(owner, wanted, folder);
    cx.spawn(async move |_, _| match answer.await {
        Ok(Ok(chosen)) => Ok(chosen),
        // Without an answer the thread has not begun.
        Ok(Err(_)) | Err(_) => Err(NoWindow),
    })
}

#[cfg(not(windows))]
fn ask<V: 'static>(_: Wanted, _: &Window, cx: &mut Context<V>) -> Task<Chosen> {
    ask_gpui(cx)
}

fn ask_gpui<V: 'static>(cx: &mut Context<V>) -> Task<Chosen> {
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |_, _| match answer.await {
        Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
        Ok(Err(_)) => Err(NoWindow),
        Err(_) => Ok(None),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn the_window_begins_where_such_files_are() {
        let home = tempfile::tempdir().unwrap();
        let roaming = home.path().join("roaming");
        let computer = Computer {
            home: home.path().to_owned(),
            env: [("AppData".to_owned(), roaming.to_str().unwrap().to_owned())].into(),
            read: Arc::new(|_| unreachable!()),
        };
        let ssh = home.path().join(".ssh");
        for (wanted, folder) in [
            (Wanted::Key, ssh.clone()),
            (Wanted::Import(OriginSource::SshConfig), ssh),
            (
                Wanted::Import(OriginSource::MremoteNg),
                roaming.join("mRemoteNG"),
            ),
        ] {
            assert_eq!(wanted.folder(&computer), Some(folder), "{wanted:?}");
        }
    }
}

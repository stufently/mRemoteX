//! The settings of the program: what counts now, and the way to change and save it. The file
//! belongs to the store; the thread of the saver reads and writes it, because that one has the
//! lock of the folder.

mod choice;
mod launch;
mod master;
mod notifying;
mod number;
pub mod place;
mod theme;
mod view;

use std::ffi::OsString;
use std::time::Duration;

use gpui_kit::{App, Global, SharedString};
use mrx_store::{Settings, Warning, WindowPlace};
use tokio::sync::oneshot;

use crate::saver::{Loaded, Saver};
use crate::strings;

pub use master::Kind;
#[cfg(test)]
pub use master::{MasterDialog, open as open_master};
pub use theme::{follow, follow_value};
pub use view::open as open_dialog;

/// The buttons of the load test and the report about memory, for testers.
const LOAD_TEST_FLAG: &str = "--load-test";

/// `arguments` with the name of the program at the front.
pub fn is_load_test(arguments: impl Iterator<Item = OsString>) -> bool {
    arguments.skip(1).any(|argument| argument == LOAD_TEST_FLAG)
}

struct Preferences {
    now: Settings,
    /// What the file has, or is going to have.
    sent: Settings,
    /// None: the file was not read yet, or could not be. Saving would put default settings in
    /// the place of what is there.
    saver: Option<Saver>,
    /// Why settings were not read or not saved.
    problem: Option<SharedString>,
    /// How often they came from the file.
    reads: usize,
}

impl Global for Preferences {}

/// Before the first window. Without `loaded` the default settings count until `loaded`.
pub fn init(cx: &mut App) {
    cx.set_global(Preferences {
        now: Settings::default(),
        sent: Settings::default(),
        saver: None,
        problem: None,
        reads: 0,
    });
}

/// Takes the settings if they were read already, or as soon as they are.
pub fn begin(mut read: oneshot::Receiver<Loaded>, saver: Option<Saver>, cx: &mut App) {
    match read.try_recv() {
        Ok(settings) => loaded(settings, saver, cx),
        Err(oneshot::error::TryRecvError::Closed) => {}
        Err(oneshot::error::TryRecvError::Empty) => {
            cx.spawn(async move |cx| {
                if let Ok(settings) = read.await {
                    cx.update(|cx| loaded(settings, saver, cx));
                }
            })
            .detach();
        }
    }
}

/// The file was read. From now on changes are saved, but not over a file that can be good.
fn loaded((settings, warning): Loaded, saver: Option<Saver>, cx: &mut App) {
    let preferences = cx.global_mut::<Preferences>();
    // The window can have moved before a slow disk has answered.
    let window = preferences.now.window.or(settings.window);
    preferences.sent = settings.clone();
    preferences.now = Settings { window, ..settings };
    let unreadable = matches!(warning, Some(Warning::SettingsUnreadable(_)));
    preferences.saver = saver.filter(|_| !unreadable);
    preferences.problem = warning.map(|warning| strings::warning(&warning).into());
    preferences.reads += 1;
    cx.refresh_windows();
}

/// Another number after the file was read: what keeps a setting for itself has to begin anew.
pub fn reads(cx: &App) -> usize {
    let preferences = cx.try_global::<Preferences>();
    preferences.map_or(0, |preferences| preferences.reads)
}

/// The settings that count now.
pub fn current(cx: &App) -> Settings {
    let preferences = cx.try_global::<Preferences>();
    preferences.map_or_else(Settings::default, |preferences| preferences.now.clone())
}

/// How long a server may take to accept a connection.
pub fn connect_limit(cx: &App) -> Duration {
    Duration::from_secs(current(cx).connect_timeout_secs.into())
}

/// The width of the tree next to the tabs, in pixels.
pub fn tree_width(cx: &App) -> u16 {
    current(cx).tree_width
}

/// Call it when the user has let go of the edge: every call writes the file.
pub fn set_tree_width(width: u16, cx: &mut App) {
    let range = Settings::TREE_WIDTH;
    let width = width.clamp(*range.start(), *range.end());
    change(cx, |settings| settings.tree_width = width);
}

/// Changes the settings and saves them. Terminals that are open keep their scrollback.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Settings)) {
    change_in_memory(cx, change);
    save(cx);
    cx.refresh_windows();
}

/// A window that is being moved must not write a file for each step.
pub fn note_place(place: WindowPlace, cx: &mut App) {
    change_in_memory(cx, |settings| settings.window = Some(place));
}

fn change_in_memory(cx: &mut App, change: impl FnOnce(&mut Settings)) {
    if cx.has_global::<Preferences>() {
        change(&mut cx.global_mut::<Preferences>().now);
    }
}

/// Sends what the file does not have yet. The document of the user never waits for it, and the
/// end of the program only for a moment.
pub fn save(cx: &mut App) {
    if !cx.has_global::<Preferences>() {
        return;
    }
    let preferences = cx.global_mut::<Preferences>();
    let Some(saver) = &preferences.saver else {
        return;
    };
    if preferences.now == preferences.sent {
        return;
    }
    preferences.sent = preferences.now.clone();
    let saved = saver.save_settings(preferences.now.clone());
    cx.spawn(async move |cx| {
        let broke = |_| Err(strings::SAVING_BROKE.to_owned());
        let saved = saved.await.unwrap_or_else(broke);
        cx.update(|cx| {
            let problem = saved.err().map(|error| strings::settings_not_saved(&error));
            cx.global_mut::<Preferences>().problem = problem.map(Into::into);
            cx.refresh_windows();
        });
    })
    .detach();
}

pub fn problem(cx: &App) -> Option<SharedString> {
    cx.try_global::<Preferences>()?.problem.clone()
}

/// The user has read it.
pub fn dismiss_problem(cx: &mut App) {
    cx.global_mut::<Preferences>().problem = None;
    cx.refresh_windows();
}

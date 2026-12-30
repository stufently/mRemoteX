//! A window that tries on a real Windows what stage 4 needs: alerts and a click on them, the
//! number on the taskbar button and the list of changes. It opens only with `--probe-alerts`,
//! instead of the program: it does not open the data folder and connects to nothing. It goes away
//! when the alerts of the program are there.

mod alerts;
mod badge;
mod changes;
mod journal;
mod listen;
mod problem;
mod registry;
mod system;
mod view;
mod window;

use std::ffi::OsString;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use tokio::sync::mpsc::unbounded_channel;

use crate::{fatal, strings};
pub use problem::Problem;
pub use system::Setting;
use system::Windows;
use window::Probe;

const FLAG: &str = "--probe-alerts";

/// Not the name that the program is going to have: the tester turns the alerts of this one off, and
/// Windows remembers that.
const APP_ID: &str = "mRemoteX.Probe";

const SIZE: Size<Pixels> = size(px(760.), px(680.));

/// `arguments` with the name of the program at the front.
pub fn is_wanted(arguments: impl Iterator<Item = OsString>) -> bool {
    arguments.skip(1).any(|argument| argument == FLAG)
}

/// Returns when the window is closed.
pub fn run() {
    let (events, heard) = unbounded_channel();
    // Before the window: Windows says early that it has a button.
    let _hooks = listen::start(events);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            begin(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, SIZE, cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some(strings::probe_title().into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let window = gpui_kit::open_window(options, cx, move |window, cx| {
                let system = Rc::new(Windows::new(APP_ID, window));
                cx.new(|cx| Probe::new(system, heard, window, cx))
            });
            cx.spawn(async move |_| {
                if let Err(error) = window.await {
                    fatal::show_error(&strings::window_open_failed(error));
                    std::process::exit(1);
                }
            })
            .detach();
        });
}

/// Without a name for Windows GPUI shows no alert.
fn begin(cx: &mut App) {
    gpui_kit::init(cx);
    cx.set_app_identity(APP_ID, strings::PROBE);
}

#[cfg(test)]
mod tests;

// Release builds must not open a console window next to the GUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_setup;
mod agents;
mod alerts;
mod changes;
mod check_box;
mod choose_file;
mod choose_session;
mod clipboard;
mod connect_form;
mod double_click;
mod fatal;
mod host_keys;
mod import;
mod input_order;
mod instance;
mod lines;
mod load_test;
mod local_shells;
mod login_dialog;
mod login_target;
mod logins;
mod main_window;
mod memory;
mod new_session;
mod open_address;
mod password_clipboard;
mod properties;
mod question;
mod quick_connect;
mod readable;
mod saver;
mod scrollbar;
mod search_bar;
mod session_tab;
mod settings;
mod start;
#[cfg(all(test, windows))]
mod start_tests;
#[cfg(test)]
mod started;
mod strings;
mod system;
mod tabs;
mod terminal_view;
#[cfg(test)]
mod test_program;
mod tmux;
mod tree_view;
mod unlock;
mod visible;
mod workspace;

use std::time::Duration;

use gpui_kit::*;
use main_window::MainWindow;
use saver::{End, SaverEnd};
use system::NoDataDir;
use workspace::LeftBehind;

/// How long the end of the program waits for the disk.
const SAVE_LIMIT: Duration = Duration::from_secs(30);

fn main() {
    // Nothing may come before this: it could load a DLL.
    let only_system_dlls = system::only_system_dlls();
    fatal::install_panic_hook();
    if let Err(error) = only_system_dlls {
        fatal::show_error(&strings::no_dll_rule(error));
        std::process::exit(1);
    }
    let folder = match system::own_data_dir() {
        Ok(dir) => Some(dir.path),
        // The window opens and says so.
        Err(NoDataDir::AppData) => None,
        // The data can be somewhere else than it seems.
        Err(error) => {
            fatal::show_error(&strings::no_data_dir(&error));
            std::process::exit(1);
        }
    };
    // Terminals parse the output on these threads. One of them can hold a thread
    // for a while, so a single one would not do.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build();
    let runtime = match runtime {
        Ok(runtime) => runtime,
        Err(error) => {
            fatal::show_error(&strings::no_runtime(error));
            std::process::exit(1);
        }
    };
    let (mut start, saver) = match start::open(&runtime, folder, fatal::show_error) {
        Ok(opened) => opened,
        Err(exit_code) => std::process::exit(exit_code),
    };
    start.load_test = settings::is_load_test(std::env::args_os());
    let handle = runtime.handle().clone();
    // It has to be there before the first window. Without it the program still works.
    let input_order = input_order::install();
    let keys_in_order = input_order.is_ok();
    // `Assets` bundles the icons that the components draw.
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            terminal_view::init(cx);
            main_window::init(cx);
            tree_view::init(cx);
            double_click::init(cx);
            start.begin_settings(cx);
            start.system = alerts::begin(&start.folder, cx);
            let (display_id, bounds) = settings::place::first(settings::current(cx).window, cx);
            let options = WindowOptions {
                display_id,
                window_bounds: Some(bounds),
                window_min_size: Some(settings::place::MIN_SIZE),
                titlebar: Some(TitlebarOptions {
                    title: Some(strings::window_title().into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let window = gpui_kit::open_window(options, cx, move |window, cx| {
                let main = cx.new(|cx| MainWindow::new(handle, keys_in_order, start, window, cx));
                if let Some(saver) = saver {
                    // Here and not after `run`: when Windows shuts down, that never returns.
                    // After the window: it can have something to save a last time.
                    cx.on_app_quit(move |cx| {
                        settings::save(cx);
                        finish(&saver);
                        async {}
                    })
                    .detach();
                }
                // After the save: this waits for the user.
                cx.on_app_quit(|cx| {
                    if cx.has_global::<LeftBehind>() {
                        fatal::show_error(strings::NOT_CLEARED_AT_THE_END);
                    }
                    async {}
                })
                .detach();
                main
            });
            cx.spawn(async move |_| {
                if let Err(error) = window.await {
                    // GPUI quits when the last window closes. There was none, so
                    // without this exit an invisible process would keep running.
                    fatal::show_error(&strings::window_open_failed(error));
                    std::process::exit(1);
                }
            })
            .detach();
        });
    // A key file on a dead network drive must not keep the program running.
    runtime.shutdown_background();
}

/// Waits for the last save, and starts the program again if the user wants that.
fn finish(saver: &SaverEnd) {
    match saver.finish(SAVE_LIMIT) {
        End::Done => {}
        End::Restart => {
            if let Err(error) = system::start_again() {
                fatal::show_error(&strings::no_restart(&error));
            }
        }
        End::TooSlow => fatal::show_error(strings::NOT_SAVED_IN_TIME),
        End::Failed(reason) => fatal::show_error(&strings::closed_unsaved(&reason)),
    }
}

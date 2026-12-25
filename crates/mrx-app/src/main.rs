// Release builds must not open a console window next to the GUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod connect_form;
mod fatal;
mod host_keys;
mod input_order;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the start of task 12 calls it on `InUse`")
)]
mod instance;
mod load_test;
mod main_window;
mod memory;
mod session_tab;
#[cfg(all(test, windows))]
mod start_tests;
mod strings;
mod system;
mod tabs;
mod terminal_view;
#[cfg(all(test, windows))]
mod test_program;

use gpui_kit::*;
use main_window::MainWindow;
use system::NoDataDir;

fn main() {
    // Nothing may come before this: it could load a DLL.
    let only_system_dlls = system::only_system_dlls();
    fatal::install_panic_hook();
    if let Err(error) = only_system_dlls {
        fatal::show_error(&strings::no_dll_rule(error));
        std::process::exit(1);
    }
    let known_hosts = match system::known_hosts_path() {
        Ok(path) => Some(path),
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
            let options = WindowOptions {
                // The memory limit is defined for 120 columns: about this width.
                window_bounds: Some(WindowBounds::centered(None, size(px(990.), px(800.)), cx)),
                window_min_size: Some(size(px(640.), px(400.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(strings::window_title().into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let window = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| MainWindow::new(handle, keys_in_order, known_hosts, window, cx))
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

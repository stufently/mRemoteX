// Release builds must not open a console window next to the GUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// The window of Task 8 is the first user of these modules.
#[allow(dead_code)]
mod connect_form;
mod fatal;
#[allow(dead_code)]
mod memory;
mod strings;
#[allow(dead_code)]
mod tabs;
#[allow(dead_code)]
mod terminal_view;

use gpui_kit::{component::label::Label, *};

struct MainWindow;

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(Label::new(strings::NO_CONNECTION))
    }
}

fn main() {
    fatal::install_panic_hook();
    // `Assets` bundles the icons that the components draw.
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            terminal_view::init(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1200.), px(800.)), cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some(strings::APP_TITLE.into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let window = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| MainWindow));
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
}

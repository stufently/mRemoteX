//! What Windows says about our notifications. It shows nothing and returns no error if somebody has
//! turned them off there.

use std::rc::Rc;

use gpui_kit::{App, Global};

use super::System;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Permission {
    /// There is no answer yet.
    #[default]
    Unasked,
    Given,
    OffForUser,
    OffForProgram,
    OffByPolicy,
    OffByManifest,
    /// Windows has answered with this code. Before the first notification that is no problem: it
    /// does not know the name of the program yet.
    Unknown(i32),
}

struct Answer(Permission);

impl Global for Answer {}

/// The last answer.
pub fn permission(cx: &App) -> Permission {
    let answer = cx.try_global::<Answer>();
    answer.map_or_else(Permission::default, |answer| answer.0)
}

/// Asks again: a person can change it at any time.
pub fn ask_permission(system: &Rc<dyn System>, cx: &App) {
    let asking = system.permission(cx);
    cx.spawn(async move |cx| {
        let now = asking.await;
        cx.update(|cx| {
            if permission(cx) != now {
                cx.set_global(Answer(now));
                // The settings can be open.
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

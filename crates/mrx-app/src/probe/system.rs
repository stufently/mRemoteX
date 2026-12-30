//! The calls to Windows that GPUI has not.

use gpui_kit::Window;
use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    ITaskbarList3, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT,
    QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetForegroundWindow, HICON, ICONINFO,
};
use windows::core::{self, HSTRING, PCWSTR};

use super::problem::Problem;
use super::{badge, registry};
use crate::{clipboard, strings};

/// Each part is a name, or why Windows does not say it.
pub struct Setting {
    /// Whether Windows shows the alerts of the program, in the words of its documentation.
    pub app: Result<&'static str, Problem>,
    /// Whether the user can be disturbed now: a game, a presentation and the like.
    pub user: Result<&'static str, Problem>,
}

/// Tests have another one: they must not leave alerts on a computer.
pub trait System {
    fn setting(&self) -> Setting;
    /// How many alerts are in the notification center.
    fn kept(&self) -> Result<u32, Problem>;
    fn show_number(&self, number: Option<u32>, scale: f32) -> Result<(), Problem>;
    fn is_in_front(&self) -> bool;
    fn has_activator(&self) -> bool;
    fn set_activator(&self, on: bool) -> Result<(), Problem>;
    fn clean(&self) -> Result<(), Problem>;
}

pub struct Windows {
    app: &'static str,
    window: HWND,
}

impl Windows {
    pub fn new(app: &'static str, window: &Window) -> Self {
        let window = clipboard::windows::handle(window).unwrap_or(std::ptr::null_mut());
        Self {
            app,
            window: HWND(window),
        }
    }

    fn setting_name(&self) -> core::Result<&'static str> {
        let app = HSTRING::from(self.app);
        let setting = ToastNotificationManager::CreateToastNotifierWithId(&app)?.Setting()?;
        Ok(match setting {
            NotificationSetting::Enabled => "Enabled",
            NotificationSetting::DisabledForApplication => "DisabledForApplication",
            NotificationSetting::DisabledForUser => "DisabledForUser",
            NotificationSetting::DisabledByGroupPolicy => "DisabledByGroupPolicy",
            NotificationSetting::DisabledByManifest => "DisabledByManifest",
            _ => strings::ANOTHER_VALUE,
        })
    }
}

impl System for Windows {
    fn setting(&self) -> Setting {
        Setting {
            app: self.setting_name().map_err(Problem::new),
            user: user_state().map_err(Problem::new),
        }
    }

    fn kept(&self) -> Result<u32, Problem> {
        let app = HSTRING::from(self.app);
        let kept = ToastNotificationManager::History()
            .and_then(|history| history.GetHistoryWithId(&app))
            .and_then(|alerts| alerts.Size());
        kept.map_err(Problem::new)
    }

    fn show_number(&self, number: Option<u32>, scale: f32) -> Result<(), Problem> {
        show_number(self.window, number, scale).map_err(Problem::new)
    }

    fn is_in_front(&self) -> bool {
        // SAFETY: the function takes nothing.
        unsafe { GetForegroundWindow() == self.window }
    }

    fn has_activator(&self) -> bool {
        registry::has_activator(self.app)
    }

    fn set_activator(&self, on: bool) -> Result<(), Problem> {
        registry::set_activator(self.app, on).map_err(Problem::new)
    }

    fn clean(&self) -> Result<(), Problem> {
        registry::clean(self.app).map_err(Problem::new)
    }
}

fn user_state() -> core::Result<&'static str> {
    use strings::user_state as state;

    // SAFETY: the function takes nothing.
    let now = unsafe { SHQueryUserNotificationState() }?;
    Ok(match now {
        QUNS_ACCEPTS_NOTIFICATIONS => state::ACCEPTS,
        QUNS_APP => state::APP,
        QUNS_BUSY => state::BUSY,
        QUNS_NOT_PRESENT => state::NOT_PRESENT,
        QUNS_PRESENTATION_MODE => state::PRESENTATION,
        QUNS_QUIET_TIME => state::QUIET_TIME,
        QUNS_RUNNING_D3D_FULL_SCREEN => state::GAME,
        _ => strings::ANOTHER_VALUE,
    })
}

/// COM is ready: GPUI has begun it on the thread of the window.
fn show_number(window: HWND, number: Option<u32>, scale: f32) -> core::Result<()> {
    let icon = number.map(|number| Icon::new(number, scale)).transpose()?;
    let text = number.map(|number| HSTRING::from(strings::number_waiting(number)));
    let text = text
        .as_ref()
        .map_or(PCWSTR::null(), |text| PCWSTR(text.as_ptr()));
    // SAFETY: the text and the icon live until the end of the call. The taskbar makes a copy of
    // the icon. A null icon takes the number away.
    unsafe {
        let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        taskbar.HrInit()?;
        taskbar.SetOverlayIcon(
            window,
            icon.as_ref().map_or(HICON::default(), |icon| icon.0),
            text,
        )
    }
}

struct Icon(HICON);

impl Icon {
    fn new(number: u32, scale: f32) -> core::Result<Self> {
        let side = (16. * scale).round().clamp(16., 256.) as usize;
        let pixels = badge::pixels(number, side);
        // One bit for each pixel, in rows of whole words. The opacity is in the other picture.
        let mask = vec![0_u8; side.div_ceil(16) * 2 * side];
        let lines = side as i32;
        // SAFETY: both pictures have the size that the calls name. The icon has copies of them.
        unsafe {
            let color = CreateBitmap(lines, lines, 1, 32, Some(pixels.as_ptr().cast()));
            let mask = CreateBitmap(lines, lines, 1, 1, Some(mask.as_ptr().cast()));
            let icon = CreateIconIndirect(&ICONINFO {
                fIcon: true.into(),
                hbmMask: mask,
                hbmColor: color,
                ..Default::default()
            });
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
            icon.map(Self)
        }
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: the icon is from `CreateIconIndirect` and is given back once.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The display scales from 100 to 300 percent.
    #[test]
    fn windows_takes_the_picture() {
        for scale in [1., 1.25, 1.5, 1.75, 2., 3.] {
            for number in [3, 12] {
                assert!(Icon::new(number, scale).is_ok(), "{number} at {scale}");
            }
        }
    }
}

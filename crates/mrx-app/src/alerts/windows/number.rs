//! The number over the taskbar button.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};
use windows::core::{HSTRING, PCWSTR, Result};

use crate::alerts::picture;
use crate::{clipboard, strings};

/// Call it on the thread of the window: GPUI has begun COM there. Zero takes the number away.
pub fn show(window: clipboard::windows::Handle, count: usize, scale: f32) -> Result<()> {
    let number = picture::text(count);
    let icon = number.map(|number| Icon::new(&number, scale)).transpose()?;
    // For screen readers.
    let text = HSTRING::from(strings::agents_wait(count));
    let (icon, text) = match &icon {
        Some(icon) => (icon.0, PCWSTR(text.as_ptr())),
        None => (HICON::default(), PCWSTR::null()),
    };
    // SAFETY: the text and the icon live until the end of the call. The taskbar makes a copy of
    // the icon.
    unsafe {
        let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        taskbar.HrInit()?;
        taskbar.SetOverlayIcon(HWND(window), icon, text)
    }
}

struct Icon(HICON);

impl Icon {
    fn new(number: &str, scale: f32) -> Result<Self> {
        let side = (16. * scale).round().clamp(16., 256.) as usize;
        let pixels = picture::pixels(number, side);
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
            for number in ["3", "9+"] {
                assert!(Icon::new(number, scale).is_ok(), "{number} at {scale}");
            }
        }
    }
}

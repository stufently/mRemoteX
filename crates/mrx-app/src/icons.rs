//! The icons of the program: those that the components draw, and a few more of the same set.

use std::borrow::Cow;

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, SharedString};

icon_assets!(More, [AppWindow, Pin]);

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        match More.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut icons = Assets.list(path)?;
        icons.extend(More.list(path)?);
        Ok(icons)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::assets::IconName;

    use super::*;

    /// The kit has more names than pictures, and draws nothing for the others.
    #[test]
    fn every_icon_has_a_picture() {
        for icon in [IconName::AppWindow, IconName::Pin, IconName::User] {
            let path = icon.path();
            assert!(Icons.load(&path).unwrap().is_some(), "{path}");
        }
    }
}

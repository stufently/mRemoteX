//! What the notifications of a program have in the registry of the user. GPUI writes the name there
//! with the first one.

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::core::HRESULT;
use windows_registry::{CURRENT_USER, Result};

const PROGRAMS: &str = r"Software\Classes\AppUserModelId";
const VALUE: &str = "CustomActivator";

/// Only with such a number Windows keeps a notification of a program without an installer in the
/// notification center. Nothing is registered under it, so that no click starts anything: while
/// the program runs, it hears of the click itself. None: there is no number.
pub const ACTIVATOR: Option<&str> = Some("{7A661365-EC89-4CC2-A9F6-DAA272B8D8EE}");

pub fn set_activator(app: &str, number: Option<&str>) -> Result<()> {
    let path = format!(r"{PROGRAMS}\{app}");
    if let Some(number) = number {
        return CURRENT_USER.create(path)?.set_string(VALUE, number);
    }
    let key = CURRENT_USER.options().read().write().open(path);
    match key.and_then(|key| key.remove_value(VALUE)) {
        Err(error) if error.code() == HRESULT::from(ERROR_FILE_NOT_FOUND) => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cleaned(String);

    impl Drop for Cleaned {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(format!(r"{PROGRAMS}\{}", self.0));
        }
    }

    #[test]
    fn the_number_is_beside_the_name() {
        // Not the entry of somebody who runs the tests.
        let app = Cleaned(format!("mRemoteX.Test.{}", std::process::id()));
        let app = app.0.as_str();
        set_activator(app, None).unwrap();
        let path = format!(r"{PROGRAMS}\{app}");
        assert!(CURRENT_USER.open(&path).is_err(), "nothing to remove");

        set_activator(app, ACTIVATOR).unwrap();
        // As GPUI does it.
        let key = CURRENT_USER.create(&path).unwrap();
        key.set_string("DisplayName", "Test").unwrap();
        assert_eq!(key.get_string(VALUE).ok().as_deref(), ACTIVATOR);
        set_activator(app, None).unwrap();
        assert!(key.get_string(VALUE).is_err());
        assert_eq!(key.get_string("DisplayName").unwrap(), "Test");
    }
}

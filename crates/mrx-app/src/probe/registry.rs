//! What the alerts of a program have in the registry of the user. GPUI writes the name there with
//! the first alert.

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::core::HRESULT;
use windows_registry::{CURRENT_USER, Result};

const PROGRAMS: &str = r"Software\Classes\AppUserModelId";
const ACTIVATOR: &str = "CustomActivator";

/// Nothing is registered under this number. Windows only has to see that there is one.
const NOBODY: &str = "{968E2C19-D1F9-42F4-A081-EA789EBA9D33}";

pub fn has_activator(app: &str) -> bool {
    let key = CURRENT_USER.open(path(app));
    key.and_then(|key| key.get_string(ACTIVATOR)).is_ok()
}

pub fn set_activator(app: &str, on: bool) -> Result<()> {
    if on {
        let key = CURRENT_USER.create(path(app))?;
        return key.set_string(ACTIVATOR, NOBODY);
    }
    let key = CURRENT_USER.options().read().write().open(path(app));
    or_nothing_there(key.and_then(|key| key.remove_value(ACTIVATOR)))
}

/// Removes everything under the name of the program.
pub fn clean(app: &str) -> Result<()> {
    or_nothing_there(CURRENT_USER.remove_tree(path(app)))
}

fn path(app: &str) -> String {
    format!(r"{PROGRAMS}\{app}")
}

fn or_nothing_there(result: Result<()>) -> Result<()> {
    match result {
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
            let _ = clean(&self.0);
        }
    }

    #[test]
    fn everything_of_the_probe_can_go() {
        // Not the probe of somebody who runs the tests.
        let app = Cleaned(format!("mRemoteX.Test.{}", std::process::id()));
        let app = app.0.as_str();
        // Nothing is there yet.
        assert!(!has_activator(app));
        set_activator(app, false).unwrap();
        clean(app).unwrap();

        set_activator(app, true).unwrap();
        assert!(has_activator(app));
        // As GPUI does it.
        let key = CURRENT_USER.create(path(app)).unwrap();
        key.set_string("DisplayName", "Test").unwrap();
        set_activator(app, false).unwrap();
        assert!(!has_activator(app));
        assert_eq!(key.get_string("DisplayName").unwrap(), "Test");

        set_activator(app, true).unwrap();
        clean(app).unwrap();
        assert!(CURRENT_USER.open(path(app)).is_err());
        // The programs of others stay.
        assert!(CURRENT_USER.open(PROGRAMS).is_ok());
    }
}

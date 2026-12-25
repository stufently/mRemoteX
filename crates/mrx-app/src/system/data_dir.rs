//! Where the program keeps its data.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Next to the exe. What is in it does not matter.
const PORTABLE: &str = "portable.txt";

#[derive(Debug)]
pub struct DataDir {
    pub path: PathBuf,
    /// The folder is next to the exe and moves with it.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing shows it yet"))]
    pub portable: bool,
}

#[derive(Debug)]
pub enum NoDataDir {
    /// The system does not say where the program is.
    Exe(io::Error),
    /// Nobody can say if `portable.txt` is there.
    Portable(io::Error),
    /// `APPDATA` does not name a folder.
    AppData,
}

/// `app_data` is the value of `APPDATA`. The folder may not exist yet.
pub fn data_dir(exe: &Path, app_data: Option<&OsStr>) -> Result<DataDir, NoDataDir> {
    if let Some(folder) = exe.parent()
        && is_there(&folder.join(PORTABLE)).map_err(NoDataDir::Portable)?
    {
        return Ok(DataDir {
            path: folder.join("data"),
            portable: true,
        });
    }
    // Without a full path the data would depend on the folder that the program starts in.
    let app_data = app_data.map(Path::new).filter(|path| path.is_absolute());
    Ok(DataDir {
        path: app_data.ok_or(NoDataDir::AppData)?.join("mRemoteX"),
        portable: false,
    })
}

/// Only "not found" means that it is not there. After any other error the program would go on
/// with the wrong data.
fn is_there(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings;

    #[test]
    fn app_data_is_the_usual_place() {
        let (folder, app_data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let exe = folder.path().join("mRemoteX.exe");
        let dir = data_dir(&exe, Some(app_data.path().as_os_str())).unwrap();
        assert_eq!(dir.path, app_data.path().join("mRemoteX"));
        assert!(!dir.portable);
        assert!(!dir.path.exists());
    }

    #[test]
    fn portable_file_wins() {
        let (folder, app_data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(folder.path().join("portable.txt"), "").unwrap();
        let exe = folder.path().join("mRemoteX.exe");
        for app_data in [Some(app_data.path().as_os_str()), None] {
            let dir = data_dir(&exe, app_data).unwrap();
            assert_eq!(dir.path, folder.path().join("data"));
            assert!(dir.portable);
        }
    }

    /// Going on with `APPDATA` would show other data, or none. A name with a NUL is an error
    /// on every system, like a folder that may not be read.
    #[test]
    fn a_portable_file_that_cannot_be_checked_is_an_error() {
        let app_data = tempfile::tempdir().unwrap();
        let exe = app_data.path().join("a\0b").join("mRemoteX.exe");
        let dir = data_dir(&exe, Some(app_data.path().as_os_str()));
        let Err(NoDataDir::Portable(error)) = dir else {
            panic!("{dir:?}");
        };
        let text = strings::no_data_dir(&NoDataDir::Portable(error));
        assert!(text.contains("portable.txt"), "{text}");
        assert!(text.contains("NUL") || text.contains("nul"), "{text}");
    }

    #[test]
    fn empty_app_data_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("mRemoteX.exe");
        for app_data in [None, Some(""), Some("relative")] {
            let dir = data_dir(&exe, app_data.map(OsStr::new));
            assert!(matches!(dir, Err(NoDataDir::AppData)), "{dir:?}");
        }
    }
}

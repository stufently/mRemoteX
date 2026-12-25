//! Where the program keeps its data.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(PartialEq, Eq, Debug)]
pub struct DataDir {
    pub path: PathBuf,
    /// The folder is next to the exe and moves with it.
    pub portable: bool,
}

/// The system does not say where programs keep their data.
#[derive(PartialEq, Eq, Debug)]
pub struct NoDataDir;

/// Not written yet: it knows no `portable.txt`.
pub fn data_dir(_exe: &Path, app_data: Option<&OsStr>) -> Result<DataDir, NoDataDir> {
    Ok(DataDir {
        path: Path::new(app_data.ok_or(NoDataDir)?).join("mRemoteX"),
        portable: false,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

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

    #[test]
    fn empty_app_data_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("mRemoteX.exe");
        for app_data in [None, Some(""), Some("relative")] {
            assert_eq!(data_dir(&exe, app_data.map(OsStr::new)), Err(NoDataDir));
        }
    }
}

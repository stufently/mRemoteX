//! Where the files of the other programs are on this computer.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, Global};
use mrx_core::OriginSource;
use mrx_import::Machine;

/// One byte more than `mrx-import` takes, so that it can say so.
const READ_LIMIT: u64 = (32 << 20) + 1;

type Read = dyn Fn(&Path) -> io::Result<Vec<u8>> + Send + Sync;

/// No `Debug`: the variables can hold secrets.
#[derive(Clone)]
pub struct Computer {
    pub home: PathBuf,
    pub env: BTreeMap<String, String>,
    /// Reads a file of mRemoteNG.
    pub read: Arc<Read>,
}

/// Only a test sets it.
impl Global for Computer {}

impl Computer {
    pub fn of(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_else(Self::this)
    }

    fn this() -> Self {
        // One that is not Unicode is nothing that the config of OpenSSH could name.
        let env = std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        Self {
            home: std::env::home_dir().unwrap_or_default(),
            env,
            read: Arc::new(read_file),
        }
    }

    /// Where the program keeps its file if nobody has changed that.
    pub fn usual_file(&self, source: OriginSource) -> Option<PathBuf> {
        let name = match source {
            OriginSource::MremoteNg => "confCons.xml",
            OriginSource::SshConfig => "config",
        };
        Some(self.usual_folder(source)?.join(name))
    }

    /// The folder of that file. The one of OpenSSH has the keys, too.
    pub fn usual_folder(&self, source: OriginSource) -> Option<PathBuf> {
        let folder = match source {
            OriginSource::MremoteNg => PathBuf::from(self.variable("APPDATA")?).join("mRemoteNG"),
            OriginSource::SshConfig => self.home.join(".ssh"),
        };
        // A relative one would depend on the folder that the program starts in.
        Some(folder).filter(|path| path.is_absolute())
    }

    pub fn machine(self) -> Machine {
        Machine {
            user: self.variable("USERNAME").unwrap_or_default().to_owned(),
            home: self.home,
            env: self.env,
        }
    }

    /// Windows does not tell capital letters in these names from small ones.
    fn variable(&self, name: &str) -> Option<&str> {
        let mut all = self.env.iter();
        all.find(|(other, _)| other.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Something else than a file could wait forever for its end.
fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::ErrorKind::IsADirectory.into());
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(READ_LIMIT).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let kind = |path: &Path| read_file(path).map_err(|error| error.kind());
        assert_eq!(kind(dir.path()), Err(io::ErrorKind::IsADirectory));
        assert_eq!(kind(&dir.path().join("a")), Err(io::ErrorKind::NotFound));
        let path = dir.path().join("b");
        fs::write(&path, "text").unwrap();
        assert_eq!(kind(&path), Ok(b"text".to_vec()));
    }

    #[test]
    fn a_folder_that_is_not_known_has_no_usual_file() {
        let mut computer = Computer::this();
        computer
            .env
            .retain(|name, _| !name.eq_ignore_ascii_case("APPDATA"));
        computer.home = PathBuf::new();
        for source in [OriginSource::MremoteNg, OriginSource::SshConfig] {
            assert_eq!(computer.usual_file(source), None);
        }
    }
}

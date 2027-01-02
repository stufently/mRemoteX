//! The folder on the disk.

#[cfg_attr(unix, path = "real/unix.rs")]
#[cfg_attr(windows, path = "real/windows.rs")]
mod system;

mod erase;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use super::{Disk, Erased, Fingerprint, MAX_FILE, new_name};
use crate::leftovers::split;

pub struct RealDisk {
    dir: PathBuf,
}

/// What has the name of a file that will be erased.
enum Found {
    Nothing,
    /// Another name of a file that is not only ours.
    Link,
    /// Open for writing, and this is its only name.
    File(File),
}

impl RealDisk {
    /// The folder must exist.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, name: &str) -> io::Result<PathBuf> {
        let mut parts = Path::new(name).components();
        match (parts.next(), parts.next()) {
            // Windows ends a name at a NUL: another file would be meant.
            (Some(Component::Normal(only)), None) if only == name && !name.contains('\0') => {
                Ok(self.dir.join(name))
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not the name of a file",
            )),
        }
    }
}

impl Disk for RealDisk {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(file) = open(&self.path(name)?)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > MAX_FILE {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        Ok(Some(bytes).filter(|bytes| !bytes.is_empty()))
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        match system::is_link(&self.path(name)?) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            link => link,
        }
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let new = new_name(name);
        let path = self.path(&new)?;
        // Left by an interrupted write, or a link that somebody put there.
        self.erase(&new)?;
        let mut file = system::create(&path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        system::rename(&self.path(from)?, &self.path(to)?)
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        erase::erase(&self.path(name)?)
    }

    fn fingerprint(&self, name: &str) -> io::Result<Option<Fingerprint>> {
        open(&self.path(name)?)?.map_or(Ok(None), Fingerprint::of_file)
    }

    fn erase_if(
        &mut self,
        name: &str,
        expected: Option<&Fingerprint>,
    ) -> io::Result<Option<Erased>> {
        erase::erase_if(&self.path(name)?, expected)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        system::sync_dir(&self.dir)
    }

    fn list(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            // A name that is not Unicode is not one of ours.
            if let Ok(name) = entry.file_name().into_string()
                && !entry.file_type()?.is_dir()
            {
                names.push(if cfg!(windows) {
                    our_spelling(name)
                } else {
                    name
                });
            }
        }
        names.sort();
        Ok(names)
    }
}

/// To read, also through a link. None: there is nothing with this name.
fn open(path: &Path) -> io::Result<Option<File>> {
    match system::open_to_read(path) {
        // A link that leads nowhere is also "not found", but the file exists.
        Err(error) if error.kind() == io::ErrorKind::NotFound && !path.is_symlink() => Ok(None),
        file => file.map(Some),
    }
}

/// As this program spells the names of its files. Other names stay as they are.
/// For Windows both are the same file, and the rest of the program compares names.
fn our_spelling(name: String) -> String {
    let lower = name.to_ascii_lowercase();
    let is_ours = split(&lower).is_some_and(|(_, end)| end.is_empty() || end.starts_with('.'));
    if is_ours { lower } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_files_have_one_spelling() {
        for (name, expected) in [
            ("Connections.json", "connections.json"),
            ("SESSION.JSON.BAK", "session.json.bak"),
            ("Known_Hosts.json.V1", "known_hosts.json.v1"),
            ("Secrets.MRX.Unreadable-1", "secrets.mrx.unreadable-1"),
            ("VAULT.mrx.new", "vault.mrx.new"),
            ("vault.mrx", "vault.mrx"),
            // Of somebody else.
            ("Connections.jsonX", "Connections.jsonX"),
            ("My Connections.json", "My Connections.json"),
            ("Щука.JSON", "Щука.JSON"),
        ] {
            assert_eq!(our_spelling(name.to_owned()), expected);
        }
    }

    /// The functions of Rust refuse a NUL themselves. `MoveFileExW` does not.
    #[test]
    fn a_name_has_no_nul() {
        let disk = RealDisk::new("folder");
        assert!(disk.path("vault.mrx").is_ok());
        for name in ["vault.mrx\0", "vault.mrx\0.new", "\0"] {
            assert!(disk.path(name).is_err(), "{name:?}");
        }
    }
}

//! A disk where something happens right after one operation.

use super::*;
use mrx_store::Erased;
use std::io;

pub type Meddle = Box<dyn FnMut(&Shared, &str) -> io::Result<()> + Send>;

/// Calls `meddle` once, right after this operation, such as "rename vault.mrx". A star at
/// the end stands for the rest of the name.
///
/// "unreadable <name>" and "too long <name>" are errors of every read, and with
/// "link <name>" an erase finds that the name has become a link. With "linked <name>" it is one
/// as soon as it is there, and "never flushed <name>" is `not_flushed` at every erase.
struct Meddler {
    disk: Shared,
    after: String,
    meddle: Option<Meddle>,
}

impl Meddler {
    fn done(&mut self, operation: &str, name: &str) -> io::Result<()> {
        let now = format!("{operation} {name}");
        let is_it = match self.after.strip_suffix('*') {
            Some(start) => now.starts_with(start),
            None => now == self.after,
        };
        if is_it && let Some(mut meddle) = self.meddle.take() {
            return meddle(&self.disk, name);
        }
        Ok(())
    }
}

impl Disk for Meddler {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match self.after.strip_suffix(name) {
            Some("unreadable ") => Err(io::ErrorKind::PermissionDenied.into()),
            Some("too long ") => Err(io::ErrorKind::FileTooLarge.into()),
            _ => self.disk.read(name),
        }
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        if self.after == format!("linked {name}") {
            return Ok(self.disk.read(name)?.is_some());
        }
        self.disk.is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.disk.write_new(name, bytes)?;
        self.done("write", name)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.disk.rename(from, to)?;
        self.done("rename", to)
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        if self.after == format!("never flushed {name}") {
            not_flushed()(&self.disk, name)?;
        }
        let mut erased = self.disk.erase(name)?;
        if self.after == format!("link {name}") {
            erased = Erased::LinkOnly;
        }
        self.done("erase", name).map(|()| erased)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.disk.sync_dir()
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.disk.list()
    }
}

pub fn meddled(before: &FailingDisk, after: &str, meddle: Meddle) -> (Shared, Opened) {
    let disk = share(before.clone());
    let own = Meddler {
        disk: disk.clone(),
        after: after.to_owned(),
        meddle: Some(meddle),
    };
    (disk, open_on(Box::new(own), home()).unwrap())
}

pub fn brings(name: &'static str, content: Vec<u8>) -> Meddle {
    Box::new(move |disk, _| {
        // Not through "<name>.new", which can be ours.
        let mut disk = disk.lock().unwrap();
        disk.write_new("theirs", &content)?;
        disk.rename("theirs.new", name)
    })
}

pub fn lies() -> Meddle {
    Box::new(|_, _| Err(io::ErrorKind::PermissionDenied.into()))
}

/// The file is empty, but nobody knows whether this is on the disk: the flush has failed.
pub fn not_flushed() -> Meddle {
    Box::new(|disk, name| {
        let mut disk = disk.lock().unwrap();
        disk.write_new("theirs", &[])?;
        disk.rename("theirs.new", name)?;
        Err(io::ErrorKind::PermissionDenied.into())
    })
}

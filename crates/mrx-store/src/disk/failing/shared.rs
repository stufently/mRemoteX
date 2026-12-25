//! A disk that a test can look at while a store has it.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Disk, Erased, FailingDisk};

fn lock(disk: &Mutex<FailingDisk>) -> MutexGuard<'_, FailingDisk> {
    disk.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Disk for Arc<Mutex<FailingDisk>> {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        lock(self).read(name)
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        lock(self).is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        lock(self).write_new(name, bytes)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        lock(self).rename(from, to)
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        lock(self).erase(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        lock(self).sync_dir()
    }

    fn list(&self) -> io::Result<Vec<String>> {
        lock(self).list()
    }
}

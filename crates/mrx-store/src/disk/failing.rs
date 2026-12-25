//! A disk in memory that stops, and loses what a real one can lose. For tests.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{fs, io};

use super::{Disk, Erased, new_name};

/// Counts the operations that change something, from 0: `write_new`, `rename`, `erase`
/// and `sync_dir`. A lost operation works for the program, but is not there after a power
/// loss. If a later one needs the name that a lost one has changed, the lost one has
/// reached the disk after all: no disk has two files with one name.
#[derive(Clone)]
pub struct FailingDisk {
    /// Every content that was written, also when no name leads to it now.
    contents: Vec<Vec<u8>>,
    /// What the program sees: names and indexes of `contents`.
    names: BTreeMap<String, usize>,
    /// What a power loss leaves.
    kept: BTreeMap<String, usize>,
    done: usize,
    stop_after: usize,
    stopped: bool,
    lost: BTreeSet<usize>,
    dir_sync_works: bool,
}

impl FailingDisk {
    /// Does not stop and loses nothing.
    pub fn new<N: Into<String>>(files: impl IntoIterator<Item = (N, Vec<u8>)>) -> Self {
        let files = files
            .into_iter()
            .map(|(name, content)| (name.into(), content));
        let (names, contents): (Vec<String>, Vec<_>) = files.unzip();
        let names: BTreeMap<_, _> = names.into_iter().zip(0..).collect();
        Self {
            contents,
            kept: names.clone(),
            names,
            done: 0,
            stop_after: usize::MAX,
            stopped: false,
            lost: BTreeSet::new(),
            dir_sync_works: true,
        }
    }

    /// A copy of the files in a real folder.
    pub fn load(dir: &Path) -> io::Result<Self> {
        let names = super::RealDisk::new(dir).list()?;
        let read = |name: String| fs::read(dir.join(&name)).map(|content| (name, content));
        let files: io::Result<Vec<_>> = names.into_iter().map(read).collect();
        Ok(Self::new(files?))
    }

    /// After so many operations nothing works any more. If the next one is a write, half
    /// of the file is there.
    #[must_use]
    pub fn stop_after(mut self, operations: usize) -> Self {
        self.stop_after = operations;
        self
    }

    /// The numbers of the renames and deletions that do not reach the disk.
    #[must_use]
    pub fn lose(mut self, operations: impl IntoIterator<Item = usize>) -> Self {
        self.lost = operations.into_iter().collect();
        self
    }

    /// As on Windows: `sync_dir` succeeds and does nothing.
    #[must_use]
    pub fn without_dir_sync(mut self) -> Self {
        self.dir_sync_works = false;
        self
    }

    pub fn operations(&self) -> usize {
        self.done
    }

    /// What the next start of the program finds. This disk does not stop.
    #[must_use]
    pub fn after_power_loss(&self) -> Self {
        Self::new(self.files_of(&self.kept))
    }

    /// The files that the program sees.
    pub fn files(&self) -> BTreeMap<String, Vec<u8>> {
        self.files_of(&self.names).collect()
    }

    /// Writes the files that the program sees to an empty real folder.
    pub fn copy_to(&self, dir: &Path) -> io::Result<()> {
        self.files_of(&self.names)
            .try_for_each(|(name, content)| fs::write(dir.join(name), content))
    }

    fn files_of(&self, names: &BTreeMap<String, usize>) -> impl Iterator<Item = (String, Vec<u8>)> {
        let content =
            |(name, &index): (&String, &usize)| (name.clone(), self.contents[index].clone());
        names.iter().map(content)
    }

    /// The number of the operation that starts now.
    fn start(&mut self) -> io::Result<usize> {
        self.stopped = self.done >= self.stop_after;
        self.running()?;
        self.done += 1;
        Ok(self.done - 1)
    }

    fn running(&self) -> io::Result<()> {
        let error = || io::Error::other("the program was stopped");
        (!self.stopped).then_some(()).ok_or_else(error)
    }

    fn create(&mut self, name: String, content: Vec<u8>) {
        self.settle(&name);
        self.contents.push(content);
        let index = self.contents.len() - 1;
        self.names.insert(name.clone(), index);
        self.kept.insert(name, index);
    }

    /// The lost operations that changed this name reach the disk.
    fn settle(&mut self, name: &str) {
        let seen = self.names.get(name).copied();
        if self.kept.get(name).copied() == seen {
            return;
        }
        if let Some(moved) = self.kept.remove(name)
            && let Some((other, _)) = self.names.iter().find(|&(_, &index)| index == moved)
        {
            self.kept.insert(other.clone(), moved);
        }
        if let Some(seen) = seen {
            self.kept.retain(|_, index| *index != seen);
            self.kept.insert(name.to_owned(), seen);
        }
    }
}

impl Disk for FailingDisk {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.running()?;
        let content = self.names.get(name).map(|&index| &self.contents[index]);
        Ok(content.filter(|content| !content.is_empty()).cloned())
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.running()?;
        let started = self.start();
        let written = match started {
            Ok(_) => bytes,
            Err(_) => &bytes[..bytes.len() / 2],
        };
        self.create(new_name(name), written.to_vec());
        started.map(|_| ())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        let operation = self.start()?;
        let index = *self.names.get(from).ok_or(io::ErrorKind::NotFound)?;
        if !self.lost.contains(&operation) {
            self.settle(from);
            self.settle(to);
            self.kept.remove(from);
            self.kept.insert(to.to_owned(), index);
        }
        self.names.remove(from);
        self.names.insert(to.to_owned(), index);
        Ok(())
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        let operation = self.start()?;
        if let Some(&index) = self.names.get(name) {
            self.contents[index].clear();
            if !self.lost.contains(&operation) {
                self.settle(name);
                self.kept.remove(name);
            }
            self.names.remove(name);
        }
        Ok(Erased::Data)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.start()?;
        if self.dir_sync_works {
            self.kept = self.names.clone();
        }
        Ok(())
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.running()?;
        Ok(self.names.keys().cloned().collect())
    }
}

//! A disk in memory that stops, and loses what a real one can lose. For tests.

mod journal;
mod shared;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{fs, io};

use super::{Disk, Erased, new_name};
use journal::{Change, Journal, Names};

/// Counts the operations that change something, from 0: `write_new`, `rename`, `erase`
/// and `sync_dir`. A lost operation works for the program, but is not there after a power
/// loss. The disk works in order for each name: if a later operation that is not lost uses
/// a name of a lost one, the lost one has reached the disk after all, and so has all that
/// it needs itself.
#[derive(Clone)]
pub struct FailingDisk {
    /// Every content that was written, also when no name leads to it now.
    contents: Vec<Vec<u8>>,
    /// What the program sees: names and indexes of `contents`.
    names: Names,
    journal: Journal,
    done: usize,
    stop_after: usize,
    stopped: bool,
    failing: BTreeSet<usize>,
    lost: BTreeSet<usize>,
    dir_sync_works: bool,
    /// How it was before each operation.
    moments: Option<Vec<Self>>,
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
            journal: Journal::new(names.clone()),
            names,
            done: 0,
            stop_after: usize::MAX,
            stopped: false,
            failing: BTreeSet::new(),
            lost: BTreeSet::new(),
            dir_sync_works: true,
            moments: None,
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

    /// The numbers of the operations that return an error, as on a full disk. The disk goes
    /// on. A write leaves half of the file, the others change nothing.
    #[must_use]
    pub fn fail(mut self, operations: impl IntoIterator<Item = usize>) -> Self {
        self.failing = operations.into_iter().collect();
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

    /// Keeps what `moments` returns.
    #[must_use]
    pub fn recording(mut self) -> Self {
        self.moments = Some(Vec::new());
        self
    }

    /// What `stop_after` leaves for each number of operations, up to all that were done. The
    /// program changes nothing after a stop, so one run is enough for all of them. `lose` still
    /// counts for each.
    pub fn moments(&self) -> Vec<Self> {
        let mut moments = self.moments.clone().expect("it was not recording");
        let mut now = self.clone();
        now.moments = None;
        moments.push(now);
        moments
    }

    /// The numbers of the operations that a power loss can undo now. To lose another one changes
    /// nothing.
    pub fn can_be_lost(&self) -> Vec<usize> {
        self.journal.can_be_lost()
    }

    pub fn operations(&self) -> usize {
        self.done
    }

    /// What the next start of the program finds. This disk does not stop.
    #[must_use]
    pub fn after_power_loss(&self) -> Self {
        Self::new(self.files_of(&self.journal.after_power_loss(&self.lost)))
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

    fn files_of(&self, names: &Names) -> impl Iterator<Item = (String, Vec<u8>)> {
        let names = names.iter();
        names.map(|(name, &index)| (name.clone(), self.contents[index].clone()))
    }

    /// The number of the operation that starts now.
    fn start(&mut self) -> io::Result<usize> {
        self.stopped = self.done >= self.stop_after;
        self.running()?;
        self.done += 1;
        let operation = self.done - 1;
        if self.failing.contains(&operation) {
            return Err(io::ErrorKind::StorageFull.into());
        }
        Ok(operation)
    }

    fn running(&self) -> io::Result<()> {
        let error = || io::Error::other("the program was stopped");
        (!self.stopped).then_some(()).ok_or_else(error)
    }

    fn change(&mut self, change: Change, operation: Option<usize>) {
        change.apply(&mut self.names);
        self.journal.add(change, operation);
    }

    /// `stopped` is the operation that begins now, on a disk that stops before it.
    fn remember(&mut self, stopped: impl FnOnce(&mut Self)) {
        if self.moments.is_some() && !self.stopped {
            let moments = self.moments.take();
            let mut moment = self.clone().stop_after(self.done);
            stopped(&mut moment);
            self.moments = moments;
            self.moments.get_or_insert_default().push(moment);
        }
    }
}

impl Disk for FailingDisk {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.running()?;
        let content = self.names.get(name).map(|&index| &self.contents[index]);
        Ok(content.filter(|content| !content.is_empty()).cloned())
    }

    /// There are no links here.
    fn is_link(&self, _name: &str) -> io::Result<bool> {
        self.running()?;
        Ok(false)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.running()?;
        self.remember(|disk| drop(disk.write_new(name, bytes)));
        let started = self.start();
        let written = match started {
            Ok(_) => bytes,
            Err(_) => &bytes[..bytes.len() / 2],
        };
        self.contents.push(written.to_vec());
        let created = Change::Create(new_name(name), self.contents.len() - 1);
        self.change(created, None);
        started.map(|_| ())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.remember(|_| ());
        let operation = self.start()?;
        if !self.names.contains_key(from) {
            return Err(io::ErrorKind::NotFound.into());
        }
        let renamed = Change::Rename(from.to_owned(), to.to_owned());
        self.change(renamed, Some(operation));
        Ok(())
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        self.remember(|_| ());
        let operation = self.start()?;
        if let Some(&index) = self.names.get(name) {
            self.contents[index].clear();
            let removed = Change::Remove(name.to_owned());
            self.change(removed, Some(operation));
        }
        Ok(Erased::Data)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.remember(|_| ());
        self.start()?;
        if self.dir_sync_works {
            self.journal = Journal::new(self.names.clone());
        }
        Ok(())
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.running()?;
        Ok(self.names.keys().cloned().collect())
    }
}

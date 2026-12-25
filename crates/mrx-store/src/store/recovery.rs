//! A damaged or missing open file. A person decides; nothing is thrown away.

use std::io;

use super::aside::set_aside;
use super::open::{clean_up, open_folder};
use super::{Folder, OpenError, Opened, Problem, Warning};
use crate::disk::{copy_name, new_name};
use crate::files::DataFile;

/// Keeps the folder locked until there is an answer. The damaged file stays as
/// `<name>.damaged-<time>`.
pub struct Recovery {
    folder: Folder,
    problem: Problem,
    warnings: Vec<Warning>,
}

#[expect(clippy::boxed_local, reason = "`Opened` has it in a box")]
impl Recovery {
    pub(super) fn new(folder: Folder, problem: Problem, warnings: Vec<Warning>) -> Self {
        Self {
            folder,
            problem,
            warnings,
        }
    }

    pub fn problem(&self) -> &Problem {
        &self.problem
    }

    /// Goes on with `<name>.bak`. An error if there is none.
    pub fn use_previous_copy(self: Box<Self>) -> Result<Opened, OpenError> {
        self.change(|folder, file| {
            let (name, disk) = (file.name(), folder.disk.as_mut());
            let copy = disk.read(&copy_name(name))?;
            let copy = copy.ok_or(io::ErrorKind::NotFound)?;
            // Before the damaged file moves: a full disk stops here. From the first rename
            // on, the next start finishes this.
            disk.write_new(name, &copy)?;
            set_aside(disk, name, file, "damaged")?;
            disk.rename(&new_name(name), name)?;
            disk.sync_dir()
        })
    }

    /// Goes on without the file. The previous copy is kept in the same way: it would be
    /// reported as a missing file at every start.
    pub fn set_aside(self: Box<Self>) -> Result<Opened, OpenError> {
        self.change(|folder, file| {
            let (name, disk) = (file.name(), folder.disk.as_mut());
            set_aside(disk, name, file, "damaged")?;
            set_aside(disk, &copy_name(name), file, "damaged")?;
            disk.sync_dir()
        })
    }

    fn change(
        self,
        change: impl FnOnce(&mut Folder, DataFile) -> io::Result<()>,
    ) -> Result<Opened, OpenError> {
        let Self {
            mut folder,
            problem,
            mut warnings,
        } = self;
        let (Problem::Damaged { file, .. } | Problem::Missing { file }) = problem;
        clean_up(&mut folder, file, &mut warnings)?;
        change(&mut folder, file).map_err(|error| OpenError::Io(file, error))?;
        open_folder(folder, warnings)
    }
}

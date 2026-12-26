//! A damaged or missing open file. A person decides; nothing is thrown away.

use std::io;

use sha2::{Digest, Sha256};

use super::aside::set_aside;
use super::load::{Loaded, load_vault};
use super::open::{open_folder, open_locked, reopen};
use super::read::read_files;
use super::{Folder, OpenError, Opened, Problem, Warning, add_leftovers};
use crate::disk::{Disk, copy_name, finish, new_name};
use crate::files::DataFile;

/// Keeps the folder locked until there is an answer. The damaged file stays as
/// `<name>.damaged-<time>`.
///
/// Meanwhile a synchronization can change the folder. If it would not open with the same
/// problem any more, an answer changes nothing by itself and opens the folder again: the
/// result can be anything that `open` gives. For a problem of the vault it is always `Locked`.
pub struct Recovery {
    folder: Folder,
    problem: Problem,
    /// What the problem was found in.
    seen: [Seen; 3],
    warnings: Vec<Warning>,
}

/// Enough to notice that a file has changed.
#[derive(PartialEq, Eq)]
pub(crate) enum Seen {
    Nothing,
    Sum([u8; 32]),
    /// Too long, or not readable now.
    Error(io::ErrorKind),
}

impl Seen {
    /// The file, its previous copy and its `.new`.
    pub(crate) fn all(disk: &dyn Disk, file: DataFile) -> [Self; 3] {
        let name = file.name();
        [name.to_owned(), copy_name(name), new_name(name)].map(|name| match disk.read(&name) {
            Ok(None) => Self::Nothing,
            Ok(Some(bytes)) => Self::Sum(Sha256::digest(&bytes).into()),
            Err(error) => Self::Error(error.kind()),
        })
    }
}

#[expect(clippy::boxed_local, reason = "`Opened` has it in a box")]
impl Recovery {
    pub(super) fn ask(
        folder: Folder,
        problem: Problem,
        warnings: Vec<Warning>,
    ) -> Result<Opened, (Folder, OpenError)> {
        let seen = Seen::all(folder.disk.as_ref(), file_of(problem));
        // Once more, after the sums: a change since the first look would pass unnoticed.
        match read_files(&folder) {
            Ok(Err(now)) if now == problem => {}
            Ok(_) => return reopen(folder, warnings),
            Err(error) => return Err((folder, error)),
        }
        Ok(Opened::Problem(Box::new(Self::new(
            folder, problem, seen, warnings,
        ))))
    }

    /// `seen`: the sums from before the problem was found.
    pub(crate) fn new(
        folder: Folder,
        problem: Problem,
        seen: [Seen; 3],
        warnings: Vec<Warning>,
    ) -> Self {
        Self {
            folder,
            problem,
            seen,
            warnings,
        }
    }

    pub fn problem(&self) -> &Problem {
        &self.problem
    }

    /// Goes on with `<name>.bak`. An error if there is none, or if it is damaged too.
    pub fn use_previous_copy(self: Box<Self>) -> Result<Opened, OpenError> {
        let no_copy = Problem::Damaged {
            file: file_of(self.problem),
            previous_copy: false,
        };
        let impossible = self.problem == no_copy;
        self.change(impossible, |folder, file| {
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
        self.change(false, |folder, file| {
            let (name, disk) = (file.name(), folder.disk.as_mut());
            set_aside(disk, name, file, "damaged")?;
            set_aside(disk, &copy_name(name), file, "damaged")?;
            disk.sync_dir()
        })
    }

    fn change(
        self,
        impossible: bool,
        change: impl FnOnce(&mut Folder, DataFile) -> io::Result<()>,
    ) -> Result<Opened, OpenError> {
        let Self {
            mut folder,
            problem,
            seen,
            mut warnings,
        } = self;
        let file = file_of(problem);
        // As the start would see it: next to a vault or a newer file nothing may be moved.
        // A problem of the vault is only in its own files, and the others are not read.
        let same = (file == DataFile::Vault
            || matches!(load_vault(folder.disk.as_ref())?, Loaded::Absent)
                && read_files(&folder)?.err() == Some(problem))
            && Seen::all(folder.disk.as_ref(), file) == seen;
        let open = if file == DataFile::Vault {
            open_locked
        } else {
            open_folder
        };
        if !same {
            return open(folder, warnings);
        }
        let failed = |error| OpenError::Io(file, error);
        if impossible {
            return Err(failed(io::ErrorKind::NotFound.into()));
        }
        let left = finish(folder.disk.as_mut(), file).map_err(failed)?;
        // It would take the place of the file as soon as that has moved.
        if left.not_erased.contains(&new_name(file.name())) {
            let text = "the file of an interrupted save cannot be deleted";
            return Err(failed(io::Error::other(text)));
        }
        add_leftovers(&mut warnings, left);
        change(&mut folder, file).map_err(failed)?;
        open(folder, warnings)
    }
}

fn file_of(problem: Problem) -> DataFile {
    let (Problem::Damaged { file, .. } | Problem::Missing { file }) = problem;
    file
}

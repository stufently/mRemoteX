//! Only one program uses the folder at a time.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::process;

use crate::disk::{Disk, RealDisk, new_name};

const LOCK: &str = "instance.lock";
/// Apart from the lock: Windows lets nobody read a file that is locked.
const PID: &str = "instance.pid";

/// Held as long as this lives. The system ends it when the program dies. The file stays:
/// if it was deleted, two programs could lock two files with the same name.
pub(crate) struct FolderLock {
    file: File,
}

/// Closing the file is not enough: on Unix a process that is just being started can have it
/// too, and the lock would stay until that process runs its own program.
impl Drop for FolderLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

pub(crate) enum LockError {
    InUse { pid: Option<u32> },
    Io(io::Error),
}

impl FolderLock {
    pub(crate) fn take(dir: &Path) -> Result<Self, LockError> {
        let mut options = File::options();
        options.write(true).create(true).truncate(false);
        let file = options.open(dir.join(LOCK)).map_err(LockError::Io)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                let pid = fs::read_to_string(dir.join(PID)).ok();
                let pid = pid.and_then(|pid| pid.trim().parse().ok());
                return Err(LockError::InUse { pid });
            }
            Err(TryLockError::Error(error)) => return Err(LockError::Io(error)),
        }
        // The number only helps to find the window. Without it the data can still be used,
        // but a wrong one must not stay.
        if write_pid(dir).is_err() {
            let _ = fs::remove_file(dir.join(PID));
        }
        Ok(Self { file })
    }
}

fn write_pid(dir: &Path) -> io::Result<()> {
    let mut disk = RealDisk::new(dir);
    disk.write_new(PID, process::id().to_string().as_bytes())?;
    disk.rename(&new_name(PID), PID)
}

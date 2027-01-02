//! Pictures for the programs of this computer: in the folder for temporary files of the user.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mrx_agent_setup::picture::{Kind, Picture};

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub fn usual() -> PathBuf {
    std::env::temp_dir().join("mRemoteX-images")
}

/// A new file. Nobody gets its path before it is whole, and a failure leaves nothing behind.
pub fn save(folder: &Path, picture: &Picture) -> io::Result<PathBuf> {
    make(folder)?;
    let now = SystemTime::now();
    drop_old(folder, now);
    let mut random = [0; 8];
    getrandom::fill(&mut random).map_err(io::Error::other)?;
    let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let random = u64::from_be_bytes(random);
    let name = format!(
        "paste-{seconds:010}-{random:016x}.{}",
        picture.kind.ending()
    );
    let path = folder.join(name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path)?;
    let written = file.write_all(&picture.bytes).and_then(|()| file.flush());
    drop(file);
    match written {
        Ok(()) => Ok(path),
        Err(error) => {
            let _ = fs::remove_file(&path);
            Err(error)
        }
    }
}

fn make(folder: &Path) -> io::Result<()> {
    let builder = DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    match builder.create(folder) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    // A link could lead to a folder that others read.
    match fs::symlink_metadata(folder)?.is_dir() {
        true => Ok(()),
        false => Err(io::ErrorKind::NotADirectory.into()),
    }
}

/// Only files with exactly our names. What cannot go now goes another time.
fn drop_old(folder: &Path, now: SystemTime) {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    for entry in entries.filter(|entry| is_ours(&entry.file_name())) {
        // Not what a link leads to.
        let is_old = entry.metadata().is_ok_and(|about| {
            let age = about
                .modified()
                .ok()
                .and_then(|at| now.duration_since(at).ok());
            about.is_file() && age.is_some_and(|age| age > WEEK)
        });
        if is_old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn is_ours(name: &OsStr) -> bool {
    let parts = name.to_str().and_then(|name| {
        let (name, ending) = name.strip_prefix("paste-")?.split_once('.')?;
        let (seconds, random) = name.split_once('-')?;
        Some((seconds, random, ending))
    });
    let kinds = [Kind::Png, Kind::Jpeg, Kind::Gif, Kind::Webp];
    parts.is_some_and(|(seconds, random, ending)| {
        seconds.len() == 10
            && seconds.bytes().all(|byte| byte.is_ascii_digit())
            && random.len() == 16
            && random
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            && kinds.iter().any(|kind| kind.ending() == ending)
    })
}

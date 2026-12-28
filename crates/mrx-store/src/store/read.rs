//! Reads all the open files, as the start of the program does.

use std::collections::BTreeMap;

use mrx_core::{Document, Secrets};

use super::load::{Loaded, SecretsFile, load, read_secrets};
use super::{Folder, OpenError, Problem, SecretsKey};
use crate::files::{
    DataFile, connections_from_json, known_hosts_from_json, older_version, session_from_json,
};

pub(crate) struct Read {
    pub(crate) written: Document,
    pub(crate) files: BTreeMap<DataFile, Vec<u8>>,
    pub(crate) secrets_key: SecretsKey,
    /// The versions of those that do not have the newest one.
    pub(crate) older: BTreeMap<DataFile, u32>,
}

/// A newer file comes before every problem: then nothing may be written at all.
pub(crate) fn read_files(folder: &Folder) -> Result<Result<Read, Problem>, OpenError> {
    let disk = folder.disk.as_ref();
    let tree = load(disk, DataFile::Connections, connections_from_json)?;
    let secrets = |bytes: &[u8]| read_secrets(folder.protector.as_ref(), bytes);
    let secrets = load(disk, DataFile::Secrets, secrets)?;
    let known_hosts = load(disk, DataFile::KnownHosts, known_hosts_from_json)?;
    let session = load(disk, DataFile::Session, session_from_json)?;

    let collect = || {
        let mut files = BTreeMap::new();
        let mut written = Document {
            tree: take(tree, DataFile::Connections, &mut files)?.unwrap_or_default(),
            secrets: Secrets::default(),
            known_hosts: take(known_hosts, DataFile::KnownHosts, &mut files)?.unwrap_or_default(),
            session: take(session, DataFile::Session, &mut files)?.unwrap_or_default(),
        };
        let secrets_key = match take(secrets, DataFile::Secrets, &mut files)? {
            None => SecretsKey::None,
            Some(SecretsFile::Unreadable) => SecretsKey::Unreadable,
            Some(SecretsFile::Open(slot, key, secrets)) => {
                written.secrets = secrets;
                SecretsKey::Open(slot, key)
            }
        };
        let older = [DataFile::Connections, DataFile::Session]
            .into_iter()
            .filter_map(|file| Some((file, older_version(file, files.get(&file)?)?)));
        Ok(Read {
            older: older.collect(),
            written,
            files,
            secrets_key,
        })
    };
    Ok(collect())
}

fn take<T>(
    loaded: Loaded<T>,
    file: DataFile,
    files: &mut BTreeMap<DataFile, Vec<u8>>,
) -> Result<Option<T>, Problem> {
    match loaded {
        Loaded::Absent => Ok(None),
        Loaded::Bad(problem) => Err(problem),
        Loaded::Good(value, bytes) => {
            files.insert(file, bytes);
            Ok(Some(value))
        }
    }
}

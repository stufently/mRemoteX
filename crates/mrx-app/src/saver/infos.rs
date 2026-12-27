//! What the window shows about files.

use mrx_store::ShownFile;

use super::folder::Folder;
use super::found::{AskedFile, FileInfo};

impl Folder {
    pub(super) fn infos(&self, names: Vec<String>) -> Vec<FileInfo> {
        names.into_iter().map(|name| self.info(name)).collect()
    }

    pub(super) fn info(&self, name: String) -> FileInfo {
        FileInfo::of(&self.path, name)
    }

    /// The time is only to look at. The answer counts for `shown`.
    pub(super) fn asked(&self, files: Vec<ShownFile>) -> Vec<AskedFile> {
        let asked = |shown: ShownFile| AskedFile {
            info: self.info(shown.name().to_owned()),
            shown,
        };
        files.into_iter().map(asked).collect()
    }
}

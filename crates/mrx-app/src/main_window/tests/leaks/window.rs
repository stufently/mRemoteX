//! A window whose data stays, and a look at what it shows.

use std::collections::BTreeMap;
use std::path::PathBuf;

use mrx_store::{KeyProtector, ProtectError};
use secrecy::zeroize::Zeroizing;
use tempfile::TempDir;

use super::super::fixture::open_with;
use super::super::*;
use super::tell;

/// Keeps the key, but not from anybody: only that way passwords are saved on every system.
pub struct Account;

impl KeyProtector for Account {
    fn protect(&self, key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        Ok(key.iter().map(|byte| byte ^ 0xA5).collect())
    }

    fn unprotect(&self, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        Ok(Zeroizing::new(self.protect(blob)?))
    }
}

pub async fn open_folder(dir: TempDir, cx: &mut TestAppContext) -> Fixture {
    let path = dir.path().to_owned();
    let open = move || mrx_store::open(&path, Arc::new(Account));
    let start = open_with(dir.path().into(), open);
    let fixture = Fixture::open(dir, start, cx).await;
    fixture.wait_for_an_answer(cx);
    fixture
}

/// Everything in the window and why its tabs have ended, also for the test that reads the output.
pub fn texts(step: &str, fixture: &Fixture, cx: &mut TestAppContext) -> String {
    let mut texts = fixture.texts(cx);
    for reason in fixture.reasons(cx) {
        texts = format!("{texts}\n{reason}");
    }
    // What goes to the system has more: also the short messages.
    let tree = fixture.accessibility_tree(cx);
    tell(step, format!("{texts}\n{tree}"));
    texts
}

/// It stays after the program.
pub fn kept_folder(name: &str) -> TempDir {
    let parent = PathBuf::from(std::env::var_os("APPDATA").unwrap());
    let mut folder = tempfile::Builder::new();
    folder.prefix(name).disable_cleanup(true);
    folder.tempdir_in(parent).unwrap()
}

/// As the data is now.
pub fn keep(name: &str, data: &BTreeMap<String, Vec<u8>>) -> TempDir {
    let dir = kept_folder(name);
    for (name, content) in data {
        std::fs::write(dir.path().join(name), content).unwrap();
    }
    dir
}

pub fn wait_for(
    what: &str,
    fixture: &Fixture,
    cx: &mut TestAppContext,
    done: impl Fn(&mut TestAppContext) -> bool,
) {
    let start = Instant::now();
    while !done(cx) {
        if start.elapsed() > Duration::from_secs(20) {
            texts("timed out", fixture, cx);
            panic!("{what}");
        }
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}

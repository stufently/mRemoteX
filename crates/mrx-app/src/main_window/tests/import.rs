//! The window that imports from another program.

mod applying;
mod choosing;
mod incomplete;
mod keyboard;
mod keys;
mod master;
mod passwords;
mod preview;
mod saving;
mod ssh_config;

use std::path::{Path, PathBuf};

use gpui_kit::Entity;
use mrx_core::{OriginSource, Tree};

use super::*;
use crate::double_click::let_time_pass;
use crate::import::{Computer, ImportWindow};

const STANDARD: &str = include_str!("../../../../mrx-import/tests/data/standard.xml");
const END: &str = "</mrng:Connections>";

/// The file has two servers in a folder, a connection of RDP, and these nodes.
pub fn with_nodes(nodes: &str) -> String {
    // The first version whose files have commands after login.
    let file = STANDARD.replace("ConfVersion=\"2.6\"", "ConfVersion=\"2.9\"");
    file.replace(END, &format!("{nodes}{END}"))
}

/// A connection with an identifier of its own.
pub fn node(name: &str, protocol: &str, host: &str, more: &str) -> String {
    format!(
        "<Node Name=\"{name}\" Type=\"Connection\" Id=\"id-{name}\" Protocol=\"{protocol}\" \
         Hostname=\"{host}\" Port=\"22\" Username=\"tester\" {more}/>"
    )
}

/// Nothing of the real computer: its home is this folder.
pub fn use_computer(home: &Path, cx: &mut TestAppContext) {
    let env = [("AppData", "roaming"), ("USERNAME", "tester")];
    let env = env.map(|(name, value)| {
        let value = match name {
            "AppData" => home.join(value).to_str().unwrap().to_owned(),
            _ => value.to_owned(),
        };
        (name.to_owned(), value)
    });
    cx.set_global(Computer {
        home: home.to_owned(),
        env: env.into(),
        read: Arc::new(|path| std::fs::read(path)),
    });
}

impl Fixture {
    pub fn open_import(&self, source: OriginSource, cx: &mut TestAppContext) {
        let workspace = self.workspace(cx).unwrap();
        self.window(cx, |window, cx| {
            crate::import::open(source, workspace, window, cx);
        });
        self.frame(cx);
    }

    /// A window with this file of mRemoteNG, read and compared with the tree.
    pub async fn importing(xml: &str, cx: &mut TestAppContext) -> Self {
        let fixture = Self::new(cx).await;
        fixture.import(xml, cx);
        fixture
    }

    pub fn import(&self, xml: &str, cx: &mut TestAppContext) {
        self.make_tall(cx);
        use_computer(self.dir.path(), cx);
        let path = self.file("confCons.xml", xml);
        self.open_import(OriginSource::MremoteNg, cx);
        self.wait_for_import(cx);
        self.name_file(&path, cx);
    }

    pub fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    /// Types it, presses Enter and waits.
    pub fn name_file(&self, path: &Path, cx: &mut TestAppContext) {
        self.replace_text("import-file", path.to_str().unwrap(), cx);
        self.press("enter", cx);
        self.wait_for_import(cx);
    }

    /// None: the window is closed and nothing of it is left.
    pub fn import_window(&self, cx: &TestAppContext) -> Option<Entity<ImportWindow>> {
        let workspace = self.workspace(cx).unwrap();
        workspace.read_with(cx, |workspace, _| workspace.import.upgrade())
    }

    /// Until nothing is read, tried or saved.
    pub fn wait_for_import(&self, cx: &mut TestAppContext) {
        let start = Instant::now();
        let is_busy = |cx: &TestAppContext| {
            let import = self.import_window(cx).expect("no window");
            import.read_with(cx, |import, _| import.is_busy())
        };
        cx.run_until_parked();
        while is_busy(cx) {
            assert!(start.elapsed() < Duration::from_secs(20), "still busy");
            std::thread::sleep(Duration::from_millis(2));
            cx.run_until_parked();
        }
        self.frame(cx);
    }

    pub fn is_off(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        self.window(cx, |window, _| window.find(id).disabled() == Some(true))
    }

    pub fn has_tick(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        self.window(cx, |window, _| window.find(id).checked().unwrap())
    }

    pub fn tree(&self, cx: &mut TestAppContext) -> Tree {
        self.document(cx, |document| document.tree.clone())
    }

    /// Every one of them is on the screen.
    pub fn shows(&self, expected: &[&str], cx: &mut TestAppContext) {
        let texts = self.texts(cx);
        for text in expected {
            assert!(texts.contains(text), "{text}\n\n{texts}");
        }
    }

    pub fn does_not_show(&self, unexpected: &[&str], cx: &mut TestAppContext) {
        let texts = self.texts(cx);
        for text in unexpected {
            assert!(!texts.contains(text), "{text}\n\n{texts}");
        }
    }
}

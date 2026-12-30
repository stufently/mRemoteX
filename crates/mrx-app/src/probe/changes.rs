//! A sample of the changes that the setup of the agents is going to show, in a dialog as there.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::diff::{Diff, DiffFile, DiffState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Window, div, px};

use crate::strings;

/// Invented. Only added lines, one of them longer than the window.
const PATCH: &str = r#"--- a/.claude/settings.json
+++ b/.claude/settings.json
@@ -1,2 +1,22 @@
 {
+  "hooks": {
+    "PermissionRequest": [
+      {
+        "hooks": [
+          {
+            "type": "command",
+            "command": "/bin/sh -c '[ ! -r \"$0\" ] || . \"$0\"' \"$HOME/.mremotex/agent-status.sh\" claude permission",
+            "timeout": 5
+          }
+        ]
+      }
+    ],
+    "Stop": [
+      {
+        "hooks": [
+          { "type": "command", "command": "agent-status.sh claude stop", "timeout": 5 }
+        ]
+      }
+    ]
+  }
 }
"#;

pub fn open(window: &mut Window, cx: &mut App) {
    // The text is a constant, and a test reads it.
    let files = DiffFile::parse(PATCH).unwrap_or_default();
    let changes = cx.new(|cx| DiffState::new(files, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(strings::CHANGES_TITLE)
            .w(px(640.))
            .child(div().h(px(380.)).child(Diff::new(&changes)))
    });
}

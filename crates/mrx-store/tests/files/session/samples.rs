//! What a program of each version has written.

use super::*;

/// Byte for byte what a program of version 1 has written.
pub const VERSION_1: &str = r#"{
  "version": 1,
  "tabs": [
    {
      "server": "00000000-0000-4000-8000-000000000001"
    },
    {
      "address": {
        "host": "2001:db8::1",
        "port": 2222,
        "user": "admin"
      }
    },
    {
      "local": "pwsh"
    }
  ],
  "active": 1,
  "expanded": [
    "00000000-0000-4000-8000-000000000002"
  ]
}"#;

pub fn version_2() -> Value {
    json!({
        "version": 2,
        "tabs": [
            {"local": "pwsh"},
            {"tmux": {"server": uuid(1), "pid": 812, "start": 1_798_300_000_u64, "id": 3,
                "created": 1_798_300_100_u64, "name": "billing", "host": "192.0.2.10",
                "port": 22, "user": "root"}},
        ],
        "active": 1,
        "expanded": [uuid(2)],
        "folders": [{"server": uuid(1), "paths": ["~/billing", "/srv/отчёты"]}],
        "launch": {"claude": "claude --continue", "antigravity": "agy -c"},
        "clipboard": [
            {"host": "Web-01", "port": 22, "user": "root", "allow": true},
            {"host": "192.0.2.10", "port": 2222, "user": "admin", "allow": false},
        ],
    })
}

pub fn version_3() -> Value {
    let mut file = version_2();
    file["version"] = json!(3);
    file["seen"] = json!([
        {"server": uuid(1), "pid": 812, "start": 1_798_300_000_u64, "pane": 4,
            "stamp": "1798300100000000000"},
        {"server": uuid(2), "pid": 7, "start": 1_798_300_001_u64, "pane": 0,
            "stamp": "1798300200123456789"},
    ]);
    file
}

//! `Match`: only the one for all counts, and nothing is run to find out.

use mrx_import::NoteKind;

use crate::sample::{Home, login, read, servers};

#[test]
fn match_all_is_for_all() {
    for line in ["Match all", "match ALL # x", "Match=all", "Match \"all\""] {
        let contents = read(&format!("Host web\n User x\n{line}\n Port 7"));
        assert_eq!(login(&contents, "web"), "x@web:7", "{line}");
        assert!(contents.notes.is_empty(), "{line}");
    }
}

#[test]
fn other_match_is_passed_over() {
    let home = Home::new();
    home.write("more", "Host hidden\n User x");
    let marker = home.path().join("marker");
    let exec = format!("exec \"touch '{}'\"", marker.display());
    for condition in ["user x", "!all", "all user x", "host web", "final", &exec] {
        let contents = home.read(format!(
            "Host web\n Port 7\nMatch {condition}\n Port 8\n User x\n Include more\n\
            Host db\n User y"
        ));
        assert_eq!(servers(&contents), ["web", "db"], "{condition}");
        assert_eq!(login(&contents, "web"), "web:7", "{condition}");
        assert_eq!(login(&contents, "db"), "y@db", "{condition}");
        let [note] = &contents.notes[..] else {
            panic!("{condition}");
        };
        assert!(note.kind == NoteKind::Unsupported("Match".to_owned()));
        assert_eq!(note.times, 1);
    }
    assert!(!marker.exists());
}

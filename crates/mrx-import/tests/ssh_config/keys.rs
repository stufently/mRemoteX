//! Key files: which ones a server gets, and what stands for the parts of a path.

use mrx_core::AuthKind;
use mrx_import::NoteKind;

use crate::sample::{Home, keys, names, read, server};

fn paths(text: &str) -> Option<Vec<String>> {
    keys(&read(text), "web")
}

#[test]
fn identity_files_add_up() {
    let text = "IdentityFile /a\nHost web\n IdentityFile /b\n IdentityFile /a\n\
        Host w*\n IdentityFile \"/c d\"";
    assert_eq!(paths(text).unwrap(), ["/a", "/b", "/c d"]);
}

#[test]
fn user_below_counts_in_the_key_path() {
    let text = "Host web\n IdentityFile /%r-%p\nHost *\n User late\n Port 7";
    assert_eq!(paths(text).unwrap(), ["/late-7"]);
}

#[test]
fn none_goes_alone() {
    let text = "Host web\n IdentityFile /a\nHost *\n IdentityFile NONE";
    assert_eq!(paths(text).unwrap(), ["/a"]);
}

#[test]
fn only_none_stops_the_folder_keys() {
    let contents = read("Host web\n IdentityFile none");
    let own = &server(&contents, "web").own;
    assert_eq!(own.key_files, Some(vec![]));
    assert_eq!(own.auth, Some(AuthKind::Password));
}

#[test]
fn own_keys_turn_on_key_login() {
    let contents = read("Host web\n IdentityFile /a\nHost db");
    assert_eq!(server(&contents, "web").own.auth, Some(AuthKind::KeyFile));
    // The folder decides.
    let own = &server(&contents, "db").own;
    assert!(own.auth.is_none() && own.key_files.is_none());
}

#[test]
fn every_part_is_replaced() {
    let home = Home::new();
    let folder = home.path().to_str().unwrap().replace('\\', "/");
    for (path, expected) in [
        ("~/.ssh/a", format!("{folder}/.ssh/a")),
        ("~\\.ssh", format!("{folder}/.ssh")),
        ("%d/a", format!("{folder}/a")),
        ("${HOME}/a", format!("{folder}/a")),
        ("${APPDATA}/$x", "/data/$x".to_owned()),
        (
            "/%%-%h-%n-%p-%r-%u",
            "/%-x.example-web-7-me-tester".to_owned(),
        ),
        ("\"C:\\Users\\a b\\key\"", "C:/Users/a b/key".to_owned()),
        (
            "\"C:\\\\Users\\\\a b\\\\key\"",
            "C:/Users/a b/key".to_owned(),
        ),
    ] {
        let text =
            format!("Host web\n HostName X.example\n Port 7\n User me\n IdentityFile {path}");
        assert_eq!(keys(&home.read(text), "web").unwrap(), [expected], "{path}");
    }
}

#[test]
fn unknown_part_leaves_the_key_out() {
    for path in [
        "/%C",
        "/%q",
        "/%",
        "${SECRET_TOKEN}",
        "${PATH}",
        "${USER}",
        "${HOME",
        "~other/a",
    ] {
        let text = format!("Host web\n IdentityFile {path}\n IdentityFile /good");
        let contents = read(&text);
        assert_eq!(keys(&contents, "web").unwrap(), ["/good"], "{path}");
        assert_eq!(names(&contents, &NoteKind::BadKey), ["web"], "{path}");
    }
    let contents = read("Host web\n User %q\n IdentityFile /%r");
    assert_eq!(names(&contents, &NoteKind::BadKey), ["web"]);
    // It would have used no other key.
    let contents = read("Host web\n IdentityFile /%C");
    assert_eq!(keys(&contents, "web").unwrap(), [""; 0]);
    assert_eq!(server(&contents, "web").own.auth, Some(AuthKind::Password));
}

#[test]
fn secret_variable_stays_secret() {
    let token = "${SECRET_TOKEN}";
    let text = format!(
        "Host web\n User {token}\n IdentityFile /{token}\n Include {token}\n {token} x\n\
        Host {token}\nHost db\n HostName {token}"
    );
    let contents = read(&text);
    let mut texts = String::new();
    for node in &contents.import.nodes {
        texts += &format!("{} {} {}", node.name, node.description, node.origin.key);
        texts += &format!("{:?} {:?}", node.own.user, node.own.key_files);
        if let mrx_core::NodeKind::Server { host, .. } = &node.kind {
            texts += host;
        }
    }
    for note in &contents.notes {
        texts += &format!("{note:?} {}", note.names.join(" "));
        if let NoteKind::Unsupported(name) = &note.kind {
            texts += name;
        }
    }
    assert!(texts.contains(token));
    assert!(!texts.contains("hunter2"));
    assert_eq!(names(&contents, &NoteKind::BadUser), ["web"]);
    // Not under the name of the folder.
    assert_eq!(server(&contents, "web").own.user.as_deref(), Some(""));
}

#[test]
fn only_the_first_50_keys_come() {
    for (count, has_note) in [(50, false), (51, true), (150, true)] {
        let lines = (0..count).map(|number| format!(" IdentityFile /{number}\n"));
        let contents = read(&format!("Host web\n{}", lines.collect::<String>()));
        let keys = keys(&contents, "web").unwrap();
        assert_eq!((keys.len(), &*keys[49]), (50, "/49"));
        let noted = names(&contents, &NoteKind::TooManyKeys);
        assert_eq!(!noted.is_empty(), has_note, "{count}");
    }
}

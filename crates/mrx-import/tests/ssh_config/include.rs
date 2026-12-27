//! Files that the first one brings in.

use mrx_import::SshConfigError;

use crate::sample::{Home, login, servers};

#[test]
fn files_stand_where_they_are_included() {
    let home = Home::new();
    home.write("sub/b.conf", "Host b\nHost *\n User from-b");
    home.write("sub/a.conf", "Host a\n User from-a");
    home.write("sub/c.txt", "Host c");
    home.write("sub/.d.conf", "Host d");
    let absolute = home.ssh("sub/a.conf");
    let absolute = absolute.to_str().unwrap();
    for (paths, expected) in [
        ("sub/a.conf", vec!["a", "web"]),
        ("sub/*.conf", vec!["a", "b", "web"]),
        ("s?b/b*", vec!["b", "web"]),
        ("sub/b.conf ~/.ssh/sub/a.conf", vec!["b", "a", "web"]),
        ("%d/.ssh/sub/a.conf", vec!["a", "web"]),
        ("${HOME}/.ssh/sub/a.conf", vec!["a", "web"]),
        (&format!("\"{absolute}\""), vec!["a", "web"]),
        ("none sub/none none/*", vec!["web"]),
    ] {
        let contents = home.read(format!("Include {paths}\nHost web\n User own"));
        assert_eq!(servers(&contents), expected, "{paths}");
        assert!(contents.notes.is_empty(), "{paths}");
        let has_b = expected.contains(&"b");
        let user = if has_b { "from-b@web" } else { "own@web" };
        assert_eq!(login(&contents, "web"), user, "{paths}");
    }
}

/// Every way to the home folder finds the file there, and nothing next to it.
fn home_is_no_pattern(home: &Home) {
    home.write("sub/a.conf", "Host a");
    for path in [
        "sub/*.conf",
        "~/.ssh/s?b/a.conf",
        "%d/.ssh/sub/*",
        "${HOME}/.ssh/sub/a.conf",
    ] {
        let contents = home.read(format!("Include {path}\nHost web"));
        assert_eq!(servers(&contents), ["a", "web"], "{path}");
        assert!(contents.notes.is_empty(), "{path}");
    }
}

#[test]
fn only_what_the_file_says_is_a_pattern() {
    let name = if cfg!(windows) { "a[b]" } else { "a*[b]?" };
    let home = Home::named(name);
    let other = home.path().parent().unwrap().join("axx[b]y/.ssh/sub");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("a.conf"), "Host other").unwrap();
    home_is_no_pattern(&home);
    // Both kinds of stars in one name cannot be told from each other.
    if cfg!(unix) {
        let contents = home.read("Include %d*/.ssh/sub/a.conf\nHost web");
        assert_eq!(servers(&contents), ["web"]);
    }
}

#[cfg(windows)]
#[test]
fn verbatim_home_is_on_this_computer() {
    home_is_no_pattern(&Home::new().verbatim());
}

#[cfg(unix)]
#[test]
fn unreadable_folder_is_told() {
    use std::ffi::OsStr;
    use std::fs::{self, Permissions};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;

    use mrx_import::NoteKind;

    use crate::sample::names;

    let home = Home::new();
    home.write("a/x.conf", "Host a");
    home.write("b/x.conf", "Host b");
    fs::set_permissions(home.ssh("a"), Permissions::from_mode(0o000)).unwrap();
    let path = home.ssh("c").join(OsStr::from_bytes(b"\xFF.conf"));
    home.write("c/x.conf", "Host c");
    fs::write(path, "").unwrap();
    for (path, expected, is_told) in [
        ("?/*.conf", vec!["b", "c", "web"], true),
        ("a/*.conf", vec!["web"], true),
        ("c/*.conf", vec!["c", "web"], true),
        // The name that is no text does not fit.
        ("c/x*", vec!["c", "web"], false),
        ("b/*.conf b/x.conf/* none/*", vec!["b", "web"], false),
    ] {
        let contents = home.read(format!("Include {path}\nHost web"));
        assert_eq!(servers(&contents), expected, "{path}");
        let told = names(&contents, &NoteKind::BadInclude);
        assert_eq!(!told.is_empty(), is_told, "{path}");
    }
    fs::set_permissions(home.ssh("a"), Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn include_in_a_host_is_only_for_it() {
    let home = Home::new();
    home.write(
        "more",
        "User x\nHost inner web\n Port 7\nHost *\n HostName all.example",
    );
    let contents = home.read("Host web\n Include more\n Port 8\nHost db");
    // Nobody gets to `inner`.
    assert_eq!(servers(&contents), ["web", "db"]);
    assert_eq!(login(&contents, "web"), "x@all.example:7");
    assert_eq!(login(&contents, "db"), "db");
}

#[test]
fn circle_is_too_deep() {
    let home = Home::new();
    home.write("again", "Include again");
    let error = home.try_read("Host web\nInclude again").err();
    assert_eq!(error, Some(SshConfigError::TooDeep));

    // Sixteen files, one in the other, are the most.
    for number in 1..17 {
        home.write(&format!("{number}"), format!("Include {}", number + 1));
    }
    assert_eq!(servers(&home.read("Include 1\nHost web")), ["web"]);
    home.write("17", "");
    let error = home.try_read("Include 1\nHost web").err();
    assert_eq!(error, Some(SshConfigError::TooDeep));
}

#[test]
fn damage_inside_has_the_line_of_the_include() {
    let home = Home::new();
    home.write("bad", "\n\n\nUser \"x");
    home.write("outer", "\nInclude bad");
    let error = home.try_read("Host web\nInclude outer").err();
    assert_eq!(error, Some(SshConfigError::Damaged { line: 2 }));
}

//! The rest of an interrupted write, or a file that only has such a name.

use super::starting_over::{assert_left, over};
use super::*;
use mrx_store::MAX_FILE;

/// Somebody puts something else into its place, or it was never begun by this program.
#[test]
fn an_unfinished_file_goes_only_as_it_was_shown() {
    let (dir, _) = vault_folder();
    let (new, copy) = ("connections.json.new", "session.json.bak.new");
    let path = |name: &str| dir.path().join(name);
    let put = |name: &str, content: &str, length: u64| {
        fs::write(path(name), content).unwrap();
        let file = fs::File::options().write(true).open(path(name));
        file.unwrap().set_len(length).unwrap();
    };
    let (whole, too_long) = (r#"{"version": 1, "nodes": []}"#, MAX_FILE as u64 + 1);
    put(new, whole, whole.len() as u64);
    let mut waiting = locked(start(dir.path()));
    let mut shown = waiting.open_files().unwrap();
    assert_eq!(names_of(&shown), [new]);
    let mut error;
    for length in [5, too_long] {
        put(new, whole, length);
        (waiting, error) = over(waiting, &shown).err().unwrap();
        assert_left(&error, &[new]);
        assert_eq!(path(new).metadata().unwrap().len(), length);
    }

    // The rest of a write is no question.
    put(new, whole, 5);
    assert_eq!(names_of(&waiting.open_files().unwrap()), [""; 0]);
    put("connections.json", whole, whole.len() as u64);
    put(new, whole, whole.len() as u64);
    assert_eq!(
        names_of(&waiting.open_files().unwrap()),
        ["connections.json"]
    );

    // Next to the file itself, and one that is no data if it is short.
    put(new, whole, too_long);
    put(copy, "", too_long);
    shown = waiting.open_files().unwrap();
    assert_eq!(names_of(&shown), ["connections.json", new, copy]);
    (waiting, error) = over(waiting, &shown[..1]).err().unwrap();
    assert_left(&error, &[new, copy]);
    assert!(over(waiting, &shown).is_ok());
    assert!(!path(new).exists() && !path(copy).exists());
}

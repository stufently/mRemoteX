//! Descriptions, and what `Debug` tells.

use mrx_import::{Note, NoteKind};

use crate::check::{contents, node};
use crate::sample::ssh;

#[test]
fn description_is_one_line() {
    let list = contents(&[ssh("web").with("Descr", " two\n\nlines\t")]);
    assert!(node(&list, "web").description == "two lines");
}

#[test]
fn long_description_is_cut_between_letters() {
    // 4096 is in the middle of a letter.
    let text = "x".to_owned() + &"Ж".repeat(3000);
    let list = contents(&[ssh("web").with("Descr", &text)]);
    let description = &node(&list, "web").description;
    assert_eq!(description.len(), 4095);
    assert!(text.starts_with(description.as_str()));
    // Nor does it end with a blank.
    let text = "x".repeat(4095) + " end";
    let list = contents(&[ssh("web").with("Descr", &text)]);
    assert_eq!(node(&list, "web").description.len(), 4095);
}

#[test]
fn debug_tells_no_name() {
    let names = vec!["hunter2".to_owned(), "hunter2".to_owned()];
    let kind = NoteKind::Unsupported("hunter2".to_owned());
    let text = format!(
        "{:?}",
        Note {
            kind,
            names,
            times: 0
        }
    );
    assert_eq!(text, "Unsupported of 2");
}

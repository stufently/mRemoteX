//! Looks for the password in the forms in which it could be written down.

use super::{SECRET, STEPS};

/// Each half alone too: a text can be cut.
const FORMS: [(&str, &[u8]); 8] = [
    ("plain", b"hunter2"),
    ("plain, the second half", "Щука".as_bytes()),
    ("UTF-16", b"h\0u\0n\0t\0e\0r\x002\0"),
    // As `secrets.mrx` has it inside.
    ("base64", b"aHVudGVyMi"),
    ("numbers", b"104, 117, 110, 116, 101, 114, 50"),
    ("hex", b"68756e74657232"),
    ("escaped", b"\\u{68}\\u{75}\\u{6e}"),
    ("escaped in JSON", b"\\u0429\\u0443"),
];

/// One line for each form that is there. It does not repeat the password.
pub fn search(place: &str, content: &[u8]) -> Vec<String> {
    let has = |form: &[u8]| content.windows(form.len()).any(|part| part == form);
    // The step, if it is a line of the output.
    let is_step = |step: &&&str| content.starts_with(format!("{step}: ").as_bytes());
    let step = STEPS.iter().find(is_step).unwrap_or(&"no step");
    let found = FORMS.iter().filter(|(_, form)| has(form));
    found
        .map(|(form, _)| format!("the password is in {place} ({step}, {form})"))
        .collect()
}

#[test]
fn every_form_is_found() {
    let bytes = SECRET.as_bytes();
    let wide: Vec<u16> = SECRET.encode_utf16().collect();
    let hidden: [Vec<u8>; 8] = [
        bytes.to_vec(),
        b"cut: hunter2".to_vec(),
        "cut: Щука".into(),
        wide.iter().flat_map(|unit| unit.to_le_bytes()).collect(),
        "aHVudGVyMi3QqdGD0LrQsA==".into(),
        format!("{bytes:?}").into(),
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
            .into(),
        SECRET.escape_unicode().to_string().into(),
    ];
    let json: String = wide.iter().map(|unit| format!("\\u{unit:04x}")).collect();
    for text in hidden.into_iter().chain([json.into()]) {
        let found = search("stdout", &text);
        assert!(!found.is_empty(), "{}", String::from_utf8_lossy(&text));
        // The message goes into a log that everybody can read.
        assert!(
            found
                .iter()
                .all(|leak| search("", leak.as_bytes()).is_empty())
        );
    }
    assert!(search("stdout", "login: Password of admin".as_bytes()).is_empty());
}

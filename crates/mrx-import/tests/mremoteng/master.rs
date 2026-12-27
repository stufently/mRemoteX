//! The password of the file.

use std::time::Instant;

use mrx_import::{Cancelled, ConfCons, OpenError, Protection, WrongPassword};
use secrecy::SecretString;

use crate::sample::{PLAIN, ssh, xml_with};
use crate::seal::{DEFAULT, root, seal, sealed, sealed_whole};

fn open(root: &str) -> ConfCons {
    let file = xml_with("2.9", root, "");
    ConfCons::open(file.as_bytes()).ok().unwrap()
}

fn try_password(file: &ConfCons, password: &str) -> Option<WrongPassword> {
    file.key(Some(&SecretString::from(password))).err()
}

#[test]
fn wrong_password_can_be_corrected() {
    let file = open(&root("Test-Master-1", 1000, false));
    assert_eq!(file.protection(), Protection::Master);
    assert!(file.key(None).is_err());
    for wrong in [
        "",
        "Test-Master-2",
        "test-master-1",
        "Test-Master-1 ",
        DEFAULT,
    ] {
        assert_eq!(try_password(&file, wrong), Some(WrongPassword), "{wrong}");
    }
    assert_eq!(try_password(&file, "Test-Master-1"), None);
}

#[test]
fn standard_password_is_not_any_password() {
    let file = open(&root(DEFAULT, 1000, false));
    assert_eq!(file.protection(), Protection::Standard);
    assert!(file.key(None).is_ok());
    assert_eq!(try_password(&file, "Test-Master-1"), Some(WrongPassword));
}

/// Opened by the password, but it says something else.
#[test]
fn other_text_is_no_proof() {
    let other = PLAIN.split("Protected").next().unwrap();
    let protected = seal("ThisIsSomething", DEFAULT);
    let file = open(&format!("{other} Protected=\"{protected}\""));
    assert_eq!(file.protection(), Protection::Master);
    assert!(file.key(None).is_err());
}

/// mRemoteNG cannot have such a password, so no time is spent on it.
#[test]
fn letters_beyond_one_byte_are_wrong_at_once() {
    let file = open(&PLAIN.replace("1000", "1000000"));
    let time = |password: &str| {
        let begin = Instant::now();
        assert_eq!(try_password(&file, password), Some(WrongPassword));
        begin.elapsed()
    };
    let tried = time("Geheim-ß1");
    assert!(time("Пароль-1") * 10 < tried);
}

#[test]
fn file_without_a_proof_is_unreadable() {
    let other = PLAIN.split("Protected").next().unwrap();
    // No text, and one byte less or more than the two that it can be.
    let sealed = [
        "",
        "ThisIsProtecte",
        "ThisIsProtected!",
        "ThisIsNotProtecte",
        "ThisIsNotProtected!",
    ];
    let sealed = sealed.map(|text| seal(text, DEFAULT));
    let texts = ["", "?"]
        .into_iter()
        .chain(sealed.iter().map(String::as_str));
    let proofs = texts.map(|text| format!("Protected=\"{text}\""));
    for proof in proofs.chain([String::new()]) {
        let whole = PLAIN.replace("=\"false\"", "=\"true\"");
        let whole = whole.split("Protected").next().unwrap();
        let whole = xml_with("2.9", &format!("{whole} {proof}"), "AAAA");
        let error = ConfCons::open(whole.as_bytes()).err();
        assert_eq!(error, Some(OpenError::EncryptedOtherwise), "{proof}");
        let file = open(&format!("{other} {proof}"));
        assert_eq!(file.protection(), Protection::Unreadable, "{proof}");
        assert!(file.key(None).is_err());
        assert!(file.contents(None).is_ok());
    }
}

#[test]
fn no_secret_in_debug_or_errors() {
    let password = seal("hunter2", DEFAULT);
    let web = ssh("web").with("Password", &password);
    let file = ConfCons::open(sealed(&[web]).as_bytes()).ok().unwrap();
    let key = file.key(None).ok().unwrap();
    let mut contents = file.contents(None).ok().unwrap();
    contents.read_passwords(&key, &|_, _| true).unwrap();
    let value = contents.import.nodes[0].password.as_ref().unwrap();
    let whole = ConfCons::open(sealed_whole("<hunter2>").as_bytes());
    let whole = whole.ok().unwrap().contents(Some(&key)).err().unwrap();
    for text in [
        format!("{value:?} {:?} {:?}", contents.notes, file.protection()),
        format!("{WrongPassword} {WrongPassword:?} {Cancelled} {Cancelled:?}"),
        format!("{whole} {whole:?}"),
    ] {
        assert!(
            !text.contains("hunter2") && !text.contains(DEFAULT),
            "{text}"
        );
    }
}

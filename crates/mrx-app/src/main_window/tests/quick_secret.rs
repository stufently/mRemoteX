//! The last field of a quick login has two meanings: a password goes to the server, the
//! passphrase of a key never does.

use std::cell::RefCell;
use std::rc::Rc;

use mrx_ssh::AuthMethod;
use secrecy::{ExposeSecret as _, SecretString};

use super::*;
use crate::quick_connect::{self, Known};

/// The dialog, and the login that it gives.
struct Asking {
    fixture: Fixture,
    chosen: Rc<RefCell<Option<AuthMethod>>>,
}

impl Asking {
    async fn new(key_file: Option<&str>, cx: &mut TestAppContext) -> Self {
        let fixture = Fixture::new(cx).await;
        let chosen: Rc<RefCell<Option<AuthMethod>>> = Rc::default();
        let known = Known {
            address: "web-01".into(),
            user: "admin".into(),
            key_file: key_file.map(Into::into),
        };
        let answer = chosen.clone();
        fixture.window(cx, |window, cx| {
            quick_connect::open(known, window, cx, move |chosen, _, _| {
                answer.replace(Some(chosen.auth()));
            });
        });
        Self { fixture, chosen }
    }

    fn shows(&self, text: &str, cx: &mut TestAppContext) -> bool {
        self.fixture.texts(cx).contains(text)
    }

    /// The password and the passphrase that would be used.
    fn connect(&self, cx: &mut TestAppContext) -> (Option<String>, Option<String>) {
        self.fixture.choose("quick-connect", cx);
        let text = |secret: SecretString| secret.expose_secret().to_owned();
        match self.chosen.take().expect("not answered") {
            AuthMethod::Password(password) => (password.map(text), None),
            AuthMethod::KeyFiles { passphrase, .. } => (None, passphrase.map(text)),
        }
    }
}

#[gpui_kit::test]
async fn a_passphrase_never_becomes_a_password(cx: &mut TestAppContext) {
    // Known from the last time, or typed now. Quotes alone are no key either.
    for (known, nothing) in [(Some("keys/a"), ""), (None, " \"\" ")] {
        let test = Asking::new(known, cx).await;
        test.fixture.replace_text("quick-key", "keys/b", cx);
        test.fixture.type_into("quick-secret", "phrase", cx);
        test.fixture.replace_text("quick-key", nothing, cx);
        assert!(test.shows(strings::PASSPHRASE_CLEARED, cx));
        // Neither does "undo" bring it back.
        test.fixture.click("quick-secret", cx);
        test.fixture.press("ctrl-z", cx);
        assert_eq!(test.connect(cx), (None, None), "{known:?}");
    }
}

#[gpui_kit::test]
async fn a_password_never_becomes_a_passphrase(cx: &mut TestAppContext) {
    let test = Asking::new(None, cx).await;
    test.fixture.type_into("quick-secret", "hunter2", cx);
    test.fixture.type_into("quick-key", "keys/a", cx);
    assert!(test.shows(strings::PASSWORD_CLEARED, cx));
    // The next one is right.
    test.fixture.type_into("quick-secret", "phrase", cx);
    assert!(!test.shows(strings::PASSWORD_CLEARED, cx));
    assert_eq!(test.connect(cx), (None, Some("phrase".into())));
}

/// The field was empty when its meaning changed, but it still knew the text.
#[gpui_kit::test]
async fn undo_brings_no_erased_secret_back(cx: &mut TestAppContext) {
    let secret = || Some("hunter2".to_owned());
    for (known, next, expected) in [
        (Some("keys/a"), "", (None, None)),
        (None, "keys/a", (None, None)),
        // The same meaning: here "undo" works.
        (Some("keys/a"), "keys/b", (None, secret())),
        (None, " ", (secret(), None)),
    ] {
        let test = Asking::new(known, cx).await;
        test.fixture.type_into("quick-secret", "hunter2", cx);
        test.fixture.replace_text("quick-secret", "", cx);
        test.fixture.replace_text("quick-key", next, cx);
        for cleared in [strings::PASSPHRASE_CLEARED, strings::PASSWORD_CLEARED] {
            assert!(!test.shows(cleared, cx), "there was nothing to clear");
        }
        test.fixture.click("quick-secret", cx);
        test.fixture.press("ctrl-z", cx);
        assert_eq!(test.connect(cx), expected, "{known:?}, {next}");
    }
}

/// As an input method leaves a text that is not finished.
#[gpui_kit::test]
async fn a_key_that_nobody_has_reported_clears_it_too(cx: &mut TestAppContext) {
    let test = Asking::new(None, cx).await;
    test.fixture.type_into("quick-secret", "hunter2", cx);
    test.fixture.click("quick-key", cx);
    test.fixture.window(cx, |window, cx| {
        let focused = window.focused_input(cx).expect("no field");
        let field = focused.as_input().expect("another field").clone();
        field.update(cx, |field, cx| field.set_value("keys/a", window, cx));
    });
    assert!(!test.shows(strings::PASSWORD_CLEARED, cx));
    test.fixture.choose("quick-connect", cx);
    assert!(test.chosen.borrow().is_none());
    assert!(test.shows(strings::PASSWORD_CLEARED, cx));
    assert_eq!(test.connect(cx), (None, None));
}

#[gpui_kit::test]
async fn a_secret_stays_while_its_meaning_does(cx: &mut TestAppContext) {
    let test = Asking::new(Some("keys/a"), cx).await;
    test.fixture.type_into("quick-secret", "phrase", cx);
    test.fixture.replace_text("quick-key", "keys/b", cx);
    assert_eq!(test.connect(cx), (None, Some("phrase".into())));

    let test = Asking::new(None, cx).await;
    // Without a secret there is nothing to tell.
    test.fixture.type_into("quick-key", "keys/a", cx);
    test.fixture.replace_text("quick-key", "", cx);
    assert!(!test.shows(strings::PASSPHRASE_CLEARED, cx));
    test.fixture.type_into("quick-secret", "hunter2", cx);
    test.fixture.type_into("quick-key", " ", cx);
    assert_eq!(test.connect(cx), (Some("hunter2".into()), None));
}

//! Key files that no login can use, and what the user hears of them.

use std::path::Path;

use mrx_ssh::{AuthMethod, LoginQuestion, SessionEvent, SshError};
use russh::keys::key::safe_rng;
use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, PrivateKey};

use super::common::login::answer;
use super::common::{TestSession, new_store, request};

fn with_key(path: &Path) -> mrx_ssh::ConnectRequest {
    let auth = AuthMethod::KeyFiles {
        paths: vec![path.to_owned()],
        passphrase: None,
    };
    // Nobody listens there: the key is read first.
    request("127.0.0.1", 9, auth)
}

fn new_key() -> PrivateKey {
    PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()
}

/// How the first key file of the user ends, without a question.
async fn end(text: &str) -> SshError {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key");
    std::fs::write(&path, text).unwrap();
    let (mut session, mut questions) = TestSession::start_asking(with_key(&path), new_store().1);
    let event = session.end().await;
    questions.assert_none();
    match event {
        SessionEvent::Failed(error) => error,
        event => panic!("{event:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_public_key_is_named() {
    let public = new_key().public_key().to_openssh().unwrap();
    for (text, is_public) in [
        (format!("{public} somebody@example\n"), true),
        (format!("\u{feff}\r\n{public}\r\n"), true),
        ("ecdsa-sha2-nistp384 AAAAE2VjZHNh".into(), true),
        ("sk-ssh-ed25519@openssh.com AAAAGnNr".into(), true),
        (
            "---- BEGIN SSH2 PUBLIC KEY ----\nComment: \"a\"\nAAAA\n".into(),
            true,
        ),
        ("-----BEGIN PUBLIC KEY-----\nMHYw\n".into(), true),
        ("ssh-keys of the team".into(), false),
        ("not a key".into(), false),
        (String::new(), false),
    ] {
        let error = end(&text).await;
        match is_public {
            true => assert!(
                matches!(error, SshError::KeyFilePublic),
                "{text}: {error:?}"
            ),
            false => assert!(
                matches!(error, SshError::KeyFileInvalid),
                "{text}: {error:?}"
            ),
        }
    }
}

/// Editors of Windows add it.
#[tokio::test(flavor = "multi_thread")]
async fn a_mark_at_the_start_of_the_file_is_passed_over() {
    let text = new_key().to_openssh(LineEnding::CRLF).unwrap();
    let error = end(&format!("\u{feff}{}", text.as_str())).await;
    assert!(matches!(error, SshError::Network(_)), "{error:?}");
}

const OLD_HEADER: &str = "Proc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,000102030405060708090A0B0C0D0E0F\n\n\
    AAECAwQFBgcICQoLDA0ODw==\n";

/// No passphrase would ever be right, so nobody is asked for one.
#[tokio::test(flavor = "multi_thread")]
async fn an_old_encrypted_key_says_what_to_do() {
    let old = |kind: &str| {
        format!(
            "-----BEGIN {kind} PRIVATE KEY-----\n{OLD_HEADER}-----END {kind} PRIVATE KEY-----\n"
        )
    };
    let error = end(&old("EC")).await;
    assert!(matches!(error, SshError::KeyFileOldEncryption), "{error:?}");
    let parameters = "-----BEGIN EC PARAMETERS-----\nBgUrgQQAIg==\n-----END EC PARAMETERS-----\n";
    let error = end(&format!("{parameters}{}", old("EC"))).await;
    assert!(matches!(error, SshError::KeyFileOldEncryption), "{error:?}");

    // The one of RSA can be opened.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key");
    std::fs::write(&path, old("RSA")).unwrap();
    let (_session, mut questions) = TestSession::start_asking(with_key(&path), new_store().1);
    let (question, sender) = questions.next().await;
    assert!(
        matches!(question, LoginQuestion::Passphrase { .. }),
        "{question:?}"
    );
    answer(sender, &["wrong"]);
}

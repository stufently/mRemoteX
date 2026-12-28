//! Questions that only the user can answer.

use mrx_ssh::{AuthMethod, ConnectRequest, LoginQuestion, SessionEvent, SshError};

use super::common::login::{LoginQuestions, answer};
use super::common::{TestSession, new_store, request};
use super::server::{Behavior, HOSTILE, serve};
use super::{PASSWORD, with_password};

pub const CODE: &str = "123456";
const PASSWORD_AND_CODE: &[(&str, bool)] = &[("Password: ", false), ("Verification code: ", false)];

pub fn start(request: ConnectRequest) -> (TestSession, LoginQuestions) {
    TestSession::start_asking(request, new_store().1)
}

pub fn without_password(port: u16) -> ConnectRequest {
    request("127.0.0.1", port, AuthMethod::Password(None))
}

pub fn assert_failed(event: &SessionEvent, right: impl Fn(&SshError) -> bool) {
    assert!(
        matches!(event, SessionEvent::Failed(error) if right(error)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn second_password_question_goes_to_the_user() {
    let (port, received) = serve(Behavior::Asks(&[
        ("Password: ", false),
        ("Password: ", false),
    ]))
    .await;
    let (mut session, mut questions) = start(with_password(port));
    let (prompts, sender) = questions.server().await;
    assert_eq!(prompts, ["Password: "]);
    assert_eq!(*received.lock().unwrap(), [PASSWORD]);
    assert_eq!(questions.refused(), ["saved password"]);
    answer(sender, &["typed"]);
    session.connected().await;
    assert_eq!(*received.lock().unwrap(), [PASSWORD, "typed"]);
    questions.assert_none();
}

#[tokio::test(flavor = "multi_thread")]
async fn new_password_question_goes_to_the_user() {
    let (port, received) = serve(Behavior::Asks(&[("New password: ", false)])).await;
    let (mut session, mut questions) = start(with_password(port));
    let (prompts, sender) = questions.server().await;
    assert_eq!(prompts, ["New password: "]);
    assert_eq!(*received.lock().unwrap(), [""; 0]);
    answer(sender, &["new"]);
    session.connected().await;
    assert_eq!(*received.lock().unwrap(), ["new"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn code_after_the_password_goes_to_the_user() {
    for (behavior, sent) in [
        (
            Behavior::PasswordIsHalf(&[("Verification code: ", true)]),
            &[PASSWORD, CODE][..],
        ),
        // The saved password is spent on a method that never works, so it is typed again.
        (
            Behavior::PasswordNeverAlone(PASSWORD_AND_CODE),
            &[PASSWORD, "typed", CODE],
        ),
    ] {
        let (port, received) = serve(behavior).await;
        let (mut session, mut questions) = start(with_password(port));
        if sent.len() == 3 {
            let (retry, sender) = questions.password().await;
            assert!(retry);
            assert_eq!(questions.refused(), ["saved password"]);
            answer(sender, &["typed"]);
        }
        let (prompts, sender) = questions.server().await;
        assert_eq!(prompts, ["Verification code: "]);
        answer(sender, &[CODE]);
        session.connected().await;
        assert_eq!(*received.lock().unwrap(), sent);
        questions.assert_none();
    }
}

/// Another login has been refused with it while this one was on its way.
#[tokio::test(flavor = "multi_thread")]
async fn a_forbidden_password_is_asked_for() {
    for behavior in [
        Behavior::Asks(&[("Password: ", false)]),
        Behavior::Drops(""),
    ] {
        let (port, received) = serve(behavior).await;
        let (mut session, mut questions) =
            TestSession::start_asking_if(false, with_password(port), new_store().1);
        let (retry, sender) = questions.password().await;
        assert!(!retry, "nobody has refused it here");
        answer(sender, &["typed"]);
        session.connected().await;
        assert_eq!(*received.lock().unwrap(), ["typed"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_exchange_takes_more_than_three_passwords() {
    let (port, received) = serve(Behavior::Asks(&[("Password: ", false); 9])).await;
    let (mut session, mut questions) = start(with_password(port));
    for _ in 0..2 {
        let (_, sender) = questions.server().await;
        answer(sender, &["typed"]);
    }
    let event = session.end().await;
    assert_failed(&event, |error| matches!(error, SshError::AuthFailed));
    assert_eq!(*received.lock().unwrap(), [PASSWORD, "typed", "typed"]);
    questions.assert_none();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_question_sends_nothing() {
    for behavior in [Behavior::Asks(&[("Code: ", false)]), Behavior::Drops("")] {
        for case in ["no", "gone", "none", "two"] {
            let (port, received) = serve(behavior).await;
            let (mut session, mut questions) = start(without_password(port));
            let (_, sender) = questions.next().await;
            match case {
                "no" => sender.send(None).unwrap(),
                "gone" => drop(sender),
                "none" => answer(sender, &[]),
                _ => answer(sender, &["one", "two"]),
            }
            let event = session.end().await;
            assert_failed(&event, |error| matches!(error, SshError::LoginCancelled));
            assert_eq!(*received.lock().unwrap(), [""; 0], "{case}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hostile_prompts_are_cut() {
    const LONG: &str = match std::str::from_utf8(&[b'x'; 5000]) {
        Ok(text) => text,
        Err(_) => panic!(),
    };
    let (port, received) = serve(Behavior::AsksAtOnce(&[(HOSTILE, true), (LONG, false)])).await;
    let (mut session, mut questions) = start(without_password(port));
    let (question, sender) = questions.next().await;
    let LoginQuestion::Server {
        name,
        instructions,
        prompts,
        ..
    } = question
    else {
        panic!("{question:?}");
    };
    let clean = "bank [2J  \u{fffd}txet\u{fffd}";
    assert_eq!(name, clean);
    assert_eq!(instructions.chars().count(), 500);
    assert!(clean.repeat(100).starts_with(&instructions));
    let prompts: Vec<_> = prompts.iter().map(|p| (p.text.as_str(), p.echo)).collect();
    assert_eq!(prompts, [(clean, true), (&LONG[..500], false)]);
    answer(sender, &["one", "two"]);
    session.connected().await;
    assert_eq!(*received.lock().unwrap(), ["one", "two"]);

    let (port, _) = serve(Behavior::AsksAtOnce(&[("Code: ", false); 10])).await;
    let (_session, mut questions) = start(without_password(port));
    assert_eq!(questions.server().await.0.len(), 10);

    let (port, _) = serve(Behavior::AsksAtOnce(&[("Code: ", false); 11])).await;
    let (mut session, mut questions) = start(without_password(port));
    let event = session.end().await;
    assert_failed(&event, |error| matches!(error, SshError::Protocol(_)));
    questions.assert_none();
}

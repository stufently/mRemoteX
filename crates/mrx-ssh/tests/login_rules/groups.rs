//! A server that asks for the password together with something else.

use mrx_ssh::SshError;

use super::common::login::answer;
use super::questions::{CODE, assert_failed, start};
use super::server::{Behavior, Round, serve};
use super::{PASSWORD, with_password};

const PASSWORD_PROMPT: (&str, bool) = ("Password: ", false);
const ALONE: Round = Round::Ask(&[PASSWORD_PROMPT]);
const WITH_CODE: Round = Round::Ask(&[PASSWORD_PROMPT, ("Code: ", true)]);
/// One password all the same: the user answers both at once.
const TWICE: Round = Round::Ask(&[PASSWORD_PROMPT, PASSWORD_PROMPT]);

#[tokio::test(flavor = "multi_thread")]
async fn after_a_typed_password_the_saved_one_stays_here() {
    // In the same exchange.
    let (port, received) = serve(Behavior::AsksInGroups(&[WITH_CODE, ALONE])).await;
    let (mut session, mut questions) = start(with_password(port));
    let (prompts, sender) = questions.server().await;
    assert_eq!(prompts, ["Password: ", "Code: "]);
    answer(sender, &["typed", CODE]);
    let (prompts, sender) = questions.server().await;
    assert_eq!(prompts, ["Password: "]);
    answer(sender, &["again"]);
    session.connected().await;
    assert_eq!(*received.lock().unwrap(), ["typed", CODE, "again"]);

    // In the next one.
    let rounds = &[WITH_CODE, Round::Refuse, ALONE];
    let (port, received) = serve(Behavior::AsksInGroups(rounds)).await;
    let (mut session, mut questions) = start(with_password(port));
    let (_, sender) = questions.server().await;
    answer(sender, &["typed", CODE]);
    let (retry, sender) = questions.password().await;
    assert!(retry);
    answer(sender, &["again"]);
    session.connected().await;
    assert_eq!(*received.lock().unwrap(), ["typed", CODE, "again"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_with_the_password_is_one_of_three() {
    for (rounds, asked) in [
        (&[WITH_CODE, TWICE, WITH_CODE, WITH_CODE][..], 3),
        (&[ALONE, WITH_CODE, TWICE, WITH_CODE], 2),
        (&[WITH_CODE, Round::Refuse, TWICE, WITH_CODE, ALONE], 3),
    ] {
        let (port, received) = serve(Behavior::AsksInGroups(rounds)).await;
        let (mut session, mut questions) = start(with_password(port));
        for _ in 0..asked {
            let (_, sender) = questions.server().await;
            answer(sender, &["typed", "typed"]);
        }
        let event = session.end().await;
        assert_failed(&event, |error| matches!(error, SshError::AuthFailed));
        questions.assert_none();
        let received = received.lock().unwrap();
        assert_eq!(
            received.iter().filter(|text| *text == "typed").count(),
            asked * 2
        );
        assert_eq!(
            received.iter().filter(|text| *text == PASSWORD).count(),
            3 - asked
        );
    }
}

/// A refused saved password must not go out again in silence, and a wrong answer of the user says
/// nothing about it.
#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_says_which_password_it_was() {
    const CODE_ALONE: Round = Round::Ask(&[("Code: ", true)]);
    let (typed, saved) = ("password", "saved password");
    for (rounds, asked, refused) in [
        (&[WITH_CODE, Round::Refuse][..], 1, &[typed][..]),
        (&[ALONE, Round::Refuse], 0, &[saved]),
        (&[ALONE, CODE_ALONE, Round::Refuse], 1, &[saved]),
        (&[ALONE, ALONE, Round::Refuse], 1, &[saved, typed]),
        (&[ALONE, WITH_CODE, Round::Refuse], 1, &[saved, typed]),
    ] {
        let (port, _) = serve(Behavior::AsksInGroups(rounds)).await;
        let (mut session, mut questions) = start(with_password(port));
        for _ in 0..asked {
            let (prompts, sender) = questions.server().await;
            answer(sender, &["typed", CODE][..prompts.len()]);
        }
        session.connected().await;
        assert_eq!(questions.refused(), refused);
    }

    // Each one in an exchange of its own.
    let rounds = &[ALONE, Round::Refuse, ALONE, Round::Refuse];
    let (port, _) = serve(Behavior::AsksInGroups(rounds)).await;
    let (mut session, mut questions) = start(with_password(port));
    let (_, sender) = questions.password().await;
    answer(sender, &["typed"]);
    session.connected().await;
    assert_eq!(questions.refused(), [saved, typed]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_without_a_hidden_password_does_not_count() {
    const OTHERS: Round = Round::Ask(&[("Password: ", true), ("Code: ", false)]);
    let rounds = &[OTHERS, OTHERS, OTHERS, ALONE];
    let (port, received) = serve(Behavior::AsksInGroups(rounds)).await;
    let (mut session, mut questions) = start(with_password(port));
    for _ in 0..3 {
        let (_, sender) = questions.server().await;
        answer(sender, &["one", "two"]);
    }
    session.connected().await;
    questions.assert_none();
    assert_eq!(received.lock().unwrap().last().unwrap(), PASSWORD);
}

//! The reasons in the window that sets up agents.

use std::collections::BTreeSet;

use mrx_agent_setup::edit::{Refused, Warning};
use mrx_agent_setup::write::Written;
use mrx_core::Agent;

use crate::strings;

#[test]
fn no_two_reasons_look_the_same() {
    let refused = [
        Refused::TooOld,
        Refused::NoVersion,
        Refused::NotJson,
        Refused::Comments,
        Refused::TooLarge,
        Refused::UnknownShape,
        Refused::BrokenLink,
        Refused::NotPlain,
        Refused::ForeignScript,
    ];
    let mut texts: Vec<_> = refused
        .iter()
        .map(|refused| strings::why_refused(Agent::Claude, *refused, true))
        .collect();
    texts.push(strings::why_refused(
        Agent::Claude,
        Refused::NoVersion,
        false,
    ));
    for written in [
        Written::Changed,
        Written::Failed,
        Written::Busy,
        Written::Unknown,
    ] {
        texts.push(strings::not_written(Agent::Claude, "/a", written, false));
    }
    texts.push(strings::not_written(
        Agent::Claude,
        "/a",
        Written::Failed,
        true,
    ));
    for warning in [
        Warning::HooksOff,
        Warning::OnlyManagedHooks,
        Warning::TwoPlaces,
        Warning::AsksAgain,
    ] {
        texts.push(strings::setup_warning(Agent::Codex, warning).to_owned());
    }
    let different: BTreeSet<_> = texts.iter().collect();
    assert_eq!(different.len(), texts.len());
}

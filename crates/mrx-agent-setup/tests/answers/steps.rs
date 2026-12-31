//! What was done, and what is still missing.

use mrx_agent_setup::edit::Setup;
use mrx_agent_setup::write::{self, HookScript, Written};
use mrx_agent_setup::{Goal, State, rows};
use mrx_core::Agent;

use super::{CLAUDE, answer, claude, found, mark};

#[test]
fn entries_without_the_script_are_not_set_up() {
    let missing = claude(&["r/x", "kmissing"]);
    let step = rows(&missing, Goal::SetUp).remove(0).into_step().unwrap();
    let steps = [step];
    let text = write::script(&steps, HookScript::Keep, &[], &mark()).stdin;
    assert!(!text.is_empty());
    assert_eq!(
        HookScript::of(&missing, &steps, Goal::SetUp),
        HookScript::Write
    );

    let plan = mrx_agent_setup::edit::plan(Agent::Claude, None).unwrap();
    let new = plan.new.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&new).unwrap();
    let new = format!("c{}", std::str::from_utf8(&new).unwrap());
    // The agent has written it again in its own form.
    let anew = format!("c{json}");
    for script in [&["kmissing"][..], &["kfile", "c# mRemoteX, revision 0.\n"]] {
        for text in [&new, &anew] {
            let mut parts = CLAUDE.to_vec();
            parts.splice(4..5, script.iter().copied());
            parts.extend(["r/x", "kfile", text]);
            let found = found(&parts).unwrap();
            let row = rows(&found, Goal::SetUp).remove(0);
            let State::Known { setup, .. } = row.state else {
                panic!("{row:?}");
            };
            assert_eq!(
                (setup, HookScript::of(&found, &[], Goal::SetUp)),
                (Setup::NeedsUpdate, HookScript::Write),
                "{script:?}"
            );
            assert_eq!(write::check(&steps, &found)[0].1, Written::Done);
        }
    }
}

/// A link that leads to another file now: nobody has touched the one that was agreed to.
#[test]
fn another_file_at_the_path_is_a_change() {
    let ours = mrx_agent_setup::edit::plan(Agent::Claude, Some(b"{}")).unwrap();
    let ours = format!("c{}", std::str::from_utf8(&ours.new.unwrap()).unwrap());
    for (goal, before, after) in [
        (Goal::Remove, ours.as_str(), "c{}"),
        (Goal::SetUp, "c{}", ours.as_str()),
    ] {
        let found = claude(&["r/a", "l", "kfile", before]);
        let steps = [rows(&found, goal).remove(0).into_step().unwrap()];
        for (real, expected) in [("r/a", Written::Done), ("r/b", Written::Changed)] {
            // The file is the link, or its folder is.
            for link in [&["l"][..], &[]] {
                let parts = [&[real][..], link, &["kfile", after]].concat();
                let written = write::check(&steps, &claude(&parts))[0].1;
                assert_eq!(written, expected, "{goal:?} {parts:?}");
            }
        }
    }
}

/// The folder with the link can come first or second, and be one of another agent.
#[test]
fn a_file_with_a_link_to_it_does_not_go_away() {
    let new = |agent| {
        let new = mrx_agent_setup::edit::plan(agent, None).unwrap().new;
        format!("c{}", std::str::from_utf8(&new.unwrap()).unwrap())
    };
    let (ours, of_qwen) = (new(Agent::Claude), new(Agent::Qwen));
    for (first, other, second, stays) in [
        (&[][..], "Pclaude", &["l"][..], true),
        (&["l"], "Pclaude", &[], true),
        (&[], "Pclaude", &[], false),
        (&[], "Pcodex", &["l"], true),
    ] {
        let mut parts = [&["r/x"][..], first, &["kfile", &ours]].concat();
        parts.extend([
            other,
            "f/home/x/.second",
            "n/home/x/.second/settings.json",
            "r/x",
        ]);
        parts.extend(second);
        parts.extend(["kfile", &ours]);
        // Nobody has a link to this one.
        parts.extend(["Pqwen", "f/home/x/.qwen", "n/home/x/.qwen/settings.json"]);
        parts.extend(["r/y", "kfile", &of_qwen]);
        let rows = rows(&claude(&parts), Goal::Remove);
        let steps = rows.iter().map(|row| {
            let goes = row.step().map(|step| step.is_deletion());
            (row.agent, row.folders.len(), goes)
        });
        let steps: Vec<_> = steps.collect();
        let mut expected = vec![
            (Agent::Claude, 2, Some(!stays)),
            (Agent::Qwen, 1, Some(true)),
        ];
        if other == "Pcodex" {
            // The entries of Claude are not its own: nothing to do there.
            expected[0].1 = 1;
            expected.insert(1, (Agent::Codex, 1, None));
        }
        assert_eq!(steps, expected, "{first:?} {other} {second:?}");
    }
}

#[test]
fn a_step_without_an_answer_is_not_done() {
    let found = claude(&["r/x", "kmissing"]);
    let step = || rows(&found, Goal::SetUp).remove(0).into_step().unwrap();
    let steps = [step(), step()];
    let read = |text: &[u8]| {
        let written = write::read(&steps, &mark(), text);
        written
            .into_iter()
            .map(|(_, written)| written)
            .collect::<Vec<_>>()
    };
    for (parts, expected) in [
        (
            &["W0:DONE\n", "W1:CHANGED\n"][..],
            [Written::Done, Written::Changed],
        ),
        (&["W1:DONE\n"], [Written::Failed, Written::Done]),
        (&["BUSY\n"], [Written::Busy, Written::Busy]),
        (&[], [Written::Failed, Written::Failed]),
    ] {
        assert_eq!(read(&answer(parts)), expected, "{parts:?}");
    }
    let whole = answer(&["W0:DONE\n"]);
    let end = whole.len() - "END\n".len();
    assert_eq!(read(&whole[..end]), [Written::Done, Written::Unknown]);
    assert_eq!(read(b""), [Written::Unknown, Written::Unknown]);
}

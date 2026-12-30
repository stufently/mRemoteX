//! What is made of the text that comes back, when a connection or a script ends too early.

use mrx_agent::hook::script;
use mrx_agent_setup::edit::{Refused, Setup, Warning};
use mrx_agent_setup::find::{self, Found, Program, ScriptFound, SetupProblem};
use mrx_agent_setup::write::{self, HookScript, Written};
use mrx_agent_setup::{Goal, State, rows};
use mrx_core::Agent;
use mrx_tmux::Mark;

fn mark() -> Mark {
    Mark::new([7; 8])
}

fn answer(parts: &[&str]) -> Vec<u8> {
    let mark = mark();
    let mut text = "a word of the login\n".to_owned();
    for part in ["BEGIN\n"].iter().chain(parts).chain(&["END\n"]) {
        text.push_str(mark.as_str());
        text.push_str(part);
    }
    text.into_bytes()
}

fn found(parts: &[&str]) -> Result<Found, SetupProblem> {
    find::read(&mark(), answer(parts).into())
}

const CLAUDE: [&str; 8] = [
    "Vclaude",
    "p/bin/claude",
    "v2.1.358 (Claude Code)",
    "S",
    "kmissing",
    "Pclaude",
    "f/home/x/.claude",
    "n/home/x/.claude/settings.json",
];

fn claude(rest: &[&str]) -> Found {
    let parts: Vec<_> = CLAUDE.iter().chain(rest).copied().collect();
    found(&parts).unwrap()
}

/// Half of a file must never be taken for the file.
#[test]
fn an_answer_that_was_cut_is_no_answer() {
    let mut parts = CLAUDE.to_vec();
    parts.extend(["r/home/x/.claude/settings.json", "kfile", "c{\"a\": 1}"]);
    let whole = answer(&parts);
    let found = find::read(&mark(), whole.clone().into()).unwrap();
    assert_eq!(rows(&found, Goal::SetUp).len(), 1);
    for length in 0..whole.len() {
        let cut = find::read(&mark(), whole[..length].to_vec().into());
        assert_eq!(cut.err(), Some(SetupProblem::NoAnswer), "{length}");
    }
    let turned = format!("{0}END\n{0}BEGIN\n", mark().as_str());
    let turned = find::read(&mark(), turned.into_bytes().into());
    assert_eq!(turned.err(), Some(SetupProblem::NoAnswer));
}

#[test]
fn a_server_that_lacks_something_says_what() {
    for (said, problem) in [
        ("Usystem", SetupProblem::NotLinux),
        ("Uhome\nprintf", SetupProblem::NoHome),
        ("Uprintf", SetupProblem::OldShell),
        ("Uawk\nsed", SetupProblem::NoTool("awk")),
        ("Usomething else", SetupProblem::NoAnswer),
    ] {
        assert_eq!(found(&[said]).err(), Some(problem), "{said}");
    }
    assert_eq!(found(&[]).err(), Some(SetupProblem::NoAnswer));
}

/// The one that a person starts can be any of them.
#[test]
fn the_oldest_program_counts() {
    let real = ["r/x", "kmissing"];
    for (others, path) in [
        (["Vclaude", "p/old", "v2.1.4"], "/old"),
        (["Vclaude", "p/new", "v2.1.400"], "/bin/claude"),
        (["Vclaude", "p/mute", "v"], "/mute"),
        (["Vclaude", "p/preview", "v2.1.358-beta.1"], "/preview"),
        (["Vcodex", "p/other", "v0.1.0"], "/bin/claude"),
    ] {
        let parts: Vec<_> = others.into_iter().chain(CLAUDE).chain(real).collect();
        let found = found(&parts).unwrap();
        let program: &Program = found.agents[0].program.as_ref().unwrap();
        assert_eq!(program.path, path);
    }
}

#[test]
fn a_warning_of_a_folder_comes_to_its_row() {
    let found = claude(&["r/x", "kmissing", "wmanaged", "woff"]);
    let row = rows(&found, Goal::SetUp).remove(0);
    assert!(row.has_step());
    assert_eq!(row.warnings, [Warning::OnlyManagedHooks, Warning::HooksOff]);

    // A link to nothing is not the same file as another one.
    let second = ["Pclaude", "f/home/y", "n/home/y/settings.json", "kbroken"];
    let parts: Vec<_> = ["kbroken"].into_iter().chain(second).collect();
    assert_eq!(rows(&claude(&parts), Goal::SetUp).len(), 2);
}

/// The name of a folder is not always text, and a line end in it could change what is shown.
#[test]
fn a_folder_that_cannot_be_shown_is_left_out() {
    let next = ["Pqwen", "f/home/x/.qwen", "n/x", "r/x", "kmissing"];
    let parts: Vec<_> = ["r/x\ny", "kmissing"].into_iter().chain(next).collect();
    let found = claude(&parts);
    let agents = found.agents.iter().map(|found| found.agent);
    assert_eq!(agents.collect::<Vec<_>>(), [Agent::Qwen]);
}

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

/// Another computer can have a newer program. Its script does all that ours does.
#[test]
fn only_an_older_script_is_replaced() {
    for (text, expected) in [
        (script::TEXT.to_owned(), ScriptFound::Current),
        ("# mRemoteX, revision 0.\n".to_owned(), ScriptFound::Old),
        (
            "# mRemoteX, revision 4000.\n".to_owned(),
            ScriptFound::Current,
        ),
        // Somebody has changed it.
        (format!("{}\n", script::TEXT), ScriptFound::Old),
        ("# mine\n".to_owned(), ScriptFound::Foreign),
    ] {
        let found = found(&["S", "kfile", &format!("c{text}")]).unwrap();
        assert_eq!(found.script, expected);
    }
}

#[test]
fn a_foreign_script_is_told_for_every_agent() {
    let mut parts = CLAUDE.to_vec();
    parts[4] = "kother";
    parts.extend(["r/x", "kmissing"]);
    let found = found(&parts).unwrap();
    let row = rows(&found, Goal::SetUp).remove(0);
    assert!(!row.has_step());
    assert!(matches!(row.state, State::Refused(Refused::ForeignScript)));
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

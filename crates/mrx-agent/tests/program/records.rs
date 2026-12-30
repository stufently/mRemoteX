use mrx_agent::program::{ProgramEvent, Records};
use mrx_agent::{Reason, Source, Status};
use mrx_core::Agent;

use super::base64;

const TRUST: Status = Status::NeedsInput(Some(Reason::Permission));
const ASKS: &str = "state=blocked:kind=permission:app=codex:id=startup/trust";

fn send(records: &mut Records, report: &str) -> bool {
    records.apply(ProgramEvent::Report(report.into()))
}

fn after(reports: &[&str]) -> Records {
    let mut records = Records::default();
    for report in reports {
        send(&mut records, report);
    }
    records
}

fn now(records: &Records) -> Option<(Agent, Status)> {
    records.raw().map(|(agent, raw)| (agent, raw.status))
}

#[test]
fn the_name_says_which_agent_it_is() {
    for (app, agent) in [
        ("claude-code", Some(Agent::Claude)),
        ("codex", Some(Agent::Codex)),
        ("antigravity", Some(Agent::Antigravity)),
        ("qwen-code", Some(Agent::Qwen)),
        ("opencode", Some(Agent::OpenCode)),
        ("claude", None),
        ("Codex", None),
        ("make", None),
        ("", None),
    ] {
        let records = after(&[&format!("state=done:app={app}")]);
        assert_eq!(now(&records), agent.map(|it| (it, Status::Done)), "{app}");
    }
    assert_eq!(now(&after(&["state=done"])), None);
}

#[test]
fn a_report_takes_the_place_of_the_last_one() {
    let message = base64("rm -r build");
    let records = after(&[&format!("state=blocked:app=codex:msg={message}")]);
    let raw = records.raw().unwrap().1;
    assert!(raw.source == Source::Tab && raw.stamp.is_none() && !raw.maybe);
    assert_eq!(raw.message.as_deref(), Some("rm -r build"));
    let mut records = records;
    assert!(send(&mut records, "state=working:app=codex"));
    assert!(records.raw().unwrap().1.message.is_none());
    // Again the same: a sign of life.
    assert!(send(&mut records, "state=working:app=codex"));
    // Broken, so the last one stays.
    assert!(!send(&mut records, "state=sleeping:app=codex"));
    assert_eq!(now(&records), Some((Agent::Codex, Status::Working)));
}

#[test]
fn a_prompt_and_a_clear_leave_nothing() {
    for state in ["idle", "working", "blocked", "done", "error"] {
        let root = format!("state={state}:app=codex");
        for event in [
            ProgramEvent::Prompt,
            ProgramEvent::Report(b"state=clear".into()),
        ] {
            let mut records = after(&[&root, ASKS]);
            assert!(records.apply(event.clone()), "{state}");
            assert_eq!(now(&records), None, "{state}");
            assert!(!records.apply(event), "{state}: nothing was there");
        }
    }
}

/// By the protocol the end of the alternate screen clears nothing. Only Qwen needs it.
#[test]
fn only_an_ended_qwen_goes_with_the_screen() {
    for app in [
        "claude-code",
        "codex",
        "antigravity",
        "qwen-code",
        "opencode",
    ] {
        for state in ["idle", "working", "blocked", "done", "error"] {
            let mut records = after(&[&format!("state={state}:app={app}")]);
            let goes = app == "qwen-code" && matches!(state, "done" | "error");
            assert_eq!(
                records.apply(ProgramEvent::ScreenLeft),
                goes,
                "{app} {state}"
            );
            assert_eq!(now(&records).is_none(), goes, "{app} {state}");
        }
    }
}

#[test]
fn a_question_at_the_start_counts() {
    let mut records = after(&[]);
    assert!(send(&mut records, ASKS));
    assert_eq!(now(&records), Some((Agent::Codex, TRUST)));
    assert!(send(&mut records, "state=idle:app=codex"));
    assert_eq!(now(&records), Some((Agent::Codex, TRUST)));
    // Another one is over, and one with a name that only begins like it.
    for id in ["startup/hooks", "startup/trust/more", "startup/tru"] {
        assert!(!send(&mut records, &format!("state=clear:id={id}")), "{id}");
        assert_eq!(now(&records), Some((Agent::Codex, TRUST)), "{id}");
    }
    let idle = Some((Agent::Codex, Status::Idle));
    for end in [
        "clear:id=startup/trust",
        "clear:id=startup",
        "done:id=startup/trust",
    ] {
        let mut records = after(&["state=idle:app=codex", ASKS]);
        assert!(send(&mut records, &format!("state={end}")), "{end}");
        assert_eq!(now(&records), idle, "{end}");
    }
    // Of two the newest is the one on the screen.
    let hooks = "state=blocked:kind=question:app=codex:id=startup/hooks";
    let question = Status::NeedsInput(Some(Reason::Question));
    let records = after(&[ASKS, hooks]);
    assert_eq!(now(&records), Some((Agent::Codex, question)));
}

#[test]
fn other_parts_do_not_count() {
    let mut records = after(&["state=working:app=claude-code"]);
    for report in [
        "state=blocked:id=job/1",
        "state=error:id=startups/1",
        "state=blocked:id=startup",
        "state=done:id=startup/trust",
        "state=clear:id=job",
        "state=blocked:id=job:app=codex",
    ] {
        assert!(!send(&mut records, report), "{report}");
        let working = Some((Agent::Claude, Status::Working));
        assert_eq!(now(&records), working, "{report}");
    }
}

#[test]
fn a_part_without_a_name_is_of_the_next_one_above() {
    const NAMELESS: &str = "state=blocked:kind=permission:id=startup/a/b";
    let codex = Some((Agent::Codex, TRUST));
    for above in [
        "state=idle:app=codex",
        "state=idle:app=codex:id=startup",
        "state=idle:app=codex:id=startup/a",
    ] {
        assert_eq!(now(&after(&[above, NAMELESS])), codex, "{above}");
        // Its name can come later.
        assert_eq!(now(&after(&[NAMELESS, above])), codex, "{above}");
    }
    assert_eq!(now(&after(&[NAMELESS])), None);
}

/// An agent that was killed clears nothing, and not every shell marks its prompt.
#[test]
fn another_program_takes_the_place_of_a_killed_one() {
    let claude = "state=working:app=claude-code";
    let mut records = after(&[claude, ASKS]);
    assert_eq!(now(&records), Some((Agent::Codex, TRUST)));
    send(&mut records, "state=clear:id=startup/trust");
    assert_eq!(now(&records), None, "Claude is long gone");
    let records = after(&[ASKS, claude]);
    assert_eq!(now(&records), Some((Agent::Claude, Status::Working)));
}

#[test]
fn many_questions_have_a_limit() {
    let mut records = Records::default();
    for n in 0..1000 {
        send(
            &mut records,
            &format!("state=blocked:app=codex:id=startup/{n}"),
        );
    }
    let last = |records: &Records| now(records).is_some();
    let mut left = 0;
    for n in (0..1000).rev() {
        left += usize::from(last(&records));
        send(&mut records, &format!("state=clear:id=startup/{n}"));
    }
    assert_eq!(left, 64);
}

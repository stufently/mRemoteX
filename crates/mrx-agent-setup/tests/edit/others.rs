//! The hooks of others, and the comments that Qwen allows.

use mrx_agent::hook::{events, script};
use mrx_agent_setup::edit::{Refused, Setup, Warning, plan, remove};
use mrx_core::Agent;

use super::{added, commands, removed};

fn group(command: &str) -> String {
    let command = serde_json::to_string(command).unwrap();
    format!(r#"{{"hooks":[{{"type":"command","command":{command}}}]}}"#)
}

#[test]
fn a_command_that_only_looks_like_ours_stays() {
    let ours = script::command(Agent::Claude, "stop");
    let looks = [
        "cat ~/.mremotex/agent-status.sh".to_owned(),
        format!("{ours} && say done"),
        format!("true; {ours}"),
        script::command(Agent::Codex, "stop"),
        script::command(Agent::Claude, ""),
        ours.replace("/bin/sh", "/bin/bash"),
        ours.to_uppercase(),
    ];
    let groups = looks.clone().map(|command| group(&command)).join(",");
    let file = format!(r#"{{"hooks":{{"Stop":[{groups}],"Unknown":[{groups}]}}}}"#);
    let nothing = remove(Agent::Claude, Some(file.as_bytes())).unwrap();
    assert_eq!(nothing.state, Setup::NotSetUp);
    let with = added(Agent::Claude, &file);
    let mut expected = looks.to_vec();
    expected.push(ours);
    assert_eq!(commands(Agent::Claude, &with, "Stop"), expected);
    assert_eq!(removed(Agent::Claude, &with), Some(file));
}

/// Codex remembers what a person has allowed by the number in the list.
#[test]
fn ours_come_last_and_codex_asks_only_about_those_behind_them() {
    let agent = Agent::Codex;
    let list = [group("a"), group("b")].join(",");
    let file = format!(r#"{{"hooks":{{"Stop":[{list}]}}}}"#);
    let with = plan(agent, Some(file.as_bytes())).unwrap();
    assert_eq!(with.warnings, []);
    let with = super::text(&with).unwrap();
    let ours = script::command(agent, "stop");
    assert_eq!(commands(agent, with, "Stop"), ["a", "b", &ours]);
    let without = remove(agent, Some(with.as_bytes())).unwrap();
    assert_eq!(without.warnings, []);

    // Somebody has added a hook since then.
    let last = format!("] }},{}],", group("c"));
    let behind = with.replacen("] }],", &last, 1);
    let list = commands(agent, &behind, "Stop");
    assert_eq!(list, ["a", "b", &ours, "c"], "{behind}");
    let without = remove(agent, Some(behind.as_bytes())).unwrap();
    assert_eq!(without.warnings, [Warning::AsksAgain]);
    let list = commands(agent, super::text(&without).unwrap(), "Stop");
    assert_eq!(list, ["a", "b", "c"]);
}

/// A person has put a hook into our group.
#[test]
fn of_a_shared_group_only_ours_goes() {
    let ours = serde_json::to_string(&script::command(Agent::Claude, "stop")).unwrap();
    let hook = |command: &str| format!(r#"{{"type":"command","command":{command},"timeout":5}}"#);
    let (ours, other) = (hook(&ours), hook(r#""x""#));
    for (hooks, left) in [
        (format!("[{ours}, {other}]"), format!("[{other}]")),
        (format!("[{other}, {ours}]"), format!("[{other}]")),
        (format!("[{ours}, {other}, {ours}]"), format!("[{other}]")),
    ] {
        let file = |hooks: &str| format!(r#"{{"hooks":{{"Stop":[{{"hooks":{hooks}}}]}}}}"#);
        assert_eq!(removed(Agent::Claude, &file(&hooks)), Some(file(&left)));
        assert_eq!(removed(Agent::Codex, &file(&hooks)), Some(file(&hooks)));
    }

    // Codex asks about the one behind ours again.
    let ours = serde_json::to_string(&script::command(Agent::Codex, "stop")).unwrap();
    let ours = hook(&ours);
    for (first, second, warnings) in [
        (&ours, &other, vec![Warning::AsksAgain]),
        (&other, &ours, vec![]),
    ] {
        let file = format!(r#"{{"hooks":{{"Stop":[{{"hooks":[{first},{second}]}}]}}}}"#);
        let without = remove(Agent::Codex, Some(file.as_bytes())).unwrap();
        assert_eq!(without.warnings, warnings, "{file}");
    }
}

const COMMENTED: &str = "// mine\n{\n  /* a */ \"model\": \"x\", // b\n  \"hooks\": { // c\n    \
    \"Stop\": [\n      { \"hooks\": [{ \"command\": \"a\" }] } // , ] }\n      /* d */\n    ] // e\n  }\n  // f\n}\n// g";
const COMMENTS: [&str; 9] = [
    "// mine", "/* a */", "// b", "// c", "// , ] }", "/* d */", "// e", "// f", "// g",
];

#[test]
fn comments_stay_in_the_settings_of_qwen() {
    let agent = Agent::Qwen;
    let with = added(agent, COMMENTED);
    for comment in COMMENTS {
        assert_eq!(with.matches(comment).count(), 1, "{comment} {with}");
    }
    assert_eq!(removed(agent, &with).as_deref(), Some(COMMENTED));
    let again = plan(agent, Some(with.as_bytes())).unwrap();
    assert_eq!(again.state, Setup::SetUp);
    let ours = with.matches("agent-status.sh").count();
    assert_eq!(events::of(agent).len(), ours);

    // Among our own lines there is one of a person: it would go with them.
    let first = with.find("\"UserPromptSubmit\"").unwrap();
    let between = format!("{}// note\n{}", &with[..first], &with[first..]);
    let refused = remove(agent, Some(between.as_bytes())).unwrap_err();
    assert_eq!(refused, Refused::Comments);
    // And a note in a file that is all ours.
    let new = plan(agent, None).unwrap().new.unwrap();
    let noted = [b"// note\n", new.as_slice()].concat();
    let refused = remove(agent, Some(&noted)).unwrap_err();
    assert_eq!(refused, Refused::Comments);
}

#[test]
fn switches_that_turn_our_hooks_off_are_told() {
    for (file, warnings) in [
        (r#"{"disableAllHooks": true}"#, vec![Warning::HooksOff]),
        (
            r#"{"allowManagedHooksOnly": true}"#,
            vec![Warning::OnlyManagedHooks],
        ),
        (
            r#"{"disableAllHooks": false, "a": {"disableAllHooks": true}}"#,
            vec![],
        ),
    ] {
        let change = plan(Agent::Claude, Some(file.as_bytes())).unwrap();
        assert_eq!(change.warnings, warnings, "{file}");
        let new = change.new.unwrap();
        let again = plan(Agent::Claude, Some(&new)).unwrap();
        assert_eq!(again.warnings, warnings, "{file}");
    }
}

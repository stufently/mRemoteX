//! Every cell of the table of events, with events as the agents have sent them. Texts, paths and
//! numbers in them are made up, and those with `docs` come from the documentation.

use mrx_agent::hook::{events, plugin, value};
use mrx_core::Agent;
use serde_json::Value;

use super::stand::{AGENTS, SERVERS_AND_SHELLS, Stand, program};

fn recorded(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => include_str!("../events/claude.jsonl"),
        Agent::Codex => include_str!("../events/codex.jsonl"),
        Agent::Antigravity => include_str!("../events/antigravity.jsonl"),
        Agent::Qwen => include_str!("../events/qwen.jsonl"),
        Agent::OpenCode => "",
    }
}

struct Case {
    /// None: the agent runs no hook for it.
    word: Option<&'static str>,
    after: String,
    gives: String,
    input: Value,
    answer: &'static str,
}

/// All words of the plugin of OpenCode, which says nothing else.
const PLUGIN: [(&str, &str, &str); 9] = [
    ("start", "gone:none", "idle:none"),
    ("prompt", "blocked:permission", "working:none"),
    ("permission", "working:none", "blocked:permission"),
    ("question", "working:none", "blocked:question"),
    ("stop", "working:none", "done:none"),
    ("fail", "working:none", "error:none"),
    ("interrupt", "blocked:question", "idle:none"),
    ("end", "working:none", "gone:none"),
    // Nothing changes, so nothing is written.
    ("prompt", "working:none", "working:none"),
];

/// With the words that the agent finds by the table. Every entry of the table has a case.
fn cases(agent: Agent) -> Vec<Case> {
    if agent == Agent::OpenCode {
        let case = |(word, after, gives): (_, &str, &str)| Case {
            word: Some(word),
            after: after.to_owned(),
            gives: gives.to_owned(),
            input: Value::Null,
            answer: "",
        };
        return PLUGIN.map(case).into();
    }
    let table = events::of(agent);
    let mut used = vec![false; table.len()];
    let mut cases = Vec::new();
    for line in recorded(agent).lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        let input = &line["input"];
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let name = text(&input["hook_event_name"]).or_else(|| text(&input["hookEventName"]));
        let kind = match name.as_deref().unwrap() {
            "SessionStart" => text(&input["source"]),
            "Notification" => text(&input["notification_type"]),
            _ => text(&input["tool_name"]).or_else(|| text(&input["toolCall"]["name"])),
        };
        let runs = |event: &events::HookEvent| {
            let is_kind = |names: &str| names.split('|').any(|name| Some(name) == kind.as_deref());
            Some(event.name) == name.as_deref() && event.matcher.is_none_or(is_kind)
        };
        let found: Vec<_> = (0..table.len()).filter(|&at| runs(&table[at])).collect();
        assert!(found.len() < 2, "{agent:?} runs two hooks at once: {line}");
        let word = found.first().map(|&at| table[at].word);
        assert_eq!(word, line["hook"].as_str(), "{agent:?}: {line}");
        found.iter().for_each(|&at| used[at] = true);
        cases.push(Case {
            word,
            after: text(&line["after"]).unwrap(),
            gives: text(&line["gives"]).unwrap(),
            input: input.clone(),
            answer: match (agent, name.as_deref()) {
                (Agent::Antigravity, Some("PreToolUse")) => r#"{"decision":"allow"}"#,
                (Agent::Antigravity, _) => "{}",
                _ => "",
            },
        });
    }
    assert!(used.iter().all(|used| *used), "{agent:?}: {used:?}");
    cases
}

#[test]
fn an_agent_runs_the_hooks_of_the_table() {
    for agent in AGENTS {
        cases(agent);
    }
}

#[test]
fn the_plugin_says_every_word() {
    for (word, ..) in PLUGIN {
        assert!(plugin::TEXT.contains(&format!("\"{word}\"")), "{word}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn every_event_gives_its_state() {
    let hosts = SERVERS_AND_SHELLS.map(|(host, shells)| tokio::spawn(every_event(host, shells)));
    for host in hosts {
        host.await.unwrap();
    }
}

async fn every_event(host: &'static str, shells: &[&str]) {
    let stand = Stand::new(host).await;
    for (shell, agent) in shells
        .iter()
        .flat_map(|shell| AGENTS.map(|agent| (shell, agent)))
    {
        let cases: Vec<_> = cases(agent)
            .into_iter()
            .filter(|case| case.word.is_some())
            .collect();
        let mut job = String::new();
        for case in &cases {
            let hook = stand.hook(shell, agent, case.word.unwrap());
            let name = agent_name(agent);
            job += &format!(
                "before 1700000000000000000:{name} {}\n\
                 {hook} <<'INPUT' >$d/out 2>$d/err; code=$?\n{}\nINPUT\n\
                 echo \"$code|$(cat $d/out)|$(cat $d/err)|$(value)|$pid|$start\"\n",
                case.after, case.input
            );
        }
        let said = stand.job(program(agent), &job).await;
        let lines: Vec<_> = said.lines().collect();
        assert_eq!(lines.len(), cases.len(), "{said}");
        for (line, case) in lines.into_iter().zip(cases) {
            let what = format!(
                "{host} {shell} {agent:?} after {}: {}",
                case.after, case.input
            );
            let [code, out, err, option, pid, start] = line.split('|').collect::<Vec<_>>()[..]
                .try_into()
                .expect(line);
            assert_eq!((code, out, err), ("0", case.answer, ""), "{what}");
            let words: Vec<_> = option.splitn(3, ':').collect();
            let expected = format!("{}:{}:{pid}:{start}", agent_name(agent), case.gives);
            assert_eq!(words[2], expected, "{what}");
            // Only an event that says something new, a question or an end, is written.
            let is_new = case.after != case.gives || matches!(case.word, Some("asks"));
            assert_eq!(words[1] != "1700000000000000000", is_new, "{what}");
            // The program itself can read it.
            let value = value::parse(option).expect(option);
            assert_eq!(
                (value.agent, value.pid.to_string()),
                (agent, pid.to_owned())
            );
        }
    }
    stand.stop().await;
}

pub fn agent_name(agent: Agent) -> &'static str {
    match agent {
        Agent::Antigravity => "antigravity",
        _ => program(agent),
    }
}

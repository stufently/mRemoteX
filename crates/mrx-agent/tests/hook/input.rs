//! What an event has in its texts, and how long that takes.

use std::fmt::Write as _;

use mrx_core::Agent;

use super::stand::{SHELLS, Stand, program};

/// The input of a word, and the state that is there after it. Before it is "blocked".
fn cases() -> Vec<(Agent, &'static str, String, &'static str)> {
    let (claude, codex, agy) = (Agent::Claude, Agent::Codex, Agent::Antigravity);
    let tasks = |text: &str, status: &str| {
        format!(
            r#"{{"last_assistant_message":"{text}","background_tasks":[{{"id":"a","status":"{status}"}}]}}"#
        )
    };
    let fake = r#"\"background_tasks\":[{\"status\":\"running\"}], \\\"status\\\":\\"#;
    let megabyte = fake.repeat(1024 * 1024 / fake.len());
    // Nobody writes only these. They cost most, so there are less of them.
    let quotes = r#"\""#.repeat(64 * 1024);
    let slashes = r"\\".repeat(64 * 1024);
    let numbers = "12,-3.5e+7,".repeat(20_000);
    let mut cases = vec![
        (claude, "stop", tasks(fake, "completed"), "done"),
        (claude, "stop", tasks(&megabyte, "completed"), "done"),
        // It really reads to the end.
        (claude, "stop", tasks(&megabyte, "running"), "working"),
        (claude, "stop", tasks(&quotes, "running"), "working"),
        (claude, "stop", tasks(&slashes, "running"), "working"),
        (
            claude,
            "stop",
            format!(r#"{{"x":[{numbers}1],"background_tasks":[]}}"#),
            "done",
        ),
        (claude, "tool", tasks(&megabyte, "running"), "working"),
        (
            codex,
            "prompt",
            format!(r#"{{"prompt":"{megabyte}"}}"#),
            "working",
        ),
    ];
    for (agent, word, input, state) in [
        // The field somewhere else, or something else in it.
        (
            claude,
            "stop",
            r#"{"background_tasks":[{"x":{"status":"running"}}]}"#,
            "done",
        ),
        (
            claude,
            "stop",
            r#"{"background_tasks":[{"x":"status","y":"running"}]}"#,
            "done",
        ),
        (
            claude,
            "stop",
            r#"{"x":[{"status":"running"}],"background_tasks":[]}"#,
            "done",
        ),
        (
            claude,
            "stop",
            r#"{"x":{"background_tasks":[{"status":"running"}]}}"#,
            "done",
        ),
        (
            claude,
            "stop",
            r#"{"a":"background_tasks","b":[{"status":"running"}]}"#,
            "done",
        ),
        (
            claude,
            "stop",
            r#"{"background_tasks":[{"status":"completed"},{"id":"\\","status":"running"}]}"#,
            "working",
        ),
        (
            claude,
            "stop",
            "{\n \"background_tasks\" : [\n  { \"status\" : \"running\" }\n ]\n}",
            "working",
        ),
        (
            codex,
            "prompt",
            r#"{"prompt":"\"agent_id\":\"a\"","x":{"agent_id":"a"}}"#,
            "working",
        ),
        (
            codex,
            "prompt",
            r#"{"prompt":"agent_id","agent_id":""}"#,
            "working",
        ),
        (
            codex,
            "prompt",
            r#"{"prompt":"agent_id","agent_id":null}"#,
            "working",
        ),
        (
            codex,
            "response",
            r#"{"error":"status","x":"failed","status":"completed"}"#,
            "blocked",
        ),
        (
            agy,
            "stop",
            r#"{"error":"fullyIdle\":false","fullyIdle":true}"#,
            "done",
        ),
        (
            agy,
            "stop",
            r#"{"x":{"fullyIdle":false},"fullyIdle":true}"#,
            "done",
        ),
        // An event that nobody can read says nothing.
        (claude, "stop", "", "blocked"),
        (claude, "stop", "no json", "blocked"),
        (
            claude,
            "stop",
            r#"{"last_assistant_message":"ab"#,
            "blocked",
        ),
        (
            claude,
            "stop",
            r#"{"last_assistant_message":"ab","background_tasks":["#,
            "blocked",
        ),
        (codex, "prompt", "[", "blocked"),
        // Of the others only the word counts.
        (claude, "tool", "", "working"),
    ] {
        cases.push((agent, word, input.to_owned(), state));
    }
    cases
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_text_cannot_look_like_a_field() {
    let stand = Stand::new("sshd").await;
    let cases = cases();
    for (number, (_, _, input, _)) in cases.iter().enumerate() {
        stand
            .sh(&format!("cat >$d/input.{number} <<'INPUT'\n{input}\nINPUT"))
            .await;
    }
    for shell in SHELLS {
        let mut slow = String::new();
        for (number, (agent, word, _, state)) in cases.iter().enumerate() {
            let hook = stand.hook(shell, *agent, word);
            let name = super::cells::agent_name(*agent);
            let job = format!(
                "before 1700000000000000000:{name} blocked:question\n\
                 TIMEFORMAT='%U %S'\n\
                 {{ time {hook} <$d/input.{number} >/dev/null; }} 2>$d/time; code=$?\n\
                 echo $code $(awk '{{ print int(($1 + $2) * 1000) }}' $d/time) $(value)"
            );
            let said = stand.job(program(*agent), &job).await;
            let [code, time, option] = said.split_whitespace().collect::<Vec<_>>()[..] else {
                panic!("{said}");
            };
            assert_eq!(code, "0");
            assert!(
                option.contains(&format!(":{name}:{state}:")),
                "{shell} {number} {agent:?} {word}: {option}"
            );
            // The agent waits for it. Usually these are 20 ms, and for a megabyte 100. Of the
            // processor, because the other tests run at the same time.
            if time.parse::<i64>().expect(&said) > 2000 {
                writeln!(slow, "{shell} {number}: {time} ms").unwrap();
            }
        }
        assert!(slow.is_empty(), "{slow}");
    }
    stand.stop().await;
}

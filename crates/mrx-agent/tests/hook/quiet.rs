//! The script never disturbs the agent and never keeps what a person has typed.

use mrx_core::Agent;

use super::stand::{AGENTS, SERVERS_AND_SHELLS, SHELLS, Stand, program};

const PROMPT: &str = "Bait4711";

/// Runs a hook with an event that has a text, and returns its code and what it has printed.
fn run(hook: &str) -> String {
    format!("echo '{{\"prompt\":\"{PROMPT}\"}}' | {hook}; echo \"=$?\"")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn nothing_goes_wrong_for_the_agent() {
    // What is not there, or does not work, before the hook runs. {} is the hook.
    let troubles = [
        (
            "tmux fails",
            "printf '#!/bin/sh\\necho no; echo no >&2; exit 1\\n' >$d/fake/tmux; chmod +x $d/fake/tmux",
            "{}",
        ),
        (
            "tmux hangs",
            "printf '#!/bin/sh\\nexec sleep 30\\n' >$d/fake/tmux; chmod +x $d/fake/tmux",
            "{}",
        ),
        (
            "awk fails",
            "printf '#!/bin/sh\\necho read; echo no >&2; exit 1\\n' >$d/fake/awk; chmod +x $d/fake/awk",
            "{}",
        ),
        (
            "no programs",
            "sed -i '1i PATH=/none' $d/home/.mremotex/agent-status.sh",
            "{}",
        ),
        (
            "no /proc",
            "sed -i 's|/proc/|/none/|g' $d/home/.mremotex/agent-status.sh",
            "{}",
        ),
        ("no script", "rm $d/home/.mremotex/agent-status.sh", "{}"),
        (
            "no script to read",
            "chmod 0 $d/home/.mremotex/agent-status.sh",
            "{}",
        ),
        (
            "no script but a folder",
            "rm $d/home/.mremotex/agent-status.sh; mkdir $d/home/.mremotex/agent-status.sh",
            "{}",
        ),
        (
            "no script but a program",
            "cat /bin/true >$d/home/.mremotex/agent-status.sh",
            "{}",
        ),
        (
            "no script that ends well",
            "echo 'echo no >&2; exit 2' >$d/home/.mremotex/agent-status.sh",
            "{}",
        ),
        ("closed input", ":", "{} <&-"),
        ("closed output", ":", "{} >&-"),
        ("everything closed", ":", "{} <&- >&- 2>&-"),
        ("full disk", ":", "{} >/dev/full"),
        ("no such word", ":", "{}x"),
    ];
    let stand = Stand::new("sshd").await;
    stand
        .sh("cp $d/home/.mremotex/agent-status.sh $d/good")
        .await;
    // One that says nothing and the one that gets an answer, and the others in one shell.
    let most = SHELLS.map(|shell| [Agent::Claude, Agent::Antigravity].map(|agent| (shell, agent)));
    let others = [Agent::Codex, Agent::Qwen, Agent::OpenCode].map(|agent| ("dash", agent));
    let hooks = [most.as_flattened(), &others].concat();
    for (what, trouble, form) in troubles {
        stand.sh(trouble).await;
        for &(shell, agent) in &hooks {
            let hook = form.replace("{}", &stand.hook(shell, agent, "stop"));
            // The word is inside of the quotes of the command.
            let hook = hook.replace("stop'x", "stopx'");
            let job = format!("SECONDS=0\n{}\necho $((SECONDS < 4))", run(&hook));
            let said = stand.job(program(agent), &job).await;
            let is_silent =
                agent != Agent::Antigravity || what.starts_with("no script") || form.contains('>');
            let answer = if is_silent { "" } else { "{}\n" };
            assert_eq!(
                said,
                format!("{answer}=0\n1\n"),
                "{what}: {shell} {agent:?}"
            );
        }
        stand
            .sh("rm -rf $d/fake/* $d/home/.mremotex/agent-status.sh; cp $d/good $d/home/.mremotex/agent-status.sh")
            .await;
    }
    stand.stop().await;
}

/// A copy that has stopped halfway. Claude takes the code of a syntax error for a "no".
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_part_of_the_script_does_nothing() {
    let shells = SHELLS.map(|shell| tokio::spawn(a_part_does_nothing(shell)));
    for shell in shells {
        shell.await.unwrap();
    }
}

async fn a_part_does_nothing(shell: &str) {
    let stand = Stand::new("sshd").await;
    stand
        .sh("cp $d/home/.mremotex/agent-status.sh $d/good")
        .await;
    // The one agent that also gets an answer.
    let hook = stand.hook(shell, Agent::Antigravity, "question");
    // Each end of a line, places inside of lines, and all but the last character.
    let job = format!(
        "before 1700000000000000000:x idle:none\n\
         ends=$(LC_ALL=C awk '{{ n += length($0) + 1; print n; print n - 7 }}' $d/good)\n\
         for size in 0 $ends; do\n\
         [ $size -ge 0 ] && [ $size -lt $(($(wc -c <$d/good) - 1)) ] || continue\n\
         head -c $size $d/good >$d/home/.mremotex/agent-status.sh\n\
         said=$(echo '{{}}' | {hook} 2>&1); [ \"$?$said\" = 0 ] || echo \"$size: $said\"\n\
         done; value; cp $d/good $d/home/.mremotex/agent-status.sh; echo '{{}}' | {hook} >/dev/null; value | cut -d: -f5"
    );
    let said = stand.job("agy", &job).await;
    let [first, second] = said.lines().collect::<Vec<_>>()[..] else {
        panic!("{shell}: {said}");
    };
    assert!(
        first.starts_with("1:1700000000000000000:x:idle:none:"),
        "{shell}: {said}"
    );
    assert_eq!(second, "question", "the whole script does nothing, too");
    stand.stop().await;
}

/// The agent writes the event into a pipe, and a pipe with no reader is an error for it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn every_event_is_read_to_its_end() {
    let stand = Stand::new("sshd").await;
    stand
        .sh("x() { head -c $1 /dev/zero | tr '\\0' x; }; { printf '{\"a\":\"'; x 1000000; printf '\"}'; } >$d/long; x 100000 >$d/broken")
        .await;
    for shell in SHELLS {
        for (agent, word, variables, input) in [
            (Agent::Claude, "tool", "", "long"),
            (Agent::Claude, "stop", "", "long"),
            // More than a pipe has room for, and no event.
            (Agent::Claude, "stop", "", "broken"),
            (Agent::Claude, "unknown", "", "long"),
            (Agent::Claude, "tool", "TMUX=", "long"),
            (Agent::Claude, "tool", "TMUX_PANE=x", "long"),
            (Agent::Codex, "tool", "", "long"),
            (Agent::Codex, "tool", "TMUX=", "long"),
            (Agent::Codex, "end", "", "long"),
        ] {
            let hook = stand.hook(shell, agent, word);
            // The `cat` of this server ends well even if nobody reads.
            let job =
                format!("busybox cat $d/{input} | {variables} {hook}; echo ${{PIPESTATUS[@]}}");
            let said = stand.job(program(agent), &job).await;
            assert_eq!(
                said, "0 0\n",
                "{shell} {agent:?} {word} {variables} {input}"
            );
        }
    }
    stand.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn no_text_of_a_person_stays_on_the_server() {
    for (host, shells) in SERVERS_AND_SHELLS {
        let stand = Stand::new(host).await;
        // tmux has an empty lock while it starts for another test.
        let files = "find $d /tmp /var/tmp /home/mrx -path '/home/mrx/hook-*' ! -path \"$d/*\" -prune \
                     -o -newer $d/begin -type f ! -name '*.job' ! -name '*.said' \
                     ! \\( -path '/tmp/tmux-*.lock' -empty \\) -print 2>/dev/null || true";
        for (shell, agent) in shells
            .iter()
            .flat_map(|shell| AGENTS.map(|agent| (shell, agent)))
        {
            let words = [
                "start", "prompt", "tool", "question", "response", "stop", "end",
            ];
            let hooks: Vec<_> = words
                .map(|word| run(&stand.hook(shell, agent, word)))
                .into();
            stand.sh("touch $d/begin; sleep 0.02").await;
            let said = stand.job(program(agent), &hooks.join("\n")).await;
            assert!(!said.contains(PROMPT), "{host} {shell} {agent:?}: {said}");
            assert_eq!(stand.sh(files).await, "", "{host} {shell} {agent:?}");
        }
        let kept = stand
            .tmux("show-options -g; tmux -L $(basename $d) list-panes -a -F '#{@mremotex_status}'; tmux -L $(basename $d) show-messages 2>/dev/null || true; tmux -L $(basename $d) list-buffers")
            .await;
        assert!(kept.contains(":gone:none:"), "{kept}");
        assert!(!kept.contains(PROMPT), "{host}: {kept}");
        stand.stop().await;
    }
}

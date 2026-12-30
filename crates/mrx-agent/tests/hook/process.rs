//! Which process is the agent.

use mrx_core::Agent;

use super::cells::agent_name;
use super::stand::{AGENTS, SERVERS, SHELLS, Stand, program};

/// What a hook writes that a program runs, with the process and start in it.
pub async fn written(stand: &Stand, name: &str, hook: &str) -> String {
    stand
        .job(name, &format!("echo '{{}}' | {hook}; value"))
        .await
}

/// A script starts the agent and waits for it, all in one group of processes. Some have the name
/// of the agent.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_process_is_the_agent_and_not_the_script_around_it() {
    for host in SERVERS {
        let stand = Stand::empty(host).await;
        stand
            .sh("mkdir $d/bin; for name in claude codex agy qwen opencode; do\n\
                 printf '#!/bin/bash\\n\"$@\" <&0 &\\nwait\\n' >$d/bin/$name; done; chmod +x $d/bin/*")
            .await;
        for agent in AGENTS {
            let name = program(agent);
            let command = format!(
                "{0}/bin/{name} {0}/bin/{name} {1}",
                stand.folder,
                stand.run(agent)
            );
            let [pane, pid, start] = stand.open(name, &command).await;
            let around = stand
                .tmux(&format!("display-message -p -t {pane} '#{{pane_pid}}'"))
                .await;
            assert_ne!(
                around.trim(),
                pid,
                "the test has no script around the agent"
            );
            for shell in SHELLS {
                let option = written(&stand, name, &stand.hook(shell, agent, "maybe")).await;
                let end = format!(":{}:blocked:maybe:{pid}:{start}\n", agent_name(agent));
                assert!(
                    option.ends_with(&end),
                    "{host} {shell} {agent:?}: {option:?}, not {end}"
                );
            }
        }
        stand.stop().await;
    }
}

/// The package has its program under two names. Its server is a third one, and a window can be
/// around it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn open_code_has_two_names() {
    let stand = Stand::empty("sshd").await;
    for name in ["opencode2", "opencode.exe"] {
        let command = format!("{0}/{name} {0}/serve {name}", stand.folder);
        let [_, pid, start] = stand.open(name, &command).await;
        for shell in SHELLS {
            let hook = stand.hook(shell, Agent::OpenCode, "stop");
            let expected = match name {
                "opencode2" => format!(":opencode:done:none:{pid}:{start}\n"),
                _ => String::new(),
            };
            let option = written(&stand, name, &hook).await;
            assert_eq!(option.get(21..).unwrap_or(""), expected, "{shell} {name}");
        }
    }
    stand.stop().await;
}

/// The hook of a program that is no agent itself, although a script with that name is around it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_script_is_never_the_agent() {
    let stand = Stand::empty("sshd").await;
    stand
        .sh("mkdir $d/bin; for name in claude qwen; do\n\
             printf '#!/bin/bash\\n$d/other $d/serve %s &\\nwait\\n' $name | sed \"s|\\$d|$d|g\" >$d/bin/$name; done\n\
             chmod +x $d/bin/*; cp /bin/bash $d/other")
        .await;
    for (agent, name) in [(Agent::Claude, "claude"), (Agent::Qwen, "qwen")] {
        let [_, pid, start] = stand
            .open(name, &format!("{}/bin/{name}", stand.folder))
            .await;
        for shell in SHELLS {
            let hook = stand.hook(shell, agent, "prompt");
            assert_eq!(written(&stand, name, &hook).await, "", "{shell} {agent:?}");
        }
        // A new version can have any name, and Claude says which process it is.
        let hook = stand.hook("dash", agent, "prompt");
        let option = written(&stand, name, &format!("CLAUDE_PID=$pid {hook}")).await;
        match agent {
            Agent::Claude => assert!(option.ends_with(&format!(":{pid}:{start}\n")), "{option}"),
            // Qwen can have it from Claude.
            _ => assert_eq!(option, ""),
        }
    }
    stand.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn claude_names_its_process_only_among_the_ancestors() {
    let stand = Stand::new("sshd").await;
    let [_, other, _] = stand
        .open(
            "other",
            &format!("{0}/claude {0}/serve other", stand.folder),
        )
        .await;
    for shell in SHELLS {
        let hook = stand.hook(shell, Agent::Claude, "asks");
        for named in ["$pid", &other, "1", "x", "$pid$pid", "-1"] {
            let option = written(&stand, "claude", &format!("CLAUDE_PID={named} {hook}")).await;
            let own = stand.job("claude", "echo $pid:$start").await;
            assert!(
                option.ends_with(&format!(":{own}")),
                "{shell} {named}: {option}"
            );
        }
        // Another program with its name in between is nearer, but not the one that Claude names.
        let inner = format!(
            "cat >$d/inner <<'END'\n{hook}\ntrue\nEND\n\
             echo '{{}}' | CLAUDE_PID=$pid $d/claude $d/inner; value; echo :$pid:$start"
        );
        let said = stand.job("claude", &inner).await;
        let (option, own) = said.split_once('\n').unwrap();
        assert!(option.ends_with(own.trim()), "{shell}: {said}");
    }
    stand.stop().await;
}

/// The helper of Qwen for one of its events is also node, and has no terminal.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_helper_of_the_agent_is_not_the_agent() {
    let stand = Stand::new("sshd").await;
    for shell in SHELLS {
        let hook = stand.hook(shell, Agent::Qwen, "fail");
        // Perl takes its code as node does. The code ends like the path of the agent.
        let helper = format!(
            "cat >$d/helper <<'END'\n{hook}\ntrue\nEND\n\
             mkdir -p $d/real; cp /usr/bin/perl $d/real/node\n\
             echo '{{}}' | setsid -w $d/real/node -e \"system('. $d/helper'); # $d/qwen\"\n\
             value; echo :$pid:$start"
        );
        let said = stand.job("qwen", &helper).await;
        let (option, own) = said.split_once('\n').unwrap();
        assert!(
            option.ends_with(own.trim()) && option.contains(":error:"),
            "{shell}: {said}"
        );
        stand
            .job(
                "qwen",
                "tmux set-option -p -u -t $TMUX_PANE @mremotex_status",
            )
            .await;
    }
    stand.stop().await;
}

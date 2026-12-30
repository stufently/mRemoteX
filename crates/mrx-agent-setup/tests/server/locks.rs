//! Two windows or two computers at the same time.

use mrx_agent_setup::Goal;
use mrx_agent_setup::write::{HookScript, Written, check};
use mrx_core::Agent;

use super::stand::{SHELLS, Stand};

const AGENTS: &str = r#"agent claude '2.1.358 (Claude Code)'; agent codex 'codex-cli 0.180.0'
    mkdir "$HOME/.claude"; echo '{"a": 1}' >"$HOME/.claude/settings.json""#;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn of_two_at_the_same_time_one_is_refused() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        // The first one waits for the disk until the second one has ended.
        stand
            .sh(r#"cat >"$d/fake/sync" <<'END'
#!/bin/sh
d=${0%/fake/sync}; : >"$d/waits"
i=0; while [ ! -e "$d/go" ] && [ $i -lt 40 ]; do sleep 0.1; i=$((i+1)); done
END
                chmod 755 "$d/fake/sync""#)
            .await;
        let claude = [stand.step(Agent::Claude, Goal::SetUp).await];
        let codex = [stand.step(Agent::Codex, Goal::SetUp).await];
        let second = async {
            stand
                .sh(r#"while [ ! -e "$d/waits" ]; do sleep 0.05; done"#)
                .await;
            let written = stand.write(&codex, HookScript::Write).await;
            stand.sh(r#": >"$d/go""#).await;
            written
        };
        let (first, second) = tokio::join!(stand.write(&claude, HookScript::Write), second);
        assert_eq!(
            (first[0], second[0]),
            (Written::Done, Written::Busy),
            "{shell}"
        );
        let found = stand.find().await;
        assert_eq!(check(&claude, &found)[0].1, Written::Done);
        assert_eq!(check(&codex, &found)[0].1, Written::Failed);
        assert_eq!(
            stand.write(&codex, HookScript::Write).await,
            [Written::Done]
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_lock_that_was_left_behind_counts_for_a_minute() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        for (age, written) in [
            ("0 seconds ago", Written::Busy),
            ("50 seconds ago", Written::Busy),
            ("70 seconds ago", Written::Done),
            // The clock was put back.
            ("1 hour", Written::Done),
        ] {
            stand
                .sh(&format!(
                    r#"rm -rf "$HOME/.mremotex" "$HOME/.codex"; mkdir -p "$HOME/.mremotex/lock"
                    echo other >"$HOME/.mremotex/lock/owner"; /usr/bin/touch -d '{age}' "$HOME/.mremotex/lock""#
                ))
                .await;
            let step = stand.step(Agent::Codex, Goal::SetUp).await;
            let result = stand.write(&[step], HookScript::Write).await;
            assert_eq!(result, [written], "{shell} {age}");
            let left = stand.sh(r#"ls "$HOME/.mremotex""#).await;
            let expected = match written {
                Written::Busy => "lock\n",
                _ => "agent-status.sh\nfolders\n",
            };
            assert_eq!(left, expected, "{shell} {age}");
        }

        // Somebody else was faster with the old lock and has a new one.
        stand
            .sh(r#"mkdir -p "$HOME/.mremotex/lock"; /usr/bin/touch -d '70 seconds ago' "$HOME/.mremotex/lock"
                cat >"$d/fake/mv" <<'END'
#!/bin/sh
case $1 in */lock) rm -rf "$1"; mkdir "$1"; echo faster >"$1/owner"; rm "$0" ;; esac
exec /usr/bin/mv "$@"
END
                chmod 755 "$d/fake/mv""#)
            .await;
        let step = [stand.step(Agent::Claude, Goal::SetUp).await];
        let written = stand.write(&step, HookScript::Keep).await;
        assert_eq!(written, [Written::Busy], "{shell}");
        let owner = r#"cat "$HOME/.mremotex/lock/owner"; rm -r "$HOME/.mremotex/lock""#;
        assert_eq!(stand.sh(owner).await, "faster\n", "{shell}");

        // The disk is slow. The lock is a new one again before the change.
        stand
            .sh(r#"printf '#!/bin/sh\n/usr/bin/touch -d "50 seconds ago" "$HOME/.mremotex/lock"\n' >"$d/fake/sync"
                cat >"$d/fake/mv" <<'END'
#!/bin/sh
date -r "$HOME/.mremotex/lock" +%s >"${0%/fake/mv}/then"
exec /usr/bin/mv "$@"
END
                chmod 755 "$d/fake/sync" "$d/fake/mv""#)
            .await;
        let written = stand.write(&step, HookScript::Keep).await;
        assert_eq!(written, [Written::Done], "{shell}");
        stand
            .sh(r#"[ $(($(date +%s) - $(cat "$d/then"))) -lt 40 ]"#)
            .await;
    }
}

/// A computer that slept for a while: somebody else has the lock now and writes.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn who_has_lost_the_lock_writes_nothing() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        stand
            .sh(r#"cat >"$d/fake/sync" <<'END'
#!/bin/sh
echo other >"$HOME/.mremotex/lock/owner"
END
                chmod 755 "$d/fake/sync""#)
            .await;
        let step = stand.step(Agent::Claude, Goal::SetUp).await;
        let written = stand.write(&[step], HookScript::Keep).await;
        assert_eq!(written, [Written::Failed], "{shell}");
        let look = r#"cd "$HOME"; cat .claude/settings.json .mremotex/lock/owner; ls .claude"#;
        let expected = "{\"a\": 1}\nother\nsettings.json\n";
        assert_eq!(stand.sh(look).await, expected, "{shell}");

        let script = r#""$HOME/.mremotex/agent-status.sh""#;
        let free = r#"rm -rf "$HOME/.mremotex/lock""#;
        stand.sh(free).await;
        stand.write(&[], HookScript::Write).await;
        stand.sh(&format!("[ ! -e {script} ]")).await;

        // The same for what goes away: just before it the script calls these two.
        stand.sh(&format!(r#"{free}; rm "$d/fake/sync""#)).await;
        assert_eq!(stand.go(Agent::Codex, Goal::SetUp).await, Written::Done);
        let step = [stand.step(Agent::Codex, Goal::Remove).await];
        for (tool, step, hook) in [
            ("cmp", &step[..], HookScript::Keep),
            ("head", &[], HookScript::Remove),
        ] {
            stand
                .sh(&format!(
                    r#"cat >"$d/fake/{tool}" <<'END'
#!/bin/sh
echo other >"$HOME/.mremotex/lock/owner"
exec /usr/bin/{tool} "$@"
END
                    chmod 755 "$d/fake/{tool}""#
                ))
                .await;
            let written = stand.write(step, hook).await;
            assert!(written.iter().all(|written| *written == Written::Failed));
            let left = format!(
                r#"{free}; rm "$d/fake/{tool}"; [ -e "$HOME/.codex/hooks.json" ]; [ -e {script} ]"#
            );
            stand.sh(&left).await;
        }
    }
}

/// Two changes within a second: the name with the date is taken.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_copy_never_replaces_another_one() {
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        stand.sh(AGENTS).await;
        stand
            .sh(r#"cat >"$d/fake/date" <<'END'
#!/bin/sh
case $1 in +%Y*) echo 20270101-000000 ;; *) exec /bin/date "$@" ;; esac
END
                chmod 755 "$d/fake/date""#)
            .await;
        for text in ["1", "2", "3"] {
            stand
                .sh(&format!(
                    r#"echo '{{"a": {text}}}' >"$HOME/.claude/settings.json""#
                ))
                .await;
            assert_eq!(stand.go(Agent::Claude, Goal::SetUp).await, Written::Done);
        }
        let copies =
            r#"cd "$HOME/.claude"; for x in settings.json.*; do echo "$x"; cat "$x"; done"#;
        assert_eq!(
            stand.sh(copies).await,
            "settings.json.mremotex-20270101-000000\n{\"a\": 1}\n\
             settings.json.mremotex-20270101-000000-2\n{\"a\": 2}\n\
             settings.json.mremotex-20270101-000000-3\n{\"a\": 3}\n",
            "{shell}"
        );
    }
}

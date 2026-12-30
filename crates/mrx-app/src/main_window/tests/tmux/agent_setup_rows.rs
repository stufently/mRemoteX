//! What stands at a file that cannot be changed as it is, and the field for another folder.

use mrx_core::Agent;

use super::agent_host::*;
use super::*;

#[gpui_kit::test]
async fn each_row_says_what_is_wrong(cx: &mut TestAppContext) {
    let change = |change: &dyn Fn(&mut Settings)| {
        let mut host = Host::of(&[Agent::Codex]);
        change(&mut host.all[0]);
        host
    };
    let mut foreign = Host::of(&[Agent::Codex]);
    foreign.script = Some("#!/bin/sh\n".into());
    for (host, words, is_off) in [
        (
            change(&|of| of.version = Some("codex-cli 0.1.0")),
            "Update the agent to 0.165.0",
            true,
        ),
        (
            change(&|of| of.version = Some("what?")),
            "did not say its version",
            true,
        ),
        (
            change(&|of| of.text = Some("{".into())),
            "not valid JSON",
            true,
        ),
        (
            change(&|of| of.kind = Some("klarge")),
            "larger than 1 MB",
            true,
        ),
        (
            change(&|of| of.kind = Some("kbroken")),
            "leads to nothing",
            true,
        ),
        (
            change(&|of| of.kind = Some("kother")),
            "not an ordinary file",
            true,
        ),
        (
            change(&|of| of.kind = Some("s/home/ann/.co\u{202e}dex-main")),
            "Set up /home/ann/.co\u{fffd}dex-main, and then make a link to its hooks.json",
            true,
        ),
        (foreign, "is not from this program, so it stays", true),
        (
            change(&|of| of.warnings = &["off"]),
            "Hooks are turned off in the config.toml",
            false,
        ),
        (
            change(&|of| of.warnings = &["inline"]),
            "Codex can warn about two places",
            false,
        ),
        (
            change(&|of| of.warnings = &["managed"]),
            "allowManagedHooksOnly",
            false,
        ),
        (
            change(&|of| of.real = Some("/srv/ho\u{202e}oks.json".into())),
            "The file behind it changes: /srv/ho\u{fffd}oks.json",
            false,
        ),
        (
            change(&|_| {}),
            "only a Codex that was started with --no-daemon",
            false,
        ),
    ] {
        let (fixture, _, _server, _) = setting_up(&host, cx).await;
        let texts = fixture.texts(cx);
        assert!(texts.contains(words), "{words}\n\n{texts}");
        assert_eq!(fixture.is_set_up_off(cx), is_off, "{words}");
        assert!(
            !texts.contains(FOREIGN) && !texts.contains('\u{202e}'),
            "{words}"
        );
    }
}

#[gpui_kit::test]
async fn a_server_without_agents_has_only_the_field(cx: &mut TestAppContext) {
    let mut host = Host::of(&[Agent::Claude]);
    host.all[0].version = None;
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    assert!(fixture.texts(cx).contains(strings::NO_AGENTS));
    assert!(fixture.is_set_up_off(cx) && fixture.has("setup-folder", cx));

    for (code, words) in [
        ("Usystem", "only on servers with Linux"),
        ("Uhome", "no home folder"),
        ("Uprintf", "too simple"),
    ] {
        fixture.click("setup-look", cx);
        wire.say(&|n| Ok(said(&format!("{n}BEGIN\n{n}{code}{n}END\n"))), cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(words), "{words}\n\n{texts}");
        assert!(!fixture.has("setup-write", cx), "{words}");
    }
}

/// The changes on the screen are those of the folder that was typed last.
#[gpui_kit::test]
async fn another_folder_is_looked_at_anew(cx: &mut TestAppContext) {
    let mut host = Host::of(&[Agent::Claude, Agent::Codex]);
    let (fixture, _, _server, wire) = setting_up(&host, cx).await;
    for bad in ["work", "~", "../x"] {
        fixture.replace_text("setup-folder", bad, cx);
        fixture.press_enter_later(cx);
        assert!(fixture.texts(cx).contains(strings::BAD_FOLDER), "{bad}");
        assert_eq!(wire.polls(), 0, "{bad}");
    }
    for name in [".claude-work", ".claude-home"] {
        fixture.replace_text("setup-folder", &format!("~/{name}"), cx);
        fixture.press_enter_later(cx);
        assert!(
            next_script(&wire).contains(&format!("'~/{name}'")),
            "{name}"
        );
        let mut other = Settings::new(Agent::Claude);
        other.folder = format!("/home/ann/{name}");
        host.all.push(other);
        host.found(&wire, cx);
        assert!(!fixture.has("setup-folder-problem", cx));
        let last = host.all.len() - 1;
        for (index, of) in host.all.iter().enumerate() {
            let is_meant = index == last || of.agent == Agent::Codex;
            assert_eq!(
                fixture.is_row_ticked(index, cx),
                is_meant,
                "{name}: {index}"
            );
        }
    }
    fixture.click("setup-write", cx);
    assert_eq!(wire.polls(), 0, "nobody can have read it");
    fixture.choose("setup-write", cx);
    let script = next_script(&wire);
    assert!(script.contains("/.claude-home/settings.json'"));
    assert!(!script.contains("/.claude-work/") && !script.contains("/.claude/"));
}

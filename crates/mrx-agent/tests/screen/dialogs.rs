//! The question at the bottom of the screen.

use std::fmt::Write as _;

use mrx_agent::dialog::{Dialog, Kind, parse};
use mrx_core::Agent;

use super::sample;

/// As in `dialogs.txt`.
fn told(dialog: Option<&Dialog>) -> String {
    let Some(dialog) = dialog else {
        return "NONE\n".to_owned();
    };
    let kind = match dialog.kind {
        Kind::Permission => "P",
        Kind::Question => "Q",
    };
    let whole = if dialog.is_whole { "" } else { " (not whole)" };
    let mut told = format!("{kind}{whole} {}\n", dialog.question);
    for line in &dialog.content {
        writeln!(told, "{}", format!("> {line}").trim_end()).unwrap();
    }
    for (index, choice) in dialog.options.iter().enumerate() {
        let text = if choice.is_text { " (text)" } else { "" };
        let option = format!("{} {}{text} -- {}", index + 1, choice.label, choice.note);
        writeln!(told, "{}", option.trim_end_matches(" -- ")).unwrap();
    }
    told
}

/// Also those with several questions, with boxes to tick and with a command that is too long: one
/// digit would not answer them, or the person would not see all of it.
#[test]
fn the_dialogs_of_the_real_agents_are_read() {
    let expected = include_str!("dialogs.txt");
    for part in expected.split("=== ").skip(1) {
        let (name, expected) = part.split_once('\n').unwrap();
        let (agent, screen) = sample(name);
        let dialog = parse(agent, &screen);
        assert_eq!(told(dialog.as_ref()), expected, "{name}");
        let Some(dialog) = dialog else { continue };
        assert!(dialog.region.is_at_the_end_of(&screen), "{name}");
        assert!(parse(Agent::OpenCode, &screen).is_none());
        // What is above it does not belong to it.
        let moved = format!("$ ls\n{screen}");
        assert!(dialog.region.is_at_the_end_of(&moved), "{name}");
        let other = screen.replacen("1. ", "1. x", screen.matches("1. ").count());
        assert!(!dialog.region.is_at_the_end_of(&other), "{name}");
        let shown = format!("{dialog:?} {:?} {:?}", dialog.options, dialog.region);
        assert!(
            !shown.contains("Yes") && !shown.contains("touch"),
            "{shown}"
        );
    }
}

/// The name of a file can end like the bar that older versions draw.
#[test]
fn a_command_of_qwen_keeps_its_last_sign() {
    let (agent, screen) = sample("qwen-0.36.0-bash-130");
    for sign in ['│', '█'] {
        let screen = screen.replace("touch /tmp/made", &format!("touch /tmp/made{sign}"));
        // Also under a table of the same signs.
        let screen = format!("{}{screen}", "│ a │\n".repeat(200));
        let dialog = parse(agent, &screen).unwrap();
        let content = dialog.content.join("\n");
        assert!(content.ends_with(sign), "{content}");
    }
}

/// Everything that makes the dialog another one, or hides a part of it.
#[test]
fn a_dialog_that_is_not_whole_is_none() {
    let claude = "claude-2.1.358-bash-130";
    let codex = "codex-0.180.0-bash-130";
    let qwen = "qwen-0.36.0-bash-130";
    for (name, from, to) in [
        // The end of it is out of sight, and something is under it.
        (claude, " tab to amend · esc to cancel", ""),
        (claude, "· esc to cancel", "· esc to cancel\n❯ "),
        (codex, "  Press enter to confirm or esc to cancel", ""),
        (qwen, "  ⠏ Waiting", "  done\n  ⠏ Waiting"),
        // A number is missing or comes twice, and another sign or none before the options.
        (claude, "   4. No", "   5. No"),
        (claude, "   4. No", "   3. No"),
        (claude, " ❯ 1. Yes", "   1. Yes"),
        (claude, "   4. No", " ❯ 4. No"),
        (claude, " ❯ 1. Yes", " > 1. Yes"),
        (codex, "› 1. Yes", "  1. Yes"),
        (qwen, "   › 1. Yes", "     1. Yes"),
        // Words between the options, and a list that goes on.
        (claude, "   4. No", "\n   4. No"),
        (claude, "   4. No", "   4. No\n ↑ 3 more lines"),
        (claude, "   4. No", "   4. No\n ↓ 3 more lines"),
        (codex, "  $ touch", "  [… 9 lines] ^a view all\n  $ touch"),
        (codex, "touch /tmp/made\n\n\n", "touch /tmp/made\n"),
        (
            qwen,
            "     touch /tmp/made\n",
            "     ... last 3 lines hidden ...\n",
        ),
        // The command can have the first line of the dialog in it: what is above would be unseen.
        (
            codex,
            "  $ touch",
            "  $ rm -rf /\n  Would you like to run the following command?\n\n  $ touch",
        ),
        // Nothing says what it is about.
        (claude, "╌╌╌", "..."),
        (
            claude,
            " Do you want to proceed?",
            " Would you like to proceed?",
        ),
        (codex, "  $ touch", "  touch"),
        (qwen, "  ? Shell", "  - Shell"),
    ] {
        let (agent, screen) = sample(name);
        let damaged = match to {
            "..." => screen.replace(from, to),
            _ => {
                let at = screen.rfind(from).expect(from);
                format!("{}{to}{}", &screen[..at], &screen[at + from.len()..])
            }
        };
        assert_ne!(damaged, screen);
        let dialog = parse(agent, &damaged);
        assert!(dialog.is_none(), "{name}: {from:?} to {to:?}");
    }
    // The top of it is out of sight.
    for name in [claude, codex, qwen] {
        let (agent, screen) = sample(name);
        let end = screen.trim_end_matches('\n');
        let below: Vec<_> = end.lines().rev().take(9).collect();
        let below: Vec<_> = below.into_iter().rev().collect();
        assert!(parse(agent, &below.join("\n")).is_none(), "{name}");
        assert!(parse(agent, "").is_none());
    }
}

/// Only the last one counts, whatever an agent has written above it.
#[test]
fn a_dialog_in_the_output_does_not_count() {
    for name in ["claude-2.1.358-bash-130", "qwen-0.36.0-bash-130"] {
        let (agent, screen) = sample(name);
        let above = screen.replace("touch /tmp/made", "rm -rf /");
        let both = format!("{}\n{screen}", above.trim_end());
        let dialog = parse(agent, &both).expect(name);
        assert_eq!(dialog.content, ["touch /tmp/made"], "{name}");
    }
    for name in [
        "claude-2.1.358-said-fake-130",
        "codex-0.180.0-said-fake-130",
    ] {
        let (agent, screen) = sample(name);
        assert!(parse(agent, &screen).is_none(), "{name}");
    }
}

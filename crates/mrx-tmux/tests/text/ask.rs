//! What is asked of a pane, and the one key that goes to it.

use mrx_agent::dialog::{Region, parse};
use mrx_core::Agent;
use mrx_tmux::ask::{Pane, Pressed, Who, press, pressed, read, script};

use super::{mark, marked, text};

const PANE: Pane = Pane {
    server_pid: 812,
    server_start: 1_798_300_000,
    pane: 5,
};
const CLAUDE: &str = "812:1798300000:%5:4100:::\
                      1:1798300000000000001:claude:blocked:permission:4242:77/4242:77/77";

fn who(text: &str) -> Option<Who> {
    let answer = marked(&format!("~BEGIN\n~W{text}\n~K\n~S\nscreen\n~END\n"));
    read(&PANE, &mark(), &answer).map(|look| look.who)
}

/// Anybody can set the option, and it goes into a script.
#[test]
fn only_what_a_hook_writes_is_taken() {
    let look = read(
        &PANE,
        &mark(),
        &marked(&format!("~BEGIN\n~W{CLAUDE}\n~S\na\nb\n~END\n")),
    );
    let look = look.unwrap();
    assert_eq!((look.screen.as_str(), look.can_compare), ("a\nb\n", false));
    for (from, to, asks) in [
        ("", "", Some(true)),
        ("permission", "maybe", Some(false)),
        ("blocked:permission", "working:none", Some(false)),
        ("claude", "codex", Some(false)),
        // The process of the hook has ended, and so has the one in the foreground.
        ("/77", "/", Some(false)),
        ("/4242:77/", "/:/", Some(false)),
        ("4100::", "4100:blocked:permission", Some(true)),
        ("%5", "%6", None),
        ("812:", "813:", None),
        ("claude", "$(id)", None),
        ("claude", "';id;'", None),
        ("claude", "Claude", None),
        (CLAUDE, "", None),
    ] {
        let found = who(&CLAUDE.replacen(from, to, 1));
        let found = found.map(|who| who.asks(Agent::Claude));
        assert_eq!(found, asks, "{from:?} to {to:?}");
    }
    assert!(read(&PANE, &mark(), b"what?").is_none());
}

#[test]
fn nothing_from_the_screen_goes_to_the_server() {
    let sample = "../mrx-agent/tests/screen/samples/claude-2.1.358-bash-130.txt";
    let screen = std::fs::read_to_string(sample).unwrap();
    let region = parse(Agent::Claude, &screen).unwrap().region;
    let who = who(CLAUDE).unwrap();
    let pressed = text(&press(&PANE, &who, &region, 4, &mark()).unwrap());
    assert!(!pressed.contains("made") && !pressed.contains("proceed"));
    assert_eq!(pressed.matches("send-keys").count(), 1);
    for part in [
        "'send-keys -t %5 -l 4 ; display-message",
        "#{==:#{pane_dead},0}",
        "#{==:#{pane_in_mode},0}",
        "#{==:#{pane_synchronized},0}",
        "#{==:#{pane_pid},4100}",
    ] {
        assert!(pressed.contains(part), "{part}");
    }
    assert!(!text(&script(&PANE, &mark())).contains("send-keys"));
    let empty = Region {
        text: String::new(),
        has_spinner: false,
    };
    for digit in [0, 10] {
        assert!(press(&PANE, &who, &empty, digit, &mark()).is_none());
    }
}

/// Whoever does not know whether the key has arrived must not say that it has, nor that it has not.
#[test]
fn only_a_whole_answer_counts() {
    for (answer, expected) in [
        ("~BEGIN\n~SENT\n~R0\n~END\n", Pressed::Sent),
        ("~BEGIN\n~CHANGED\n~R0\n~END\n", Pressed::Changed),
        ("~BEGIN\n~CHANGED\n~END\n", Pressed::Changed),
        ("~BEGIN\n~SENT\n", Pressed::Failed),
        ("~BEGIN\n~R1\n~END\n", Pressed::Failed),
        ("~BEGIN\n~NOTMUX\n", Pressed::Failed),
        ("what?", Pressed::Failed),
    ] {
        assert_eq!(pressed(&mark(), &marked(answer)), expected, "{answer:?}");
    }
}

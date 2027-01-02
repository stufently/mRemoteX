//! Answers an agent as a button of a notification does, for `scripts/check-agents.sh`: reads the question in
//! a pane, waits for a line on its input, and then presses the digit.
//!
//!   answer claude %0 4

use std::io::{Write as _, stdin};
use std::process::{Command, Stdio};

use mrx_agent::dialog::parse;
use mrx_core::Agent;
use mrx_tmux::ask::{Pane, press, pressed, read, script};
use mrx_tmux::{Mark, Script};

fn run(script: &Script) -> Vec<u8> {
    let mut shell = Command::new(script.command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    shell
        .stdin
        .take()
        .unwrap()
        .write_all(&script.stdin)
        .unwrap();
    shell.wait_with_output().unwrap().stdout
}

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let [agent, pane, digit] = &arguments[..] else {
        panic!("answer AGENT PANE DIGIT");
    };
    let agent = match agent.as_str() {
        "claude" => Agent::Claude,
        "codex" => Agent::Codex,
        "qwen" => Agent::Qwen,
        _ => panic!("no such agent"),
    };
    let format = "#{pid} #{start_time}";
    let tmux = Command::new("/usr/bin/tmux")
        .args(["display-message", "-p", "-t", pane, format])
        .output()
        .unwrap();
    let server = String::from_utf8(tmux.stdout).unwrap();
    let (pid, start) = server.trim().split_once(' ').unwrap();
    let pane = Pane {
        server_pid: pid.parse().unwrap(),
        server_start: start.parse().unwrap(),
        pane: pane.trim_start_matches('%').parse().unwrap(),
    };
    let mark = Mark::new(*b"question");
    let look = read(&pane, &mark, &run(&script(&pane, &mark))).expect("nothing to read");
    let dialog = parse(agent, &look.screen).expect("no question");
    let asks = look.who.asks(agent);
    println!("{} options, asks: {asks}", dialog.options.len());
    stdin().read_line(&mut String::new()).unwrap();
    let mark = Mark::new(*b"pressing");
    let digit = digit.parse().unwrap();
    let key = press(&pane, &look.who, &dialog.region, digit, &mark).unwrap();
    println!("{:?}", pressed(&mark, &run(&key)));
}

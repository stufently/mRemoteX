//! A server with agents and their settings. The test answers for its scripts.

use std::fmt::Write as _;

use mrx_agent::hook::script;
use mrx_agent_setup::edit;
use mrx_core::Agent;

use super::*;

/// Is in the settings of the person, and never on the screen.
pub const FOREIGN: &str = "sk-somebody-else";

#[derive(Clone)]
pub struct Settings {
    pub agent: Agent,
    /// What the program says. None: there is no program.
    pub version: Option<&'static str>,
    pub folder: String,
    pub file: &'static str,
    /// Where a link leads.
    pub real: Option<String>,
    pub text: Option<String>,
    /// What the search says of it in place of a text.
    pub kind: Option<&'static str>,
    pub warnings: &'static [&'static str],
}

#[derive(Clone, Default)]
pub struct Host {
    pub all: Vec<Settings>,
    pub script: Option<String>,
}

fn name(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Antigravity => "antigravity",
        Agent::Qwen => "qwen",
        Agent::OpenCode => "opencode",
    }
}

impl Settings {
    /// With settings of the person, but for OpenCode: there the whole file is ours.
    pub fn new(agent: Agent) -> Self {
        let (version, file) = match agent {
            Agent::Claude => ("2.1.358 (Claude Code)", "settings.json"),
            Agent::Codex => ("codex-cli 0.180.0", "hooks.json"),
            Agent::Antigravity => ("1.6.0", "hooks.json"),
            Agent::Qwen => ("0.30.1", "settings.json"),
            Agent::OpenCode => ("2.5.0", "mremotex.js"),
        };
        let has_text = agent != Agent::OpenCode;
        Self {
            agent,
            version: Some(version),
            folder: format!("/home/ann/.{}", name(agent)),
            file,
            real: None,
            text: has_text.then(|| format!("{{\n  \"key\": \"{FOREIGN}\"\n}}\n")),
            kind: None,
            warnings: &[],
        }
    }

    pub fn path(&self) -> String {
        format!("{}/{}", self.folder, self.file)
    }

    pub fn set_up(&mut self) {
        let old = self.text.as_ref().map(String::as_bytes);
        let new = edit::plan(self.agent, old).unwrap().new;
        self.text = new.map(|new| String::from_utf8(new.to_vec()).unwrap());
    }

    pub fn remove(&mut self) {
        let old = self.text.as_ref().map(String::as_bytes);
        let new = edit::remove(self.agent, old).unwrap().new;
        self.text = new.map(|new| String::from_utf8(new.to_vec()).unwrap());
    }
}

impl Host {
    pub fn of(agents: &[Agent]) -> Self {
        Self {
            all: agents.iter().map(|agent| Settings::new(*agent)).collect(),
            script: None,
        }
    }

    /// The same after everything was written.
    pub fn with_all(mut self) -> Self {
        self.all.iter_mut().for_each(Settings::set_up);
        self.script = Some(script::TEXT.into());
        self
    }

    pub fn output(&self, n: &str) -> ExecOutput {
        let mut out = format!("{n}BEGIN\n");
        for of in &self.all {
            if let Some(version) = of.version {
                let agent = name(of.agent);
                writeln!(out, "{n}V{agent}{n}p/usr/bin/{agent}{n}v{version}").unwrap();
            }
        }
        write!(out, "{n}H/home/ann").unwrap();
        out.push_str(&match &self.script {
            Some(text) => format!("{n}S{n}kfile{n}c{text}"),
            None => format!("{n}S{n}kmissing"),
        });
        for of in &self.all {
            let (agent, folder, path) = (name(of.agent), &of.folder, of.path());
            let real = of.real.as_ref().unwrap_or(&path);
            write!(out, "{n}P{agent}{n}f{folder}{n}n{path}{n}r{real}").unwrap();
            match (of.kind, &of.text) {
                (Some(kind), _) => write!(out, "{n}{kind}"),
                (None, Some(text)) => write!(out, "{n}kfile{n}c{text}"),
                (None, None) => write!(out, "{n}kmissing"),
            }
            .unwrap();
            for warning in of.warnings {
                write!(out, "{n}w{warning}").unwrap();
            }
        }
        writeln!(out, "{n}END").unwrap();
        said(&out)
    }

    /// Answers the search that waits.
    pub fn found(&self, wire: &Wire, cx: &mut TestAppContext) {
        assert!(is_search(&next_script(wire)), "no search");
        wire.say(&|n| Ok(self.output(n)), cx);
    }
}

pub fn said(text: &str) -> ExecOutput {
    ExecOutput {
        stdout: text.into(),
        stderr: Vec::new(),
        status: Some(0),
    }
}

/// The only script that waits for an answer.
pub fn next_script(wire: &Wire) -> String {
    assert_eq!(wire.polls(), 1, "one at a time");
    wire.polls.borrow().front().unwrap().script.clone()
}

pub fn is_search(script: &str) -> bool {
    script.contains("\ntyped() {")
}

pub fn is_change(script: &str) -> bool {
    script.contains("\nif begin; then\n")
}

/// The answer to a change, with a line for each step.
pub fn written(n: &str, lines: &[&str]) -> ExecOutput {
    let lines: String = lines.iter().map(|line| format!("{n}{line}\n")).collect();
    said(&format!("{n}BEGIN\n{lines}{n}END\n"))
}

/// The window of "web-01", after its search.
pub async fn setting_up(
    host: &Host,
    cx: &mut TestAppContext,
) -> (Fixture, NodeId, TcpListener, Wire) {
    let (fixture, id, server, wire) = listed::listed(&Tmux::new(&[(3, "billing")]), cx).await;
    fixture.make_tall(cx);
    fixture.choose_in_menu("web-01", strings::AGENT_STATUS, cx);
    host.found(&wire, cx);
    (fixture, id, server, wire)
}

//! A server with tmux that only answers.

use mrx_ssh::ExecOutput;

/// The mark of this call: `MRX` and 16 digits.
pub fn mark_in(script: &str) -> String {
    let start = script.find("MRX").expect("no mark");
    script[start..start + 19].to_owned()
}

/// What runs on the server.
#[derive(Clone)]
pub struct Tmux {
    /// The number and the name of each session.
    pub sessions: Vec<(u32, String)>,
    /// When tmux was started.
    pub start: u64,
    pub destroy_unattached: &'static str,
    pub exit_unattached: &'static str,
    /// The process of each client and the number of its session.
    pub clients: Vec<(u32, u32)>,
    /// Of each session.
    pub windows: u32,
    /// The name of each window.
    pub title: String,
    /// When each session was.
    pub created: u64,
    /// The time there.
    pub now: u64,
    /// Panes that a client shows, by its process. Without it: the first one of its session.
    pub screens: Vec<(u32, u32)>,
    /// A pane that is in another window by now, and that window.
    pub moved: Option<(u32, u32)>,
    /// The sessions are one group: all have the windows of this one.
    pub group: Option<u32>,
    /// What the script finds out about agents, without its mark.
    pub statuses: Vec<String>,
    /// The pane, and what tmux 3.9 knows itself: state, kind, name and message.
    pub programs: Vec<(u32, String)>,
}

impl Tmux {
    pub fn new(sessions: &[(u32, &str)]) -> Self {
        let owned = |(id, name): &(u32, &str)| (*id, (*name).to_owned());
        Self {
            sessions: sessions.iter().map(owned).collect(),
            start: 1_798_300_000,
            destroy_unattached: "off",
            exit_unattached: "off",
            clients: Vec::new(),
            windows: 1,
            title: "bash".into(),
            created: 1_798_300_100,
            now: 1_798_300_200,
            screens: Vec::new(),
            moved: None,
            group: None,
            statuses: Vec::new(),
            programs: Vec::new(),
        }
    }

    /// A hook has reported this so many seconds ago. The state has its reason after a ":".
    pub fn hook(mut self, pane: u32, agent: &str, state: &str, age: u64) -> Self {
        let stamp = self.now - age;
        // As the system numbers "/dev/pts/<pane>".
        let terminal = (136 << 8) | (pane & 0xff) | ((pane & 0xf_ff00) << 12);
        self.statuses.push(format!(
            "A{pane}:1:{stamp}000000000:{agent}:{state}:4242:77:S:{terminal}:77"
        ));
        self
    }

    /// An agent runs there that says nothing.
    pub fn runs(mut self, pane: u32, command: &str) -> Self {
        self.statuses.push(format!("F{pane}:{command}"));
        self
    }

    /// tmux 3.9 has heard this from Claude.
    pub fn hears(mut self, pane: u32, [state, kind, message]: [&str; 3]) -> Self {
        let told = [state, kind, "claude-code", message].join("\n");
        self.programs.push((pane, told));
        self.runs(pane, "claude")
    }

    pub fn output(&self, n: &str) -> ExecOutput {
        let (start, destroy) = (self.start, self.destroy_unattached);
        let title = &self.title;
        let created = self.created;
        let windows = self.sessions.iter().flat_map(|session| {
            let windows = 0..self.windows;
            let first = self.group.unwrap_or(session.0) * 100;
            windows.map(move |window| (session, first + window))
        });
        let panes = windows.map(|((id, name), pane)| {
            let moved = self.moved.filter(|(moved, _)| *moved == pane);
            let window = moved.map_or(pane, |(_, window)| window);
            // As with "base-index 1".
            let index = window % 100 + 1;
            let attached = self.clients.iter().filter(|(_, shown)| shown == id).count();
            let told = self.programs.iter().find(|(of, _)| *of == pane);
            let told = told.map_or("\n\n\n", |(_, told)| told).replace('\n', n);
            format!(
                "{n}<812{n}{start}{n}${id}{n}{created}{n}{attached}{n}@{window}{n}%{pane}{n}0{n}/dev/pts/{pane}{n}bash{n}{told}{n}{destroy}{n}{name}{n}{index}{n}0{n}{title}{n}>\n"
            )
        });
        let panes: String = panes.collect();
        let clients = self.clients.iter().map(|(pid, id)| {
            let shown = self.screens.iter().find(|(of, _)| of == pid);
            let pane = shown.map_or(id * 100, |(_, pane)| *pane);
            format!("{n}[812{n}{start}{n}{pid}{n}${id}{n}@{pane}{n}%{pane}{n}]\n")
        });
        let clients: String = clients.collect();
        let statuses = self.statuses.iter().map(|line| format!("{n}{line}\n"));
        let statuses: String = statuses.collect();
        let (exit, now) = (self.exit_unattached, self.now);
        let (status, error) = match self.sessions.is_empty() {
            true => (1, "no server running on /tmp/tmux-1000/default\n"),
            false => (0, ""),
        };
        let stdout = format!(
            "{n}BEGIN\n{n}Vtmux 3.4\n{panes}{n}P{status}\n{clients}{n}C{status}\n{n}X{exit}\n{statuses}{n}T{now}\n{n}END\n"
        );
        let stderr = format!("{n}P\n{error}{n}C\n{error}{n}X\n");
        ExecOutput {
            stdout: stdout.into(),
            stderr: stderr.into(),
            status: Some(0),
        }
    }
}

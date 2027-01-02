use mrx_agent::{Pane, Status};
use mrx_ssh::{ExecError, ExecLimits, ExecOutput, Program, SessionHandle, visible};
use mrx_tmux::{Mark, SessionKey, attach, poll};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tokio::sync::oneshot::{Receiver, error::TryRecvError};

type Reply = Receiver<Result<ExecOutput, ExecError>>;

#[derive(Default)]
pub struct Picker {
    pending: Option<(Mark, Reply)>,
    next: Option<Instant>,
    found: Option<poll::Found>,
    rows: Value,
    models: std::collections::HashMap<(SessionKey, u32, mrx_core::Agent), Pane>,
}

fn mark() -> Option<Mark> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).ok()?;
    Some(Mark::new(bytes))
}
fn id(key: SessionKey) -> String {
    format!(
        "{}-{}-{}-{}",
        key.server_pid, key.server_start, key.id, key.created
    )
}

impl Picker {
    pub fn update(&mut self, handle: &SessionHandle) -> Value {
        let now = Instant::now();
        if let Some((token, mut rx)) = self.pending.take() {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.pending = Some((token, rx));
                    return self.rows.clone();
                }
                Ok(Ok(out)) => poll::read(&token, &out.stdout, &out.stderr).ok(),
                _ => None,
            };
            self.next = Some(now + Duration::from_secs(5));
            let mut live = std::collections::HashMap::new();
            self.rows = match &result {
                Some(found) => Value::Array(
                    found
                        .sessions
                        .iter()
                        .map(|session| {
                            let mut states = Vec::new();
                            let mut details = vec![if session.windows == 1 {
                                "1 window".into()
                            } else {
                                format!("{} windows", session.windows)
                            }];
                            for pane in &session.panes {
                                if let Some(agent) = pane.agent {
                                    let key = (session.key, pane.pane, agent);
                                    let mut model = self
                                        .models
                                        .remove(&key)
                                        .unwrap_or_else(|| Pane::new(agent));
                                    model.update(pane.raw.clone(), found.server_now, now);
                                    let state = label(&model, now);
                                    live.insert(key, model);
                                    states.push(json!([pane.pane, format!("{agent:?}"), state]));
                                    details.push(format!("{agent:?} · {state}"));
                                }
                            }
                            json!([
                                id(session.key),
                                session.name.chars().map(visible).collect::<String>(),
                                details.join("  ·  "),
                                states,
                                session.attached
                            ])
                        })
                        .collect(),
                ),
                None => json!("tmux unavailable"),
            };
            self.models = live;
            self.found = result;
        }
        if self.next.is_none_or(|t| t <= now)
            && let Some(token) = mark()
        {
            let script = poll::script(&token);
            let rx = handle.exec(
                script.command,
                script.stdin,
                ExecLimits {
                    bytes: 1 << 20,
                    time: Duration::from_secs(10),
                },
            );
            self.pending = Some((token, rx));
        }
        self.rows.clone()
    }
    pub fn start(&self, target: &str) -> Option<(Program, Option<attach::FirstLine>)> {
        if target.is_empty() {
            return Some((Program::LastShell, None));
        }
        let found = self.found.as_ref()?;
        let session = found.sessions.iter().find(|s| id(s.key) == target)?;
        let token = mark()?;
        Some((
            Program::Command(attach::command(&session.key, None, &found.version, &token)),
            Some(attach::FirstLine::new(&token)),
        ))
    }
}

pub struct Action(Mark, Reply, bool);
impl Action {
    pub fn wait(self) -> bool {
        let Ok(Ok(out)) = self.1.blocking_recv() else {
            return false;
        };
        if self.2 {
            mrx_tmux::create::read(&self.0, &out.stdout, &out.stderr).is_ok()
        } else {
            mrx_tmux::end::read(&self.0, &out.stdout, &out.stderr).is_ok()
        }
    }
}
impl Picker {
    pub fn manage(
        &self,
        handle: &SessionHandle,
        op: &str,
        target: &str,
        name: &str,
    ) -> Option<Action> {
        let token = mark()?;
        let script = if op == "create" {
            mrx_tmux::create::script(
                &mrx_tmux::create::NewSession {
                    name: name.to_owned(),
                    folder: String::new(),
                    command: String::new(),
                },
                &token,
            )
            .ok()?
        } else {
            let key = self
                .found
                .as_ref()?
                .sessions
                .iter()
                .find(|s| id(s.key) == target)?
                .key;
            match op {
                "end" => mrx_tmux::end::script(&key, &token),
                "rename" => mrx_tmux::end::rename(&key, name, &token)?,
                _ => return None,
            }
        };
        let rx = handle.exec(
            script.command,
            script.stdin,
            ExecLimits {
                bytes: 65536,
                time: Duration::from_secs(10),
            },
        );
        Some(Action(token, rx, op == "create"))
    }
}

fn label(model: &Pane, now: Instant) -> String {
    let Some(shown) = model.shown(now) else {
        return "Unknown".into();
    };
    let name = match shown.status {
        Status::NeedsInput(_) => "Needs input",
        Status::Working => "Working",
        Status::Idle => "Idle",
        Status::Done => "Done",
        Status::Error => "Error",
        Status::Unknown => "Unknown",
    };
    format!("{name}{}", if shown.guess { "?" } else { "" })
}

#[derive(Default)]
pub struct Direct {
    records: mrx_agent::program::Records,
    pane: Option<(mrx_core::Agent, Pane)>,
}
impl Direct {
    pub fn rows(&mut self, events: Vec<mrx_term::ProgramEvent>, now: Instant) -> Value {
        for event in events {
            if !self.records.apply(event) {
                continue;
            }
            let Some((agent, raw)) = self.records.raw() else {
                self.pane = None;
                continue;
            };
            if self.pane.as_ref().is_some_and(|(a, _)| *a != agent) {
                self.pane = None
            }
            let (_, model) = self.pane.get_or_insert_with(|| (agent, Pane::new(agent)));
            model.update(Some(raw), 0, now);
        }
        let Some((agent, model)) = &self.pane else {
            return json!([]);
        };
        json!([[
            "shell",
            "",
            "",
            [[0, format!("{agent:?}"), label(model, now)]]
        ]])
    }
    pub fn typed(&mut self) {
        if let Some((_, model)) = &mut self.pane {
            model.typed(Instant::now())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_alerts_exclude_messages_and_clear_at_prompt() {
        let mut d = Direct::default();
        let now = Instant::now();
        let mut term = crate::terminal(false);
        let mut report = |state: &str| {
            term.feed(
                format!("\x1b]7501;app=codex:state={state}:message=cHJpdmF0ZQ==\x07").as_bytes(),
            );
            term.take_programs()
        };
        assert_eq!(
            d.rows(report("blocked"), now),
            json!([["shell", "", "", [[0, "Codex", "Needs input"]]]])
        );
        assert_eq!(d.rows(report("done"), now)[0][3][0][2], "Done");
        assert_eq!(
            d.rows(vec![], now + Duration::from_secs(6))[0][3][0][2],
            "Done"
        );
        assert_eq!(
            d.rows(
                vec![mrx_term::ProgramEvent::Prompt],
                now + Duration::from_secs(7)
            ),
            json!([])
        );
    }
}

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
            self.rows = match &result {
                Some(found) => Value::Array(
                    found
                        .sessions
                        .iter()
                        .map(|session| {
                            let mut details = vec![if session.windows == 1 {
                                "1 window".into()
                            } else {
                                format!("{} windows", session.windows)
                            }];
                            for pane in &session.panes {
                                if let Some(agent) = pane.agent {
                                    let mut model = Pane::new(agent);
                                    model.update(pane.raw.clone(), found.server_now, now);
                                    let state = model
                                        .shown(now)
                                        .map(|s| {
                                            let name = match s.status {
                                                Status::NeedsInput(_) => "Needs input",
                                                Status::Working => "Working",
                                                Status::Idle => "Idle",
                                                Status::Error => "Error",
                                                Status::Done => "Done",
                                                Status::Unknown => "Unknown",
                                            };
                                            format!("{name}{}", if s.guess { "?" } else { "" })
                                        })
                                        .unwrap_or_else(|| "Unknown".into());
                                    details.push(format!("{agent:?} · {state}"));
                                }
                            }
                            json!([
                                id(session.key),
                                session.name.chars().map(visible).collect::<String>(),
                                details.join("  ·  ")
                            ])
                        })
                        .collect(),
                ),
                None => json!("tmux unavailable"),
            };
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

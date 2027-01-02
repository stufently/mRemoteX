//! Android owns views and the document picker. Only this module starts SSH sessions.
#[cfg(unix)]
mod files;
mod import;
mod sessions;

use mrx_core::HostRecord;
use mrx_ssh::*;
use mrx_store::{
    DataFile, Disk, RealDisk, finish, known_hosts_from_json, known_hosts_to_json, replace,
};
use mrx_term::{
    GridSize, InputMode, KeyPress, MouseAction, MouseEvent, MouseMode, TerminalModel, encode_key,
    encode_mouse, encode_paste,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CString, c_char},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::Duration,
};
use tokio::{
    runtime::{Builder, Handle},
    sync::oneshot,
};

struct Trust(PathBuf);
impl KnownHostsFile for Trust {
    fn save(&self, records: &[HostRecord]) -> Result<(), SaveKeysError> {
        known_hosts_to_json(records)
            .and_then(|bytes| replace(&mut RealDisk::new(&self.0), DataFile::KnownHosts, &bytes))
            .map_err(|_| SaveKeysError::Failed("Cannot save host keys".into()))
    }
}
fn trust(dir: &str) -> Option<HostKeyStore> {
    let mut disk = RealDisk::new(dir);
    let file = DataFile::KnownHosts;
    finish(&mut disk, file).ok()?;
    let records = match disk.read(file.name()).ok()? {
        Some(bytes) => known_hosts_from_json(&bytes).ok()?,
        None => vec![],
    };
    HostKeyStore::new(records, Arc::new(Trust(dir.into()))).ok()
}

type Question = (String, oneshot::Sender<bool>);
type Challenge = (Value, oneshot::Sender<Option<Vec<SecretString>>>);
struct View {
    direct: sessions::Direct,
    challenge: Option<Challenge>,
    retry: bool,
    watching: bool,
    choosing: bool,
    term: TerminalModel,
    dirty: bool,
    status: String,
    question: Option<Question>,
    picker: Option<sessions::Picker>,
    first: Option<mrx_tmux::attach::FirstLine>,
    /// What the login still wanted when it was cancelled.
    wanted: Option<&'static str>,
    /// Lines of a swipe that do not make a notch of the wheel yet.
    swiped: i32,
}
#[derive(Clone)]
struct Sink(Arc<Mutex<View>>);
impl HostKeyPrompt for Sink {
    fn ask(&self, q: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (tx, rx) = oneshot::channel();
        self.0.lock().unwrap().question = Some((format!("{}\n{}", q.algorithm, q.fingerprint), tx));
        rx
    }
}
/// Never echo the server's prompts into status messages or notifications.
impl LoginPrompt for Sink {
    fn ask(&self, question: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        let mut view = self.0.lock().unwrap();
        let fields = match &question {
            LoginQuestion::Server {
                name,
                instructions,
                prompts,
                ..
            } => {
                json!({"title":format!("{name}\n{instructions}"),"fields":prompts.iter().map(|p|&p.text).collect::<Vec<_>>()})
            }
            LoginQuestion::Password { retry: false, .. } => {
                json!({"fields":["Additional password"]})
            }
            LoginQuestion::Passphrase { .. } | LoginQuestion::Password { retry: true, .. } => {
                view.wanted = Some(if matches!(question, LoginQuestion::Passphrase { .. }) {
                    "the passphrase of the private key is missing or wrong"
                } else {
                    "the server refused the password"
                });
                return NoLogin.ask(question);
            }
        };
        let (tx, rx) = oneshot::channel();
        view.challenge = Some((fields, tx));
        rx
    }
}
impl SessionSink for Sink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut v = self.0.lock().unwrap();
        v.dirty = true;
        if let Some(first) = &mut v.first {
            let Some((_, tail)) = first.feed(bytes) else {
                return vec![];
            };
            v.first = None;
            return v.term.feed(&tail);
        }
        v.term.feed(bytes)
    }
    fn on_event(&mut self, event: SessionEvent) {
        let mut v = self.0.lock().unwrap();
        v.question = None;
        v.challenge = None;
        v.retry = matches!(
            event,
            SessionEvent::Failed(
                SshError::ConnectionLost | SshError::Network(_) | SshError::ConnectTimeout
            )
        );
        v.choosing = false;
        v.status = match event {
            SessionEvent::LoggedIn | SessionEvent::Exited { .. } => {
                v.choosing = true;
                v.picker.get_or_insert_default();
                v.first = None;
                "Sessions".into()
            }
            SessionEvent::Connected => "Connected".into(),
            SessionEvent::Closed { .. } => "Closed".into(),
            SessionEvent::Failed(SshError::LoginCancelled) if v.wanted.is_some() => {
                format!("Disconnected · {}", v.wanted.unwrap_or_default())
            }
            SessionEvent::Failed(error) => format!("Disconnected · {error}"),
        };
    }
}
struct Tab {
    handle: SessionHandle,
    sink: Sink,
}
struct App {
    rt: Handle,
    keys: Arc<HostKeyStore>,
    tabs: HashMap<i64, Tab>,
}
static APP: Mutex<Option<App>> = Mutex::new(None);
fn runtime() -> Option<Handle> {
    static RT: OnceLock<Handle> = OnceLock::new();
    if let Some(rt) = RT.get() {
        return Some(rt.clone());
    }
    let rt = Builder::new_current_thread().enable_all().build().ok()?;
    let handle = rt.handle().clone();
    std::thread::Builder::new()
        .name("ssh".into())
        .spawn(move || rt.block_on(std::future::pending::<()>()))
        .ok()?;
    RT.set(handle.clone()).ok()?;
    Some(handle)
}

fn terminal(tmux: bool) -> TerminalModel {
    let programs = if tmux {
        mrx_term::Programs::Drop
    } else {
        mrx_term::Programs::Answer
    };
    TerminalModel::new(
        GridSize::new(80, 24),
        10000,
        mrx_term::Offers {
            programs,
            ..Default::default()
        },
    )
}

fn screen(term: &TerminalModel) -> Value {
    let screen = term.screen();
    let rgb = |mrx_term::Rgb(r, g, b)| i32::from_be_bytes([255, r, g, b]);
    let mut runs = Vec::new();
    for (row, line) in screen.lines.iter().enumerate() {
        for run in line {
            let s = &run.style;
            runs.push(json!([
                row,
                run.col,
                run.width,
                run.text,
                rgb(s.fg),
                rgb(s.bg),
                s.bold,
                s.underline,
                s.italic,
                s.strikethrough,
                s.selected
            ]));
        }
    }
    json!({"runs":runs,"cursor":screen.cursor})
}

/// How many lines of a swipe are one notch of a wheel.
const NOTCH: i32 = 3;
/// A swipe for the program, as the wheel on the desktop. `None`: the history scrolls instead.
fn swipe(lines: i32, rest: &mut i32, cell: (u16, u16), mode: InputMode) -> Option<Vec<u8>> {
    if mode.mouse != MouseMode::Off {
        let total = *rest + lines;
        *rest = total % NOTCH;
        let event = MouseEvent {
            action: if total > 0 {
                MouseAction::WheelUp
            } else {
                MouseAction::WheelDown
            },
            col: cell.0,
            row: cell.1,
            shift: false,
            alt: false,
            ctrl: false,
        };
        let bytes = encode_mouse(&event, mode).unwrap_or_default();
        return Some(bytes.repeat((total / NOTCH).unsigned_abs() as usize));
    }
    *rest = 0;
    if !mode.alternate_scroll {
        return None;
    }
    let press = KeyPress {
        key: if lines > 0 { "up" } else { "down" },
        key_char: None,
        ctrl: false,
        alt: false,
        shift: false,
    };
    Some(encode_key(&press, mode)?.repeat(lines.unsigned_abs() as usize))
}

fn dispatch(mut a: Value, data: &[u8]) -> Option<Value> {
    let op = a[0].as_str()?.to_owned();
    if op == "import" {
        let Value::String(password) = a[1].take() else {
            return None;
        };
        return import::profiles(data, password);
    }
    if op == "validate" {
        return Some(json!({"host":mrx_core::clean_host(a[1].as_str()?)?}));
    }
    // A panic in one tab must not take the others with it.
    let mut guard = APP.lock().unwrap_or_else(PoisonError::into_inner);
    if op == "init" {
        if guard.is_none() {
            *guard = Some(App {
                rt: runtime()?,
                keys: Arc::new(trust(a[1].as_str()?)?),
                tabs: HashMap::new(),
            })
        }
        return Some(json!({}));
    }
    let app = guard.as_mut()?;
    let id = a[1].as_i64()?;
    if op == "open" {
        let host = mrx_core::clean_host(a[2].as_str()?)?;
        let port = u16::try_from(a[3].as_u64()?).ok()?;
        let user = a[4].as_str()?.to_owned();
        let password = match a[5].take() {
            Value::String(s) => s,
            _ => return None,
        };
        let auth = if a[6] == true {
            #[cfg(target_os = "android")]
            {
                if data.is_empty() || data.len() > 1024 * 1024 {
                    return None;
                }
                AuthMethod::KeyDocument {
                    file: std::str::from_utf8(data)
                        .ok()?
                        .trim_start_matches('\u{feff}')
                        .to_owned()
                        .into(),
                    passphrase: Some(password.into()),
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                return None;
            }
        } else {
            AuthMethod::Password(Some(password.into()))
        };
        let keep = a[7].as_u64()?;
        let request = ConnectRequest {
            host,
            port,
            user,
            auth,
            size: PtySize { cols: 80, rows: 24 },
            timeouts: Timeouts::default(),
            keepalive: (keep > 0).then(|| Duration::from_secs(keep.min(86400))),
            begin: if a[8] == true {
                Begin::Wait
            } else {
                Begin::Shell
            },
        };
        let sink = Sink(Arc::new(Mutex::new(View {
            direct: Default::default(),
            term: terminal(a[8] == true),
            dirty: true,
            status: "Connecting…".into(),
            question: None,
            picker: None,
            first: None,
            challenge: None,
            retry: false,
            watching: a[8] == true,
            choosing: false,
            wanted: None,
            swiped: 0,
        })));
        let handle = spawn_session(
            &app.rt,
            request,
            app.keys.clone(),
            Arc::new(sink.clone()),
            Arc::new(sink.clone()),
            Box::new(sink.clone()),
        );
        if let Some(old) = app.tabs.insert(id, Tab { handle, sink }) {
            old.handle.close()
        }
        return Some(json!({}));
    }
    if op == "close" {
        app.tabs.remove(&id)?.handle.close();
        return Some(json!({}));
    }
    let tab = app.tabs.get(&id)?;
    #[cfg(unix)]
    if op == "files" {
        let handle = tab.handle.clone();
        drop(guard);
        return files::run(&handle, &a);
    }
    let mut v = tab.sink.0.lock().ok()?;
    if op == "manage" {
        let job = v.picker.as_ref()?.manage(
            &tab.handle,
            a[2].as_str()?,
            a[3].as_str()?,
            a[4].as_str()?,
        )?;
        drop(v);
        drop(guard);
        return job.wait().then(|| json!({}));
    }
    match op.as_str() {
        "frame" | "watch" => {
            let mut frame = json!({"status":v.status,"retry":v.retry,"challenge":v.challenge.as_ref().map(|p|&p.0),"question":v.question.as_ref().map(|q|&q.0)});
            if v.watching && matches!(v.status.as_str(), "Connected" | "Sessions") {
                let rows = v.picker.get_or_insert_default().update(&tab.handle);
                if v.choosing {
                    frame["sessions"] = rows.clone();
                }
                if op == "watch" {
                    frame["agents"] = rows;
                }
            }
            if op == "watch" {
                if !v.watching && v.status == "Connected" {
                    let events = v.term.take_programs();
                    frame["agents"] = v.direct.rows(events, std::time::Instant::now());
                }
                return Some(frame);
            }
            if v.dirty {
                frame["screen"] = screen(&v.term);
                v.dirty = false
            } else {
                // Nothing has changed since the last frame, so the size stays.
                v.term.free_unused();
            }
            return Some(frame);
        }
        "start" => {
            if !v.choosing {
                return None;
            }
            let (program, first) = v.picker.as_ref()?.start(a[2].as_str()?)?;
            v.first = first;
            if a[2] == "" {
                v.watching = false;
                v.term.set_programs(mrx_term::Programs::Answer);
            }
            v.choosing = false;
            v.status = "Starting…".into();
            tab.handle.start(program);
        }
        "answer" => {
            let (_, tx) = v.challenge.take()?;
            let _ = tx.send(a[2].as_array().map(|values| {
                values
                    .iter()
                    .map(|s| SecretString::from(s.as_str().unwrap_or_default().to_owned()))
                    .collect()
            }));
        }
        "select" | "extend" => {
            let col = u16::try_from(a[2].as_u64()?).ok()?;
            let row = u16::try_from(a[3].as_u64()?).ok()?;
            if op == "select" {
                v.term
                    .select(col, row, false, mrx_term::SelectionKind::Words)
            } else {
                v.term.extend_selection(col, row, true)
            }
        }
        "copy" => return Some(json!({"text":v.term.selected_text()})),
        "clear" => v.term.clear_selection(),
        "trust" => {
            let _ = v.question.take()?.1.send(a[2].as_bool()?);
        }
        "resize" => {
            let cols = a[2].as_u64()?.clamp(2, 500) as u16;
            let rows = a[3].as_u64()?.clamp(1, 250) as u16;
            v.term.resize(GridSize::new(cols, rows));
            tab.handle.resize(PtySize { cols, rows });
        }
        "scroll" => {
            let size = v.term.size();
            let limit = i64::from(size.rows);
            let lines = a[2].as_i64()?.clamp(-limit, limit) as i32;
            let cell = (
                a[3].as_u64()?.min(u64::from(size.cols) - 1) as u16,
                a[4].as_u64()?.min(u64::from(size.rows) - 1) as u16,
            );
            let mode = v.term.input_mode();
            let bytes = if v.status == "Connected" {
                swipe(lines, &mut v.swiped, cell, mode)
            } else {
                None
            };
            match bytes {
                Some(bytes) => tab.handle.send(bytes),
                None => v.term.scroll_lines(lines),
            }
        }
        "text" | "key" | "paste" if v.status == "Connected" => {
            let text = a[2].as_str()?;
            let mode = v.term.input_mode();
            let bytes = match op.as_str() {
                "paste" => encode_paste(text, mode),
                "key" => encode_key(
                    &KeyPress {
                        key: text,
                        key_char: None,
                        ctrl: a[3] == true,
                        alt: false,
                        shift: a[4] == true,
                    },
                    mode,
                )?,
                _ => text.as_bytes().to_vec(),
            };
            v.direct.typed();
            v.term.scroll_to_bottom();
            tab.handle.send(bytes)
        }
        _ => return None,
    }
    v.dirty = true;
    Some(json!({}))
}

// The JNI adapter owns both arrays for this call and returns each result to mrx_free once.
#[unsafe(no_mangle)]
unsafe extern "C" fn mrx_call(
    input: *const u8,
    len: usize,
    extra: *const u8,
    size: usize,
) -> *mut c_char {
    let reply = std::panic::catch_unwind(|| {
        let bytes = unsafe { std::slice::from_raw_parts(input, len) };
        let data = if size == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(extra, size) }
        };
        dispatch(serde_json::from_slice(bytes).ok()?, data)
    })
    .ok()
    .flatten()
    .unwrap_or(json!({"error":true}));
    CString::new(reply.to_string()).unwrap().into_raw()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mrx_free(ptr: *mut c_char) {
    drop(unsafe { CString::from_raw(ptr) });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In tmux the phone has no history of its own: a swipe that only moved it did nothing.
    #[test]
    fn a_swipe_goes_to_the_program_that_wants_it() {
        for (what, output, lines, expected, rest) in [
            ("shell", "", 4, None, 0),
            ("less", "\x1b[?1049h", -2, Some("\x1b[B\x1b[B"), 0),
            (
                "tmux",
                "\x1b[?1049h\x1b[?1000h\x1b[?1006h",
                4,
                Some("\x1b[<64;3;5M"),
                1,
            ),
            (
                "tmux, too short",
                "\x1b[?1000h\x1b[?1006h",
                -2,
                Some(""),
                -2,
            ),
        ] {
            let mut term = TerminalModel::new(GridSize::new(80, 24), 100, Default::default());
            term.feed(output.as_bytes());
            let mut left = 0;
            let bytes = swipe(lines, &mut left, (2, 4), term.input_mode());
            assert_eq!(bytes.as_deref(), expected.map(str::as_bytes), "{what}");
            assert_eq!(left, rest, "{what}");
        }
    }

    /// Nobody cancels a login on the phone: "cancelled" hid a wrong password.
    #[test]
    fn a_refused_password_is_named() {
        let mut sink = Sink(Arc::new(Mutex::new(View {
            direct: Default::default(),
            term: TerminalModel::new(GridSize::new(80, 24), 100, Default::default()),
            dirty: false,
            status: String::new(),
            question: None,
            picker: None,
            first: None,
            challenge: None,
            retry: false,
            watching: false,
            choosing: false,
            wanted: None,
            swiped: 0,
        })));
        drop(LoginPrompt::ask(
            &sink,
            LoginQuestion::Password {
                host: HostId::new("example.org", 22),
                user: "tester".into(),
                retry: true,
            },
        ));
        sink.on_event(SessionEvent::Failed(SshError::LoginCancelled));
        let status = sink.0.lock().unwrap().status.clone();
        assert_eq!(status, "Disconnected · the server refused the password");
    }
}

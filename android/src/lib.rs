//! Android owns views and the document picker. Only this module starts SSH sessions.
mod import;
mod sessions;

use mrx_core::HostRecord;
use mrx_ssh::*;
use mrx_store::{
    DataFile, Disk, RealDisk, finish, known_hosts_from_json, known_hosts_to_json, replace,
};
use mrx_term::{GridSize, KeyPress, TerminalModel, encode_key, encode_paste};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CString, c_char},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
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
struct View {
    term: TerminalModel,
    dirty: bool,
    status: String,
    question: Option<Question>,
    picker: Option<sessions::Picker>,
    first: Option<mrx_tmux::attach::FirstLine>,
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
        v.picker = None;
        v.status = match event {
            SessionEvent::LoggedIn | SessionEvent::Exited { .. } => {
                v.picker = Some(sessions::Picker::default());
                v.first = None;
                "Sessions".into()
            }
            SessionEvent::Connected => "Connected".into(),
            SessionEvent::Closed { .. } => "Closed".into(),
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
                s.strikethrough
            ]));
        }
    }
    json!({"runs":runs,"cursor":screen.cursor})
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
    let mut guard = APP.lock().ok()?;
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
        let auth = if let Some(fd) = a[6].as_i64() {
            #[cfg(target_os = "android")]
            {
                use std::os::fd::BorrowedFd;
                // The picker holds its descriptor until this synchronous JNI call returns.
                let fd = i32::try_from(fd).ok()?;
                if fd < 0 {
                    return None;
                }
                let borrowed = unsafe { BorrowedFd::borrow_raw(fd) };
                AuthMethod::KeyDocument {
                    file: borrowed.try_clone_to_owned().ok()?.into(),
                    passphrase: Some(password.into()),
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                let _ = fd;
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
            term: TerminalModel::new(GridSize::new(80, 24), 10000, Default::default()),
            dirty: true,
            status: "Connecting…".into(),
            question: None,
            picker: None,
            first: None,
        })));
        let handle = spawn_session(
            &app.rt,
            request,
            app.keys.clone(),
            Arc::new(sink.clone()),
            Arc::new(NoLogin),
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
    let mut v = tab.sink.0.lock().ok()?;
    match op.as_str() {
        "frame" => {
            let mut frame = json!({"status":v.status,"question":v.question.as_ref().map(|q|&q.0)});
            if let Some(picker) = &mut v.picker {
                frame["sessions"] = picker.update(&tab.handle);
            }
            if v.dirty {
                frame["screen"] = screen(&v.term);
                v.dirty = false
            }
            return Some(frame);
        }
        "start" => {
            let (program, first) = v.picker.as_ref()?.start(a[2].as_str()?)?;
            v.first = first;
            v.picker = None;
            v.status = "Starting…".into();
            tab.handle.start(program);
        }
        "trust" => {
            let _ = v.question.take()?.1.send(a[2].as_bool()?);
        }
        "resize" => {
            let cols = a[2].as_u64()?.clamp(2, 500) as u16;
            let rows = a[3].as_u64()?.clamp(1, 250) as u16;
            v.term.resize(GridSize::new(cols, rows));
            tab.handle.resize(PtySize { cols, rows });
        }
        "scroll" => v
            .term
            .scroll_lines(a[2].as_i64()?.clamp(-10000, 10000) as i32),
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
                        shift: false,
                    },
                    mode,
                )?,
                _ => text.as_bytes().to_vec(),
            };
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

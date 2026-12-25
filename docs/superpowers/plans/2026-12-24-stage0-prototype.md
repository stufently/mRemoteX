# Этап 0: прототип и проверка стека. План реализации

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ZIP для Windows с настоящими SSH-вкладками, по которому владелец решает, остаётся ли стек GPUI: память, поток вывода, кириллица, масштаб.

**Architecture:** Три crate. `mrx-term` хранит модель терминала и кодирует ввод, `mrx-ssh` держит соединение, `mrx-app` рисует окно. Первые два не знают про GUI и проверяются на Linux. Вывод сервера разбирается прямо в задаче, которая читает канал: пока терминал не успевает, чтение ждёт, и память не растёт.

**Tech Stack:** Rust 1.100.1 (edition 2024), gpui-kit 1.1.0, alacritty_terminal 0.26.0, russh 0.67.1, Tokio, GitHub Actions, Docker.

**Spec:** `docs/superpowers/specs/2026-12-24-mremotex-v1-design.md` (разделы 2, 3, 5, 6, 11, 12, 13)

## Global Constraints

- Windows 10 и 11, x64. Без Electron и WebView.
- Лицензия MIT. Зависимости: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0. Другие разрешительные лицензии (например, Unicode-3.0 у `icu_segmenter` внутри GPUI) исполнитель проверяет и добавляет в `deny.toml` с пояснением. GPL, LGPL, AGPL и неизвестная лицензия: остановиться и доложить. Проверка в CI.
- Код, тестовые файлы и иконки mRemoteNG, muxel и Oryxis не копировать. Из MyXterm (Apache-2.0) и agterm (MIT) можно с указанием авторства.
- Свой SSH-протокол и свой разбор терминала не писать.
- Интерфейс на английском, все строки в `crates/mrx-app/src/strings.rs`.
- Секреты не попадают в журналы, `Debug`, тексты ошибок и паник.
- 10 вкладок по 120 столбцов с прокруткой 10 000 строк: не больше 500 МБ Private Bytes.
- На хост разработки ничего не ставить: сборка и тесты в Docker под текущим пользователем.
- Коммиты: до 50 символов, imperative, без подписей и атрибуции.

## Review Focus

1. Символ UTF-8 разрезан между двумя пакетами SSH: кириллица не превращается в «�» (задача 2).
2. Окно сжато почти до нуля: терминал остаётся не меньше 2×1, программа не падает (задача 2).
3. Русская раскладка: Ctrl+C всё равно прерывает программу (задача 3).
4. Сервер закрыл соединение посреди вывода: последние байты видны, вкладка сообщает о закрытии (задача 5).
5. Неверная парольная фраза ключа: понятная ошибка, фраза в ней не встречается (задача 5).

## Файлы

| Путь | Ответственность |
|---|---|
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml` | workspace, версии, лицензии |
| `crates/mrx-term/src/model.rs` | `TerminalModel`: байты, размер, прокрутка |
| `crates/mrx-term/src/screen.rs` | `Screen`: снимок видимой части для рисования |
| `crates/mrx-term/src/input.rs` | клавиши и вставка в байты |
| `crates/mrx-term/src/stream.rs`, `crates/mrx-ssh/src/{transport,shell,error}.rs` | появились по ходу работы: подготовка вывода для разбора; TCP и обмен ключами, shell в PTY, тексты ошибок |
| `crates/mrx-ssh/src/hostkey.rs` | хранилище и проверка ключей серверов |
| `crates/mrx-ssh/src/auth.rs` | вход: ключ, пароль, keyboard-interactive |
| `crates/mrx-ssh/src/session.rs` | соединение, PTY, чтение и запись |
| `crates/mrx-app/src/{main,strings,terminal_view,connect_form,tabs,memory}.rs` | окно |
| `crates/mrx-app/src/{main_window,session_tab,host_keys,load_test,system,fatal}.rs` и одноимённые папки | появились по ходу работы: главное окно, вкладка с сессией, вопросы о ключах серверов, нагрузочный тест, сведения о системе, сообщения о сбоях |
| `tests/fixture/` | контейнер с sshd и tmux |
| `scripts/test-linux.sh` | все проверки, которые идут на Linux |
| `.github/workflows/ci.yml` | Linux, Windows, ZIP |

---

### Task 1: Workspace, CI и пустое окно

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `.gitignore`, `LICENSE`, `AGENTS.md`, `CLAUDE.md`, `CHANGELOG.md`, `scripts/test-linux.sh`, `.github/workflows/ci.yml`
- Create: `crates/mrx-term/{Cargo.toml,src/lib.rs}`, `crates/mrx-ssh/{Cargo.toml,src/lib.rs}`, `crates/mrx-app/{Cargo.toml,src/main.rs,src/strings.rs}`

**Interfaces:**
- Produces: команда `scripts/test-linux.sh`; артефакт CI `mRemoteX-windows-x64.zip` с `mRemoteX.exe` и `LICENSE`.

- [ ] **Step 1: Workspace.** `rust-toolchain.toml`: channel `1.100.1`, components rustfmt и clippy. Версии зависимостей в `[workspace.dependencies]` точные (`=`): `gpui-kit = "=1.1.0"`, `alacritty_terminal = "=0.26.0"`, `russh = "=0.67.1"`. Профиль release: `lto = "thin"`, `strip = true`. Имя бинарника `mRemoteX`, в release `windows_subsystem = "windows"`.
- [ ] **Step 2: Окно.** По примеру из `gpui-kit/src/lib.rs`: `gpui_kit::application().with_assets(Assets)`, `gpui_kit::init`, `gpui_kit::open_window` с заголовком `mRemoteX` и размером 1200×800. Из `strings.rs` выводится `No connection`.
- [ ] **Step 3: `scripts/test-linux.sh`.** Запускает в `rust:1.100.1-trixie` под `--user "$(id -u):$(id -g)"`, с `CARGO_HOME` и `CARGO_TARGET_DIR` внутри игнорируемого `target/`: `cargo fmt --all --check`, затем `clippy --all-targets --locked -- -D warnings` и `test --locked` для `mrx-term` и `mrx-ssh`. `mrx-app` на Linux не собирается: ему нужны системные библиотеки GUI.
- [ ] **Step 4: CI.** Actions закреплены по SHA с версией в комментарии: checkout v7.0.1, upload-artifact v7.0.2, rust-cache v2.9.3. `permissions: contents: read`. Задания: `linux` (`scripts/test-linux.sh`), `windows` (`windows-2025`: clippy и test для всего workspace с `--locked`, `build --release --locked`, ZIP), `licenses` (cargo-deny по правилу из Global Constraints).
- [ ] **Step 5: Документы.** `AGENTS.md` до 150 строк: назначение, карта crate, команды проверки, запреты из Global Constraints, ссылки на спеку и план. `CLAUDE.md`: одна строка со ссылкой на `AGENTS.md`. `LICENSE`: MIT.
- [ ] **Step 6: Проверка.** Run: `scripts/test-linux.sh`. Expected: exit 0. После push все три задания CI зелёные, ZIP скачивается, внутри `mRemoteX.exe`.
- [ ] **Step 7: Commit.** `git commit -m "Add workspace, CI and empty window"`

Если `gpui-kit` не собирается на Windows или cargo-deny находит GPL в дереве зависимостей: остановиться и доложить. Стек молча не менять.

### Task 2: Модель терминала

**Files:**
- Create: `crates/mrx-term/src/model.rs`, `crates/mrx-term/src/screen.rs`
- Test: `crates/mrx-term/tests/model.rs`

**Interfaces:**
- Produces:

```rust
pub struct GridSize { pub cols: u16, pub rows: u16 }
impl GridSize { pub fn new(cols: u16, rows: u16) -> Self } // не меньше 2×1
pub struct TerminalModel { /* Term, Processor, накопитель событий */ }
impl TerminalModel {
    pub fn new(size: GridSize, scrollback: usize) -> Self;
    /// Разбирает вывод. Возвращает байты, которые надо отправить серверу.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8>;
    pub fn resize(&mut self, size: GridSize);
    pub fn size(&self) -> GridSize;
    pub fn scroll_lines(&mut self, delta: i32); // > 0: к старым строкам
    pub fn history_len(&self) -> usize;
    pub fn title(&self) -> Option<&str>;
    pub fn input_mode(&self) -> InputMode;
    pub fn screen(&self) -> Screen;
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct InputMode { pub app_cursor: bool, pub bracketed_paste: bool }
pub struct Rgb(pub u8, pub u8, pub u8);
pub struct RunStyle { pub fg: Rgb, pub bg: Rgb, pub bold: bool, pub italic: bool, pub underline: bool }
/// Соседние ячейки одного стиля. Широкий символ занимает width = 2 и идёт отдельным run.
pub struct Run { pub col: u16, pub width: u16, pub text: String, pub style: RunStyle }
pub struct Screen { pub size: GridSize, pub lines: Vec<Vec<Run>>, pub cursor: Option<(u16, u16)> } // (col, row)
impl Screen { pub fn line_text(&self, row: u16) -> String } // без пробелов справа
```

- [ ] **Step 1: Падающие тесты**

```rust
fn term() -> TerminalModel { TerminalModel::new(GridSize::new(80, 24), 10_000) }

#[test] fn utf8_split_between_chunks() {
    let mut t = term(); let b = "Привет".as_bytes();
    for x in b { t.feed(&[*x]); }
    assert_eq!(t.screen().line_text(0), "Привет");
}
#[test] fn tiny_size_is_clamped() {
    let mut t = term(); t.feed(b"hello"); t.resize(GridSize::new(0, 0));
    assert_eq!((t.size().cols, t.size().rows), (2, 1)); t.feed("я漢".as_bytes()); t.screen();
}
#[test] fn device_attributes_are_answered() { assert!(term().feed(b"\x1b[c").starts_with(b"\x1b[?")); }
#[test] fn background_query_is_answered() { assert!(term().feed(b"\x1b]11;?\x07").starts_with(b"\x1b]11;rgb:")); }
#[test] fn scrollback_is_limited() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 100);
    for i in 0..1000 { t.feed(format!("{i}\r\n").as_bytes()); }
    assert_eq!(t.history_len(), 100);
}
#[test] fn alternate_screen_restores_text() {
    let mut t = term(); t.feed(b"before\x1b[?1049h\x1b[2Jvim\x1b[?1049l");
    assert_eq!(t.screen().line_text(0), "before");
}
#[test] fn truecolor_and_inverse() {
    let mut t = term(); t.feed(b"\x1b[38;2;1;2;3mA\x1b[7mB");
    let s = t.screen(); assert_eq!(s.lines[0][0].style.fg, Rgb(1, 2, 3)); assert_eq!(s.lines[0][1].style.bg, Rgb(1, 2, 3));
}
#[test] fn wide_char_is_its_own_run() {
    let mut t = term(); t.feed("a漢b".as_bytes()); let l = &t.screen().lines[0];
    assert_eq!((l[1].col, l[1].width, l[1].text.as_str()), (1, 2, "漢")); assert_eq!(l[2].col, 3);
}
#[test] fn bracketed_paste_mode_is_reported() {
    let mut t = term(); t.feed(b"\x1b[?2004h"); assert!(t.input_mode().bracketed_paste);
}
```

Плюс модульный тест в `model.rs`, `osc52_emits_no_clipboard_events`: накопитель записывает все события; после `ESC]52;c;aGk=BEL` и `ESC]52;c;?BEL` в нём нет ни `ClipboardStore`, ни `ClipboardLoad`.

- [ ] **Step 2:** Run: `scripts/test-linux.sh`. Expected: FAIL, типы не определены.
- [ ] **Step 3: Реализация** (`Config::osc52 = Osc52::Disabled`) поверх `Term` и `vte::ansi::Processor` из `alacritty_terminal`. `EventListener` складывает события в общий накопитель: `PtyWrite` и ответы на `ColorRequest` возвращает `feed`, `Title` запоминается, остальное отбрасывается. Одна тёмная палитра; inverse разрешается при построении `Run`. Пустые ячейки со стандартным фоном в конце строки в `Run` не попадают.
- [ ] **Step 4:** Run: `scripts/test-linux.sh`. Expected: PASS.
- [ ] **Step 5: Commit.** `git commit -m "Add terminal model"`

### Task 3: Кодирование ввода

**Files:**
- Create: `crates/mrx-term/src/input.rs`
- Test: `crates/mrx-term/tests/input.rs`

**Interfaces:**
- Consumes: `InputMode` из задачи 2.
- Produces:

```rust
pub struct KeyPress<'a> {
    pub key: &'a str,              // имя из gpui Keystroke::key: "c", "enter", "up", "f5"
    pub key_char: Option<&'a str>, // набранный символ
    pub ctrl: bool, pub alt: bool, pub shift: bool,
}
/// None: обычный символ, он придёт через ввод текста (IME).
pub fn encode_key(key: &KeyPress<'_>, mode: InputMode) -> Option<Vec<u8>>;
/// \r\n и \n становятся \r. С bracketed paste текст обрамляется, ESC из него удаляется.
pub fn encode_paste(text: &str, mode: InputMode) -> Vec<u8>;
/// true: в тексте есть перевод строки, а bracketed paste выключен.
pub fn paste_needs_confirmation(text: &str, mode: InputMode) -> bool;
```

- [ ] **Step 1: Падающие тесты** (вспомогательная `k(key, ctrl, alt, shift)` ставит `key_char: None`)

```rust
#[test] fn control_keys() {
    let m = InputMode::default();
    assert_eq!(encode_key(&k("c", true, false, false), m), Some(vec![0x03]));
    assert_eq!(encode_key(&k("[", true, false, false), m), Some(vec![0x1b]));
    assert_eq!(encode_key(&k("space", true, false, false), m), Some(vec![0x00]));
}
#[test] fn ctrl_c_on_russian_layout() {
    let p = KeyPress { key: "c", key_char: Some("с"), ctrl: true, alt: false, shift: false };
    assert_eq!(encode_key(&p, InputMode::default()), Some(vec![0x03]));
}
#[test] fn altgr_text_is_not_a_shortcut() {
    let p = KeyPress { key: "q", key_char: Some("@"), ctrl: true, alt: true, shift: false };
    assert_eq!(encode_key(&p, InputMode::default()), None);
}
#[test] fn arrows_follow_cursor_mode() {
    let app = InputMode { app_cursor: true, ..Default::default() };
    assert_eq!(encode_key(&k("up", false, false, false), InputMode::default()), Some(b"\x1b[A".to_vec()));
    assert_eq!(encode_key(&k("up", false, false, false), app), Some(b"\x1bOA".to_vec()));
    assert_eq!(encode_key(&k("up", true, false, false), app), Some(b"\x1b[1;5A".to_vec()));
}
#[test] fn editing_keys() {
    let m = InputMode::default();
    for (key, want) in [("enter", "\r"), ("tab", "\t"), ("backspace", "\x7f"), ("escape", "\x1b"),
        ("delete", "\x1b[3~"), ("home", "\x1b[H"), ("end", "\x1b[F"), ("pageup", "\x1b[5~"),
        ("pagedown", "\x1b[6~"), ("insert", "\x1b[2~"), ("f1", "\x1bOP"), ("f5", "\x1b[15~"), ("f12", "\x1b[24~")] {
        assert_eq!(encode_key(&k(key, false, false, false), m), Some(want.as_bytes().to_vec()), "{key}");
    }
    assert_eq!(encode_key(&k("tab", false, false, true), m), Some(b"\x1b[Z".to_vec()));
}
#[test] fn plain_text_goes_through_ime() { assert_eq!(encode_key(&k("a", false, false, false), InputMode::default()), None); }
#[test] fn alt_letter_has_escape_prefix() { assert_eq!(encode_key(&k("b", false, true, false), InputMode::default()), Some(b"\x1bb".to_vec())); }
#[test] fn paste_cannot_break_out() {
    let m = InputMode { bracketed_paste: true, ..Default::default() };
    assert_eq!(encode_paste("a\r\nb\x1b[201~c", m), b"\x1b[200~a\rb[201~c\x1b[201~".to_vec());
    assert_eq!(encode_paste("a\nb", InputMode::default()), b"a\rb".to_vec());
}
#[test] fn multiline_paste_needs_confirmation() {
    let on = InputMode { bracketed_paste: true, ..Default::default() };
    for t in ["a\nb", "a\r", "ls\n"] { assert!(paste_needs_confirmation(t, InputMode::default())); assert!(!paste_needs_confirmation(t, on)); }
    assert!(!paste_needs_confirmation("ls", InputMode::default()));
}
```

- [ ] **Step 2:** Run: `scripts/test-linux.sh`. Expected: FAIL.
- [ ] **Step 3: Реализация** трёх функций. Модификаторы у стрелок, Home, End, Delete, PageUp/Down и F-клавиш по схеме xterm: `1 + shift + 2*alt + 4*ctrl`.
- [ ] **Step 4:** Run: `scripts/test-linux.sh`. Expected: PASS.
- [ ] **Step 5: Commit.** `git commit -m "Encode keyboard and paste input"`

### Task 4: Ключи серверов

**Files:**
- Create: `crates/mrx-ssh/src/hostkey.rs`
- Test: `crates/mrx-ssh/tests/hostkey.rs`

**Interfaces:**
- Produces:

```rust
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct HostId { /* host, port */ }
impl HostId { pub fn new(host: &str, port: u16) -> Self } // регистр и скобки IPv6 не важны
pub enum HostKeyStatus { Trusted, Unknown, Changed { old_fingerprint: String } }
pub struct HostKeyStore { /* путь, записи */ }
impl HostKeyStore {
    pub fn open(path: PathBuf) -> Result<Self, HostKeyError>; // нет файла: пусто; испорчен: ошибка
    pub fn check(&self, host: &HostId, key: &PublicKey) -> HostKeyStatus;
    pub fn trust(&self, host: &HostId, key: &PublicKey) -> Result<(), HostKeyError>; // отказ, если Changed
}
pub fn fingerprint(key: &PublicKey) -> String; // "SHA256:…", как у ssh-keygen -l
```

`PublicKey` это `russh::keys::PublicKey`. Файл: JSON, запись через временный файл рядом и rename.

- [ ] **Step 1: Падающие тесты:** `unknown_then_trusted_after_reopen`; `changed_key_is_reported_with_old_fingerprint`; `trust_refuses_to_replace_changed_key` (после отказа `check` по-прежнему `Changed`, файл не изменился); `other_key_type_for_known_host_is_changed`; `host_case_and_ipv6_brackets_match` (`Web-01` и `web-01`; `[::1]` и `::1`); `same_host_other_port_is_unknown`; `corrupt_file_is_an_error_not_empty`; `fingerprint_matches_ssh_keygen` (ключ и отпечаток, полученные `ssh-keygen`, лежат в тесте константами).
- [ ] **Step 2:** Run: `scripts/test-linux.sh`. Expected: FAIL.
- [ ] **Step 3: Реализация.** Внутри `Mutex`: одно хранилище общее для всех вкладок.
- [ ] **Step 4:** Run: `scripts/test-linux.sh`. Expected: PASS.
- [ ] **Step 5: Commit.** `git commit -m "Add host key store"`

Команды для замены изменившегося ключа в прототипе нет: соединение просто отклоняется. Она появится на этапе 1.

### Task 5: SSH-сессия

**Files:**
- Create: `crates/mrx-ssh/src/auth.rs`, `crates/mrx-ssh/src/session.rs`, `tests/fixture/Dockerfile`, `tests/fixture/compose.yml`
- Modify: `scripts/test-linux.sh`
- Test: `crates/mrx-ssh/tests/session.rs`, модульные тесты в `auth.rs`

**Interfaces:**
- Consumes: `HostId`, `HostKeyStore`, `HostKeyStatus`, `fingerprint` из задачи 4.
- Produces:

```rust
pub enum AuthMethod {
    Password(SecretString),
    KeyFile { path: PathBuf, passphrase: Option<SecretString> },
}
pub struct PtySize { pub cols: u16, pub rows: u16 }
pub struct ConnectRequest { pub host: String, pub port: u16, pub user: String, pub auth: AuthMethod, pub size: PtySize, pub timeouts: Timeouts }
pub struct Timeouts { pub tcp: Duration, pub handshake: Duration, pub auth: Duration } // Default: по 15 секунд
pub enum SessionEvent { Connected, Closed { exit_status: Option<u32> }, Failed(SshError) } // отмена через close(): Closed { None }
#[derive(Debug, thiserror::Error)]
pub enum SshError { ConnectTimeout, Network(String), HostKeyRejected,
    HostKeyChanged { old: String, new: String }, KeyFileUnreadable, WrongPassphrase,
    AuthFailed, UnsupportedPrompt, ConnectionLost, Protocol(String) }
pub trait SessionSink: Send + 'static {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8>; // возвращает ответ серверу
    fn on_event(&mut self, event: SessionEvent);      // Closed или Failed ровно один раз, последним
}
pub struct HostKeyQuestion { pub host: HostId, pub algorithm: String, pub fingerprint: String }
pub trait HostKeyPrompt: Send + Sync + 'static {
    fn ask(&self, question: HostKeyQuestion) -> tokio::sync::oneshot::Receiver<bool>;
}
pub fn spawn_session(rt: &tokio::runtime::Handle, request: ConnectRequest, keys: Arc<HostKeyStore>,
    prompt: Arc<dyn HostKeyPrompt>, sink: Box<dyn SessionSink>) -> SessionHandle;
#[derive(Clone)] pub struct SessionHandle { /* отправитель команд */ }
impl SessionHandle { pub fn send(&self, bytes: Vec<u8>); pub fn resize(&self, size: PtySize); pub fn close(&self); }
pub(crate) fn is_password_prompt(prompt: &str) -> bool;
```

`SecretString` из crate `secrecy`.

- [ ] **Step 1: Контейнер.** `ubuntu:26.04` с openssh-server, tmux, vim, htop. Пользователь `mrx`, вход по паролю и ключу. Ещё два sshd: порт 2223 только keyboard-interactive через PAM, порт 2224 оба способа. Журнал sshd доступен тестам через общий том только на чтение. `test-linux.sh` создаёт одноразовые ключи в `target/fixture` отдельным контейнером под `--user "$(id -u):$(id -g)"`. Всего восемь: OpenSSH ed25519, rsa, ecdsa, ed25519 с фразой; .ppk (`puttygen`) версии 2 и 3, каждая с фразой и без. Публичные ключи монтируются только на чтение, entrypoint копирует их в `authorized_keys` с владельцем `mrx` и правами 0600. Затем скрипт поднимает compose, ждёт healthcheck, запускает тесты с `--include-ignored` в той же сети и убирает контейнер через `trap`. Порты на хост не публикуются. Пароль стенда случайный и передаётся через env.
- [ ] **Step 2: Падающие тесты.** Интеграционные с `#[ignore = "needs tests/fixture"]`; без нужных env они падают, а не проходят молча:
  - `login_with_each_key_type`: все восемь ключей из шага 1; команда `echo o''k` (в эхе слова `ok` нет) даёт `ok`.
  - `login_with_password`, `login_with_keyboard_interactive_password` (порт 2223).
  - `wrong_password_fails_once`: порт 2224, sshd с password и keyboard-interactive сразу; `AuthFailed`, ровно одно завершающее событие, в журнале sshd ровно одна неудачная попытка с паролем.
  - `wrong_passphrase_is_clear_and_secret_free`: OpenSSH, .ppk версий 2 и 3, с неверной фразой и вовсе без неё; `WrongPassphrase`; фразы нет в `Display` и `Debug` ошибки.
  - `unknown_host_waits_for_answer`: до ответа попытки входа нет; ответ `false` даёт `HostKeyRejected`; ответ `true` сохраняет ключ, второе подключение не спрашивает.
  - `human_may_think_longer_than_timeout`: `handshake` = 1 секунда, ответ `true` через 3 секунды; вход успешен.
  - `close_cancels_every_phase`: TCP к молчащему адресу; открытый вопрос о ключе; сервер, который принял TCP и молчит. После `close()` везде `Closed` за секунду.
  - `changed_host_key_never_asks`: в хранилище заранее другой ключ; `HostKeyChanged`, `ask` не вызван, пароль не отправлен.
  - `resize_reaches_remote`: после `resize(100, 40)` команда `stty size` печатает `40 100`.
  - `server_close_keeps_last_output`: команда `printf 'la''st'; exit 3` (в эхе слова `last` нет) даёт `last`, затем `Closed { exit_status: Some(3) }`.
  - `close_ends_session`: после `close()` приходит `Closed` за 5 секунд.
  - Модульный `password_prompt_rules`: да для `Password: `, `mrx@host's password:`, `Пароль:`; нет для `Verification code:`, `One-time password (OATH):`, `New password:`, `Current password:`, `Password + token:` и пустой строки.
- [ ] **Step 3:** Run: `scripts/test-linux.sh`. Expected: FAIL, типы не определены.
- [ ] **Step 4: Реализация.**
  - Соединение ведёт одна задача с `select!` по трём событиям: работа, отмена (`CancellationToken` из `close()`), срок. Срок лежит в `watch<Option<Instant>>`: `check_server_key` перед вопросом человеку ставит `None`, после ответа `now + handshake`. Общий `timeout` вокруг `connect` не использовать: он оборвёт связь, пока человек сверяет отпечаток. `keepalive_interval` 30 секунд, `nodelay` включён.
  - `check_server_key` сам решает по `HostKeyStore`. Сертификат сервера вместо ключа отклоняется: `HostKeyRejected`.
  - Для RSA брать `best_supported_rsa_hash()`.
  - Пароль: сначала метод password; если сервер его не предлагает, keyboard-interactive. Пароль отправляется не больше одного раза за вход: если метод password его отверг, в keyboard-interactive он уже не подставляется. Автоответ только на единственный скрытый вопрос, где `is_password_prompt` истинно; иначе `UnsupportedPrompt`. Окно для одноразового кода и прочих вопросов появится на этапе 1; прототип с такими серверами не работает, и это сказано в инструкции владельцу. Пустой список вопросов подтверждается пустым ответом.
  - PTY `xterm-256color`, затем shell. Канал разделяется через `split()`: одна задача читает и вызывает `on_output` частями до 64 КБ, другая пишет команды. Поэтому Ctrl+C уходит даже во время потока.
  - Ответы из `on_output` идут в отдельную очередь до 64 КБ через `try_send`; лишние отбрасываются, чтение никогда их не ждёт. Ввод пользователя пишется раньше ответов. `close()` отменяет обе задачи, даже если запись ждёт сервер.
- [ ] **Step 5:** Run: `scripts/test-linux.sh`. Expected: PASS, в выводе видны и интеграционные тесты.
- [ ] **Step 6: Commit.** `git commit -m "Add SSH session"`

### Task 6: Поток вывода не съедает память

**Files:**
- Test: `crates/mrx-ssh/tests/flood_memory.rs` (один тест, замер памяти в своём процессе), `crates/mrx-ssh/tests/flood_input.rs`

**Interfaces:**
- Consumes: всё из задачи 5.

- [ ] **Step 1: Тесты:**
  - `slow_reader_stops_the_server`: приёмник спит 50 мс на каждый вызов, на сервере `yes`, 20 секунд. RSS теста (`/proc/self/status`, VmRSS) после пятой секунды растёт не больше чем на 32 МБ.
  - `ctrl_c_works_during_flood`: приёмник спит 5 мс; через 3 секунды отправлен `0x03`, затем `echo done-$((40+2))`; `done-42` приходит за 10 секунд.
  - `replies_do_not_block_reading`: сервер 5 секунд шлёт поток `ESC[c` и не читает ввод; чтение не останавливается, `close()` срабатывает за секунду.
- [ ] **Step 2:** Run: `scripts/test-linux.sh`. Expected: PASS. Очередь канала в russh 0.67.1 ограничена окном (`src/channels/queue.rs`, `Config::window_size` = 2 МБ), поэтому нового кода не ждём.
- [ ] **Step 3: Если Ctrl+C опаздывает,** уменьшить `window_size` до 256 КБ и повторить. Если растёт память, остановиться и доложить с замерами: вариант с правленой копией russh по образцу MyXterm решает владелец.
- [ ] **Step 4: Проверка самого теста.** Временно заменить чтение на неограниченную очередь: `slow_reader_stops_the_server` обязан упасть. Вернуть как было.
- [ ] **Step 5: Commit.** `git commit -m "Test output flood limits"`

### Task 7: Терминал в окне

**Files:**
- Create: `crates/mrx-app/src/terminal_view.rs`
- Test: модульные тесты в том же файле

**Interfaces:**
- Consumes: `TerminalModel`, `Screen`, `Run`, `GridSize`, `encode_key`, `encode_paste`, `KeyPress`; `SessionHandle`, `SessionSink`, `SessionEvent`, `PtySize`.
- Produces:

```rust
pub struct SharedTerminal { pub model: Mutex<TerminalModel>, pub dirty: AtomicBool }
/// Мост: разбирает вывод в SharedTerminal, события передаёт в окно.
pub struct ViewSink { /* Arc<SharedTerminal>, канал событий */ }
impl SessionSink for ViewSink { .. }
pub struct TerminalView { /* Arc<SharedTerminal>, SessionHandle, FocusHandle, набираемый текст IME */ }
impl TerminalView { pub fn new(shared: Arc<SharedTerminal>, session: SessionHandle, cx: &mut Context<Self>) -> Self;
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>); }
pub fn grid_size(width: f32, height: f32, cell_w: f32, cell_h: f32) -> GridSize;
```

- [ ] **Step 1: Падающие тесты:** `grid_size_rounds_down_and_clamps` (`grid_size(805.0, 490.0, 8.0, 20.0)` даёт 100×24; нулевая и отрицательная ширина, нулевая ячейка дают 2×1); `sink_marks_dirty_and_returns_replies` (`on_output(b"\x1b[c")` возвращает ответ, `dirty` = true).
- [ ] **Step 2:** `git commit -m "Add terminal view tests"`, push. Expected: задание `windows` в CI падает на этих тестах.
- [ ] **Step 3: Рисование.** `canvas`: фон через `paint_quad`, текст каждого `Run` через `shape_line(text, font_size, runs, Some(cell_width))` и `paint`, курсор прямоугольником. Шрифт Cascadia Mono, запасной Consolas, 14 px; ширина ячейки из `ch_width`. Блокировка модели держится только на время `screen()`.
- [ ] **Step 4: Обновление.** Видимая вкладка раз в кадр, не чаще 60 раз в секунду, проверяет `dirty` и перерисовывается. Невидимая не рисует, но её вывод разбирается. Когда ничего не меняется, перерисовок нет.
- [ ] **Step 5: Ввод.** `on_key_down` через `encode_key`; текст и IME через `EntityInputHandler`, набираемый текст виден у курсора и до подтверждения не отправляется. Ctrl+Shift+V и правая кнопка вставляют через `encode_paste`; если `paste_needs_confirmation`, сначала окно с числом строк и началом текста, по умолчанию `Cancel`. Колесо прокручивает, ввод возвращает вниз. Клик ставит фокус. Новый размер отправляется, только когда изменилась сетка.
- [ ] **Step 6: Commit.** `git commit -m "Render terminal and handle input"`
- [ ] **Step 7:** Push. Expected: CI зелёный на этом коммите.

Выделение, копирование, поиск и мышь в программах в прототип не входят: на решение о стеке они не влияют, делаются на этапе 1.

### Task 8: Подключение, вкладки и замеры

**Files:**
- Create: `crates/mrx-app/src/connect_form.rs`, `crates/mrx-app/src/tabs.rs`, `crates/mrx-app/src/memory.rs`
- Modify: `crates/mrx-app/src/main.rs`, `crates/mrx-app/src/strings.rs`
- Test: модульные тесты в `connect_form.rs` и `tabs.rs`

**Interfaces:**
- Consumes: `spawn_session`, `ConnectRequest`, `HostKeyPrompt`, `TerminalView`, `ViewSink`.
- Produces:

```rust
pub struct FormInput { pub host: String, pub port: String, pub user: String, pub key_path: String, pub secret: SecretString } // без Debug
pub enum FormError { HostEmpty, UserEmpty, BadPort, SecretOrKeyRequired }
/// Есть key_path: ключ, secret это фраза (может быть пустой). Нет: secret это пароль.
pub fn parse_form(input: &FormInput, size: PtySize) -> Result<ConnectRequest, FormError>;
pub struct TabList<T> { /* вкладки, активная */ }
impl<T> TabList<T> { pub fn push(&mut self, tab: T); pub fn close(&mut self, index: usize) -> Option<T>;
    pub fn next(&mut self); pub fn prev(&mut self); pub fn active(&self) -> Option<usize>; }
pub struct MemoryUsage { pub private_bytes: u64, pub working_set: u64 }
pub fn memory_usage() -> std::io::Result<MemoryUsage>; // K32GetProcessMemoryInfo, PrivateUsage
```

- [ ] **Step 1: Падающие тесты:** `form_defaults_port_to_22`, `form_rejects_port_0_and_65536`, `form_trims_host_and_user_but_not_secret`, `form_chooses_key_or_password`; `tabs_wrap_in_visible_order`, `closing_active_tab_selects_neighbour`, `closing_last_tab_leaves_none`; `memory_usage_is_not_zero`.
- [ ] **Step 2:** `git commit -m "Add form and tab tests"`, push. Expected: задание `windows` падает на этих тестах.
- [ ] **Step 3: Окно.** Сверху форма: Host, Port, User, Key file, Password / passphrase (скрытое поле, очищается после подключения), кнопки `Connect` и `Connect ×10`. Под ней вкладки с крестиком, Ctrl+Tab и Ctrl+Shift+Tab. Внизу строка: Private Bytes, Working Set, число вкладок, размер сетки, обновление раз в секунду.
- [ ] **Step 4: Ключ сервера.** Неизвестный: поверх окна адрес, алгоритм, отпечаток, кнопки `Trust and connect` и `Cancel`; по умолчанию выбрана `Cancel`. Одновременные вопросы про один и тот же ключ того же сервера объединяются в один. Изменившийся: оба отпечатка и только `Close`. Хранилище: `%APPDATA%\mRemoteX\known_hosts.json`.
- [ ] **Step 5: Завершение.** Текст ошибки или `Connection closed` показывается во вкладке, последний вывод остаётся. Закрытие вкладки вызывает `close()` и освобождает модель.
- [ ] **Step 6: Нагрузка.** Меню `Load test` с предупреждением, что команды уйдут в shell всех открытых вкладок: `Fill scrollback` (`for i in $(seq 10100); do printf '%0119d\n' "$i"; done`), `Flood active tab 60 s` (`timeout 60 yes; echo flood-$((40+2))`, контрольная строка `flood-42`). `Copy report` кладёт в буфер версию программы и Windows, масштаб экрана, сетку, число подключённых вкладок, наименьшую длину прокрутки среди них (`history_len`), наименьшую и наибольшую ширину их моделей, Private Bytes сейчас, а для последнего `Flood`: память до начала, максимум за время потока (замер раз в секунду) и после, обработано МБ, самую долгую паузу в выводе и пришла ли контрольная строка. Новый размер окна получают все вкладки, в том числе скрытые. Адресов и логинов в отчёте нет.
- [ ] **Step 7: Commit.** `git commit -m "Add connect form, tabs and load test"`
- [ ] **Step 8:** Push. Expected: CI зелёный на этом коммите, ZIP собран.

### Task 9: Проверка на Windows и решение о стеке

**Files:**
- Create: `docs/prototype-gate.md`
- Modify: `AGENTS.md`, `CHANGELOG.md`

- [ ] **Step 1: Инструкция владельцу** в `docs/prototype-gate.md`, по-русски, с полем для ответа у каждого пункта:
  1. Скачать ZIP, запустить (SmartScreen: More info → Run anyway).
  2. Подключиться по ключу и по паролю; сверить отпечаток.
  3. Набрать кириллицу, Ctrl+C на русской раскладке, вставить текст.
  4. Открыть vim, htop, tmux; изменить размер окна.
  5. Проверить чёткость на своём масштабе и после переноса на другой монитор.
  6. Память сразу после запуска. Окно на 120 столбцов, `Connect ×10`, `Fill scrollback`, подождать минуту, `Copy report`. Замер годится, только если в отчёте 10 подключённых вкладок, у всех ширина 120, а наименьшая прокрутка 10 000. **Порог: не больше 500 МБ Private Bytes.**
  7. То же при 220 столбцах, для сведения.
  8. `Flood active tab 60 s`: окно отвечает; в отчёте вывод шёл без пауз дольше 2 секунд и контрольная строка пришла; максимум за время потока не больше чем на 100 МБ выше начала, после завершения не больше чем на 50 МБ.
  9. Закрыть все вкладки и записать память. Снова открыть и заполнить 10 вкладок при 120 столбцах: результат не больше чем на 50 МБ выше первого замера с 10 заполненными вкладками.
- [ ] **Step 2: Проверка перед передачей.** Полный `scripts/test-linux.sh`, зелёный CI на том же коммите, ZIP скачан и распакован. В отчёте прямо сказать, что окно на настоящем Windows исполнитель не видел.
- [ ] **Step 3: Commit.** `git commit -m "Add prototype gate checklist"`
- [x] **Step 4: Решение.** Записать результаты владельца в тот же файл. Все пункты прошли: писать план этапа 1. Не прошла память: сначала измерить, что её занимает (пустое окно, прокрутка, остальное), затем вместе с владельцем выбрать между меньшей прокруткой по умолчанию и стеком B. Этап 1 до решения не начинать.

---

## Дальше: дорожная карта

У каждого этапа будет свой план. Он пишется после приёмки предыдущего, потому что опирается на получившиеся интерфейсы.

| Этап | Что получит владелец | Разделы спеки |
|---|---|---|
| 1. Менеджер подключений | Дерево, свойства с наследованием, вкладки, база и мастер-пароль, замена ключа сервера, локальная вкладка, выделение и копирование. Можно работать каждый день | 4, 5, 6, 9 |
| 2. Импорт | Переезд из mRemoteNG с паролями и из `~/.ssh/config`. Нужен экспорт с выдуманными данными от владельца | 10 |
| 3. tmux | Сессии в дереве, вход, создание, переподключение, восстановление вкладок | 7, 9 |
| 4. Статусы агентов | OSC 7501, хуки четырёх агентов, уведомления, счётчик | 8 |
| 5. Выпуск | Поиск по прокрутке, OSC 52, ссылки, замеры, README, ZIP в Releases | 5, 11 |

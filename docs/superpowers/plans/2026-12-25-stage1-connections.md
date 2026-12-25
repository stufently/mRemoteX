# Этап 1: менеджер подключений. План реализации

Дата: 2026-12-25. Статус: утверждён владельцем 2026-12-25.
Пометка **[решение автора]** означает: спека этого не говорит, решение принято при написании плана и может быть отменено. Вопросы, которые меняют видимое поведение или хранение, решил владелец: раздел «Решения владельца».

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ZIP для Windows, с которым можно работать каждый день: дерево серверов со свойствами и наследованием, вкладки, сохранённые пароли, мастер-пароль, проверка ключа сервера, локальная вкладка.

**Architecture:** К трём crate добавляются три без GUI. `mrx-core` хранит дерево, наследование и команды и ничего не знает о диске. `mrx-store` читает и пишет файлы, шифрует и блокирует папку данных. `mrx-local` запускает локальный shell. `mrx-store` и `mrx-ssh` зависят от `mrx-core`, но не друг от друга. Окно меняет данные только командами `mrx-core`, а диск работает в отдельном потоке. DPAPI спрятан за trait, поэтому всё, кроме самого вызова Windows, проверяется на Linux.

**Tech Stack:** Rust 1.100.1, gpui-kit 1.1.0, alacritty_terminal 0.26.0, russh 0.67.1, argon2 0.6.0, aes-gcm 0.11.1, windows-sys 0.61.2, GitHub Actions, Docker.

**Spec:** `docs/superpowers/specs/2026-12-24-mremotex-v1-design.md` (разделы 4, 5, 6, 9, 11, 12, 13)

## Global Constraints

- Windows 10 и 11, x64. Без Electron и WebView. Свой SSH-протокол и свой разбор терминала не писать.
- Зависимости: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0 и уже разобранное в `deny.toml`. GPL, LGPL, AGPL и неизвестная лицензия: остановиться и доложить.
- Код, тестовые файлы и иконки mRemoteNG, muxel и Oryxis не копировать.
- Интерфейс на английском, все строки в `crates/mrx-app/src/strings.rs`.
- Секреты не попадают в JSON, журналы, `Debug`, тексты ошибок и паник. Ошибка разбора расшифрованного JSON хранит только строку и столбец: текст `serde_json` цитирует значения.
- 10 вкладок по 120 столбцов с прокруткой 10 000 строк: не больше 500 МБ Private Bytes.
- На хост ничего не ставить: сборка и тесты в Docker. Новые crate добавляются в списки `-p` в `scripts/test-linux.sh` (clippy, сборка тестов, тесты).
- Файл кода больше 200 строк делить, когда его трогает задача.
- Коммиты: до 50 символов, imperative, без подписей и атрибуции. Репозиторий публичный: без настоящих адресов, имён и локальных путей.
- «Expected: FAIL/PASS» без другой команды означает `scripts/test-linux.sh`. Тесты `mrx-app` и `cfg(windows)` идут в задании `windows` после push: сначала коммит с тестами и красный CI, затем реализация и зелёный.

## Review Focus

1. Мастер-пароль или пароль сервера набран и сразу нажат Enter, пока окно занято: уходит весь пароль, а не его начало (задача 1).
2. Питание пропало во время сохранения или включения мастер-пароля: данные целы, старый адрес не получил новый пароль (задачи 5–8).
3. Папка с паролями перенесена на другой компьютер: дерево открывается, база паролей не затирается (задача 6).
4. Сохранённый пароль после переноса или правки адреса и порта пошёл бы на другой сервер: программа спрашивает до изменения (задачи 4, 13).
5. Сервер присылает в вопросе при входе управляющие символы или сотню вопросов: окно показывает безопасный текст, лишнее отклоняется (задача 11).

## Буквы и Enter под нагрузкой: что показали исходники

**Причина.** `run_foreground_task` в `gpui_platform_windows` 0.3.0 (`platform.rs`, 1357), если задачи окна заняли больше 10 мс, выбирает из очереди сообщения `PM_QS_INPUT`. Туда входят нажатия клавиш и мыши, но не `WM_CHAR`: его кладёт в очередь `TranslateMessage` как обычное сообщение. Буква печатает через `WM_CHAR`, Enter обрабатывается уже на `WM_KEYDOWN` и обгоняет её. То же с щелчком мыши и Ctrl+Tab: конец набранного может уйти в другую вкладку. В gpui-fast 0.1.24 тот же цикл, новее 0.3.0 на crates.io нет. На настоящем Windows ошибка не воспроизведена, её видели только под Wine.

| Вариант без копии GPUI | Что закрывает | Цена |
|---|---|---|
| **А. Перехват `WH_GETMESSAGE` в своём потоке (выбран)** | Терминал, все поля ввода, щелчки, горячие клавиши | Около 80 строк `unsafe` в `mrx-app`, один вызов на каждое сообщение |
| Б. Отправлять `key_char` прямо из `on_key_down` терминала | Только обычные буквы в терминале | Поля паролей остаются с ошибкой; мёртвые клавиши и AltGr по-прежнему идут через `WM_CHAR` |
| В. Подменить оконную процедуру | Ничего: цикл GPUI обрабатывает `WM_KEYDOWN` до неё | — |
| Г. Меньше работы в потоке окна | Делает ошибку реже | Гарантии нет |

**Выбор [решение автора].** Перехват вызывается, когда `GetMessage` или `PeekMessage` уже достали сообщение, но ещё не отдали его циклу. Перед нажатием клавиши или кнопки мыши он отправляет окну ждущие буквы **предыдущей** клавиши и только их.

- Свою букву узнаём по скан-коду: в `lParam` у `WM_CHAR` он тот же, что у `WM_KEYDOWN`, из которого её сделал `TranslateMessage`. Помнить нужно одну клавишу: буквы более ранних ушли при предыдущем нажатии. Первая чужая буква останавливает разбор. Поэтому Enter и буква, которую другая программа положила в очередь после него, местами не меняются.
- Время сообщения не годится: `GetMessageTime` описано как момент постановки в очередь, и буква, сделанная с опозданием, может оказаться «позже» Enter.
- `PeekMessageW` отдаёт `WM_QUIT` при любом фильтре. Поэтому сначала просмотр с `PM_NOREMOVE`, и `WM_QUIT` остаётся в очереди.

Остаётся открытым: IME (идёт другими сообщениями), Alt+код на цифровой клавиатуре, знаки от программ через `SendInput` без скан-кода. Их порядок не хуже нынешнего, IME проверяет тестировщик.

## Хранение

### Файлы

Папка: `%APPDATA%\mRemoteX`; если рядом с exe есть `portable.txt`, то `data` рядом с exe **[решение автора: отдельная папка, чтобы её было легко скопировать]**.

| Файл | Без мастер-пароля | С мастер-паролем |
|---|---|---|
| `settings.json`: вид и поведение окна, без адресов | открыт | открыт |
| `connections.json`: дерево | открыт | внутри `vault.mrx` |
| `session.json`: открытые вкладки, раскрытые папки дерева | открыт | внутри `vault.mrx` |
| `known_hosts.json`: ключи серверов, формат прототипа без изменений | открыт | внутри `vault.mrx` |
| `secrets.mrx`: пароли и парольные фразы | шифрован, ключ под DPAPI | внутри `vault.mrx` |
| `vault.mrx` | нет | всё содержимое одним файлом |
| `instance.lock`, `instance.pid` | блокировка папки | то же |

Режим определяет одно: есть `vault.mrx` или нет. Один файл на всё выбран, чтобы переход был одной заменой, без состояния «половина зашифрована». Рядом с каждым файлом данных лежит предыдущая копия `<имя>.bak`.

### Шифрованный файл, версия 1

| Смещение | Длина | Что |
|---|---|---|
| 0 | 8 | `MRXSTORE` |
| 8 | 4 | версия, u32 LE, `1` |
| 12 | 4 | длина заголовка, u32 LE, не больше 65 536 |
| 16 | n | заголовок JSON: `content` (`secrets` или `vault`) и `key` |
| 16+n | 12 | nonce |
| 28+n | m | AES-256-GCM от JSON содержимого; в проверяемые данные входят все байты до nonce |
| конец−32 | 32 | SHA-256 всех предыдущих байтов |

`key` — одно из двух:

```json
{"dpapi": "<base64: ключ данных после CryptProtectData>"}
{"argon2id": {"m_kib": 131072, "t": 3, "p": 1, "salt": "<16 байт>", "nonce": "<12 байт>", "wrapped": "<ключ данных, 32+16 байт>"}}
```

- Ключ данных случайный, 32 байта. Мастер-пароль через Argon2id даёт ключ, который шифрует только ключ данных; проверяемые данные — `mremotex key v1` и параметры с солью. Поэтому «неверный пароль» и «файл испорчен» различимы. Nonce новый при каждой записи, из `getrandom`.
- SHA-256 не защищает от злоумышленника, это делает AES-GCM. Она отличает испорченный файл от неверного пароля ещё до вопроса.
- 128 МиБ и 3 прохода — выше минимума OWASP (19 МиБ, 2 прохода) **[решение автора]**. При чтении допустимы `m` от 19 МиБ до 1 ГиБ, `t` 1–16, `p` 1–4; иначе файл испорчен, и память под чужие числа не выделяется.
- Порядок проверки: подпись, версия, SHA-256, заголовок, ключ, содержимое. Файл больше 64 МиБ не читается.

### JSON и версии

```json
{"version": 1, "nodes": [
  {"id": "8c0e…", "type": "folder", "name": "Prod", "own": {"user": "admin", "password": {"saved": "b7c1…"}}, "children": [
    {"id": "51d2…", "type": "ssh", "name": "web-01", "host": "192.0.2.10", "own": {"port": 2222}}]}]}
```

В `own` лежат только свои значения; нет поля — наследуется. У пароля это `"ask"` или `{"saved": "<номер>"}`, самого пароля нет. Номер случайный и свой у каждого сохранённого значения: новый пароль — новый номер, запись под старым номером не меняется. `key_files` — список, потому что импорт OpenSSH на этапе 2 принесёт несколько ключей; окно этапа 1 правит один путь.

- У каждого файла своя `version`, она читается первой. Неизвестное поле в известной версии — ошибка, а не молчаливая потеря.
- Версия новее: программа называет файл, предлагает только `Close` и ничего не пишет.
- Версия старее: `upgrade(from, value)` по одному шагу; перед первой записью старый файл сохраняется как `<имя>.v<N>`. На этом этапе есть только версия 1, шагов нет, есть место для них и тест на отказ.

### Запись

0. Готовый файл больше 64 МиБ (тот же предел, что при чтении): отказ `TooLarge`, на диске ничего не изменилось. Для включения мастер-пароля то же.
1. Новое содержимое пишется в `<имя>.new`, затем `sync_all` (на Windows это `FlushFileBuffers`).
2. Текущий файл копируется в `.bak` через `<имя>.bak.new`.
3. `<имя>.new` переименовывается поверх текущего. Windows: свой вызов `MoveFileExW` с `REPLACE_EXISTING` и `WRITE_THROUGH`, потому что `tempfile` второй флаг не ставит. Linux: `rename` и `fsync` папки. `ReplaceFileW` не взят: по документации при ошибке 1176 без имени копии текущий файл исчезает.

**Что обещано при отключении питания.** Содержимое после `sync_all` на диске. Порядок имён обещает только Linux, через `fsync` папки. На Windows документированного способа для обычной программы нет: `WRITE_THROUGH` прямо обещает сброс только для переноса копированием. Поэтому план считает, что любое переименование или удаление последнего действия может пропасть, в любом сочетании, и держится на правилах:

- **Стереть** — значит обрезать файл до нуля, `sync_all`, удалить. Пустой файл читается как отсутствующий: пропавшее удаление не возвращает данные. Обрезается только обычный файл с одной жёсткой ссылкой, проверка идёт по тому же открытому файлу. У ссылки удаляется только имя в нашей папке, с предупреждением: её содержимое лежит и в другом месте.
- Основного файла нет, а `<имя>.new` целый (сумма или разбор JSON сходятся): `open` заканчивает переименование. Основной есть: `.new` стирается. `.bak.new` стирается всегда. Рядом с `vault.mrx` открытые файлы до верного пароля не трогаются.
- Есть `vault.mrx` или целый `vault.mrx.new`: открытые файлы не читаются никогда.

Допущение одно: сброшенный на диск файл после сбоя находится под старым или новым именем. Для Windows это не доказано документацией.

**Дерево и пароли без мастер-пароля** лежат в двух файлах. Сначала `secrets.mrx` с записями и для нового дерева, и для последнего записанного, затем `connections.json`. Дерево ссылается на номера, поэтому при любом сбое старый адрес остаётся со старым паролем. Худшее при потере питания: только что введённый пароль спросят снова. Ненужные записи уходят при следующем сохранении; предыдущая копия дерева находит свои пароли.

**Файл изменил кто-то другой** (синхронизация, Блокнот, другой компьютер): программа не пишет ничего и показывает выбор `Restart` или `Keep mine`. Второе сохраняет чужую версию как `<имя>.outside-<время>`. Для `known_hosts.json` есть только `Restart`: иначе вернулся бы отозванный ключ сервера. Для `vault.mrx` окно говорит, что `Keep mine` вернёт и прежние ключи серверов **[решение автора]**.

### Переходы

| Действие | Шаги по порядку; **жирный** — точка, после которой действует новое |
|---|---|
| Включить | показать лишние файлы (ниже) → собрать всё из памяти в `vault.mrx.new`, прочитать и расшифровать его → **переименовать в `vault.mrx`** → прочитать и расшифровать под новым именем → стереть свои остатки |
| Сменить | показать файлы под старыми паролями (ниже) → проверить старый пароль → новые соль и ключ данных → **заменить `vault.mrx`** → тем же содержимым заменить `vault.mrx.bak`. Пропало переименование при потере питания: действует старый пароль |
| Выключить | проверить пароль → записать в `vault.mrx` суммы будущих открытых файлов → записать `secrets.mrx`, `known_hosts.json`, `session.json`, `connections.json`, прочитать обратно → стереть `vault.mrx.bak` → **стереть `vault.mrx`** |
| Начать заново | назвать открытые файлы, `Delete them` или `Cancel` → стереть их; не вышло или среди них ссылка — остановиться → переименовать `vault.mrx.bak`, затем **`vault.mrx`** в `….locked-<время>` |

- «Открытые файлы» — `connections.json`, `session.json`, `known_hosts.json`, `secrets.mrx` и их `.bak`, `.new`, `.v<N>`.
- **Свои остатки.** Внутри `vault.mrx` лежат имена и SHA-256 открытых файлов, из которых он сделан или которые пишет выключение; сохранения несут список дальше, пока хоть один из них на диске. После верного пароля файлы стираются, только если **все** открытые файлы совпали со списком. Недописанный `.new` и `.bak.new` — не данные, они стираются всегда. Не стёрлось — предупреждение и новая попытка при запуске.
- **Иначе это конфликт**, и до ответа не меняется ничего. Так бывает, когда мастер-пароль выключили, а синхронизация вернула старый `vault.mrx`. Окно называет файлы и время их изменения: `Use the open files` (сначала `vault.mrx.bak`, затем `vault.mrx` получают имя `.outside-<время>`), `Use the encrypted data` (так же откладываются открытые файлы, окно говорит, что они читаются без пароля) или `Close`.
- «Начать заново» проверить суммы не может: пароля нет. Поэтому окно говорит, что открытые файлы могут быть новее базы и их можно сначала перенести.
- Повреждённый `vault.mrx`: только `Use the previous copy`, `Start over` по правилам выше или `Close`. `Start without it` для него нет.
- **Файлы под старыми паролями**: `vault.mrx.outside-*`, `.locked-*`, `.damaged-*`, `.v<N>`. Смена пароля их не перешифрует, поэтому окно называет их: `Delete these files and continue` или `Cancel`.
- **Лишние файлы**, которых в новой базе нет. `connections.json.outside-*`, `.damaged-*` и такие же для вкладок и ключей серверов читаются без пароля: окно называет их и предлагает `Delete these files and continue` или `Cancel`, чтобы сначала их перенести. `secrets.mrx.unreadable-*`, `.damaged-*`, `.outside-*` остаются: окно говорит, что они зашифрованы учётной записью Windows, а не мастер-паролем.
- Обещание окна: программа не оставляет в папке своих файлов, читаемых без пароля. Файлы, которые положил туда сам человек, она не трогает.
- Включение не удалось до переименования: `vault.mrx.new` стирается. Если не стёрся и он, `Store` до перезапуска отказывает в записи: иначе при запуске старая база победила бы новые правки.
- У `.bak` другая соль, чем у `vault.mrx`: копия заменяется, старый пароль не должен её открывать.

**Забытый мастер-пароль.** В окне входа есть `Forgot the password?`: восстановить нельзя, можно начать заново. `Start over` оставляет зашифрованную базу под другим именем: пароль могут вспомнить **[решение автора]**.

**Чего защита не даёт.** Программа под той же учётной записью Windows может прочитать базу без мастер-пароля и память работающей программы. Стёртые файлы могут остаться в резервных копиях и на SSD. Скопированный пароль видят другие программы, пока он в буфере обмена. Поле ввода GPUI держит набранный пароль в своей памяти без затирания. Окно включения мастер-пароля говорит о резервных копиях, README — обо всём.

Ещё три предела. Кто под той же учётной записью изменит `connections.json` при закрытой программе, направит сохранённый пароль на другой уже известный сервер. Ключ сервера, удалённый из файла на диске, перестаёт действовать после перезапуска программы. `WM_CHAR`, который другая программа положила после Enter с тем же скан-кодом, что у предыдущей клавиши, встанет перед Enter.

## Библиотеки

Проверено по crates.io 25.12.2026: это последние стабильные версии, кроме windows-sys (есть 0.101.0; остаётся 0.61.2, она уже прямая зависимость проекта). Все уже есть в `Cargo.lock`, лицензии разрешены в `deny.toml`.

| Crate | Лицензия | Настройка | Зачем |
|---|---|---|---|
| `argon2 =0.6.0` | MIT или Apache-2.0 | без default, `alloc`, `zeroize` | ключ из мастер-пароля |
| `aes-gcm =0.11.1` | то же | без default, `aes`, `alloc`, `zeroize` | шифрование с проверкой |
| `sha2 =0.11.3`, `base64 =0.23.1`, `getrandom =0.4.4`, `zeroize =1.9.2` | то же | — | контрольная сумма, заголовок, случайные байты, затирание |
| `uuid =1.30.0` | то же | `v4`, `serde` | ID узлов и секретов |
| `polling =3.12.0` | то же | — | ждать вывод локального shell; тип из API `alacritty_terminal::tty` |
| `windows-sys =0.61.2` | то же | плюс `Win32_Foundation`, `Win32_Security_Cryptography`, `Win32_Storage_FileSystem`, `Win32_System_DataExchange`, `Win32_System_LibraryLoader`, `Win32_System_Memory` | DPAPI, замена файла, буфер обмена, поиск DLL |

ChaCha20-Poly1305 не взят: это ещё один crate без выигрыша. `portable-pty` не взят: `alacritty_terminal::tty` уже в программе и работает на Linux, поэтому локальная вкладка проверяется в Docker. Для `argon2` и `blake2` в `[profile.dev.package]` ставится `opt-level = 3`, иначе тесты идут минутами.

## Файлы

| Путь | Ответственность |
|---|---|
| `crates/mrx-app/src/input_order.rs` | порядок клавиш, скан-код последней клавиши |
| `crates/mrx-term/src/{mouse,selection}.rs` | мышь для программ, выделение |
| `crates/mrx-core/src/{tree,props,command,document}.rs` | дерево, наследование, команды, всё содержимое |
| `crates/mrx-store/src/{container,disk,files}.rs` | шифрованный файл, атомарная запись, JSON и версии |
| `crates/mrx-store/src/{store,master,leftovers,lock,protect}.rs` | открытие и сохранение, мастер-пароль, остатки перехода, блокировка, DPAPI |
| `crates/mrx-ssh/src/{hostkey,login}.rs` | доверенные ключи без диска, вопросы при входе |
| `crates/mrx-local/src/{shells,session}.rs` | список оболочек, локальный shell |
| `crates/mrx-app/src/{saver,unlock,tree_view,properties,login_dialog,password_clipboard,settings}.rs` | поток записи и новые части окна |

---

### Task 1: Порядок букв и Enter

**Files:**
- Create: `crates/mrx-app/src/input_order.rs`
- Modify: `crates/mrx-app/src/main.rs`, `crates/mrx-app/src/terminal_view/keys.rs`, `Cargo.toml`
- Test: модульные тесты в `input_order.rs` (`cfg(windows)`) и `keys.rs`

**Interfaces:**
- Produces:

```rust
/// Ставит перехват для текущего потока. Вызывать в main до открытия окна.
pub fn install() -> std::io::Result<InputOrder>;
pub struct InputOrder { /* HHOOK; Drop снимает перехват */ }
/// Скан-код клавиши, чьё нажатие обрабатывается сейчас. Не на Windows: None.
pub fn last_scan_code() -> Option<u16>;
// keys.rs: имя клавиши в раскладке US по скан-коду набора 1
fn us_key_by_scan_code(code: u16) -> Option<&'static str>;
```

- [ ] **Step 1: Попытка воспроизвести на Windows.** Тест `typed_line_keeps_its_order_under_load`: своё окно, копия цикла GPUI (занять поток на 20 мс, затем `PeekMessageW` с `PM_QS_INPUT`), `SendInput` с `ab` и Enter. Без перехвата ожидается Enter раньше букв. Если на машине CI окно не получает ввод (`SetForegroundWindow` не сработал), тест получает `#[ignore = "needs an interactive desktop"]`, и отчёт задачи прямо говорит: на Windows ошибка не воспроизведена.
- [ ] **Step 2: Падающий тест, который от рабочего стола не зависит**

```rust
#[test] fn letters_in_the_queue_come_before_the_next_key() {
    let window = RecordingWindow::new(); let _order = install().unwrap();
    window.press_and_translate('a'); window.post_key(VK_RETURN);
    // Фильтр достаёт клавишу раньше букв, как PM_QS_INPUT в GPUI.
    let key = window.peek_only(WM_KEYDOWN);
    assert_eq!(key.wParam, VK_RETURN as usize);
    assert_eq!(window.seen(), ["char a"]);
}
```

  Клавиши кладутся парой: нажатие проходит через обычный цикл с `TranslateMessage`, поэтому скан-код у буквы настоящий.

```rust
#[test] fn a_letter_queued_after_enter_stays_after_it() {
    window.post_key(VK_RETURN); window.post(WM_CHAR, 'x'); window.run_loop();
    assert_eq!(window.seen(), ["key enter", "char x"]);
}
#[test] fn quit_is_not_swallowed() {
    window.press_and_translate('a'); window.post_key(VK_RETURN); unsafe { PostQuitMessage(7) };
    window.peek_only(WM_KEYDOWN);
    assert_eq!(window.seen(), ["char a"]); assert_eq!(window.next_message(), Quit(7));
}
```

  Так же: `quit_with_no_letters_is_kept`; `letters_come_before_a_click` (`WM_LBUTTONDOWN`); `looking_without_removing_changes_nothing` (`PM_NOREMOVE`: `seen()` пуст); `letters_of_another_window_stay_in_the_queue`; `dropping_the_guard_removes_the_hook`.
- [ ] **Step 3: Тест раскладки в `keys.rs`:** Ctrl и скан-код `0x35` с именем `"."` даёт `\x1f` (Ctrl+/ на русской раскладке); Ctrl+Shift и `0x07` с именем `":"` даёт `\x1e`; без скан-кода работает прежняя таблица букв.
- [ ] **Step 4: Реализация.** `SetWindowsHookExW(WH_GETMESSAGE, …, GetCurrentThreadId())`. На `WM_KEYDOWN`, `WM_SYSKEYDOWN` и нажатиях мыши при `wParam == PM_REMOVE`: `PeekMessageW(hwnd, WM_CHAR, WM_CHAR, PM_NOREMOVE | PM_QS_POSTMESSAGE)`; если это `WM_CHAR` со скан-кодом предыдущей клавиши, достать его тем же вызовом с `PM_REMOVE` и отдать `DispatchMessageW`; иначе остановиться. Если второй вызов всё же вернул `WM_QUIT`, повторить его через `PostQuitMessage(wParam)` и остановиться. Затем запомнить скан-код новой клавиши и вызвать `CallNextHookEx`. Вложенный вызов перехвата видит `WM_CHAR` и ничего не делает. Перехват не паникует: паника через границу FFI завершает процесс. Не удалось поставить: программа работает дальше, в нижней строке `Keyboard order protection is off`.
- [ ] **Step 5:** Push. Expected: `windows` зелёный. Мутации: убрать `DispatchMessageW`; не сравнивать скан-код; доставать сразу с `PM_REMOVE` без проверки `WM_QUIT`. Каждая обязана уронить свой тест.
- [ ] **Step 6: Commit.** `git commit -m "Keep typed letters before the next key"`

Ручная проверка тестировщика: `Load test` → `Flood`, в это время 300 строк в `cat` на второй вкладке и ввод через IME.

### Task 2: Проверка лицензий в исходниках

**Files:**
- Modify: `scripts/source_notices.py`, `scripts/third-party-licenses.py`, `scripts/test-linux.sh`
- Create: `scripts/test_source_notices.py` (`unittest`; Python 3.13 уже есть в образе `rust:1.100.1-trixie`)

**Interfaces:**
- Produces: `ACCEPTED_SPDX: frozenset[str]`; `spdx_ids(line: str) -> set[str]`; `pointers(comment, folder) -> set[str]` с путями от корня пакета.

- [ ] **Step 1: Падающие тесты** (временный «crate» из одного файла, вызывается `notices`):
  - `gpl_header_without_copyright_stops`: `// Distributed under the terms of the GNU GPL v3` → `UnknownNotice`. Сегодня проходит: быстрый отбор `MAYBE` не знает слова GPL и пропускает файл целиком;
  - `spdx_behind_code_is_read`: `int x; /* SPDX-License-Identifier: GPL-2.0 */` → `UnknownNotice`; та же строка с `MIT` проходит;
  - `unknown_spdx_id_stops`: `LicenseRef-Foo`, `SSPL-1.0`, `EUPL-1.2`, `MIT AND Foo-1.0` → `UnknownNotice`; `GPL-2.0 OR MIT` останавливает, как и сегодня: выбор лицензии записывает человек в `READ`;
  - `pointer_in_a_subfolder_needs_that_file`: `third_party/x/a.c` со словами `see the LICENSE file` при одном `LICENSE` в корне → `UnknownNotice` с путём `third_party/x/LICENSE`; после добавления этого файла проходит;
  - `spdx_text_in_a_string_is_not_a_license`: `let s = "SPDX-License-Identifier: ";` проходит (и сегодня, это защита от перегиба).

  Входы прогнаны через нынешний скрипт: первый, SPDX за кодом, четыре неизвестных ID и указатель из подпапки сейчас проходят без остановки.
- [ ] **Step 2:** Run: `python3 -I scripts/test_source_notices.py` в том же образе из `test-linux.sh`. Expected: FAIL.
- [ ] **Step 3: Реализация.** Из строки SPDX берутся все ID, и каждый должен быть в списке; разбирать `OR` и `AND` не нужно. Исключения после `WITH` перечислены там же. `MAYBE` дополняется словами `NOT_PERMISSIVE` и `SPDX`. `ACCEPTED_SPDX` совпадает со списком `allow` в `deny.toml`, это проверяет `check_accepted`. Указатель ищется сначала в папке файла, затем выше до корня; файл выше засчитывается, только если между ними нет своей папки `third_party`, `vendor` или `external`. Разобранные исключения добавляются в `READ` и `NO_SUCH_FILE` с причиной.
- [ ] **Step 4:** Expected: PASS, задание `licenses` зелёное на настоящем дереве.
- [ ] **Step 5: Commit.** `git commit -m "Close gaps in the source license check"`

### Task 3: Мышь, выделение и границы терминала

**Files:**
- Create: `crates/mrx-term/src/mouse.rs`, `crates/mrx-term/src/selection.rs`, `crates/mrx-app/src/terminal_view/{mouse,ime}.rs`
- Modify: `crates/mrx-term/src/{model,screen,stream,lib}.rs`, `crates/mrx-app/src/terminal_view.rs`, `crates/mrx-app/src/terminal_view/{paint,paste}.rs`
- Test: `crates/mrx-term/tests/{mouse,selection}.rs`, модульные тесты `mrx-app`

**Interfaces:**
- Produces:

```rust
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum MouseMode { #[default] Off, Click, Drag, Motion }
// InputMode получает: pub mouse: MouseMode, pub sgr_mouse: bool, pub utf8_mouse: bool, pub alternate_scroll: bool
pub enum MouseButton { Left, Middle, Right }
pub enum MouseAction { Press(MouseButton), Release(MouseButton), Move(Option<MouseButton>), WheelUp, WheelDown }
pub struct MouseEvent { pub action: MouseAction, pub col: u16, pub row: u16, pub shift: bool, pub alt: bool, pub ctrl: bool }
/// None: программа такое событие не просила.
pub fn encode_mouse(event: &MouseEvent, mode: InputMode) -> Option<Vec<u8>>;
pub enum SelectionKind { Cells, Words, Lines }
impl TerminalModel {
    pub fn select(&mut self, col: u16, row: u16, right_half: bool, kind: SelectionKind);
    pub fn extend_selection(&mut self, col: u16, row: u16, right_half: bool);
    pub fn clear_selection(&mut self);
    pub fn selected_text(&self) -> Option<String>;
} // RunStyle получает pub selected: bool
```

- [ ] **Step 1: Падающие тесты**

```rust
#[test] fn sgr_reports() {
    let m = sgr(MouseMode::Drag);
    assert_eq!(encode_mouse(&press(Left, 0, 0), m), Some(b"\x1b[<0;1;1M".to_vec()));
    assert_eq!(encode_mouse(&release(Left, 299, 9), m), Some(b"\x1b[<0;300;10m".to_vec()));
    assert_eq!(encode_mouse(&wheel_up(4, 2), m), Some(b"\x1b[<64;5;3M".to_vec()));
    assert_eq!(encode_mouse(&ctrl(press(Right, 0, 0)), m), Some(b"\x1b[<18;1;1M".to_vec()));
    assert_eq!(encode_mouse(&moved(Some(Left), 1, 1), m), Some(b"\x1b[<32;2;2M".to_vec()));
}
#[test] fn old_encoding_stops_at_column_223() {
    assert_eq!(encode_mouse(&press(Left, 0, 0), x10(MouseMode::Click)), Some(b"\x1b[M !!".to_vec()));
    assert_eq!(encode_mouse(&press(Left, 223, 0), x10(MouseMode::Click)), None);
}
#[test] fn movement_is_sent_only_when_asked() {
    assert_eq!(encode_mouse(&moved(None, 1, 1), sgr(MouseMode::Drag)), None);
    assert!(encode_mouse(&moved(None, 1, 1), sgr(MouseMode::Motion)).is_some());
    assert_eq!(encode_mouse(&press(Left, 0, 0), InputMode::default()), None);
}
#[test] fn wrapped_line_is_copied_as_one() { /* 10 столбцов, "0123456789abc" */ assert_eq!(text, "0123456789abc"); }
#[test] fn wide_characters_are_copied_whole() { /* выделена правая половина 漢 */ assert_eq!(text, "漢"); }
```

  Плюс `selection_survives_output_below_and_dies_with_its_lines`; `long_title_is_cut_at_a_letter` (OSC длиннее 4096 байт кириллицей, со сдвигом на байт: заголовок не пуст); `marks_on_one_cell_are_limited` (1 000 000 U+0301 подряд, в том числе по байту за раз: в ячейке не больше 16).
- [ ] **Step 2:** Expected: FAIL.
- [ ] **Step 3: `mrx-term`.** Выделение — `Term::selection` и `selection_to_string` из `alacritty_terminal`. Кодировщика мыши в нём нет, его пишем по документации xterm. Предел знаков на ячейку ставит `StreamFilter`. Прежний тест `combining_marks_in_text_are_kept` (100 знаков) меняется на 16: решение этапа 0 оставить знаки без предела было временным.
- [ ] **Step 4: Окно [решение автора: правила xterm и Windows Terminal].**
  - Программа включила мышь: события идут ей. С зажатым Shift мышь выделяет, правая кнопка вставляет, колесо листает прокрутку. Не включила: левая кнопка выделяет, двойной щелчок берёт слово, тройной строку.
  - Выделение копируется в буфер при отпускании кнопки; щелчок без движения буфер не трогает. Ctrl+Shift+C копирует снова. Ctrl+C всегда уходит программе.
  - Колесо в alternate screen без мыши и с `alternate_scroll` посылает стрелки (vim, less).
  - Движение шлётся, только когда сменилась ячейка; кнопка, отпущенная за краем, закрывает нажатие. Незакрытое нажатие при потере фокуса отпускается.
- [ ] **Step 5: Вставка и IME:** предпросмотр заменяет `�` ещё U+00AD, U+061C, U+FEFF и U+E0000–E007F; вставка больше 1 МиБ спрашивает всегда (`Paste 3.4 MB?`), больше 16 МиБ отклоняется; набираемый IME текст стирается при потере фокуса. Тесты: `preview_shows_tag_characters`, `huge_paste_is_confirmed_even_with_bracketed_paste`, `preedit_goes_with_the_focus`.
- [ ] **Step 6:** Expected: PASS, CI зелёный. **Commit.** `git commit -m "Add mouse, selection and copy"`

### Task 4: Дерево, наследование и команды

**Files:**
- Create: `crates/mrx-core/{Cargo.toml,src/lib.rs,src/tree.rs,src/props.rs,src/command.rs,src/document.rs}`
- Modify: `Cargo.toml`, `scripts/test-linux.sh`
- Test: `crates/mrx-core/tests/{tree,props,command}.rs`

**Interfaces:**
- Produces:

```rust
pub struct NodeId(Uuid);
pub enum Protocol { Ssh }
pub enum NodeKind { Folder, Server { protocol: Protocol, host: String } }
pub enum AuthKind { Password, KeyFile }
pub struct SecretId(Uuid); // свой у каждого сохранённого значения
pub enum SecretSource { Ask, Saved(SecretId) }
pub enum SecretKind { Password, Passphrase }
/// None: значение берётся от папки.
#[derive(Default)]
pub struct Props { pub port: Option<u16>, pub user: Option<String>, pub auth: Option<AuthKind>, pub key_files: Option<Vec<PathBuf>>,
    pub password: Option<SecretSource>, pub passphrase: Option<SecretSource>, pub login_command: Option<String>, pub keepalive_secs: Option<u32> }
pub enum Source { Own, Folder(NodeId), Default }
pub struct Sourced<T> { pub value: T, pub from: Source }
pub enum Secret { Ask, Saved(SecretId) }
pub struct Resolved { pub port: Sourced<u16>, pub user: Sourced<Option<String>>, pub auth: Sourced<AuthKind>, pub key_files: Sourced<Vec<PathBuf>>,
    pub password: Sourced<Secret>, pub passphrase: Sourced<Secret>, pub login_command: Sourced<Option<String>>, pub keepalive_secs: Sourced<u32> }
impl Tree { pub fn resolve(&self, id: NodeId) -> Option<Resolved>; pub fn find(&self, query: &str) -> Vec<NodeId>;
    pub fn children(&self, parent: Option<NodeId>) -> &[NodeId]; pub fn get(&self, id: NodeId) -> Option<&Node>; }

pub enum Command {
    AddFolder { parent: Option<NodeId>, name: String }, AddServer { parent: Option<NodeId>, name: String, host: String },
    Rename { id: NodeId, name: String }, SetHost { id: NodeId, host: String }, SetProps { id: NodeId, props: Props },
    SetSecret { id: NodeId, kind: SecretKind, value: Option<SecretString> }, // Some: новый SecretId; None: удалить и наследовать
    Duplicate { id: NodeId }, Remove { id: NodeId }, Move { id: NodeId, parent: Option<NodeId>, index: usize },
} // без Debug
impl Document {
    pub fn apply(&mut self, command: Command, logins: LoginChange) -> Result<Option<NodeId>, CommandError>; // Some: созданный узел
}
pub enum LoginChange { Refuse, Allow } // Allow: человек уже согласился
pub enum CommandError { NoSuchNode, EmptyName, BadHost, BadPort, IntoItself, ParentIsServer, TooDeep, UnknownSecret, BadPassword, LoginChanges(Vec<NodeId>) }
pub struct Document { pub tree: Tree, pub secrets: Secrets, pub known_hosts: Vec<HostRecord>, pub session: SessionState }
pub struct Secrets { /* BTreeMap<SecretId, SecretString>; без Debug и Serialize */ }
pub struct HostRecord { pub host: String, pub port: u16, pub key: String }
pub struct SessionState { pub tabs: Vec<SavedTab>, pub active: Option<usize>, pub expanded: Vec<NodeId> }
pub enum SavedTab { Server(NodeId), Address { host: String, port: u16, user: String }, Local(String) }
pub fn parse_address(text: &str) -> Result<Address, AddressError>; // user@host:port, [::1]:22
```

- [ ] **Step 1: Падающие тесты**

```rust
#[test] fn nearest_folder_wins_and_is_named() {
    // Prod(user=admin, port=2222) > EU(port=2200) > web
    let r = doc.tree.resolve(web).unwrap();
    assert_eq!((r.port.value, r.port.from), (2200, Source::Folder(eu)));
    assert_eq!((r.user.value.as_deref(), r.user.from), (Some("admin"), Source::Folder(prod)));
    assert_eq!((r.keepalive_secs.value, r.keepalive_secs.from), (30, Source::Default));
}
#[test] fn passphrase_belongs_to_the_node_of_the_key() {
    // У папки ключ и фраза, у сервера свой ключ без фразы.
    assert!(matches!(doc.tree.resolve(web).unwrap().passphrase.value, Secret::Ask));
}
#[test] fn own_ask_stops_the_folder_password() { /* у папки Saved, у сервера Ask */ assert!(matches!(r.password.value, Secret::Ask)); }
#[test] fn saved_password_does_not_move_to_another_port() {
    // Обе папки дают один адрес и пользователя, но порты 22 и 2222; пароль сохранён у сервера.
    assert_eq!(doc.apply(move_to(web, other_port), Refuse), Err(LoginChanges(vec![web]))); assert!(before == after);
    assert!(doc.apply(move_to(web, other_port), Allow).is_ok());
}
#[test] fn folder_cannot_move_into_its_child() { assert_eq!(moved, Err(CommandError::IntoItself)); assert!(before == after); }
```

  Плюс: `duplicate_copies_secrets_and_not_ids` (копия стоит следом с именем `web-01 (copy)`, у её пароля свой номер); `remove_takes_secrets_of_the_whole_branch`; `one_rule_for_every_command` (`Move`, `SetHost`, `SetProps` сервера и папки, удаление своего пароля: меняются адрес, порт, пользователь, ключ, унаследованный пароль; без сохранённого пароля и ключа вопроса нет); `new_password_gets_a_new_id`; `password_with_a_line_break_is_refused` (`\n`, `\r`, `\t`, U+0085, 4097 байт → `BadPassword`, дерево прежнее); `failed_command_changes_nothing` для каждой ошибки; `find_ignores_case_in_cyrillic` (имя и адрес; порядок дерева); `addresses` (`root@web`, `web:2222`, `[::1]:22`, `::1`; отказ на `web:0`, `@web`, пробел и управляющий символ внутри).
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация.** Значения по умолчанию: порт 22, вход по паролю с вопросом, пользователя и команды нет, keepalive 30 секунд, `0` выключает. Глубина не больше 32 (вложенный JSON тратит два уровня на узел, а `serde_json` читает не больше 127), имя и адрес без управляющих символов. Парольная фраза берётся от узла, который дал ключ **[решение автора]**. Ключ и пароль наследуются независимо от пользователя, как в mRemoteNG.
  **Одно правило для пароля [решение автора, продолжает решение 4].** `Move`, `SetHost` и `SetProps` сначала применяются к копии дерева. Для каждого сервера сравниваются до и после: адрес, порт, пользователь, способ входа, ключ, номера пароля и фразы. Что-то изменилось, и сервер после этого входит без вопроса (сохранённый пароль или файл ключа) — `LoginChanges`. Если пароля нет, сервер и пользователя и так покажет окно входа. Так же проверяется `SetSecret` с `None`: после удаления своего пароля сервер взял бы сохранённый пароль папки. `AddServer`, `Duplicate` и новый пароль не спрашивают: человек только что сам выбрал папку или ввёл его. `SetProps` с чужим номером секрета — `UnknownSecret`.
  **Сохраняемый пароль** — без переносов строк и управляющих знаков, до 4096 байт; проверяет `SetSecret`, позже и импорт. Поэтому предпросмотр вставки никогда не покажет скопированный пароль: на одну короткую строку он не открывается.
  Описания узла на этом этапе нет: в спеке оно появляется с импортом (этап 2), вместе с полем и поиском по нему.
- [ ] **Step 4:** Expected: PASS. **Commit.** `git commit -m "Add connection tree and commands"`

### Task 5: Шифрованный файл и атомарная запись

**Files:**
- Create: `crates/mrx-store/{Cargo.toml,src/lib.rs,src/container.rs,src/disk.rs,src/files.rs}`
- Modify: `Cargo.toml`, `scripts/test-linux.sh`
- Test: модульные тесты `container.rs`, `crates/mrx-store/tests/{files,disk}.rs`

**Interfaces:**
- Consumes: `Document` и его части из задачи 4.
- Produces:

```rust
pub enum Content { Secrets, Vault }
pub struct Kdf { pub m_kib: u32, pub t: u32, pub p: u32 } // Kdf::DEFAULT = 131072, 3, 1
pub enum KeySlot { Dpapi { blob: Vec<u8> }, Argon2id { kdf: Kdf, salt: [u8; 16], nonce: [u8; 12], wrapped: [u8; 48] } }
pub struct DataKey(/* Zeroizing<[u8; 32]>, без Debug */);
pub fn seal(content: Content, slot: &KeySlot, key: &DataKey, plain: &[u8]) -> Result<Vec<u8>, SealError>;
/// Всё, что видно без ключа.
pub fn read_header(bytes: &[u8]) -> Result<Sealed<'_>, FileError>;
impl Sealed<'_> { pub fn slot(&self) -> &KeySlot; pub fn open(&self, key: &DataKey) -> Result<Zeroizing<Vec<u8>>, FileError>; }
pub fn wrap_with_password(key: &DataKey, password: &SecretString, kdf: Kdf) -> Result<KeySlot, SealError>;
pub fn unwrap_with_password(slot: &KeySlot, password: &SecretString) -> Result<DataKey, UnlockError>;
pub enum UnlockError { WrongPassword, NoMemory }
pub enum FileError { Damaged(Place), Newer { version: u32 } } // Place: часть файла или строка и столбец, без содержимого

pub enum DataFile { Connections, Session, KnownHosts, Secrets, Vault }
pub trait Disk: Send { // RealDisk и FailingDisk для тестов
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>>; // пустой файл: None
    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()>; // <name>.new и sync_all
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>; // Windows: WRITE_THROUGH
    fn erase(&mut self, name: &str) -> io::Result<Erased>; // обрезать до нуля, sync_all, удалить
    fn sync_dir(&mut self) -> io::Result<()>; // Windows: ничего не обещает
    fn list(&self) -> io::Result<Vec<String>>; }
pub enum Erased { Data, LinkOnly } // LinkOnly: удалено только имя
pub const MAX_FILE: usize = 64 << 20; // и чтение, и запись
/// Остановка после операции n; lost: переименования и удаления, которые «не дошли до диска».
pub struct FailingDisk { /* stop_after: usize, lost: Vec<usize>, dir_sync_works: bool */ }
```

- [ ] **Step 1: Падающие тесты**
  - `vault_opens_only_with_its_password`: пароль `пароль hunter2`; с другим — `WrongPassword`, не `Damaged`.
  - `every_changed_byte_is_noticed`: переворот каждого байта по очереди даёт ошибку; то же с пересчитанной SHA-256, как сделал бы злоумышленник; ни один вариант не паникует. `cut_file_is_damaged`: любая длина от 0 до полной.
  - `newer_version_is_named_before_anything_else`: версия 2 с неизвестным заголовком и без верной суммы → `Newer { version: 2 }`.
  - `foreign_kdf_numbers_do_not_take_memory`: `m_kib = u32::MAX` → `Damaged` быстрее 100 мс.
  - `secrets_file_is_not_a_vault`: `Content` другого рода → `Damaged`.
  - `two_seals_differ`: nonce и соль не повторяются.
  - `version_1_vector_still_opens`: файл, созданный один раз и сохранённый в тесте base64, открывается всегда. Он ловит нечаянную смену формата.
  - `erase_spares_the_target_of_a_link`: символическая и жёсткая ссылка на файл вне папки → `LinkOnly`, тот файл побайтно прежний (Linux и Windows CI).
  - `lost_erase_leaves_no_data`: удаление пропало, `read` даёт `None`; `whole_new_file_is_finished` и `cut_new_file_is_ignored`.
  - `replace_keeps_the_previous_copy`; `reader_never_sees_a_missing_file` (второй поток читает во время 1000 замен); `json_error_hides_the_value` (`"port": "hunter2"`: в тексте ошибки и `Debug` нет `hunter2`); `unknown_field_is_an_error`; `known_hosts_of_the_prototype_is_read`.
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация** по разделу «Хранение». Тесты берут `Kdf` с минимумом 19 МиБ; отдельный тест проверяет, что новые файлы пишутся с `Kdf::DEFAULT`. Длина открытого текста считается заранее, и буфер выделяется один раз: рост `Vec` оставил бы копии без затирания.
- [ ] **Step 4:** Expected: PASS. **Commit.** `git commit -m "Add encrypted file format"`

### Task 6: Хранилище

**Files:**
- Create: `crates/mrx-store/src/{store,lock,protect}.rs`
- Test: `crates/mrx-store/tests/{store,crash}.rs`

**Interfaces:**
- Produces:

```rust
pub trait KeyProtector: Send + Sync {
    fn protect(&self, key: &[u8]) -> Result<Vec<u8>, ProtectError>;
    fn unprotect(&self, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError>; }
/// Refused: Windows отказалась, причина неизвестна; код только для сообщения.
pub enum ProtectError { Refused { code: u32 }, Unavailable }
pub enum Opened { Ready(Box<Store>, Document, Vec<Warning>), Locked(Box<LockedStore>), Problem(Box<Recovery>) }
pub fn open(dir: &Path, protector: Arc<dyn KeyProtector>) -> Result<Opened, OpenError>;
pub enum OpenError { InUse { pid: Option<u32> }, Newer { file: DataFile, version: u32 }, Io(DataFile, io::Error) }
/// Только обычные файлы: повреждённый или пропавший vault.mrx открывается как Locked.
pub enum Problem { Damaged { file: DataFile, previous_copy: bool }, Missing { file: DataFile } }
pub enum Warning { SecretsUnreadable, SecretMissing(NodeId, SecretKind), NotDeleted(String), OpenFileLeft(String), LinkRemoved(String) }
/// Держит блокировку папки, пока человек решает. Прежний файл остаётся как ….damaged-<время>.
pub struct Recovery { /* блокировка, Disk */ }
impl Recovery { pub fn problem(&self) -> &Problem;
    pub fn use_previous_copy(self: Box<Self>) -> Result<Opened, OpenError>; // дальше открывает под той же блокировкой
    pub fn set_aside(self: Box<Self>) -> Result<Opened, OpenError>; }
pub enum Part { Connections { tree: Tree, secrets: Secrets }, KnownHosts(Vec<HostRecord>), Session(SessionState) }
impl Store { // хранит последнее записанное; ошибка записи его не меняет
    pub fn save(&mut self, part: Part) -> Result<Vec<Warning>, StoreError>;
    /// Только после SecretsUnreadable: старая база остаётся как ….unreadable-<время>.
    pub fn start_new_secrets(&mut self) -> io::Result<()>;
    /// Ответ Keep mine. Для KnownHosts всегда ошибка.
    pub fn keep_mine(&mut self, file: DataFile) -> Result<(), StoreError>; }
pub enum StoreError { Io(DataFile, io::Error), ChangedOutside(DataFile), TooLarge(DataFile), RestartNeeded, SecretsUnreadable, Protect(ProtectError) }
```

- [ ] **Step 1: Падающие тесты** (`FakeProtector`: XOR и имя «учётной записи»)
  - `nothing_open_has_a_secret`: пароль `hunter2-Щука`; ни в одном файле папки, включая `.bak` и временные, нет его байтов в UTF-8, UTF-16LE и base64.
  - `another_account_keeps_the_tree_and_the_secrets_file`: дерево открыто, `SecretsUnreadable`; сохранение дерева проходит, `secrets.mrx` побайтно прежний; новый пароль → `StoreError::SecretsUnreadable`, после `start_new_secrets()` сохраняется, старая база рядом. То же, если защита вернула 32 чужих байта: сумма файла верна, расшифровка не прошла.
  - `damaged_newer_and_missing_files_are_never_overwritten`: для каждого `DataFile` и каждого состояния `open` даёт свою ошибку, папка побайтно прежняя. `Missing`: файла нет, а `.bak` есть.
  - `empty_folder_is_a_fresh_start`; `saved_mark_without_a_secret_asks` (`SecretMissing`, значение ведёт себя как `Ask`).
  - `second_open_is_refused`: второй процесс (тест запускает сам себя) получает `InUse`; после `kill` первого папка открывается. `recovery_keeps_the_folder_locked`: пока первый держит `Problem`, второй получает `InUse`; после `use_previous_copy` тоже.
  - `outside_change_stops_the_save`: `connections.json` изменён снаружи, `save` → `ChangedOutside`, папка побайтно прежняя; после `keep_mine` и `save` чужая версия в `.outside-…`, `.bak` не испорчен. `revoked_host_key_does_not_come_back`: ключ удалён из `known_hosts.json` снаружи; сохранение другого ключа и `keep_mine` отказывают, файл прежний; `vault.mrx`, изменённый снаружи, сохранение дерева не трогает.
  - `crash.rs`: `every_stop_leaves_old_or_new`. `FailingDisk` останавливается после операции n; для каждого n сохранение дерева с добавленным, заменённым и удалённым паролем, затем `open`: дерево целиком старое или новое, у каждого `Saved` есть запись. `host_and_password_change_together`: сервер A с паролем 1 становится B с паролем 2; после любой остановки пара (адрес, пароль) — только (A, 1) или (B, 2). `power_loss_never_mixes`: для каждого n пропадает каждая одна, каждая пара и все операции с именами, с работающим `sync_dir` и без; пара та же или (B, спросить). Отдельно полный диск (ошибка без остановки): `save` возвращает `Io`, следующий `save` проходит. `too_large_file_is_never_written`: `TooLarge`, папка побайтно прежняя, программа открывает её снова.
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация.** Блокировка — `File::try_lock` на `instance.lock` всё время работы, файл не удаляется. PID пишется в отдельный файл: занятую часть файла Windows читать не даёт. Не на Windows настоящего `KeyProtector` нет: `Unavailable`, пароли не сохраняются, запасного открытого хранения нет.
- [ ] **Step 4:** Expected: PASS. **Commit.** `git commit -m "Add store with crash-safe saves"`

### Task 7: Мастер-пароль: включение и вход

**Files:**
- Create: `crates/mrx-store/src/master.rs`, `crates/mrx-store/src/leftovers.rs`
- Test: `crates/mrx-store/tests/master.rs`, дополнение `crash.rs`

**Interfaces:**
- Consumes: `Store`, `Disk`, `Opened` из задач 5 и 6.
- Produces:

```rust
impl LockedStore {
    /// Some: vault.mrx испорчен или пропал; previous_copy — есть ли целая копия.
    pub fn damage(&self) -> Option<VaultDamage>;
    pub fn use_previous_copy(self: Box<Self>) -> Result<Opened, OpenError>;
    pub fn unlock(self: Box<Self>, password: &SecretString) -> Result<(Box<Store>, Document, Vec<Warning>), (Box<LockedStore>, UnlockFailure)>; }
pub struct VaultDamage { pub previous_copy: bool }
pub enum UnlockFailure { WrongPassword, NoMemory, Damaged(VaultDamage), Newer { version: u32 }, Conflict { files: Vec<String> } }
pub struct ExtraFiles { pub readable: Vec<String>, pub encrypted: Vec<String>, pub older_password: Vec<String> }
impl Store {
    pub fn has_master_password(&self) -> bool;
    pub fn extra_files(&self) -> io::Result<ExtraFiles>;
    /// delete: файлы из readable, на удаление которых человек согласился. Есть другие: FilesLeft.
    pub fn set_master_password(&mut self, new: &SecretString, delete: &[String]) -> Result<Vec<Warning>, MasterError>; }
pub enum MasterError { TooShort, WrongPassword, SecretsUnreadable, NoMemory, FilesLeft(Vec<String>), Store(StoreError) }
```

- [ ] **Step 1: Падающие тесты**
  - `turning_on_leaves_no_open_copies`: в дереве имя `secret-name`, адрес, пользователь, команда входа, вкладка, ключ сервера и пароль; до этого несколько сохранений, чужая правка, `connections.json.damaged-…` и `connections.json.new` от прерванной записи. Без согласия на удаление — `FilesLeft` с именами, папка прежняя. После согласия и включения в папке только `settings.json`, `vault.mrx` и файлы блокировки, ни одной из этих строк в них нет.
  - `unreadable_base_survives_turning_on`: `secrets.mrx.unreadable-…` побайтно прежний и назван в `encrypted`.
  - `changed_open_file_is_a_conflict`: включение прервано до стирания, один открытый файл изменён; `unlock` → `Conflict` с именами, папка побайтно прежняя. Без изменения остатки стёрты.
  - `damaged_vault_never_opens_the_tree`: включение прервано до стирания, `vault.mrx` испорчен или пропал при целом `.bak`: `open` даёт `Locked` с `damage()`, не `Problem` и не `Ready`.
  - `newer_document_inside_the_vault`: контейнер версии 1, внутри документ версии 2 → `Newer`, копия не предлагается, папка прежняя; то же внутри `secrets.mrx` → `OpenError::Newer`.
  - `after_turning_on_saves_go_to_the_vault`: сохранить каждую `Part`, открыть заново, всё на месте, открытых файлов нет.
  - `too_much_data_stops_the_switch`: части меньше предела, вместе больше → `TooLarge`; `unreadable_secrets_stop_the_switch`: `SecretsUnreadable`. В обоих случаях папка побайтно прежняя.
  - `short_password_is_refused` (7 символов нет, 8 есть; считаются символы, не байты) **[решение автора]**.
  - `crash.rs`: остановка после каждой операции включения и потеря имён (одна, пара, все). `open` (с верным паролем, если есть база) даёт весь `Document`; после `unlock` открытых остатков нет.
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация** по таблице «Переходы». Содержимое берётся из `Store`. Окно перед переходом записывает дерево и вкладки; если запись не удалась, переход не начинается.
- [ ] **Step 4:** Expected: PASS. Мутации: стирать открытые файлы до записи `vault.mrx.new`; не заканчивать переименование целого `.new`; удалять без обрезания; не сверять суммы. Все обязаны уронить тесты. **Commit.** `git commit -m "Add master password"`

### Task 8: Мастер-пароль: смена, выключение, начать заново

**Files:**
- Modify: `crates/mrx-store/src/{master,leftovers}.rs`
- Test: `crates/mrx-store/tests/master_changes.rs`, дополнение `crash.rs`

**Interfaces:**
- Consumes: всё из задачи 7.
- Produces:

```rust
impl Store {
    /// delete: согласие на файлы из older_password. Есть другие: FilesLeft.
    pub fn change_master_password(&mut self, old: &SecretString, new: &SecretString, delete: &[String]) -> Result<Vec<Warning>, MasterError>;
    pub fn remove_master_password(&mut self, old: &SecretString) -> Result<Vec<Warning>, MasterError>; }
pub enum Keep { OpenFiles, Vault }
impl LockedStore { // всё под той же блокировкой
    /// Ответ на Conflict; пароль проверяется снова.
    pub fn resolve(self: Box<Self>, password: &SecretString, keep: Keep) -> Result<Opened, (Box<LockedStore>, UnlockFailure)>;
    pub fn open_files(&self) -> io::Result<Vec<String>>; // показать перед start_over
    pub fn start_over(self: Box<Self>, delete: &[String]) -> Result<Opened, (Box<LockedStore>, MasterError)>; }
```

- [ ] **Step 1: Падающие тесты**
  - `returned_old_vault_destroys_nothing`: копия `vault.mrx`, выключить мастер-пароль, добавить сервер, пароль и ключ сервера, вернуть старый `vault.mrx`, ввести старый пароль → `Conflict`, папка побайтно прежняя. `Keep::OpenFiles`: новое дерево, пароль и ключ на месте. `Keep::Vault`: они целы в `.outside-…`.
  - `old_password_opens_nothing_after_a_change`: в папке есть `vault.mrx.outside-…` и `.locked-…`; без согласия `FilesLeft` с именами и прежняя папка; после согласия старый пароль не открывает ни один файл.
  - `round_trip_keeps_everything`: включить, сменить, выключить; `Document` равен исходному. `wrong_old_password_changes_nothing`.
  - `start_over_keeps_the_locked_file`: данные пусты, старый файл открывается прежним паролем. `start_over_never_opens_leftovers`: включение и выключение прерваны на каждом шаге, затем `start_over` с согласием, тоже с остановкой на каждом шаге и потерей удалений; ни дерево, ни пароли, ни ключи серверов без мастер-пароля не открываются. Без согласия, при ссылке или если файл не стирается — ошибка, `vault.mrx` на месте.
  - `crash.rs`: остановка после каждой операции смены, выключения и `resolve`. `open` и верный пароль дают весь `Document`, копии под старым паролем после `unlock` нет. При потере имён допустим и `Conflict`: любой ответ на него даёт тот же `Document`.
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация** по таблице «Переходы».
- [ ] **Step 4:** Expected: PASS. Мутации: не заменять `.bak` при смене; при выключении не записать суммы заранее; `start_over` без проверки согласия. Все обязаны уронить тесты. **Commit.** `git commit -m "Add master password changes"`

### Task 9: Windows: DPAPI, папка данных, вторая копия программы

**Files:**
- Create: `crates/mrx-store/src/dpapi.rs` (`cfg(windows)`), `crates/mrx-app/src/instance.rs`
- Modify: `crates/mrx-app/src/{main,system}.rs`, `scripts/check-imports.ps1` (добавить `crypt32.dll`, часть Windows 10), `Cargo.toml`
- Test: `crates/mrx-store/tests/dpapi.rs`, модульные тесты `system.rs` и `instance.rs`

**Interfaces:**
- Produces:

```rust
pub struct Dpapi; impl KeyProtector for Dpapi { .. }
pub struct DataDir { pub path: PathBuf, pub portable: bool }
pub fn data_dir(exe: &Path, app_data: Option<&OsStr>) -> Result<DataDir, NoDataDir>;
/// Показывает окно работающей копии. false: окно не найдено.
pub fn show_running_copy(pid: u32) -> bool;
```

- [ ] **Step 1: Падающие тесты.** Их выполняет задание `windows` в CI под настоящей учётной записью машины:
  - `dpapi_round_trip`: 32 байта туда и обратно; `blob` не содержит исходных байтов; два вызова дают разное;
  - `changed_blob_never_gives_the_key`: переворот каждого байта даёт ошибку или не тот ключ, без окна и паники. Код ошибки тест не проверяет: по документации он бывает разным, а вызов может и удаться с испорченным результатом;
  - `store_with_dpapi_survives_a_restart`: `open`, пароль, `save`, новый процесс теста открывает и читает его;
  - `portable_file_wins`, `empty_app_data_is_an_error` (обычные тесты путей).

  Отказ под **другой** учётной записью CI не проверяет: второго пользователя с профилем там нет. Поведение программы при отказе проверено на Linux через `FakeProtector`, сам отказ Windows — пункт ручной проверки (задача 17).
- [ ] **Step 2:** Push. Expected: `windows` красный на этих тестах.
- [ ] **Step 3: Реализация.** `CryptProtectData` и `CryptUnprotectData` с `CRYPTPROTECT_UI_FORBIDDEN`, без `LOCAL_MACHINE`: ключ доступен только этой учётной записи. Дополнительные байты — постоянная `mRemoteX secrets v1`: они не секрет, а защита от путаницы с чужими данными. Память от Windows затирается до `LocalFree`. Любой отказ — `Refused` с кодом. Порча файла сюда не доходит, её раньше ловит SHA-256. Окно пишет: `Windows cannot open the saved passwords. This happens after a move to another computer or account.` Оно ничего не удаляет само; `start_new_secrets` — только по кнопке.
- [ ] **Step 4: Поиск DLL.** Первая строка `main`: `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`. Иначе `alacritty_terminal` берёт `conpty.dll` из папки exe или из `PATH`, и чужая DLL попала бы в процесс с расшифрованными паролями. Проверить, что окно и системный выбор файла открываются.
- [ ] **Step 5: Вторая копия (решение 1).** `InUse`: найти окно процесса из `instance.pid` с именем `mRemoteX.exe`, развернуть, вывести вперёд, выйти с кодом 0. Окно не найдено (другой компьютер, другая учётная запись): сообщение `This data folder is in use by another copy of mRemoteX`.
- [ ] **Step 6:** Expected: CI зелёный. **Commit.** `git commit -m "Protect secrets with DPAPI"`

### Task 10: Доверенные ключи в хранилище и замена ключа

**Files:**
- Modify: `crates/mrx-ssh/{Cargo.toml,src/hostkey.rs,src/transport.rs,src/lib.rs}`, `crates/mrx-ssh/tests/{hostkey,common/mod}.rs`, `crates/mrx-app/src/main_window/known_keys.rs`
- Create: `crates/mrx-app/src/saver.rs`

**Interfaces:**
- Produces:

```rust
/// Сохраняет весь список. Может ждать диск; вызывается не из потока окна.
pub trait KnownHostsFile: Send + Sync + 'static { fn save(&self, records: &[HostRecord]) -> Result<(), SaveKeysError>; }
pub enum SaveKeysError { ChangedOutside, Failed(String) } // ChangedOutside → HostKeyError::Conflict
impl HostKeyStore {
    pub fn new(records: Vec<HostRecord>, file: Arc<dyn KnownHostsFile>) -> Result<Self, HostKeyError>;
    /// Заменяет ключ, только если старый и новый отпечатки — те, что видел пользователь.
    pub fn replace(&self, host: &HostId, old: &str, new: &str) -> Result<(), HostKeyError>; }
// saver.rs: один поток владеет Store; порядок заданий сохраняется.
pub struct Saver { /* канал */ }
impl Saver { pub fn save(&self, part: Part) -> oneshot::Receiver<Result<Vec<Warning>, StoreError>>; }
impl KnownHostsFile for Saver { .. }
```

- [ ] **Step 1: Падающие тесты:** `replace_needs_both_fingerprints` (сервер успел показать третий ключ: отказ, список прежний); `replace_without_a_refused_connection_is_refused`; `not_saved_means_not_trusted` и `not_saved_means_not_replaced`; `replaced_key_connects_without_a_restart` (настоящий sshd со вторым ключом); `trusting_a_trusted_key_writes_nothing`; `outside_change_is_a_conflict` (`trust` и `replace` → `Conflict`, ключ не принят, соединения нет); `tree_save_keeps_a_key_trusted_meanwhile` (хранилище с мастер-паролем: дерево взято, ключ сервера A принят, ключ B заменён, затем дерево записано; после открытия A и B на месте; то же в обратном порядке). Прежние проверки `is_err()` сравнивают с `Changed`. Тест `a_save_that_hangs_holds_up_no_other_tab` остаётся.
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация.** Ключами серверов владеет только `HostKeyStore`: при запуске он забирает `Document::known_hosts`, и никто другой не посылает `Part::KnownHosts`. Каждая запись несёт одну часть, остальные `Store` берёт из последнего записанного, поэтому дерево не может вернуть старые ключи. Нынешнее слияние с файлом уходит: папку держит одна копия, а любое чужое изменение — `Conflict` и совет перезапустить программу. Проверяет это `Store`, один раз для `known_hosts.json` и `vault.mrx`. `HostKeyStore` больше не знает пути, формата и блокировки: формат перешёл в `mrx-store`, папку держит одна программа. Отвергнутый ключ хранится в памяти до закрытия программы, чтобы `replace` записал именно его. Окно пока открывает хранилище без мастер-пароля: включить его ещё негде.
- [ ] **Step 4: Окно [решение автора].** В сообщении `The key of the server has changed` остаётся только `Close`. Замена — пункт `Replace server key…` в меню вкладки (в меню сервера он появится в задаче 13): оба отпечатка, причина для осторожности, по умолчанию `Cancel`. Она не запускает подключение сама. Совет править `known_hosts.json` руками убирается.
- [ ] **Step 5:** Expected: PASS, CI зелёный. **Commit.** `git commit -m "Allow an explicit host key change"`

### Task 11: Вход: вопросы сервера, ключи, время ожидания

**Files:**
- Create: `crates/mrx-ssh/src/login.rs`
- Modify: `crates/mrx-ssh/src/{auth,session,transport,error,lib}.rs`, `crates/mrx-ssh/tests/common/mod.rs`, `crates/mrx-app/src/{connect_form,session_tab}.rs`, `tests/fixture/*`
- Test: `crates/mrx-ssh/tests/{login_rules,prompts}.rs`

**Interfaces:**
- Produces:

```rust
pub enum AuthMethod { Password(Option<SecretString>), KeyFiles { paths: Vec<PathBuf>, passphrase: Option<SecretString> } }
// ConnectRequest получает: pub keepalive: Option<Duration>
pub enum LoginQuestion { // без секретов, тексты уже безопасны
    Password { host: HostId, user: String, retry: bool }, Passphrase { path: PathBuf, retry: bool },
    Server { host: HostId, name: String, instructions: String, prompts: Vec<ServerPrompt> } }
pub struct ServerPrompt { pub text: String, pub echo: bool }
pub trait LoginPrompt: Send + Sync + 'static { fn ask(&self, question: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>>; }
pub struct NoLogin; impl LoginPrompt for NoLogin { .. } // всегда None
pub fn spawn_session(rt: &Handle, request: ConnectRequest, keys: Arc<HostKeyStore>, prompt: Arc<dyn HostKeyPrompt>,
    login: Arc<dyn LoginPrompt>, sink: Box<dyn SessionSink>) -> SessionHandle;
```

- [ ] **Step 1: Падающие тесты** против sshd. В fixture добавляются пакет `libpam-google-authenticator` (Ubuntu 26.04, 1.11) и порт 2225: `PAMServiceName sshd-code`, в этой службе после `common-auth` строка `auth required pam_google_authenticator.so`. Проверено в контейнере с OpenSSH 10.2: сервер спрашивает `Password:`, затем `Verification code:`. Код — одноразовый запасной из `~/.google_authenticator`: `test-linux.sh` создаёт его на запуск, как пароль, и он годится на один вход, поэтому порт берёт один тест. Остальные вопросы задаёт сервер russh внутри `login_rules.rs`, он там уже есть:
  - `one_time_code_is_asked_and_never_filled_in`: порт 2225; сохранённый пароль ушёл один раз, код спрошен, вход удался;
  - `second_password_question_goes_to_the_user`; `new_password_question_goes_to_the_user`;
  - `no_saved_password_asks`, `wrong_password_asks_again_twice`: всего три попытки, затем `AuthFailed`;
  - `wrong_passphrase_asks_before_connecting`; `second_key_is_tried`;
  - `time_of_the_human_does_not_count`: ответ через срок `auth` плюс секунда, вход удался; `closing_the_tab_ends_the_question`: получатель закрыт;
  - `hostile_prompts_are_cut`: больше 10 вопросов → `Protocol`; текст до 500 символов, без управляющих знаков и знаков направления письма;
  - `silent_server_is_noticed`: keepalive 1 с, соединение идёт через TCP-посредника внутри теста, который после входа перестаёт передавать байты, но не закрывает сокеты → `ConnectionLost` за 5 с; `key_file_on_a_dead_disk_times_out` (именованный канал).
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация.** Правило автоответа не меняется: один раз за вход, только на единственный скрытый вопрос, где `is_password_prompt` истинно. `partial_success` продолжает вход следующим методом сервера. `keepalive_max` 3, `None` выключает. Ответ `None` или закрытое окно — новая ошибка `SshError::LoginCancelled`. До задачи 14 окно передаёт `NoLogin`: программа собирается и работает как раньше.
- [ ] **Step 4:** Expected: PASS. **Commit.** `git commit -m "Ask the user during login"`

### Task 12: Запуск программы и сохранение

**Files:**
- Create: `crates/mrx-app/src/unlock.rs`, `crates/mrx-app/src/start.rs`
- Modify: `crates/mrx-app/src/{main,main_window,saver,fatal}.rs`
- Test: модульные тесты с `gpui_kit::test`, как в `main_window/tests.rs`

**Interfaces:**
- Consumes: `open`, `Opened`, `Recovery`, `OpenError`, `LockedStore`, `Saver`.
- Produces:

```rust
pub enum StartScreen { Loading, Locked { wrong: bool, busy: bool }, Problem(Box<Recovery>), Stopped(OpenError), Ready }
pub struct Workspace { pub document: Document, /* Saver, состояние сохранения */ }
impl Workspace { /// Единственный путь для правок: команда, затем запись.
    pub fn run(&mut self, command: Command, logins: LoginChange, cx: &mut Context<Self>) -> Result<Option<NodeId>, CommandError>;
    pub fn unsaved(&self) -> Option<&SharedString>; }
```

- [ ] **Step 1: Падающие тесты:** `locked_window_shows_nothing_of_the_data` (ни дерева, ни вкладок, ни имён в заголовке); `wrong_password_keeps_the_window_and_clears_the_field`; `enter_unlocks_once` (два Enter подряд, одна проверка); `newer_file_offers_only_close` (и `UnlockFailure::Newer`); `outside_change_offers_restart` (у ключей серверов нет `Keep mine`); `start_over_names_what_it_deletes`; `damaged_vault_offers_no_start_without_it`; `conflict_closes_without_changes` (по умолчанию `Close`); `panic_text_reaches_nobody`; `damaged_file_asks_before_using_the_copy`; `failed_save_stays_visible_until_a_save_works`; `closing_waits_for_the_last_save` (не дольше 5 с, затем вопрос); `second_main_thread_panic_is_shown`.
- [ ] **Step 2:** Push. Expected: `windows` красный. **Step 3: Реализация.** Чтение, Argon2 и запись идут вне потока окна. Повреждённый файл: `Use the previous copy` (с временем копии), `Start without it`, `Close`; у `vault.mrx` вместо второго `Start over`; выбирает человек, сама программа ничего не подменяет **[решение автора]**. Для `known_hosts.json` сказано: без него все серверы станут неизвестными. `fatal.rs`: ветка `verbose` убирается, отладочная сборка тоже пишет только место паники. `panic_text_reaches_nobody` запускает сам себя отдельным процессом с настоящим `install_panic_hook`, паника с `hunter2-Щука` в главном и в другом потоке; в stdout и stderr этих байтов нет, место есть. Ошибка записи — красная полоса `Changes are not saved: …` с кнопкой `Try again`.
- [ ] **Step 4:** Expected: CI зелёный. **Commit.** `git commit -m "Open the store and unlock it"`

### Task 13: Дерево и свойства в окне

**Files:**
- Create: `crates/mrx-app/src/password_clipboard.rs`, `crates/mrx-app/src/tree_view.rs`, `crates/mrx-app/src/tree_view/{drag,menu}.rs`, `crates/mrx-app/src/properties.rs`, `crates/mrx-app/src/properties/fields.rs`
- Modify: `Cargo.toml`, `crates/mrx-app/src/main_window/render.rs`, `crates/mrx-app/src/strings.rs`
- Test: модульные тесты

**Interfaces:**
- Consumes: `Workspace::run`, `Tree::{resolve,find}`, `CommandError::LoginChanges`.
- Produces: `pub enum TreeRequest { Open(NodeId), ReplaceKey(NodeId) }` (событие `TreeView`); `pub fn drop_target(row: NodeId, kind: RowKind, part: f32) -> Drop`, `pub enum Drop { Before(NodeId), Into(NodeId), After(NodeId) }`.

```rust
impl Workspace { /// После согласия. Пароль идёт из Secrets прямо в буфер, окно его не получает.
    pub fn copy_password(&mut self, id: NodeId, cx: &mut Context<Self>) -> Result<(), CopyError>; }
pub trait PasswordClipboard { // WindowsClipboard и поддельный для тестов
    fn put(&self, password: &SecretString) -> Result<Ticket, CopyError>;
    /// Очищает, только если в буфере всё ещё наше значение.
    fn clear(&self, ticket: Ticket) -> Result<(), CopyError>; }
pub struct Ticket(u32); // номер состояния буфера, не пароль
pub enum CopyError { NothingSaved, Busy, Failed } // без текста
```

- [ ] **Step 1: Падающие тесты:** `drop_targets` (верхняя и нижняя четверть строки папки — до и после, середина — внутрь; у сервера две половины); `search_shows_matches_with_their_folders` и `clearing_search_restores_expanded_folders`; `delete_names_what_goes` (`Delete "Prod"? 2 folders and 14 servers…`, по умолчанию `Cancel`); `login_change_asks_first` (перенос, адрес, порт папки; названы серверы, до ответа дерево прежнее, по умолчанию `Cancel`); `inherited_field_shows_its_folder` (`2200 — from "EU"`); `clearing_an_own_field_inherits_again`; `properties_never_receive_a_saved_password` (в поле пусто, рядом `Saved`); `copying_asks_and_names_the_server` (до ответа буфер прежний; у унаследованного названа папка); `copied_password_is_cleared_once` (через 30 с и при выходе; другая запись в буфере цела); `new_copy_restarts_the_time`; на Windows `password_formats_are_set` и `foreign_clipboard_is_not_cleared`; `renaming_is_done_by_enter_and_dropped_by_escape`.
- [ ] **Step 2:** Push. Expected: красный. **Step 3: Дерево.** `gpui_component::tree` с `TreeState`; строки перетаскиваются через `on_drag` на содержимом строки, как советует документация `gpui-base`. F2 — имя, Delete — удалить, Enter и двойной щелчок — открыть, Ctrl+F — поиск, правая кнопка — меню. Над деревом меню, `+ Server` и `+ Folder`. Клавиши работают, только когда фокус в дереве: Delete в терминале остаётся у терминала.
- [ ] **Step 4: Свойства.** Под деревом, граница двигается. Каждое наследуемое поле: значение, откуда оно, переключатель `Own / Inherit`. Правка записывается при уходе из поля или по Enter. Пароль: `Inherit`, `Ask every time`, `Saved` с `Change…`, `Copy password…` и `Remove` (решение 3). На экран пароль не выводится никогда. У парольной фразы копирования нет **[решение автора]**. Под `Command after login`: `This is plain text. Do not put passwords here.` Путь к ключу выбирается системным окном (`prompt_for_paths`).
- [ ] **Step 5: Копирование пароля [решения автора].** Вопрос: `Copy the password of "web-01"? Other programs can read the clipboard. It is cleared after 30 seconds.`, для унаследованного ещё `The password comes from the folder "Prod".` По умолчанию `Cancel`.
  - `ClipboardItem` в GPUI своих форматов Windows не ставит, поэтому `windows-sys`. `OpenClipboard` с настоящим окном: с `NULL` после `EmptyClipboard` запись не удаётся.
  - Сначала три формата, затем `CF_UNICODETEXT`: `ExcludeClipboardContentFromMonitorProcessing` (любые данные), `CanIncludeInClipboardHistory` и `CanUploadToCloudClipboard` (DWORD 0). Не встал хоть один — буфер очищается, пароль не копируется. Форматы действуют на журнал и облако Windows; чужой программе они читать не мешают.
  - После `CloseClipboard` берётся `GetClipboardSequenceNumber`, затем проверяется, что владелец — наше окно. При очистке буфер открывается, номер и владелец сверяются, и только тогда `EmptyClipboard`. Сам пароль для сравнения не хранится. При выходе очистка идёт до закрытия окна. Буфер занят — короткие повторы, затем `The clipboard could not be cleared`.
  - Промежуточный UTF-16 затирается. После аварийного завершения пароль останется в буфере: это сказано в README.
- [ ] **Step 6:** Expected: CI зелёный. **Commit.** `git commit -m "Add connection tree and properties"`

### Task 14: Подключение из дерева и вкладки

**Files:**
- Create: `crates/mrx-app/src/login_dialog.rs`, `crates/mrx-app/src/main_window/{connect,restore}.rs`
- Modify: `crates/mrx-app/src/{session_tab,tabs}.rs`, `crates/mrx-app/src/connect_form.rs` (становится строкой быстрого подключения)
- Test: модульные тесты

**Interfaces:**
- Consumes: `Resolved`, `Secrets`, `LoginPrompt`, `SavedTab`, `parse_address`.
- Produces: `pub fn request_for(document: &Document, id: NodeId, size: PtySize) -> Result<ConnectRequest, ConnectProblem>`; `pub enum ConnectProblem { NoUser, NoKeyFile }`; `TabState::Waiting` (вернулась при запуске, ждёт щелчка); `TabList::move_tab(from, to)`.

- [ ] **Step 1: Падающие тесты:** `request_takes_inherited_values`; `double_click_opens_another_tab`; `moved_tabs_keep_ctrl_tab_order`; `enter_reconnects_only_a_finished_tab` (прокрутка остаётся; Enter в живой вкладке уходит серверу); `key_and_login_errors_do_not_reconnect_by_themselves`; `login_command_runs_once_after_connect`; `password_is_saved_only_after_the_server_took_it` (флажок `Save`, вход не удался — ничего не записано); `password_is_not_saved_for_a_changed_server` (во время входа меняются адрес, порт папки, пользователь или сервер удалён: `SetSecret` не посылается, окно говорит об этом); `deleted_server_keeps_its_open_tab`; `restored_ssh_tabs_wait_for_a_click` (ни одного соединения); `tab_of_a_deleted_server_is_not_restored`.
- [ ] **Step 2:** Push. Expected: красный. **Step 3: Реализация.**
  - Быстрое подключение `user@host:port` (решение 6): окно входа с паролем или ключом, флажок `Save to the tree` выключен.
  - Окно входа показывает сервер и пользователя, вопросы идут по одному. Поля скрыты, если сервер не разрешил показ. Флажок `Save password` выключен, его нет у вопросов самого сервера: одноразовый код не сохраняется.
  - Введённый пароль сохраняется, только если узел сейчас даёт те же адрес, порт и пользователя, что в начале этого входа (для фразы ещё и тот же файл ключа). Иначе `Password not saved: the server was changed during login.`
  - Обрыв: последняя строка `Connection lost. Press Enter to reconnect.` Сохранённый пароль снова отправляется не больше одного раза за вход.
  - Команда после входа отправляется после `Connected` как набранный текст с Enter.
  - `session.json` пишется через секунду после изменения вкладок и при выходе. Возвращаются SSH и локальные вкладки; tmux — этап 3 **[решение автора]**.
- [ ] **Step 4:** Expected: CI зелёный. **Commit.** `git commit -m "Connect from the tree"`

### Task 15: Локальная вкладка

**Files:**
- Create: `crates/mrx-local/{Cargo.toml,src/lib.rs,src/shells.rs,src/session.rs}`
- Modify: `crates/mrx-app/src/{session_tab,terminal_view}.rs`, `scripts/test-linux.sh`
- Test: `crates/mrx-local/tests/session.rs`, модульные тесты `shells.rs`

**Interfaces:**
- Produces:

```rust
pub struct LocalShell { pub id: String, pub name: String, pub program: PathBuf, pub args: Vec<String> }
pub fn installed_shells(system: &dyn System) -> Vec<LocalShell>; // System: файлы, переменные, вывод wsl.exe
pub fn parse_wsl_list(output: &[u8]) -> Vec<String>; // UTF-16LE от "wsl.exe --list --quiet"
pub trait LocalSink: Send + 'static { fn on_output(&mut self, bytes: &[u8]) -> Vec<u8>; fn on_end(&mut self, end: LocalEnd); }
pub enum LocalEnd { Exited(Option<i32>), Failed(String) }
pub fn spawn_local(shell: &LocalShell, cols: u16, rows: u16, sink: Box<dyn LocalSink>) -> LocalHandle; // send, resize, close
```

- [ ] **Step 1: Падающие тесты** (Linux, `/bin/sh`): `echo_and_exit_code` (вывод до конца, затем `Exited(Some(3))`); `resize_reaches_the_program` (`stty size`); `close_ends_the_shell` (PID исчез за 2 с, в том числе во время `yes`); `slow_window_stops_the_flood` (как `slow_reader_stops_the_server`); `missing_program_is_an_error`. `shells.rs`: `wsl_names_are_read` (UTF-16, `\r\n`, имя с пробелом; `docker-desktop` скрыт); `no_wsl_is_no_error`. Windows CI: `cmd_runs_from_a_path_with_spaces`, `powershell_echoes_cyrillic`.
  Контейнеру тестов в `test-linux.sh` добавляются `USER=tester` и `SHELL=/bin/sh`: у его пользователя нет записи в `passwd`, и без них `tty` не запускает shell.
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация.** `alacritty_terminal::tty::new` и один поток на вкладку с `Poller`. Чтение на Windows даёт 0 и при пустом канале, и в конце, поэтому конец — это `ChildEvent::Exited` плюс вычитанный остаток. Программы берутся по полным путям из `System32` и `Program Files`, не из `PATH`; путь передаётся сразу в кавычках, потому что `tty` сам их не ставит. Список WSL читается вне потока окна не дольше 5 с.
- [ ] **Step 4: Окно.** Меню `+` у вкладок. Без записи в дереве. Shell закончился: код выхода, Enter запускает заново.
- [ ] **Step 5:** Expected: PASS, CI зелёный. **Commit.** `git commit -m "Add local shell tabs"`

### Task 16: Настройки, темы и окна мастер-пароля

**Files:**
- Create: `crates/mrx-app/src/settings.rs`, `crates/mrx-app/src/settings/{view,master}.rs`, `crates/mrx-store/src/settings.rs`
- Modify: `crates/mrx-app/src/main_window/render.rs`
- Test: `crates/mrx-store/tests/settings.rs`, модульные тесты окна

**Interfaces:**
- Produces: `pub struct Settings { pub theme: ThemeChoice, pub right_click_pastes: bool, pub scrollback: u32, pub connect_timeout_secs: u16, pub window: Option<WindowPlace>, pub tree_width: u16 }`; `enum ThemeChoice { System, Light, Dark }`; `load_settings(dir) -> (Settings, Option<Warning>)`, `save_settings(dir, &Settings)`.

- [ ] **Step 1: Падающие тесты:** `settings_have_no_connection_data` (список полей закреплён тестом: файл открыт и с мастер-паролем); `damaged_settings_become_defaults_and_are_kept`; `newer_settings_are_not_overwritten`; `scrollback_is_limited` (от 100 до 100 000, действует для новых вкладок); `window_outside_all_screens_is_centered`; `master_dialog_needs_two_equal_passwords`; `turning_on_warns_about_loss_first`; `turning_on_names_extra_files` и `changing_names_files_with_older_passwords` (без согласия ничего не меняется).
- [ ] **Step 2:** Expected: FAIL. **Step 3: Реализация.** Тема через `Theme::sync_system_appearance` и `observe_window_appearance`; терминал тёмный в обеих темах (решение 5). Срок подключения заменяет `Timeouts::tcp`. Мастер-пароль: `Set…`, `Change…`, `Remove…`; перед включением текст `If you forget it, the server list and all passwords are lost. Nobody can restore them.` и флажок `I understand`, строка о резервных копиях. После закрытия окна поля очищаются. `Load test` виден только при запуске с `--load-test` (решение 7).
- [ ] **Step 4:** Expected: CI зелёный. **Commit.** `git commit -m "Add settings and master password dialogs"`

### Task 17: Приёмка этапа

**Files:**
- Create: `docs/stage1-check.md`
- Modify: `AGENTS.md`, `CHANGELOG.md`, `README.md`, `.github/workflows/ci.yml` (текст выпуска: это больше не прототип)

- [ ] **Step 1: Сквозной поиск секретов.** Тест `no_secret_leaves_the_program`: вход с паролем `hunter2-Щука` на sshd, неверный пароль, испорченные файлы, ошибка записи; копирование пароля с занятым буфером, паника в потоке сеанса. Тест идёт отдельным процессом в отладочной сборке; его stdout и stderr, тексты ошибок, `Debug` всех событий и папка данных пароля не содержат.
- [ ] **Step 2: Список для тестировщика** по-русски, с полем для ответа, без адресов и имён: 300 строк под нагрузкой и IME; дерево, перетаскивание, свойства; htop, vim, tmux мышью, выделение и копирование; пароль после перезапуска; папка данных под другой учётной записью или на другом компьютере; вторая копия программы; мастер-пароль: включить, перезапустить, сменить, забыть; `Copy password…`: вставить, затем проверить, что в `Win+V` пароля нет, а через 30 с и после выхода буфер пуст; одноразовый код; замена ключа; сон компьютера и Enter; PowerShell, cmd, WSL; светлая тема, 150 %; память: 10 вкладок, порог 500 МБ (запуск с `--load-test`).
- [ ] **Step 3: Проверка.** Полный `scripts/test-linux.sh`, зелёный CI на том же коммите, мутационный прогон по `mrx-core`, `mrx-store` и `input_order.rs`. В отчёте названо всё, чего на Windows никто не видел.
- [ ] **Step 4: Commit.** `git commit -m "Add stage 1 checklist"`. Тестовый выпуск — тегом, после приёмки владельцем.

---

## Отложенные замечания этапа 0

**Взяты в этот план:** порядок ввода; Ctrl+/ и Ctrl+Shift+6 на русской раскладке (1); четыре замечания о лицензиях (2); мышь, знаки на одной ячейке без предела, обрезанный посреди буквы заголовок, предпросмотр вставки, огромная вставка, текст IME при потере фокуса, размер `terminal_view.rs` и `paint.rs` (3); замена ключа без перезапуска, лишняя запись, слабые проверки и длина `hostkey.rs` (10); одноразовый код, файл ключа на мёртвом диске, размер `transport.rs` (11); вторая паника главного потока, размер `main_window.rs` (12).

**Закрыты ещё на этапе 0:** лицензии в ZIP, запуск exe на Windows, долгий `CSI b`, Ctrl+[ и соседние клавиши, причина несохранённого ключа, нулевая ширина ячейки, изменение размера всех вкладок разом, тест окна о смене ключа, влияние чужих паник на тест. Комментарий о пределе OSC и строки старого плана правятся вместе с OSC 52 или не нужны.

| Не берём | Почему |
|---|---|
| Нет CI для чужих pull request | Чужих правок пока нет; решить до приглашения участников, этап 5 |
| Версия Rust записана в двух местах | Правило есть в `AGENTS.md`, расхождение ломает проверку сразу |
| Нет автотеста выхода, когда окно не открылось | Проверено вручную, код не меняется |
| Вывод перед отказом сервера в shell теряется | Ошибка видна, теряется только пояснение сервера |
| Новый ключ сервера посреди сеанса выглядит как обрыв | Соединение закрыто безопасно, случай редкий |
| Парольная фраза видна в списке процессов при создании тестовых ключей | Только тест, фраза на один запуск |
| Разборщик держит около 2 МБ на вкладку | Входит в измеренные 353 МБ |
| Ответ о цвете берёт палитру конца порции; режим 2026 объявлен, но не копит кадр | Вреда не видели; смотреть вместе с мерцанием на этапе 5 |
| Враждебный вывод: `ESC[2J` и `ESC#8` до 80 мс, сумма `CSI Z` на очень широком окне, REP с 32 параметрами, столбец курсора | Окно не зависает, нужен злой сервер |
| Предел 32 МБ в тесте потока можно сделать строже | Измерено 4,7 МБ, рост тест ловит |
| Около 48 кадров в секунду на мониторе 144 Гц | На глаз незаметно, замер на этапе 5 |
| Перенос 10 000 строк при изменении ширины в потоке окна | Скрытые вкладки уже идут по одной с паузами |
| Счётчики раз в секунду берут замки терминалов | Паузы под нагрузкой: 0,00 с |
| Единицы измерения собираются вне `strings.rs`; тихий `Flood` без данных о памяти | Только нагрузочный тест, он скрыт |
| Комментарий о раскладке в `input.rs`; Ctrl+Alt+Space; тесты Alt+Tab и Alt+Escape | Эти сочетания забирает Windows |
| Символическая ссылка вместо файла данных заменяется обычным файлом | Замена через переименование иначе не атомарна; перенаправить можно всю папку |
| `is_password_prompt` принимает и `Password for user@host:` | Так спрашивает PAM во FreeBSD, это обычный пароль |
| Очередь ввода без предела | Её заполняет только сам пользователь; вставка теперь ограничена |

**Не входит в этап:** импорт (2); tmux, его вкладки и режим двойного щелчка с сессиями (3); статусы и «следующий ждущий агент» (4); поиск по прокрутке, OSC 52 с пределом 4096 байт и разрешением на сервер, ссылки (5). Описание узла и исходный тип RDP/VNC приходят с импортом (2), недавние папки и режим двойного щелчка — с tmux (3).

## Решения владельца

Приняты 25.12.2026.

| № | Вопрос | Решение |
|---|---|---|
| 1 | Программу запустили второй раз с теми же данными | Показать уже открытое окно, данные пишет одна копия |
| 2 | Сменили мастер-пароль: что с предыдущей копией | Сразу заменить: старый пароль не открывает ни базу, ни её копию. Отложенные раньше файлы под старыми паролями программа называет и меняет пароль только после согласия их удалить. Если забыт новый пароль, копия не поможет |
| 3 | Можно ли посмотреть сохранённый пароль | Скопировать в буфер обмена после вопроса. На экране не показывать никогда |
| 4 | Сервер перетащили в папку, где другие логин или пароль | Спросить, только если вход меняется |
| 5 | Терминал в светлой теме | Остаётся тёмным |
| 6 | Чем входить при быстром подключении | Каждый раз спрашивать пароль или ключ, рядом флажок «сохранить в дерево» |
| 7 | Меню `Load test` | Показывать только при запуске с `--load-test` |

## Проверка плана

- **Спека.** Раздел 4: задачи 3, 13, 14, 16. Раздел 5: 3, 14, 15, 16. Раздел 6: 10, 11, 14. Раздел 9: 5–9, 12, 14, 16. Раздел 12: команды и `Protocol` в 4, единый путь правок в 12. Раздел 13, сценарии этапа: неверный пароль и одноразовый код (11), неизвестный и изменённый ключ (10), .ppk версий 2 и 3 (уже есть в `session.rs`, остаются), включение мастер-пароля без открытых копий (7).
- **Осознанные пробелы.** Настоящий отказ DPAPI под чужой учётной записью, IME под нагрузкой и вид окна проверяет человек (17). Воспроизвести порядок ввода на Windows может не получиться (1). Потерю питания проверяет только `FailingDisk`: сохранность имён на NTFS документация не обещает (5).
- **Риски.** Перехват сообщений и ограничение поиска DLL меняют поведение всего процесса: если сломается системное окно или IME, отступление для первого — вариант Б, для второго — своя обёртка ConPTY без поиска `conpty.dll`. Переход к мастер-паролю стирает открытые файлы, поэтому задачи 7 и 8 не принимаются без теста на каждую точку сбоя и на потерю имён. Правило скан-кода опирается на то, что `TranslateMessage` повторяет его в `WM_CHAR`; первый прогон теста на Windows это подтвердит или отменит.

# Этап 2: импорт. План реализации

Дата: 2026-12-27. Статус: утверждён владельцем 2026-12-27.
Пометка **[решение автора]** означает: спека этого не говорит, решение принято при написании плана и может быть отменено. Два вопроса о паролях решил владелец: раздел «Решения владельца».

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** перенести в mRemoteX серверы из mRemoteNG (`confCons.xml`, по желанию с паролями) и из `~/.ssh/config`: сначала предпросмотр, потом одно сохранение, исходный файл не меняется.

**Architecture:** новый crate `mrx-import` без GUI и без записи на диск превращает файл в список узлов `mrx_core::Import` и список замечаний. `mrx-core` сравнивает этот список с деревом и добавляет новое одной командой. Окно показывает предпросмотр и работает через `changes::run`, как любая другая правка. Разбор и расшифровка идут вне потока окна.

**Tech Stack:** Rust 1.100.1, gpui-kit 1.1.0, roxmltree 0.21.3, pbkdf2 0.13.0, sha1 0.11.0, aes-gcm 0.11.1.

**Spec:** `docs/superpowers/specs/2026-12-24-mremotex-v1-design.md` (разделы 10, 12, 13)

## Global Constraints

- Действуют все Global Constraints плана этапа 1 (`2026-12-25-stage1-connections.md`): лицензии, секреты, строки интерфейса на английском, файлы до 200 строк, Docker, вид коммитов, смысл «Expected: FAIL/PASS».
- mRemoteNG под GPL. Из него взяты только факты о формате; код, тестовые файлы и иконки не копировать.
- Исходный файл только читается. В репозитории нет чужих `confCons.xml`: образцы делаются своими с адресами из 192.0.2.0/24 и выдуманными паролями.
- Имена, адреса, пользователи и пароли из файла не попадают в журналы, `Debug`, тексты ошибок и паник. Ошибка разбора хранит только строку и столбец.
- Пределы: файл 32 МиБ, 200 000 узлов XML, 15 000 записей `Node` (было 20 000: с ними наибольший импорт на 32 уровнях давал `vault.mrx` 77 МБ при пределе 64 МиБ), 1 000 000 итераций PBKDF2, вложенность `MAX_DEPTH` (32). `~/.ssh/config` вместе с Include: 1 МиБ, 16 уровней, 1 000 файлов. Одно значение 4096 байт, весь текст результата 8 МиБ: длинная строка в `Host *` размножается по всем серверам.
- Новый crate добавляется в списки `-p` в `scripts/test-linux.sh`, в таблицу `AGENTS.md`; версии библиотек берутся из `Cargo.lock`, где они уже есть.
- Ветка `feat/stage2`. `feat/stage1` не менять, пока идёт её проверка; после слияния этапа 1 влить `main` сюда.

## Review Focus

1. Файл импортировали второй раз после переименований, переносов и правок в mRemoteX: правки целы, дублей нет (задача 3).
2. Сервер без своего пароля попал в папку с паролем: чужой пароль на него не уходит (задача 4).
3. Мастер-пароль набран неверно или забыт: можно повторить или импортировать без паролей; целиком зашифрованный файл честно отменяется (задачи 5, 7).
4. Файл испорчен, огромен или сделан нарочно (DTD, глубокая вложенность, миллиард итераций): понятная ошибка, окно не зависает (задачи 4, 5, 7).
5. В `~/.ssh/config` общие настройки стоят в `Host *` и в файлах Include: сервер получает то же, что получил бы от `ssh` (задача 6).

## Формат `confCons.xml`: что проверено по исходникам

Проверены 1.76.20 (пишет 2.6) и сборка 1.78.2 NB 3782 (пишет 2.9). Файлов 2.7 и 2.8 у нас не будет: их поддержка сделана по исходникам, и в отчёте это сказано.

| Что | Факт | Следствие |
|---|---|---|
| Корень `Connections` | `ConfVersion`, `EncryptionEngine`, `BlockCipherMode`, `KdfIterations`, `FullFileEncryption`, `Protected` | Не AES/GCM или версия ниже 2.6: импорт без паролей; если при этом файл зашифрован целиком — отмена. Выше 2.9: импорт с замечанием |
| Итерации | Без атрибута 1000; окно mRemoteNG даёт 1000–50 000 | Меньше 1000 или больше 1 000 000: пароли не читаем |
| Строка | Base64: соль 16, nonce 16, шифртекст, метка 16; соль — проверяемые данные; текст UTF-8 | `AesGcm<Aes256, U16>`, обычный `Aes256Gcm` с nonce 12 не подходит |
| Пароль файла | Один байт на символ, 0–255. На символе старше 255 библиотека mRemoteNG падает | Кодируем Latin-1. Кириллица в мастер-пароле невозможна: сразу «неверный пароль», без перебора |
| `Protected` | `ThisIsNotProtected` под стандартным паролем `mR3m` или `ThisIsProtected` под мастер-паролем | Пароль проверяется один раз, до расшифровки записей |
| Полное шифрование | В корне лежит Base64; внутри несколько `Node` без общего корня | После расшифровки обернуть в свой корень и применить все пределы заново |
| Наследование | В атрибут унаследованного поля пишется уже действующее значение, у пароля — пустая строка. С 2.7 `Inherit*` пишется, только если true. У прямых детей корня наследование не действует | `Protocol` и `Descr` брать как есть. `InheritX` у верхних узлов не учитывать |
| `Id` | GUID; у повторов mRemoteNG меняет второй при загрузке | Ключ повтора, см. ниже |
| DPAPI, хранилище ключей 1.78.2 | Относятся к настройкам и базе данных программы, не к `confCons.xml` | Читать нечего. Оговорка спеки о DPAPI закрывается без кода |

## Данные

### Модель

- `Node` получает `description: String` (одна строка, до 4096 байт) и `origin: Option<Origin>`. `Origin { source: OriginSource, key: String }`, `OriginSource::{MremoteNg, SshConfig}`.
- `NodeKind::Foreign { protocol: String, host: String }` — серая строка. Адрес может быть пустым. Порт, пользователь и пароль остаются в `own` и наследуются, как у сервера; пароль можно скопировать или убрать, входа по нему нет.
- `Duplicate` сбрасывает `origin` у копии и всего внутри: копия не считается импортированной.
- Ключ для mRemoteNG: у сервера `Id`; у второго с тем же `Id` — `<Id>#2` и дальше; без `Id` — путь из имён, как они записаны в файле, и номер среди одноимённых. У папки всегда путь, а не `Id`: до конца 2026 года mRemoteNG давал папке новый `Id` при каждой загрузке, и повторный импорт дублировал бы все папки. Для `ssh_config` — имя из `Host`, для папки — пустой ключ.

### `connections.json`, версия 2

```json
{"id": "51d2…", "type": "foreign", "protocol": "RDP", "name": "win-01", "host": "192.0.2.30",
 "description": "Test", "origin": {"from": "mremoteng", "key": "8c0e…"}, "own": {"port": 3389}}
```

- Пустые `description` и `origin` не пишутся. Версия растёт только у `connections.json`; у остальных файлов остаётся 1, поэтому общая константа `VERSION` делится по файлам.
- Каждый файл и каждая часть `vault.mrx` сверяются со своей наибольшей версией: `session` версии 2 — это `Newer`, хотя `connections` версии 2 читается.
- Файл версии 1 читается, и загрузка запоминает его версию. Перед первой записью, чем бы она ни была вызвана (дерево, вкладки, ключ сервера), старый файл сохраняется как `connections.json.v1`, с мастер-паролем — `vault.mrx.v1`: так обещал этап 1.
- Включение и смена мастер-пароля копию не делают, а уже лежащую удаляют по правилам этапа 1: старый пароль не должен открывать ничего. Выключение удаляет `vault.mrx.v1` вместе с `vault.mrx` и его `.bak`, иначе после нового включения он открывался бы прежним паролем.
- Копия пишется через `write_new`, поэтому сбой может оставить `*.v1.new`. Сейчас `leftovers.rs`, `leftovers/extra.rs` и `disk.rs::finish` таких имён не знают: открытое дерево осталось бы рядом с `vault.mrx`. Эти имена добавляются.
- Программа этапа 1 на версии 2 откажется открыться и ничего не испортит. Вернуться на неё можно через копию `.v1`, но пароли, которые после обновления сменили или удалили, она спросит заново; это написать в тексте выпуска.

### Как значения переходят в дерево

| Поле | Сервер | Папка |
|---|---|---|
| Порт | наследуется — пусто, иначе своё число | только если кто-то внутри наследует его через неё **[решение автора]**: папка mRemoteNG хранит порт RDP 3389, и новый SSH-сервер в ней получил бы его |
| Пользователь | наследуется — пусто; пустой — `""`, если у папки выше есть пользователь, иначе пусто | если не пуст или кто-то наследует |
| Пароль | наследуется — пусто; есть — сохранить; нет, не читали или не расшифрован — `ask` | если не пуст или кто-то наследует |
| Вход | `password`, если сохранён свой пароль или из файла унаследован сохранённый пароль папки; иначе пусто, чтобы ключ папки подействовал | пусто |
| `OpeningCommand` (2.7+) | команда после входа, только по отдельной галке, те же правила, что у пользователя **[решение автора]** | то же |

У папки «пусто» означает «наследуется от папки выше», поэтому поле, через которое кто-то внутри наследует пустое значение, пишется явно: `""` или `ask`.

**Главное правило: новый сервер входит ровно так, как в файле.** Таблица даёт только вид записи, а дерево могло измениться: импортированную папку перенесли, сменили ей порт, пароль или команду. Поэтому каждый новый сервер несёт с собой ожидаемый вход, и после добавления `mrx-core` сравнивает с ним `Tree::resolve`. Поле, которое разошлось, пишется серверу в `own`: порт, пользователь, команда (в том числе «нет команды», если галка снята). Пароль — тоже: если он пришёл не от той папки, что в файле, сервер получает `ask` и попадает в замечания. Если пароль той же самой папки сменил сам пользователь, новый сервер наследует новый: это обычное наследование. Ключи и пользователь папки `SSH config` тоже действуют такими, какими их оставил пользователь.

SSH1 становится обычным сервером с замечанием: mRemoteX входит только по SSH 2. SSH-запись без адреса пропускается с причиной. Перевод строки в описании становится пробелом.

### Повторный импорт

Узел с уже известным `origin` не меняется и не перемещается. Новый узел встаёт в папку с нужным `origin`, где бы она теперь ни была, в конец. Удалённый в mRemoteX узел считается новым и вернётся; предпросмотр показывает его среди добавляемых. Новые узлы mRemoteNG без папки идут в конец верхнего уровня.

## `~/.ssh/config`

- Сервером становится каждое имя в `Host` без `*`, `?` и `!`: `Host web db` даёт два сервера. Повтор имени сервера не добавляет. Адрес — `HostName`, без него имя.
- Расчёт по всему файлу сверху вниз: первое найденное `HostName`, `User`, `Port`; `IdentityFile` накапливаются. Если имя подходит под шаблон с `!`, блок не действует для этого имени, для остальных действует. Ключевые слова без учёта регистра, `ключ=значение`, кавычки, комментарии.
- `Include` раскрывается на своём месте **[решение автора]**: без него у многих файлов не видно серверов. Относительный путь — от `~/.ssh`, шаблоны `*` и `?`, несуществующий файл пропускается. Include внутри `Host` действует только для него. В его пути раскрываются `~`, `%%`, `%d`, `%u` и те же переменные; сетевой путь, не файл и слишком широкий шаблон пропускаются с замечанием.
- `Match all` действует как `Host *`. Остальные `Match` пропускаются целиком, до следующего `Host` или `Match`, вместе с их `Include`, и показываются как неподдерживаемые; `Match exec` никогда не запускается.
- Подстановки: `%%` и `%h` в `HostName`; `~`, `%%`, `%d`, `%h`, `%n`, `%p`, `%r`, `%u`, `${ИМЯ}` в `IdentityFile`. Из переменных только `HOME`, `USERPROFILE`, `HOMEDRIVE`, `HOMEPATH`, `USERNAME`, `USER`, `APPDATA`, `LOCALAPPDATA`: путь пишется в открытый файл, и токен из окружения не должен туда попасть. Они раскрываются после прохода по всему файлу: `User` и `Port` могут стоять ниже. Те же подстановки, кроме `~` и `%r`, действуют в `User`: так делает `ssh` 10. Ключ с другой подстановкой пропускается с замечанием. У сервера не больше 50 ключей. Значение `none` убирается из списка само, остальные ключи остаются.
- Есть свои ключи — `key_files` и `auth: KeyFile`. Был только `none` — `key_files: Some(vec![])` и `auth: Password`, чтобы ключи папки не подействовали. `IdentityFile` нет — оба поля пусты.
- Все серверы идут в папку `SSH config`. У неё в `own`: пользователь — имя учётной записи Windows, ключи — те из `id_rsa`, `id_ecdsa`, `id_ed25519`, что лежат в `~/.ssh`. Есть хоть один ключ — `auth: KeyFile`, иначе `Password`. Так поступает и `ssh`, если `User` и `IdentityFile` не указаны, а исправить это можно в одном месте **[решение автора]**. Папка создаётся, только если в неё есть что добавить.
- Прочие директивы называются в предпросмотре один раз с числом. Сервер с `ProxyJump` или `ProxyCommand` импортируется, в описание пишется `Needs ProxyJump: a direct connection may not work`; то же для `SSHTunnelConnectionName` из mRemoteNG.

## Окно импорта

Меню над деревом: `Import from mRemoteNG…` и `Import from SSH config…`. Путь подставлен, если файл есть: `%APPDATA%\mRemoteNG\confCons.xml` и `%USERPROFILE%\.ssh\config`; рядом `Browse…`.

```text
Import from mRemoteNG
File  [C:\Users\…\confCons.xml            ] [Browse…]

Will be added:   3 folders, 41 servers
Greyed out:      5 RDP, 1 VNC (kept in the tree, cannot be opened)
Already here:    12 (not changed)
Skipped:         1
  old-box: no address
Notes:
  2 servers use SSH 1 in mRemoteNG. mRemoteX uses SSH 2 only.
[ ] Also import saved passwords
[ ] Also import commands that run after login
      web-01: sudo -i
                                   [Cancel] [Import]
```

- Обе галки сняты по умолчанию; галка команд видна, только если они есть, и показывает каждую целиком: чужой файл не должен незаметно выполнить что-то на сервере. С галкой паролей для файла под мастер-паролем появляется поле `mRemoteNG password`. Неверный пароль — ошибка у поля, попыток сколько угодно. Целиком зашифрованный файл спрашивает пароль сразу, до предпросмотра.
- Расшифровка показывает `Reading passwords: 120 of 400` и отменяется. Сбой одной записи: сервер добавляется без пароля и назван в итоге.
- Перед применением план считается заново на текущем дереве. Если числа изменились, показывается новый предпросмотр.
- Итог mRemoteNG: `mRemoteNG keeps PuTTY keys outside of this file.` и список верхних папок из импорта, где есть серверы с пустым `auth`; у каждой `Choose key…`. Ключ ставится папке через `Command::SetProps`. Серверы с сохранённым паролем, своим или папки, продолжают входить по паролю.

## Файлы

| Файл | Что делает |
|---|---|
| `crates/mrx-core/src/origin.rs` | `Origin`, `OriginSource` |
| `crates/mrx-core/src/import.rs` | `Import`, `ImportNode`, `ImportPlan`, сравнение с деревом |
| `crates/mrx-core/src/command/edit/import.rs` | добавление одной командой |
| `crates/mrx-store/src/files/upgrade.rs` | версия 1 → 2, копия `.v1` |
| `crates/mrx-import/src/mremoteng/{xml,crypto,nodes,values}.rs` | разбор, расшифровка, узлы, наследование |
| `crates/mrx-import/src/ssh_config/{lines,include,resolve,nodes}.rs` | строки, Include, расчёт, узлы |
| `crates/mrx-import/src/note.rs` | `Note`: замечания и причины пропуска |
| `crates/mrx-app/src/import/{view,preview,password,done}.rs`, `import.rs` | окно |
| `crates/mrx-app/src/strings/import.rs` | тексты |

---

### Task 1: Описание, происхождение и чужие узлы в модели и файле

**Files:**
- Create: `mrx-core/src/origin.rs`, `mrx-store/src/files/upgrade.rs`
- Modify: `mrx-core/src/{tree,props,login,command}.rs`, `tree/load.rs`, `command/edit.rs`, `command/edit/duplicate.rs`; `mrx-store/src/{files,settings}.rs`, `files/{connections,vault,session,known_hosts,secrets}.rs`, `disk.rs`, `leftovers.rs`, `leftovers/extra.rs`, `store/load.rs`, сохранение, `master/`; места в `mrx-app`, где перебирается `NodeKind`

**Interfaces:**
- Produces: `Node.description: String`, `Node.origin: Option<Origin>`, `NodeKind::Foreign { protocol: String, host: String }`, `Command::SetDescription { id: NodeId, text: String }`, `CommandError::BadDescription`, `pub fn clean_line(text: &str) -> String`: любая цепочка управляющих символов — один пробел (`clean_name` дала бы два на `\r\n`).

- [ ] **Step 1: Тесты `mrx-core`.** `copy_forgets_where_it_came_from` (папка с сервером внутри); `foreign_node_has_no_login` (`changed_logins` его не называет, `SetHost` даёт `NoSuchNode`, внутрь ничего не добавить); `search_finds_the_description`; `description_is_one_line` (`"a\r\nb"` → `"a b"`, 4097 байт → `BadDescription`; то же проверяет `Node::is_valid` при чтении файла); `two_nodes_cannot_have_one_origin` (`from_nodes` → `BadNode`).
- [ ] **Step 2: Тесты `mrx-store`.** `version_1_is_read`; `old_file_is_kept_before_the_first_save`: `connections.json.v1` побайтно равен старому, вторая запись его не трогает; то же `vault.mrx.v1`; `FailingDisk` на записи копии: старый файл цел, сохранение сообщает об ошибке; копия появляется и тогда, когда первой записью после обновления стали вкладки или ключ сервера; `master_password_leaves_no_old_copy`: первая запись — включение или смена мастер-пароля, `.v1` нет, смена не останавливается на `FilesLeft`; после выключения нет и `vault.mrx.v1`, в том числе после сбоя на каждом шаге; `unfinished_copy_is_removed`: `connections.json.v1.new` исчезает при включении мастер-пароля, `vault.mrx.v1.new` — при его смене; `only_connections_have_version_2`: версия 2 у `session`, `known_hosts`, `secrets`, `settings` и у самого `vault.mrx`, отдельно и частью внутри него, — `Newer`; версия 3 у `connections` — тоже; узел `foreign` с `children` — файл испорчен; туда-обратно со всеми новыми полями.
- [ ] **Step 3: Expected: FAIL**, затем реализация. В окне `Foreign` пока только не ломает сборку: `login_target.rs`, `connect.rs` → «нет такого сервера», `count_below` считает его сервером.
- [ ] **Step 4: Expected: PASS. Commit.** `git commit -m "Keep descriptions and foreign connections"`

### Task 2: Серые строки, описание и несколько ключей в окне

**Files:**
- Modify: `mrx-app/src/tree_view/{row,rows,menu,actions}.rs`, `properties/{view,fields,key,edit}.rs`, `changes.rs`, `strings/{tree,properties}.rs`

**Interfaces:**
- Consumes: всё из задачи 1.
- Produces: `properties::fields::{first_key(PathBuf), remove_key(PathBuf), inherit_keys()} -> Change` вместо `key_file`; `Field::Description`.

- [ ] **Step 1: Тесты окна.** `foreign_row_is_grey_and_says_its_type`: цвет `muted_foreground`, подпись `RDP`, имя для чтения с экрана `win-01, RDP, cannot be opened`; `foreign_row_does_not_open`: Enter и двойной щелчок не создают вкладку, пунктов `Open` и замены ключа в меню нет, а `Rename`, `Delete` и перенос работают; `foreign_password_can_be_copied`: `Copy password…` есть только при сохранённом пароле, своём или папки, и работает через тот же вопрос, что у сервера; вопрос об удалении папки называет их отдельно: `2 servers, 1 other connection`; у чужого узла в свойствах имя, тип, адрес, описание, порт, пользователь и пароль (сохранить, убрать); тип и адрес не правятся.
- [ ] **Step 2: Тесты ключей.** `other_keys_stay_when_the_first_changes`: `[a, b, c]`, новый путь `x` → `[x, b, c]`; под полем список `Also tried, in this order` с `Remove` у каждого; `Inherit` убирает все; пустое поле убирает только первый ключ, и первым становится следующий; был один — снова наследуется. Парольная фраза и вопрос о ней — только если сменился `key_files[0]`: удаление второго ключа её не трогает.
- [ ] **Step 3: Красный CI `windows`, реализация, зелёный CI. Commit.** `git commit -m "Show foreign connections in grey"`

### Task 3: Команда импорта

**Files:**
- Create: `mrx-core/src/import.rs`, `mrx-core/src/command/edit/import.rs`
- Modify: `mrx-core/src/{lib,command}.rs`

**Interfaces:**
- Consumes: `Origin`, `NodeKind::Foreign`.
- Produces:
  - `Import { nodes: Vec<ImportNode>, skip_empty_folders: bool }`; папка стоит раньше содержимого.
  - `ImportNode { origin: Origin, parent: Option<Origin>, name: String, description: String, kind: NodeKind, own: Props, password: Option<SecretString>, expects: Option<ExpectedLogin> }`, без `Debug`; `expects` есть у серверов и чужих узлов, у вторых сверяется только пароль; в `own` сохранённых секретов нет.
  - `ExpectedLogin { port: Expect<u16>, user: Expect<Option<String>>, command: Option<String>, password: ExpectedPassword }`; `Expect::{Exactly(T), FromFolder}`; `ExpectedPassword::{Own, Ask, Folder(Origin)}`. `FromFolder` только у пользователя: в `ssh_config` нет `User` или в mRemoteNG он пуст и своего пароля у сервера нет. Со своим паролем пустой пользователь — `Exactly(None)`, чтобы пароль не ушёл под именем из папки. Нет `Port` в `ssh_config` — `Exactly(22)`.
  - `ImportOptions { commands: bool, fill_passwords: bool }`, `Copy`; без `commands` поле `login_command` у всех узлов отбрасывается, а ожидаемая команда — «нет».
  - `Document::plan_import(&self, import: &Import, options: ImportOptions) -> ImportPlan`; `ImportPlan { folders: usize, servers: usize, foreign: BTreeMap<String, usize>, known: usize, too_deep: Vec<Origin>, passwords: usize, filled: usize, foreign_password: Vec<Origin> }`, `PartialEq`; `ImportPlan::changes_anything()` учитывает и `filled`.
  - `Command::Import { import: Rc<Import>, options: ImportOptions }`; `apply` возвращает `Ok(None)`.

- [ ] **Step 1: Тесты.** `second_import_adds_nothing` (после переименования, переноса и смены адреса в дереве; документ равен себе); `new_server_goes_to_the_moved_folder`; `deleted_node_comes_back`; `order_is_kept`; `too_deep_branch_is_left_out` (узел на 32-м уровне добавлен, всё с 33-го пропущено, остальное добавлено); `plan_is_what_apply_does` (числа плана равны разнице деревьев); `empty_folder_is_skipped_when_asked`; `bad_import_changes_nothing` (содержимое раньше папки, негодный адрес, пароль из двух строк); `new_server_logs_in_as_in_the_file`, по случаю на строку: папку перенесли под другую с сохранённым паролем; папке сменили порт при сервере со своим паролем; папке сменили пользователя при сервере с пустым пользователем и своим паролем; папке `SSH config` сменили порт, а у нового `Host` его нет; порт 2222 у папки при первом импорте никто не наследовал, а новый сервер наследует; у папки есть команда, а галка снята; без изменений в `own` ничего лишнего; `known_servers_log_in_as_before`: действующий вход каждого старого сервера до и после импорта одинаков; `commands_need_their_option`.
- [ ] **Step 2: Тесты `fill_passwords`** (вопрос 2): пароль получает известный сервер, у которого по `Tree::resolve` вход по паролю, пароль — `Ask`, а адрес, порт и пользователь те же, что в файле. Нет: другой адрес; порт или пользователь сменились у папки; пароль сохранён у сервера или пришёл от папки; вход по ключу. Для чужого узла те же условия, кроме способа входа, и тип в файле должен быть прежним. Папкам пароли не дополняются. Число — `filled`.
- [ ] **Step 3: Expected: FAIL**, реализация через `Edit`: одна копия дерева, один вызов `Secrets::update`. **Expected: PASS. Commit.** `git commit -m "Add an import command"`

### Task 4: Разбор `confCons.xml`

**Files:**
- Create: `mrx-import/Cargo.toml`, `src/{lib,note}.rs`, `src/mremoteng.rs`, `src/mremoteng/{xml,nodes,values}.rs`, тесты
- Modify: `Cargo.toml`, `scripts/test-linux.sh`, `AGENTS.md`

**Interfaces:**
- Consumes: `Import`, `ImportNode`.
- Produces:
  - `ConfCons::open(bytes: &[u8]) -> Result<ConfCons, OpenError>`; `OpenError::{TooBig, TooMany, NotConfCons, Damaged { line: u32, column: u32 }, EncryptedOtherwise}`.
  - `ConfCons::contents(&self) -> Result<Contents, OpenError>` для файла без полного шифрования; `Contents { import: Import, notes: Vec<Note>, passwords: Vec<(usize, String)> }`: номер узла и строка Base64.
  - `Note { kind: NoteKind, names: Vec<String> }`; `NoteKind::{NoAddress, BadAddress, Ssh1, Tunnel, NewerVersion, PasswordsUnreadable, BadPassword, OutsideCredentials, Unsupported(String), …}`.

- [ ] **Step 1: Тесты разбора.** BOM UTF-8; UTF-16 с BOM переводится в UTF-8 до разбора, непарный суррогат → `Damaged`, предел 32 МиБ действует и на результат; DTD → `Damaged`; 32 МиБ + 1 байт → `TooBig`; 15 001 запись → `TooMany`; 100 000 вложенных `Node` — ошибка, стек цел (обход без рекурсии); обрезанный файл называет строку, а текст ошибки не содержит ничего из файла; чужой XML → `NotConfCons`.
- [ ] **Step 2: Тесты значений**, по одному на строку таблицы «Как значения переходят в дерево», и общий пример: папка `Prod` (admin, порт 2222) > `EU` (наследует всё) > `web-02` (наследует всё) входит как admin на 2222; `web-01` в `Prod` со своими root и 22; `folder_port_of_rdp_stays_out`; `server_without_password_asks` внутри папки с паролем; `empty_folder_password_stops_inheritance`: `A` с паролем > `B` с пустым своим > `c` наследует → `c` спрашивает; `top_node_ignores_inherit`; `inherit_missing_means_false` (2.7+); порт 0, 65536 и `abc` → порт 22 с замечанием; пустое имя → адрес; два одинаковых `Id`; без `Id`.
- [ ] **Step 3: Тесты типов.** Каждый из RDP, VNC, ARD, Telnet, Rlogin, RAW, HTTP, HTTPS, ICA, PowerShell, WSL, Terminal, AnyDesk, IntApp и незнакомый `Foo` → `Foreign` с этим именем; SSH1 и SSH2 → сервер. Пароль, порт и пользователь чужого узла переходят по той же таблице, что у сервера. `ExternalCredentialProvider` не `None` → замечание `OutsideCredentials`.
- [ ] **Step 4: Expected: FAIL**, реализация. roxmltree: `allow_dtd: false`, `nodes_limit: 200_000`. **Expected: PASS. Commit.** `git commit -m "Read connections of mRemoteNG"`

### Task 5: Пароли mRemoteNG

**Files:**
- Create: `mrx-import/src/mremoteng/crypto.rs`, `scripts/confcons_vectors.py`, `mrx-import/tests/data/*.xml`
- Modify: `src/mremoteng.rs`

**Interfaces:**
- Produces:
  - `ConfCons::protection(&self) -> Protection`; `Protection::{Standard, Master, Unreadable}`; `ConfCons::is_fully_encrypted(&self) -> bool`.
  - `ConfCons::key(&self, master: Option<&SecretString>) -> Result<FileKey, WrongPassword>`; `None` — стандартный пароль.
  - `ConfCons::contents(&self, key: Option<&FileKey>) -> Result<Contents, OpenError>` заменяет подпись задачи 4; без ключа на целиком зашифрованном файле — `OpenError::NeedsPassword`.
  - `Contents::read_passwords(&mut self, key: &FileKey, go_on: &(dyn Fn(usize, usize) -> bool + Sync)) -> Result<(), Cancelled>`.

- [ ] **Step 1: Образцы.** `scripts/confcons_vectors.py` в одноразовом контейнере Python с библиотекой `cryptography` (версию проверить в день работы) делает файлы независимо от нашего кода: стандартный пароль, `Test-Master-1`, `Geheim-ß1` (Latin-1), полное шифрование, 50 000 итераций. Пароли записей: `Test-Pass-1`, `Пароль<&>2`, у RDP `Rdp-Pass-1`.
- [ ] **Step 2: Тесты.** Все образцы читаются; кириллический мастер-пароль → `WrongPassword` без вычисления ключа; `KdfIterations` 999 и 1 000 001 → `Unreadable`; Twofish, Serpent, CCM, EAX и версия 2.5 → `Unreadable` с узлами, а целиком зашифрованные → `EncryptedOtherwise`; одна испорченная строка → узел с `ask` и замечание, остальные прочитаны; пароль из двух строк → `BadPassword`; отмена после третьего; внутренний XML с DTD и сверх пределов отклонён; `no_secret_in_debug_or_errors`.
- [ ] **Step 3: Expected: FAIL**, реализация. Ключ на каждую строку свой, поэтому работа делится между `available_parallelism()` потоками `std::thread::scope`; открытый текст сразу в `SecretString`, ключи в `Zeroizing`. В `[profile.dev.package]` добавить `sha1` и `pbkdf2` с `opt-level = 3`.
- [ ] **Step 4: Замер.** Наибольший импорт (15 000 узлов, 32 уровня, 8 МиБ текста) сохраняется и читается через `mrx-store` с его пределом 64 МиБ, иначе предел снизить. 500 паролей по 50 000 итераций в release: время и число ядер в отчёт. **Expected: PASS. Commit.** `git commit -m "Decrypt passwords of mRemoteNG"`

### Task 6: `~/.ssh/config`

**Files:**
- Create: `mrx-import/src/ssh_config.rs`, `src/ssh_config/{lines,include,resolve,nodes}.rs`, тесты
- Modify: `scripts/test-linux.sh` (файл `passwd` для контейнера тестов)

**Interfaces:**
- Produces: `read_ssh_config(path: &Path, machine: &Machine) -> Result<Contents, SshConfigError>`; `Machine { home: PathBuf, user: String, env: BTreeMap<String, String> }` — тесты не зависят от компьютера. `SshConfigError::{Unreadable, TooBig, TooDeep, Damaged { line: u32 }}`.

- [ ] **Step 1: Тесты расчёта.** `first_value_wins` (`Host web` с портом 2222 до `Host *` с портом 22, и наоборот); `identity_files_add_up` в порядке файла; `negated_name_leaves_the_block` (`Host *.example.com !bad.example.com`: действует для `web.example.com`, не для `bad.example.com`); `user_below_counts_in_the_key_path`; `none_goes_alone` (ключ у сервера и `none` в `Host *` → ключ остаётся); `only_none_stops_the_folder_keys`; `own_keys_turn_on_key_login` (`auth: KeyFile`); `two_names_two_servers`; `stars_are_not_servers`; регистр, `Port=2222`, `"C:\\Users\\a b\\key"`, комментарий; каждая подстановка из раздела; `${SECRET_TOKEN}` не раскрывается, в узлах и замечаниях её значения нет; незакрытая кавычка → номер строки.
- [ ] **Step 2: Тесты Include и Match.** Относительный путь, шаблон в алфавитном порядке, внутри `Host`, цикл → `TooDeep`, нет файла; `Match all`; `Match user x` со своими `Port` и `Include` не меняет сервер из `Host` выше; `Match exec "touch marker"` файла не создаёт и даёт замечание.
- [ ] **Step 3: Тесты узлов.** `ProxyJump` пишет описание; папка `SSH config` с пользователем и только существующими ключами; повторный импорт с новым `Host` добавляет один сервер.
- [ ] **Step 4: Сверка с настоящим `ssh`.** Тест с `#[ignore = "needs tests/fixture"]` вызывает `ssh -G -F <файл> <имя>` в контейнере тестов: в образе `rust:1.100.1-trixie` он есть, а `scripts/test-linux.sh` монтирует туда `passwd` из fixture, без него `ssh` не запускается. `hostname`, `port`, `user` равны нашим; `identityfile` сверяется с нашим списком до подстановок и до удаления `none`, потому что `ssh -G` печатает его таким, и только у серверов, где он задан. Подстановки проверяют отдельные тесты Step 1.
- [ ] **Step 5: Expected: FAIL → PASS. Commit.** `git commit -m "Read servers from the SSH config"`

### Task 7: Окно импорта

**Files:**
- Create: `mrx-app/src/import.rs`, `src/import/{view,preview,password}.rs`, `strings/import.rs`, тесты
- Modify: `mrx-app/Cargo.toml`, `tree_view/menu.rs`, `strings.rs`, `changes.rs` (`Questions::hold() -> QuestionGuard` для окна импорта)

**Interfaces:**
- Consumes: `ConfCons`, `Contents`, `read_ssh_config`, `Document::plan_import`, `Command::Import`, `changes::run`.
- Produces: `import::open(source: OriginSource, workspace: Entity<Workspace>, window: &mut Window, cx: &mut App)`.

- [ ] **Step 1: Тесты окна.** Числа и причины в предпросмотре; `Cancel` ничего не меняет; импорт — одно сохранение; `Import` выключена и видно `Everything is already here.`, только если `changes_anything()` — нет: новых узлов нет, но с галкой есть что дополнить → включена; обе галки сняты при открытии; команды видны целиком и без галки не попадают в дерево; неверный мастер-пароль оставляет окно и чистит поле; целиком зашифрованный файл без пароля не даёт предпросмотра; дерево изменилось при открытом предпросмотре → новые числа до применения; закрытие окна отменяет работу; имена проходят через `visible_text`, каждый элемент имеет имя для чтения с экрана; вопрос о закрытии программы учитывает это окно, как остальные.
- [ ] **Step 2: Тест потока.** Чтение файла, разбор и расшифровка идут в фоновой задаче: пока файл «читается», окно обрабатывает нажатия.
- [ ] **Step 3: Красный CI `windows`, реализация, зелёный CI. Commit.** `git commit -m "Add the import window"`

### Task 8: Ключ на папку после импорта

**Files:**
- Create: `mrx-app/src/import/done.rs`, тесты
- Modify: `import.rs`, `properties/key.rs` (общий выбор файла)

- [ ] **Step 1: Тесты.** В итоге только верхние папки импорта, где есть SSH-сервер с пустым `auth`; после `Choose key…` у папки `auth: KeyFile` и один ключ, сервер без пароля входит по ключу, сервер со своим или унаследованным паролем — по паролю; папку удалили при открытом итоге → сообщение, ничего не создано; для `ssh_config` списка нет; непрочитанные пароли названы поимённо.
- [ ] **Step 2: Красный CI, реализация, зелёный CI. Commit.** `git commit -m "Offer a key for imported folders"`

### Task 9: Приёмка этапа

**Files:**
- Create: `docs/stage2-check.md`
- Modify: `AGENTS.md` (сейчас ровно 150 строк: вынести тему в `docs/`), `CHANGELOG.md`, `README.md`, текст выпуска в `ci.yml`

- [ ] **Step 1: Настоящие файлы.** Шесть файлов тестировщика (1.76.20 и 1.78.2: обычный, с мастер-паролем, целиком зашифрованный) лежат вне репозитория. Временный тест читает их и сверяет папки, наследование, оба пароля и RDP с тем, что было введено. Итог в отчёт, файлы не коммитить. Не пришли к этому дню — этап не принимается, владельцу сказать.
- [ ] **Step 2: Секреты.** `no_secret_leaves_the_program` расширить: импорт с паролем `hunter2-Щука`, неверный мастер-пароль, испорченная строка, ошибка записи. В stdout, stderr, `Debug`, `connections.json` и текстах окна пароля нет.
- [ ] **Step 3: Список для тестировщика:** импорт своего файла без паролей и с ними, повторный импорт, мастер-пароль, ключ на папку, `~/.ssh/config`, серые строки, обновление с данных этапа 1.
- [ ] **Step 4: Проверка.** Полный `scripts/test-linux.sh`, зелёный CI на том же коммите, мутационный прогон по `mrx-import`, `import.rs` и `upgrade.rs`, ревью Codex и agy. Commit `Add stage 2 checklist`, ZIP тестовым тегом.

---

## Решения владельца

Приняты 27.12.2026.

| № | Вопрос | Решение |
|---|---|---|
| 1 | Пароли серых строк (RDP, VNC) | Переносить в базу паролей по той же галке; в меню строки есть `Copy password…` |
| 2 | Сначала импортировали без паролей, потом ещё раз с галкой | Дополнить пароли там, где их нет, а адрес, порт и пользователь не менялись |

## Не входит в этап

- Импорт CSV, экспорт, файлы mRemoteNG до 2.6 с паролями, Twofish, Serpent, CCM, EAX, базы SQL.
- Сессии PuTTY и их ключи из реестра; параметры `SSHOptions`; ProxyJump и туннели (не в версии 1).
- Обновление уже импортированных серверов из изменённого файла: спека требует добавлять только новое.
- Отмена импорта одной кнопкой: добавленные папки удаляются из дерева как обычно.

## Проверка плана

- **Спека.** Раздел 10: общее — задачи 3, 4, 7; mRemoteNG — 1, 2, 4; пароли — 5, 7, 8; `~/.ssh/config` — 6. Раздел 12: команды в 3, импорт без GUI в 4–6. Раздел 13: повторный импорт — 3, большой и испорченный XML — 4, 5.
- **Отступление от спеки.** Чтения DPAPI нет: в `confCons.xml` её не бывает.
- **Осознанные пробелы.** Файлы 2.7 и 2.8 без настоящих образцов. Скорость расшифровки на слабом компьютере не измерена.
- **Риски.** Версия 2 файла дерева закрывает путь назад на сборку этапа 1, кроме копии `.v1`. Правило о порте папки — наша догадка о том, чего ждёт человек; проверит тестировщик.

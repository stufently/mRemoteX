# Where the code is

Read the part about a crate before you change it: it also says which code alone may do something.
A new module or rule adds its line here.

- `mrx-core/src`: `command.rs` alone changes connections (`Document::apply`, `take_back`), `login.rs`
  decides when a saved password or key needs a question, `import.rs` is a list to import and its plan
  (both by `command/edit/import.rs`), `props.rs` resolves inherited settings, `tree.rs` has the nodes,
  `origin.rs` their source, `address.rs` reads names, `document.rs` is what is saved, `session.rs` the
  tabs and what is remembered of sessions, with the limits (`SessionState::tidy`), `session/pins.rs` the pinned sessions, `debug.rs` hides names.
- `mrx-agent/src`: `status.rs` has the states, a report (`Raw`) and `summary` for a row that stands
  for several agents. `rules.rs` (`Pane`, one agent) alone decides what is shown of the reports and
  since when an agent waits, `rules/event.rs` has the pauses and limits: they depend on the `Source`
  of the report. Time is a parameter, and the age of an event is by the clock of the server.
  `seen.rs` remembers which ends a person has seen. The message of an agent is cut, not cleaned.
  `program.rs` is the protocol of OSC 7501 and alone knows how agents call themselves in it: `program/report.rs` reads one report, `program/records.rs`
  keeps what counts of them for one terminal; Qwen is silent when it ends after a turn, so there the end of the
  alternate screen counts. No `Debug` shows a message.
  `hook/value.rs` alone reads the option `@mremotex_status` that a hook sets on its pane, and
  `hook/agent-status.sh` alone writes it: it runs on the servers of others at each step of an agent,
  so it always ends with 0, waits for nothing and writes no text of a person anywhere. After a change
  raise `REVISION` in `hook/script.rs` once it was released. `hook/events.rs` has the events of each
  agent: another agent is a table there, a name in `value.rs` and in the script, and its recorded
  events in `tests/events`. The command in `script.rs` stays as it is: a person has trusted it in
  Codex. OpenCode has no hooks: `hook/opencode.ts` (`hook/plugin.rs`) runs in the process of its window,
  works out one word from the open session with its sub-agents and runs the same script. All of its code
  is in `try`, and it never waits: an error there stops the screen of a person. It has a `REVISION` of
  its own. `tests/hook` runs the script in the containers of `tests/fixture`, `tests/agents` with the
  real agents.
- `mrx-agent-setup/src`: `edit.rs` (`plan`, `remove`) alone decides what becomes of a file with
  settings. It works on bytes: `edit/json.rs` finds the places, `insert.rs` and `cut.rs` change only
  there, `ours.rs` says which hook is ours, `plugin.rs` is the file of OpenCode. Any doubt is a
  `Refused`, not a try. `find.rs` has the script that looks for agents (`find/agents.sh`,
  `settings.sh`) and reads its answer, `rows.rs` makes one row of each file, also if several folders
  lead to it. `write.rs` has the script that alone changes files (`write/lock.sh`, `files.sh`, `hook.sh` for our own one, which moves aside before the last look at it): a new
  text gets a name next to the file and then takes its place, and a file that a person has not seen
  like this stays. Only a file that is byte for byte ours goes without a copy (`Step::keeps_copy`). `paths.sh` is in both. The settings are secret and not to be trusted: they are only
  in `Zeroizing`, on stdin, in variables of the shell and on pipes, never in an argument of a program,
  in `Debug` or in a file of this computer. `tests/server` runs both in three shells, and ends the
  writing at each program that it calls.
- `mrx-import/src`: `mremoteng.rs` reads `confCons.xml`, `ssh_config.rs` the config of OpenSSH: only
  its `include.rs` opens files, and nothing is ever run. A bad entry becomes a `Note`: `mrx-core`
  refuses a list with one bad value. `scripts/confcons_vectors.py` makes the files in `tests/data`;
  those in `tests/data/saved` are from mRemoteNG itself and stay byte for byte (`.gitattributes`).
- `mrx-store/src`: `container.rs` is the encrypted file, with `container/key.rs` (master password)
  and `container/header.rs`; `files.rs` has the names, versions and JSON of the data files, and
  `files/upgrade.rs` the copies `<name>.v<number>` of all older files that the first save after an
  upgrade makes, `older_vault` in `files/vault.rs` the number for `vault.mrx`: every new way to write
  must call `Store::keep_old_files` first; `disk.rs` has the rules of writing
  (`replace`, `finish`), `disk/real.rs` the folder and `disk/failing.rs` a disk for tests that
  stops, fails and loses renames. Never write a data file in another way. `store.rs` is the way in
  for the window: `open` and `Store::save`, with
  `store/{open,read,load,save,seal,outside,recovery}.rs`; `lock.rs` keeps a second copy of the
  program out, `protect.rs` is the protection of the key by the system and `dpapi.rs` the one of
  Windows. `master.rs` is the master password: `master/{turn_on,change,turn_off}.rs` (the order of
  their steps keeps the data), `master/unlock.rs`, `master/resolve.rs` (open files that the vault
  does not know), `master/start_over.rs`, `master/vault.rs` (saving); `leftovers.rs` finds what can be
  read next to a vault: before the right password never read as data, moved or erased. With consent
  a file goes only as a `ShownFile`: name and sum. `settings.rs` is `settings.json`: always open, so
  nothing in it about a server, user or folder; the one file without `replace` and a copy. A new
  field in `settings/json.rs` is written only if it is not the default: older programs refuse it.
- `mrx-term/src`: `stream.rs` prepares raw output for the parser (`stream/limit.rs` cuts long
  strings, `stream/taken.rs` says which do not go to the parser: `stream/osc52.rs` has the text for the
  clipboard, `stream/osc8.rs` looks at a whole link before the parser gets it, `stream/messages.rs` has what a
  program tells the person (OSC 9 and 777), `stream/programs.rs` the
  reports of programs and what ends them, also each `CSI ? 1049 l`, whatever screen the terminal shows:
  `stream/state.rs` sees it), `model.rs` keeps the terminal,
  `selection.rs` selects its text, `search.rs` finds a text in it, in parts, because the model is locked
  meanwhile (`search/find.rs` goes through the cells, `search/found.rs` selects a match and knows whether
  its text is still there, `search/marks.rs` marks what is on the screen), `screen.rs` takes snapshots, `input.rs` encodes keys and pastes, `mouse.rs` the mouse.
  `link.rs` finds the web link in a cell: `link/written.rs` in the text, `link/marked.rs` one of OSC 8, whose
  text can name another host (`link/claim.rs`). `link/follow.rs` goes through a text without a space,
  `link/joined.rs` alone decides which rows may be one address (always a question), `link/bare.rs` which
  text without `https://` is an address. `link/address.rs` (`WebAddress::parse`) alone decides which
  address may be opened: a change there is one of a filter for hostile servers. No `Debug` shows an address.
- `mrx-ssh/src`: `session.rs` runs a session from start to end with `transport.rs` (TCP, key
  exchange), `hostkey.rs`, `auth.rs` (order of the methods; `auth/key_file.rs` alone reads a
  key and says why a file is none, `auth/keyboard.rs` has the questions of
  the server) and `shell.rs` (a program in the PTY); `session/run.rs` has the order of the steps.
  `exec.rs` runs commands next to the terminal, never in the task that calls the sink, and closes
  their channels; every channel is opened by `channel.rs`. `login.rs` asks the user, `error.rs` has the texts that are safe
  to show, and `visible.rs` cleans what the server writes. While the server waits for an answer
  russh reads nothing: `transport/stream.rs` watches the connection. `HostKeyStore` alone owns the
  trusted keys and saves them through `KnownHostsFile`: nobody else sends `Part::KnownHosts`.
- `mrx-agent/src/dialog.rs` reads the question of an agent from the text of its screen and `said.rs` its last
  answer, only for a notification and never for its state. They are strict: what is not exactly as in
  `tests/screen/samples` is nothing. A new version of an agent needs new samples.
- `mrx-tmux/src`: `poll.rs` asks for the sessions, `ask.rs` looks at the screen of a pane and sends one key if it is still
  the same (`ask/who.rs`: whose), `attach.rs` shows one, `pane.rs` brings a pane to
  the front, `create.rs` and `end.rs` do what their names say; each has the text of
  its command and reads the answer. `create.rs` alone knows that the default `codex` needs an option. `key.rs` says which session is meant: a command goes to a session only with this check, never by its name. `mark.rs`
  separates our output from the noise of a login shell. Text of a person gets into a script only
  through `quote.rs` and never on a command line; no `Debug` shows it. What tmux says comes out
  as it is: clean it for the screen. `poll/script.rs` has the text of a poll: its shell loop reads
  `/proc` without a process for each pane, and prints of an option only what a hook can write. Behind a shell or
  node in the foreground it looks for an agent in the same process group; of its command only the name
  of the agent gets into the answer.
  `poll/status.rs` alone decides which agent is in a pane and whether a report counts: its process
  must be alive, the same one and on the terminal of the pane. `watch.rs` says when
  to poll a server and over which connection, `retry.rs` when a tab connects again, `queue.rs` which tab is next and whether a saved
  password may still be sent; the time is a parameter there. The ids of a window and a pane are for commands, `Place` has what a person
  sees. `tests/versions` runs the commands
  with tmux 3.0a, 3.4, 3.6a, 3.8b and a commit of the main branch (3.9 is not released yet:
  `Dockerfile.next`) in the containers of `tests/fixture/tmux`; never with the tmux
  of the host.
- `mrx-local/src`: `shells.rs` finds the shells and `wsl.rs` asks WSL; `session.rs` runs a shell on
  a thread of its own. `session/unix.rs` uses `alacritty_terminal` and is only for tests.
  `session/windows.rs` starts the console itself, because the library never closes its handles. Only
  the thread of `console.rs` closes the console, while another one reads: before Windows 11 24H2
  closing hangs otherwise.
- `mrx-app/src`: `main_window.rs` joins `connect_form.rs` (quick connections), `tabs.rs`,
  `session_tab.rs`, `host_keys.rs` and `load_test.rs`; `terminal_view.rs` draws and takes input. In
  `terminal_view/`: `frame.rs` (size, drawn copy), `render.rs`, `paint.rs`, `blocks.rs` (block
  elements), `picture.rs` (the last one of a program, after a loss), `keys.rs`, `ime.rs`, `mouse.rs`,
  `place.rs` (the cell under the pointer), `selection.rs`, `wheel.rs`, `paste.rs`, `links.rs` (what
  Ctrl shows and a click is for: only a link of the last frame; `links/click.rs` opens or copies it). Only `open_address.rs` gives an address
  to the system, and only a `WebAddress` after a click: a test counts the calls. Copy text only with
  `clipboard.rs`. Text from a server gets there only through `main_window/clipboard.rs`, which
  looks up the answer for the login each time; `terminal_view/copies.rs` keeps the last text, and only
  while the tab is watched, `clipboard/from_server.rs` the question of a tab,
  `main_window/render/clipboard_bar.rs` shows it. No event and no `Debug` has that text. Call
  `watch_tabs` after each change of the tab on the screen. Reports of an agent go another way, because
  they count for hidden tabs, too, and so do messages of programs: `terminal_view/programs.rs` keeps both on the thread of the session,
  `main_window/agents.rs` waits for them, and `SessionTab::agent` has the last one. Only a tab with a
  shell on a server takes them: a terminal that gets a session of tmux needs `leave_agents_to_tmux`.
  `agents.rs` (`Agents`, one for the window) has the agents of all panes and tabs and alone tells the tree
  and the tabs what to show. `agents/drawn.rs` is that picture and says which tab counts, `agents/seen.rs`
  what a person has seen, `agents/waiting.rs` who waits and who is next, `agents/ended.rs` who has finished, `agents/screen.rs` which pane a tab shows and that a
  person types there, `agents/mark.rs` the words, `agents/places.rs` in which tab or session each one is, `agents/question.rs` which question
  is another one after a loss. `alerts.rs` alone decides when a notification comes and goes, without a clock and a
  window: `alerts/news.rs` has what it can be about and the rule against doubles (`Now::speaking`),
  `alerts/messages.rs` who has a message (a `Speaker`: one connection of a tab and its session), `alerts/pauses.rs` the pause of a tab
  or an agent, `alerts/untold.rs` what nobody has heard of. It knows no text. `main_window/alerts.rs` asks it after each change and shows it, `main_window/alerts/reading.rs` reads the
  screen of the agent first, `main_window/alerts/words.rs` has
  the text and alone gives Windows one of a program or an agent, `main_window/alerts/clicked.rs` leads to the place, `alerts/asked.rs` alone says which answers a
  notification offers, `main_window/alerts/questions.rs` which question a button is for and that it counts once, `main_window/alerts/answering.rs` sends the key,
  `main_window/alerts/report.rs` has the lines of the report. `alerts/permission.rs` keeps what Windows says about our notifications. `alerts::System` is what GPUI has not (`alerts/windows.rs`: the number on the taskbar button, the permission,
  the end of old notifications, their icon); tests have another one. `alerts/button.rs` keeps the number that
  the button should have and what Windows has said to it, for the report, and brings a newer number after an older one. `alerts/icon.rs` alone writes the file
  of that icon, `mremotex.png` in the data folder, as soon as there is an agent or a message, and replaces what has its
  name instead of writing to it. An error there is never shown. `Agents` gets the
  tabs and the screen from `sync_agents`, which `watch_tabs` and `sync_sessions` call. Everything that
  leads to an agent calls `go_to_agent` (`main_window/agents/going.rs`), which asks if others see the
  session. A tab that still connects keeps the pane (`tmux/wanted.rs`) and asks once more by the first
  answer; for an open one `tmux/monitor/switching.rs` sends the command.
  `main_window/quick_line.rs` says when the line for a quick connection is there, and `main_window/hiding.rs`
  hides the tree with the properties: first `Properties::settle` writes what was typed there.
  `main_window/keys.rs` has the keys of the whole window; `terminal_view/keys.rs` must let them pass.
  `main_window/full_screen.rs` has F11, as a key and not as an action, because only a key says that it is held.
  While the window fills the screen, `settings/theme.rs` notes no place of it.
  `search_bar.rs` is the field over a corner of a terminal, whose size it must not change, one for each
  tab (`main_window/find.rs` opens and closes it); `terminal_view/search.rs` searches in the background,
  and `stop_search` must come before whatever makes its result unwanted: input takes the model from
  `model_for_input`. The text of the field must not get into a log, an error or a file.
  `input_order.rs` keeps typed letters before the next key (a message hook on
  Windows); `memory.rs`, `system.rs` and `fatal.rs` talk to the system. `system/dll_search.rs` lets
  only DLLs from System32 in: the first line of `main`, keep it there. `system/data_dir.rs` chooses
  the data folder, `start.rs` opens it and `saver.rs` owns the `Store` on one thread, also while it
  is locked or waits for an answer (`saver/folder.rs`): save only through `Saver`. `unlock.rs` is
  the window before the data is open: the master password and questions about files, as plain data
  (`unlock/question.rs`); it shows no name of a server. `workspace.rs` has the open document: change
  it only with `Workspace::run`, which also saves. `main_window/stage.rs` switches from one to the
  other, `main_window/closing.rs` waits for the last save. `tree_view.rs` is the tree and
  `properties.rs` what is under it; `main_window/connections.rs` does what they ask for.
  `main_window/connect.rs` makes a request from the document of now, for every connection anew; only
  `start_session` begins one. `logins.rs` brings the questions of a login to `login_dialog.rs`,
  `login_target.rs` decides whether a typed password may still be saved, `main_window/logged_in.rs`
  does it. `local_shells.rs` finds the shells of this computer, and only `main_window/shells.rs`
  starts one: a program never comes from a file. `main_window/restore.rs` opens the tabs again,
  and `show_active` starts the shell of a local one when it is shown for the first time;
  `workspace/session.rs` saves them in silence. A tab of tmux goes its own way from the login to the
  client: `main_window/tmux.rs` compares the login with the one that has found the session and asks
  for the sessions, `tmux/steps.rs` says what comes next, `tmux/sink.rs` takes the first line of the
  client out of the output, `main_window/consent.rs` asks when a session can end with its window or others would see another pane.
  A new session: `main_window/tmux/asking.rs` opens the window (`new_session.rs`, which only asks),
  and `main_window/tmux/creating.rs` sends the script over the connection of the new tab.
  `tmux/creating.rs` has its steps: the script leaves the tab when it is sent, so nothing can send
  it twice, and `tmux/created.rs` reads the answer and makes the tab one of that session. Until
  then `SessionTab::is_creating`: it is not saved and does not connect by itself.
  A double click that shows the sessions first: `tmux/choosing.rs` (`SessionTab::choosing`) has what
  the connection waits for until the choice; the tab is no tab of tmux before that.
  `main_window/tmux/choosing.rs` opens the list (`choose_session.rs`, which only asks) and carries
  the choice out. Before such a tab goes on, by an answer or by a choice, `drop_old_choices` looks at
  the account once more. A shell of such a connection is
  `Program::LastShell`: the session ends with it. What opens by itself (this list, a refused new
  session) comes only from `check_questions`, and only if `main_window/calm.rs` finds nobody typing.
  `settings/launch.rs` has the commands for the agents, which are in `session.json`.
  `tmux/monitor.rs` (`Sessions`) has the sessions of all servers in the tree and alone polls for
  them, ends them and switches their panes, one command for a server at a time; `Watch` says when. `main_window/tmux/` gives it
  the tabs that are logged in to the account of now (`monitor.rs`), opens the connection only for
  the list (`own.rs`, with `tmux/own.rs`, which refuses every question) and asks before an end
  (`ending.rs`). After the consent `tmux/monitor/ending.rs` polls once more and sends the command only
  if no more is at stake (`stake.rs`, also whether tmux can end with all sessions) than the question has shown; otherwise it is asked anew. `logins/refusals/verdict.rs` has the refused saved passwords, for all threads: a
  login writes its refusal there through its `Verdict`, without the window, and reads it just
  before it sends one. Take the `Verdict` first and ask `Refusals::may_send_saved` after that.
  `main_window/questions.rs` decides when a question may appear (`may_ask`): one of a connection
  without a person (`Begins::Alone`) only while its tab is on the screen. `double_click/typing.rs` keeps
  what is typed for the terminal from answering it: a window that comes by itself takes
  `Typing::unexpected`, puts what can have the keyboard into `Typing::around` and each button that
  says "yes" into `Typing::yes`. A button acts when a key or the mouse comes up, and there it counts
  when that very key or the mouse goes down. A question that comes to the screen again calls
  `Typing::again`: what is drawn already has the old `Typing`. Call `Typing::stop` with the answer, and close such a
  window from outside with `Guarded::close`: otherwise it takes keys while it fades away.
  The status of agents is set up in `agent_setup.rs`, a window that alone calls `mrx-agent-setup`:
  `agent_setup/asking.rs` sends its scripts, `shown.rs` has the answer and what is chosen of it,
  `changes.rs` what the button would do, `outcome.rs` what the files say after it. `room.rs` says
  how many lines the changes get, the layout in `view.rs` gives the agents the rest, `head.rs` is what stands before the agents. The scripts go
  through `Sessions::run` (`tmux/monitor/running.rs`), so they wait for the poll and it for them. Only
  `NoChannel` means that nothing has run. The answer has the settings of a person: it stays in
  `Zeroizing`, and `clear` drops it with the window. `tests/tmux/agent_live.rs` runs the window against
  `tests/fixture`, by hand: no CI job has both.
  `tree_view/main_menu.rs` is the menu above the tree, `menu.rs` the one of a row.
  `tree_view/branches.rs` puts the sessions under the servers: a row is a `RowId`, and only
  `RowId::Node` is in the document. `session_row.rs` draws a session and has its menu, `agent_row.rs` one of several agents,
  `state_icon` there who else shows it, `tab_row.rs` the agent of a tab without tmux, `bell.rs` the icon of what is folded, `request.rs` what the tree asks the window to do. `rows/inside.rs` alone says what stands under a server.
  What is pinned (`SessionState::is_pinned`, by the real name) comes first in `branches.rs`. That order is only for the tree: who waits and where the keys go does not look at it.
  `MainWindow::current_row` says what is on the screen and `tree_view/rows/here.rs` which row stands for it. `here.rs` draws the mark on that row and on its tab. It is no selection.
  `main_window/render/waiting.rs` has the button over the tabs and the mark of a tab that waits, `all_tabs.rs` the list of all tabs.
  Who waits comes only from `Agents::waiting`, so the button, the bells, the key and the taskbar say the same.
  `main_window/tmux/again.rs` has all connections without a person: a lost tab after its pause
  (`tmux/again.rs`), the saved tabs after the start and the connection only for the list. Each of them
  waits in the queue of `Refusals`, and only `start_waiting` begins it; `sync_sessions` calls that after
  each change. A tab on the screen does not wait for a question that nobody sees:
  `main_window/tmux/way.rs` ends that login and gives its turn away. Tell the queue about every other login too. Tabs that must not connect by themselves
  any more come from `Refusals::take_stopped`. `session_tab/state.rs` says what a tab is doing, also in
  words.
  Each connection of a tab has a number (`SessionTab::attempt`): check it with `tab_in` when an
  answer comes later. The name of a session goes to the screen only through `visible.rs`.
  A change by a person goes through `changes.rs`, which asks before a saved password gets another
  login. `import.rs` imports: it reads on a thread of its own, `import/keys.rs` gives folders a
  key, `workspace/take_back.rs` undoes an unsaved one.
  `import/progress.rs` tells the window how far the passwords are, about ten times in a second.
  A question goes through `question.rs`: its first button changes nothing. `password_clipboard.rs`
  and `workspace/copying.rs` are the only way of a saved password to the clipboard. Close the window
  only with `MainWindow::try_to_close`, or `leave` to lose changes: both clear it. Read the settings
  with `settings::current`, change them with `settings::change`. `settings/theme/dark.rs` has the colors of the dark theme, `light.rs` the one that the light theme changes, and `tests/dark_colors.rs` counts their contrast. `icons.rs` has the icons that the kit does not bring by itself. `settings/place.rs` is the place of
  the window, the first and the saved one: both fit on the screen, `settings/master.rs` the dialogs of the master password; `workspace/master.rs` and
  `saver/master.rs` carry it out. A new saved part of the document belongs into
  `Workspace::saved_first`. `instance.rs` shows the window of a running copy. `visible.rs` makes
  text from outside safe to show, `readable.rs` is for what a screen reader must find
  or say by itself,
  `scrollbar.rs` for a list where a person must see that there is more, `check_box.rs` for check boxes, `choose_file.rs` for files (each purpose has a folder to begin in), `test_program.rs` for processes.

`mrx-app/windows` has the drawings of the icon, what `scripts/make-icon.sh` makes of them and the
resources of the exe (`mremotex.rc`); `mrx-app/build.rs` adds the version.

After `TerminalModel::resize`, call `free_unused` once the size stays: the terminal library keeps up
to twice the memory. `MainWindow` does this for all tabs.

## Android

- `android/Main.java` owns the phone's profile list, document picker and tab navigation.
  `Terminal.java` draws snapshots and reads the clipboard only for a user-initiated paste.
  `bridge.c` passes byte arrays to `android/src/lib.rs`, the sole Android caller of
  `spawn_session`. It passes a bounded in-memory key to `mrx-ssh/auth/key_file.rs`
  and saves phone trust through `KnownHostsFile`. `import.rs` projects desktop documents to
  public profile fields. Dialogs open through `Main.secure`, which keeps them out of
  screenshots. `sessions.rs` runs tmux polls and selects sessions by identity.
- `Vault.java` handles Keystore and biometric operations. `Connections.java` runs the
  foreground service, retry policy and agent alerts. `Main.Tab` owns the temporary
  login and clears it on close. `Terminal.java` writes only explicitly confirmed selections.
- `Files.java` handles Android document grants. `android/src/files.rs` streams SFTP
  through `SessionHandle::sftp` and the existing channel pool. `mrx-tmux/src/end.rs`
  also builds the identity-checked rename command.

# Changelog

## Unreleased

### Added

- 2026-12-24: Cargo workspace with `mrx-term`, `mrx-ssh` and `mrx-app`, an empty
  application window, Linux checks in Docker, and CI that builds the Windows ZIP
  and checks dependency licenses.
- 2026-12-24: Terminal model in `mrx-term`: parses server output, keeps the
  scrollback, answers terminal queries and gives screen snapshots for drawing.
  The server cannot access the clipboard (since 2026-12-29 it can with consent).
- 2026-12-24: Input encoding in `mrx-term`: keys as xterm sends them, Ctrl and
  Alt shortcuts by key and not by typed text, paste without control characters.
- 2026-12-24: Host key store in `mrx-ssh`: remembers the key of each server in a
  JSON file, reports a changed key with the old fingerprint and never replaces it.
  A damaged file is an error, not an empty list.
- 2026-12-24: SSH sessions in `mrx-ssh`: login with a private key (OpenSSH, PEM,
  PuTTY), a password or a keyboard-interactive password, a question about an
  unknown host key, a shell in a PTY. The password is sent at most once. Servers
  that ask for a one-time code are not supported yet. `scripts/test-linux.sh`
  tests this with real sshd servers in Docker.
- 2026-12-24: Terminal view in `mrx-app`: draws text, colors, wide characters and
  the cursor at most 60 times per second and only after a change, sends keys and
  composed text (IME), scrolls with the wheel, pastes with Ctrl+Shift+V or the
  right button. A paste that a shell would run at once is confirmed first. Ctrl
  and Alt shortcuts work in a Russian layout.
- 2026-12-24: Connect form, tabs and load test in `mrx-app`: login with a password
  or a key file, one or ten tabs at once, Ctrl+Tab. An unknown host key is a
  question with "no" as the default; a changed key is shown with both fingerprints
  and refused. Keys are kept in `%APPDATA%\mRemoteX\known_hosts.json`. The status
  bar shows the memory in use. "Load test" fills the scrollback or floods a tab;
  "Copy report" copies the measurements, without addresses and user names.
- 2026-12-24: Checklist for the prototype on a real Windows: `docs/prototype-gate.md`.
- 2026-12-24: The report and the title of the window name the build. The report says
  whether a flood was valid: `timeout` must have ended it after a minute.
- 2026-12-24: Shift+Insert pastes like Ctrl+Shift+V.
- 2026-12-24: The report names the processor of the computer and says if the program is
  emulated.
- 2026-12-24: First results of the prototype in `docs/prototype-gate.md`. They came from
  Wine and not from Windows, see the correction below.
- 2026-12-24: Results of build 43fc64d on a real Windows x64 in `docs/prototype-gate.md`:
  the memory and flood limits are passed.
- 2026-12-24: CI prints the DLL imports of the exe and refuses any that Windows 10
  does not have. cargo-deny also checks sources and security advisories.
- 2026-12-25: The ZIP has `THIRD-PARTY-LICENSES.html`: the licenses and notices of all
  crates in the exe, of the icons and of the Rust standard library, and links to the
  terms of the Microsoft C runtime. CI fails if a license is not allowed or has no text.
- 2026-12-25: Test builds on the GitHub Releases page, no account needed. Pushing a tag
  like `v0.1.0-test.1` publishes the ZIP of that CI run as a pre-release.
- 2026-12-25: The mouse in the terminal. It selects text (double click: a word, triple
  click: a line), and the selection is copied when the button is released;
  Ctrl+Shift+C copies it again. Programs that ask for the mouse get it (vim, htop,
  tmux); with Shift it still selects, pastes and scrolls. On the alternate screen
  without a mouse (less) the wheel sends cursor keys.
- 2026-12-25: A paste over 1 MB is always confirmed, and one over 16 MB is refused.
- 2026-12-25: The tree of connections in the new crate `mrx-core`, not in the window yet:
  folders and servers, settings inherited from folders, commands to change them. A saved
  password or a key is not used for another address, port or user without a question.
- 2026-12-25: The files of the connection manager in the new crate `mrx-store`, not in the
  window yet: an encrypted file (AES-256-GCM, a master password through Argon2id), JSON for
  the tree, tabs, server keys and passwords, and writing that leaves the old or the new
  file after a crash. What is erased is emptied first, and links are never followed.
- 2026-12-25: `mrx-store` opens the data folder and saves to it, not in the window yet. An
  old address never gets a new password, wherever the program stops. Only one program uses
  the folder. A damaged, missing or newer file is never overwritten: a person chooses the
  previous copy or a start without the file, and is asked again if the folder has changed
  meanwhile, also if a vault or a newer file has appeared. A file that somebody else has changed stops the
  save. Passwords of another Windows account are kept, and the tree still opens.
- 2026-12-25: The master password in `mrx-store`, not in the window yet: turning it on and
  unlocking. Then the tree, tabs, server keys and passwords are in one encrypted file, and
  the open files are erased, wherever the program stops. Copies that would stay readable
  are named first. Open files that are not the ones the vault was made from are a question
  and are not erased. A damaged vault never opens old open files; its previous copy can be
  used. A copy or a vault that a synchronization brings meanwhile stops the switch and is
  not erased, and names in other letters than ours are found on Windows. So does a copy of
  a file that this program has not saved yet: the first save stops instead of a later one
  writing over it.
- 2026-12-25: `mrx-store` protects the key of the saved passwords with the user account
  of Windows (DPAPI), not in the window yet.
- 2026-12-25: With a file `portable.txt` next to the exe the program keeps its data in the
  folder `data` next to the exe and not in `%APPDATA%\mRemoteX`.
- 2026-12-25: A second copy of the program can show the window of the first one. The start
  does not use it yet.
- 2026-12-25: While the program runs, Windows takes DLLs that are loaded by name only from
  System32, not from the folder of the exe or `PATH`. The same holds for the DLLs that the
  exe itself needs.
- 2026-12-25: If nobody can say whether `portable.txt` is next to the exe, the program names
  the problem and ends. It would go on with other data.
- 2026-12-25: Changing the master password, turning it off and starting over without it, in
  `mrx-store`, not in the window yet. After a change the old password opens nothing in the
  folder. An old vault that comes back next to newer open files is a question, and what is
  not chosen stays under another name. A new start keeps the encrypted file and begins only
  after every open file is gone; an error of the disk while they are deleted stops it. The
  same password again is refused, and an old vault that comes during a change is named.
- 2026-12-26: "Replace server key…" in the menu of a tab, after a server has shown another
  key. It shows both fingerprints, with "Cancel" as the default, and does not connect. It
  replaces the key only if the trusted key and the key of the server are still the ones on
  the screen. Nobody has to edit `known_hosts.json` by hand any more.
- 2026-12-26: The program opens its data folder through `mrx-store`, and one thread saves
  everything in order. A second copy shows the window of the first one and ends. Keys that
  the prototype has trusted stay trusted. The start waits up to 5 seconds for the folder;
  then the window opens and says that it still reads.
  The end of the program waits up to 30 seconds for what is being saved.
- 2026-12-26: The window opens encrypted data with the master password and asks about a
  damaged or missing file, about open files next to encrypted data and before a new start
  without the password. It chooses nothing itself: Enter closes the program or goes back.
  Before that it shows neither the form nor a name of a server.
- 2026-12-26: Changes that are not saved are shown in red until a save works, with a way
  on: "Try again", "Restart" or "Keep mine". Closing the window waits up to 5 seconds for
  the last save and then asks. Messages of the store about its files are shown too, also
  those after a new server key was saved. Nothing changes the tree yet.
- 2026-12-26: Local shells in the new crate `mrx-local`, not in the window yet: Windows
  PowerShell, PowerShell 7, the Command Prompt and the distributions of WSL. A shell starts
  in the home folder. Its output comes to the end before the exit code, a slow window stops
  a flood, and closing never waits for the shell. A closed shell leaves no thread and no
  memory behind.
- 2026-12-26: Logins that need the user, in `mrx-ssh`; the window has no dialog for them yet.
  A missing or wrong password is asked for, with three tries in all, and so are the
  passphrase of a key (before the connection) and one-time codes. A saved password goes out
  once and only to the question for the password, and never after a typed one. A passphrase
  goes only to its own key file. Several key files are tried in order, and a server can want
  more than one method. Texts of the server are cut and cannot hide or reorder anything, and more than 10 questions at
  once end the login. The time limit stops while a person thinks. A server that leaves
  meanwhile ends the question. The keepalive interval is a setting of each connection.
- 2026-12-26: The tree of folders and servers in the window: search, new folders and servers,
  another name (F2), copies, deleting after a question, moving with the mouse.
- 2026-12-26: The properties of a folder or a server under the tree: what is set there and
  what comes from which folder. Changes that would give a saved password or a key to another
  login name the servers and ask first. A saved password is never shown. What was typed there
  is saved before the window closes; if that fails, the window stays and says why.
- 2026-12-26: "Copy password…" after a question. Windows keeps the password out of the
  history of the clipboard and out of the cloud, and the program clears it after 30 seconds
  and when it ends, unless something else has been copied. After a crash it stays there.
- 2026-12-26: "Settings…" in the status bar: theme (like Windows, light, dark; the terminal
  stays dark), paste with the right button, lines of history for new tabs, and how long to
  wait for a server. The window opens where it was, if that screen is still there, and the
  tree has the width that the mouse gave it. The file `settings.json` says nothing about
  servers, users or folders. A damaged one is kept.
- 2026-12-26: The master password can be set, changed and removed in the settings. Files that
  could be read without it, or with an older one, are named and deleted only after consent.
  Strange characters in the names of files are shown as �, and warnings that a change has
  made untrue go. If `settings.json` cannot be read at the start, it is not written either.
- 2026-12-26: Enter or a double click in the tree connects, every time in a new tab, with
  the settings of now and the login command after the login. The window asks for a missing or
  wrong password, a passphrase and what the server wants to know, one question after another,
  each with its server and tab. "Save password" is off at first, saves only what the server
  has accepted and only if the server is still the same, and is not there for one-time codes.
- 2026-12-26: A tab whose session has ended keeps its text, and Enter connects again. Nothing
  reconnects by itself. Tabs can be moved with the mouse.
- 2026-12-26: The next start shows the same tabs and open folders. The tabs connect only when
  somebody clicks on them or presses Enter. A failed save of `session.json` stops nothing.
- 2026-12-26: Tabs with shells of this computer: "+" at the tabs, or "Local shell" in the empty
  window, lists PowerShell, Command Prompt and the distributions of WSL. A shell that has ended
  says so with its exit code, and Enter starts it again. The next start shows these tabs too; a
  shell starts only after a click or Enter, and only if this computer still has it.
- 2026-12-26: A test lets a copy of the program live through logins, damaged files, failed saves
  and a panic, and looks for the password in its output, its texts and its data folder.
- 2026-12-26: Checklist for stage 1 on a real Windows: `docs/stage1-check.md`. The README says what
  the program does, what it does not do yet and what the protection does not give.

- 2026-12-27: Folders and servers can have a description, a field in the properties that the
  search finds, too. The tree can keep connections of other programs that mRemoteX cannot open,
  such as RDP, and where an imported node came from. Such a connection is a grey row with its
  type. It can be renamed, moved, deleted and duplicated, and its password copied, but nothing
  opens it. Its properties show the type and the address and change the rest. There is no import
  yet.
- 2026-12-27: The properties list all key files of a folder or server in the order in which they
  are tried, each own one with a `Remove` button, and at most 50 after the first one. A change of the first key keeps the others, an empty field removes only the first one,
  and `Inherit` removes all. The saved passphrase goes only with the first key.
- 2026-12-27: `mrx-core` can compare a list of imported connections with the tree and add what is
  new with one command, not in the window yet. Known nodes stay as they are, wherever they are now.
  A new server logs in as in the file: what its folders would give it differently, such as another
  port, user or command, or a password of another folder or for another user, is not inherited. If
  its password does not come, it uses the key of its folder. If asked for, a known server that
  asks for a password gets the one of the file, but only if its address, port and user are the
  same. A list that contradicts itself or is too big (15,000 nodes, 4096 bytes in one text,
  8 MiB in all) is refused as a whole.
- 2026-12-27: The new crate `mrx-import` reads `confCons.xml` of mRemoteNG, not in the window
  yet: folders, SSH servers and the connections that mRemoteX cannot open, with what they
  inherit. A bad entry becomes a note and does not spoil the others. A server without a
  password in the file asks, also in a folder that has one. A folder is known by its name and
  place: the same name in the same place is the same folder at the next import, and one that was
  renamed in mRemoteNG comes as a new one, but only with new connections in it. Damaged
  files, files over 32 MiB or with a DTD and files made to keep the program busy are refused.
- 2026-12-27: `mrx-import` decrypts the passwords of mRemoteNG and files that are encrypted as
  a whole (AES-GCM), not in the window yet. The password of the file is checked once and can be
  tried again. A saved password that cannot be read becomes a note, and its server asks. The
  work uses all processors and can be cancelled. Files with another encryption, or with less
  than 1000 or more than 1,000,000 iterations, come without passwords.
- 2026-12-27: `mrx-import` reads the config file of OpenSSH, not in the window yet. Every name
  in a `Host` line becomes a server with the address, user, port and key files that `ssh` would
  use, also from `Include` and `Match all`. All of them come into the folder `SSH config`, which
  has the user of the computer and the usual keys in `~/.ssh`. Other settings are counted, and a
  server behind `ProxyJump` or `ProxyCommand` says so in its description. No command out of the
  file is run. Only `HOME`, `APPDATA` and six more variables are replaced. An `Include` on the
  network or of something that is not a file is not opened. At most 50 keys come for a server,
  1 MiB in 1000 files is read, and more is refused.
- 2026-12-27: In an import a key file counts for more than its path: with many short ones the
  data files could have become too big to save.
- 2026-12-27: The menu above the tree imports from mRemoteNG and from the config of OpenSSH. The
  window finds the usual file, or one can be chosen. Before anything changes it shows how much is
  new, what is already in the tree, and what is left out or changed and why. Saved passwords and
  commands that run after login come only with a tick, and every command is shown whole. A file
  with a password of mRemoteNG asks for it. Reading and decrypting does not stop the window, and
  closing it ends the work. If the tree has changed meanwhile, the new numbers are shown first.
  An import is one save. If it cannot be saved, the tree goes back to what it was, and only
  passwords that were saved meanwhile stay. If the tree itself has changed, the import stays, and
  the window tells when it is saved. The password of mRemoteNG is forgotten once the saved ones
  are read or not wanted any more, and at once if the file has none.
- 2026-12-27: mRemoteNG keeps PuTTY keys outside of its file. After an import from it the window
  names the imported folders that have new servers without a password, wherever these folders are
  now, and `Choose key…` sets a key for all of such a folder. Servers that came with a password go
  on using it, and the program asks before the login of any other one changes. A key that the
  folder has already is shown, and goes only after a question. The key of servers in no imported
  folder is set in their properties.
- 2026-12-27: The search for the password in all that the program shows and writes also imports a file
  of mRemoteNG with it: encrypted, open and damaged, with a wrong password of the file and a save
  that fails.
- 2026-12-27: Checklist for stage 2, the import, on a real Windows: `docs/stage2-check.md`. The text
  of a test release names the import.
- 2026-12-28: Sessions in `mrx-ssh` run commands next to the terminal on the same connection, with a
  limit for the time and the output, and can start a command in the terminal instead of the shell.
  A connection can wait after the login and outlive its programs. At most eight commands run at a
  time on one connection.
- 2026-12-28: The new crate `mrx-tmux` lists, shows, creates and ends the sessions of tmux 3.0 and
  newer on a server. A session is known by its number, its creation and the process of tmux, so
  another one that gets the same number or name is left alone. Tested with tmux 3.0a, 3.4, 3.6a and
  3.8a.
- 2026-12-28: `mrx-tmux` decides when to ask a server for its sessions (every 3 seconds, after three
  failures or without a free channel every 30), when a tab connects again (after 1, 2, 5, 10 and
  then 30 seconds) and which tab is next: at most four at a time and one for each server. A failed
  login or a refused saved password stops the waiting tabs of that server.
- 2026-12-28: The import names new servers that have neither a user of their own nor one from a
  folder. They came without a word, and the first connection said that no user is set.
- 2026-12-28: The import is tested with six files that mRemoteNG 1.76.20 and 1.78.2 have saved:
  plain, with a password and encrypted as a whole. Everything in them is made up.
- 2026-12-28: The tree shows the tmux sessions of a server under it while a tab from the tree is
  connected: which are open here, which are in use elsewhere, and "no data" if the server does not
  answer. Double click or Enter opens a session or goes to its tab. "End session…" ends it after a
  question; if the connection is lost meanwhile, it says that nobody knows. After the last tab the
  rows stay as "disconnected". If the server has no room for one more channel, mRemoteX logs in once
  more only for the list, and only without any question: with a trusted server key and a key file
  or a saved password that was not refused. A refused one stays here until no server with this
  address and user has it any more.
- 2026-12-28: A tab can show a session of tmux. After the login it
  looks for the session first and then shows it on an empty screen, asks before that if the
  settings of tmux end the session with its last window, and says how it has ended: detached, the
  session is gone, or nobody knows. If the server has another address or user than when the
  session was found, nothing connects. The tab comes back at the next start.
- 2026-12-28: A tab with a session of tmux connects again by itself after the connection is lost,
  after 1, 2, 5, 10 and then every 30 seconds, and says when; Enter does it at once. The saved
  tabs do it after the start, the one on the screen first. At most four of these logins run at
  once and one for each server, also counting the one only for the list of the sessions. After a
  login that fails, a refused key of the server or a question that nobody answers, all lost tabs
  of that server wait for Enter. Its questions appear when the tab is on the screen, so they do
  not take the keyboard from another one; until then the tab says that it waits. A saved password that the server has refused is not sent again:
  Enter asks for another one. Tabs without tmux connect only when the user wants it, as before.
- 2026-12-28: "New session…" in the menu of a server, over the tree and in the tab of a session that
  is gone creates a session of tmux: a name, a folder (the last ten of the server are in a list)
  and what to start there: only the shell, Claude, Codex, Antigravity or Qwen (since 2026-12-30 also OpenCode). The tab creates it
  over its own connection and then shows it. If the name is taken, the folder is missing or tmux
  refuses, the window comes back with what was typed and says why. If the connection is lost or
  the answer does not come in time, the tab says that nobody knows whether the session was
  created: it does not try it again by itself and does not come back at the next start. The window
  warns before if tmux there ends with its last window (`exit-unattached`), and the tab says so
  if the new session has ended at once.
- 2026-12-28: The commands that start the agents are in the settings.
- 2026-12-29: "Double click on a server" in the settings: "Opens a new shell", as before, or "Shows its
  sessions first". Then the tab logs in, lists the sessions of tmux there and goes on over the same
  connection with the one that is chosen, or with "New shell". A session that has a tab already is
  shown in that tab. If that one has no connection any more, the new tab shows the session without
  another login, and the old one closes. "Cancel" closes the new tab. Without sessions, without tmux
  or if they cannot be listed, a shell opens at once. The list waits while somebody types in a field,
  and nothing in it has the keyboard at first. The program before this one does not know this setting: while it is on,
  that program finds `settings.json` damaged, keeps a copy and takes the default settings. With "Opens
  a new shell" the file is as before. If the server is deleted or gets another address, port or user
  before the choice, the tab ends and says why, and no shell opens there.
- 2026-12-29: A server can copy text to the clipboard of this computer (OSC 52, as tmux and vim
  do it), but only with consent. The first text brings a question over the terminal: "Allow for
  this server", "Not now" (until the tab closes) or "Never". The keyboard stays in the terminal.
  The answer counts for the address, port and user; "Ask again" in the menu of the server takes
  it back. Answers for quick connections last until the program ends. Only the tab on the
  screen of the window in use can copy, a server can never read the clipboard, and local shells
  cannot write to it. A text above 1 MiB of base64 is not copied, and the program says so.
- 2026-12-29: Checklist for stage 3, the sessions of tmux, on a real Windows: `docs/stage3-check.md`.
  The text of a test release names the sessions and what going back to test.7 needs. The commands
  in the lists never change the settings of all sessions of a user.
- 2026-12-29: The search for the password also covers the names of sessions, folders and commands
  that were in open files before the master password was set. More tests: one-time codes for a tab
  of tmux, equal names on two servers and a server with room for one channel.
- 2026-12-30: The states of AI agents in the new crate `mrx-agent`, not in the window yet: what is
  shown of the reports of an agent, when it is only a guess, since when an agent waits for a person
  and which finished turns were seen.
- 2026-12-30: A tab with a shell on a server understands what agents say about themselves (OSC 7501),
  also in the background; the window does not show it yet. Claude Code, Codex, Qwen Code and
  Antigravity do so by themselves, and Claude Code and Antigravity only after the answer that the
  terminal gives now. The prompt of a shell (OSC 133;A), a full reset of the terminal (ESC c) and
  the end of the connection mean that there is no agent any more. Tabs of tmux and local shells give
  no answer and take no reports.
- 2026-12-30: Poll of the panes in `mrx-tmux`: which agent is in each pane, and what it has reported
  through the option of a hook or through the fields of tmux 3.9. A report counts only while its
  process is alive on the terminal of that pane. An agent is also found behind a script that has
  started it and waits for it. `pane.rs` brings a pane to the front, and
  `attach.rs` can begin at one. The window does not show any of it yet. The tests also run with a
  commit of the main branch of tmux.
- 2026-12-30: The tree and the tabs show what AI agents do. One agent is in the row of its session,
  several have a row each with the window and the pane; a folded server and a closed folder show the
  most important status under them. A tab with an agent has its status instead of the dot. The icons
  differ in shape, a guess is pale, and the pointer brings the words, the message of the agent and
  when it finished; a screen reader hears the words. "Done" becomes "idle" when the pane of the agent
  is on the screen of the window in use, also after a restart. Without data from the server no status
  is shown.
- 2026-12-30: A double click on the row of an agent, Enter or "Open" brings its pane to the front, in
  the open tab or in a new one. "Next waiting agent" in the menu of the tree and Ctrl+Shift+J go round
  the agents that surely wait, the one that waits longest first. If others see the session, the
  program asks before, because their screens change, too. An agent in tmux that asks through its hook
  is "maybe working" as soon as somebody types something for it here, until its next report.
- 2026-12-30: The script in `mrx-agent` that the hooks of Claude Code, Codex, Antigravity and Qwen
  Code will run on a server, and the table of their events. Nothing sets it up yet. It says in an
  option of the pane of tmux what the agent does, never disturbs the agent and keeps nothing of what
  a person has typed. `scripts/check-agents.sh` tries it with the real agents, without a network.
- 2026-12-30: OpenCode is the fifth agent: in "New session…", in the settings of the commands, in the
  poll of the panes (also as `opencode2`) and in what a tab understands. OpenCode has no hooks, so
  `mrx-agent` has a plugin for its window that runs the same script. An error, a script that hangs
  or another version of OpenCode does not disturb the window. Nothing sets the plugin up yet.
  What the plugin says counts more than what tmux 3.9 knows: OpenCode tells its terminal neither
  the end of a turn nor an error.
- 2026-12-30: The new crate `mrx-agent-setup` puts our hooks into the settings of the agents on a
  server and takes them out again; the window does not use it yet. It finds the agents, their
  versions and their folders, and changes only our own lines: everything else in a file stays as it
  is, byte by byte. A file is replaced in one step, the old one stays next to it under a name with
  the date, and a file that was changed meanwhile is left alone. Whatever it does not understand it
  refuses with a reason. A link stays a link, a file that two folders share is changed once, and a
  folder that is made of links into another one gets no file of its own.
- 2026-12-30: "Agent status…" in the menu of a connected server sets up the status of the agents
  there. The window finds them and shows each file with its state, the lines that it gets, the whole
  script and the name of the copy, and never anything else out of a file. Only its button writes, and
  no key does by itself. After that, and after a break in the middle, the files are read again, and
  they decide what the window says: which agents notice it, which want a restart, and that Codex
  wants its hooks confirmed. A folder that the search does not know can be typed. "Remove" takes all
  of it out again.
  An agent whose entry could not be removed keeps its status on the panes; that of the others goes.
- 2026-12-30: A notification of Windows when an agent has waited for an answer for six seconds and the
  window is not in use: "Claude is waiting", "billing on web-01". A click opens the pane of the agent.
  One question calls once, more than three at once are one notification, and what waited before the
  start or before a lost connection calls nobody. The text of the agent is never in it. The taskbar
  button shows how many agents wait, and with a notification it stays marked until the window is
  opened. The notifications can be turned off in the settings; the first one writes the name of the
  program to the registry of the user, also with `portable.txt`. What a crash has left in the
  notification center goes at the next start. Clicks and numbers were tried on Windows 11 with a
  probe, not with this build yet.
- 2026-12-30: Checklist for stage 4, the states of agents, on a real Windows: `docs/stage4-check.md`.
  The text of a test release names the states and what going back to test.12 needs. The update to
  this build and the way back were tried on Linux with both programs. The search for a password in
  everything that leaves the program also covers the option of a hook and the folders with settings.
- 2026-12-31: Search in the terminal: `Ctrl+Shift+F` or `Find in the terminal` in the menu above the tree
  opens a field over a corner of the terminal, whose size stays the same. The search begins at the
  selection, and the last match stays selected when the field closes. `Enter` and `F3` go to older
  matches, `Shift+Enter` and `Shift+F3` to newer ones, `Escape` closes it. It finds plain text in the scrollback and on the screen, in the
  background, and marks all matches that are visible. Nothing is copied, each tab has its own text, and
  that is not saved. Hidden text is not found. In a program with a screen of its own, such as tmux, only
  that screen is searched, and the field says so. `Ctrl+F` still goes to the program.
- 2026-12-31: The title of the window and the report of the load test name the version of the program next
  to the commit.
- 2026-12-31: The program has an icon of its own: in the Explorer, in its window and on the taskbar.
  The properties of the exe show its name, version and license. The notifications have the icon,
  too: for this the program writes `mremotex.png` to the data folder and its path to the registry of
  the user as soon as an agent waits, unless the notifications are turned off. Without that file they
  come as before.
- 2026-12-31: The CI can publish a full release: the tag `vX.Y.Z` with the version of `Cargo.toml`.
  `vX.Y.Z-test.N` stays a pre-release, and any other tag that begins with `v` is refused before the
  build. Pull requests run the same checks.
- 2026-12-31: A full release is refused if its commit is not in `main`. `scripts/publish-release.sh`
  publishes both kinds and takes the kind from the tag itself; its tests run with `test-linux.sh`.
- 2026-12-31: The README has pictures of the program on Windows, the installation, the search and the web
  links, why sessions of tmux can vanish after the logout, and how to move the data folder. New:
  `docs/moving-from-mremoteng.md`.
- 2026-12-31: Web links in `mrx-term`: finds the address under a cell, in the text or set by the program
  (OSC 8). Only `http` and `https` without a name or a password count, and what may be cut or names
  another host is marked. A sequence of OSC 8 that the library would change or cut sets no link.
- 2026-12-31: Ctrl and a click open the web link under the pointer. With Ctrl the link is underlined and
  the status bar shows where it really leads. An address that may be cut, or whose text names another
  one, is opened only after a question. Beside a link the program in the terminal gets the click as before.
  The pointer alone makes no new copy of the screen.
- 2026-12-31: A web link whose text goes on with a sign such as a picture (`https://example.com/📁/report`) is
  opened only after a question. The part before the sign opened at once.
- 2026-12-31: Checklist for stage 5 on a real Windows: `docs/stage5-check.md`.
- 2027-01-02: Ctrl, Shift and a click copy the address of a web link. Until then they did nothing. The status
  bar says what a click does, and the notice says if the address is doubtful.
- 2027-01-02: Links that a program sets itself (OSC 8) work inside tmux 3.4 and newer if the session is
  opened from the tree: tmux left them out, because it did not know that our terminal has them. The
  settings of the server stay as they are. Claude and Codex give their links this way.
- 2027-01-02: An address that a program has broken over several rows is one link, also in a list, a quotation,
  a table or a pane of tmux. It opens only after a question with the whole address, because the next row
  can be a line of its own, such as a password. An address that the terminal itself has wrapped, or that
  the program gives as a link (OSC 8), opens at once. An address without `https://`, such
  as `github.com/owner/repo`, opens after a question and is never added to the address above it.
- 2027-01-02: A click counts for the link that was pressed, also if new output has moved its text before the
  release. Another link in its place ends the click.
- 2027-01-02: A notification of Windows when an agent has finished or has stopped with an error, if nobody
  sees it: "Claude has finished". One for each turn. It goes when the agent works again or somebody looks
  at it. What was over before the program knew the agent calls nobody, and neither does a guess. An agent
  that ends again within five seconds calls once more after them, with its last end.
- 2027-01-02: A notification about an agent shows what it has written about its question or its end, if it
  has: one line of at most 200 characters, cleaned. The title is ours: "Claude is waiting: billing on
  web-01". Until now no notification had such a text. It still gets into no report and no log. Hooks
  bring no text, so inside tmux before 3.9 there is none.
- 2027-01-02: Programs can notify: `OSC 9;text` and `OSC 777;notify;title;text` from a tab that nobody sees,
  on a server, in tmux with passthrough or in a local shell. The title is "Message from" and the name of the
  tab, the text is cleaned and cut, and a click opens the tab. One tab shows one message, and a new one
  after five seconds at the earliest. `OSC 9;4` (progress) and other commands with a number are no messages,
  and a bell alone is none. A new connection of the tab, or another session of tmux in it, takes its
  message away: the click would lead to something else. In a tab with an agent whose state is known only the state calls, so that
  nobody is called twice.
- 2027-01-02: The settings have two more check boxes, for finished agents and for messages of programs.
  The file of the settings names them only if they are off. A build up to test.21 refuses such a file and
  takes the defaults: turn both on before going back.
- 2027-01-02: "Copy report" says how many notifications Windows was asked to show, how many were clicked and
  whether Windows shows them. If it does not, the settings say so, too.
- 2027-01-02: A session of tmux can be pinned in its menu in the tree: it stands above the other ones of its
  server, with a small pin. The pin is for the server and the name, so a new session with the same name is
  pinned, too, and a renamed one is not. It works without a connection and stays after a restart. At most
  100 for one server. The pins are in `session.json`, or in the vault, and only if there are any. A build up
  to test.22 takes a file with pins for a damaged one, and with a master password the whole vault: unpin all
  before going back, or go back with a copy of the data folder.
- 2027-01-02: In the tree the sessions that are open in a tab here stand above the other ones of their server, below
  the pinned ones.
- 2027-01-02: The tree marks the row of what the tab on the screen shows: a blue line on the left and a bold
  name. It is the session, the agent in a tab, or the server for a plain tab. A closed server or folder has
  the mark for what is in it. It is no selection and moves none. A screen reader says "current tab".
- 2027-01-02: [docs/notifications.md](docs/notifications.md) says how Codex, Qwen Code, Antigravity and OpenCode can send
  the beginning of their answer, too. The script and the plugin for it are in `docs/examples`.
- 2027-01-02: [docs/notifications.md](docs/notifications.md) says how a server can send notifications, also through tmux,
  and has a hook with which Claude Code sends the beginning of its answer.
- 2027-01-02: F11 makes the window fill the whole screen, without its title and the taskbar, and brings it back,
  as in browsers and Windows Terminal. `Full screen` in the menu above the tree does the same, and in this mode
  a button over the tabs leads back. The tabs and the tree stay. A program in the terminal does not get F11
  any more, but it still gets F11 with Shift, Ctrl or Alt. The next start is an ordinary one, at the place from before.
- 2027-01-02: A picture can be pasted into an agent on a server. The program sends it over the connection of the tab
  to `~/.cache/mremotex/images`, where only the user can read it, and pastes its path without Enter. Text in the
  clipboard comes first. In tmux `Ctrl+V` does this only in a pane with an agent. Without tmux it also
  works at the prompt of a shell such as bash or zsh. `vim` and other programs of the whole screen get the key as
  before. If the tab
  shows something else meanwhile, the path is not typed but shown, with a button that inserts it. The limit is 20 MB.
  A new picture removes our own ones of more than seven days. In a local tab the picture is saved in the folder for
  temporary files.

### Changed

- 2026-12-30: `session.json` has version 3, with the finished turns that somebody has seen (1000 at
  most). Before the first save the file of version 2 is kept as `session.json.v2`, or the vault as
  `vault.mrx.v3`. An older program does not open the new files.
- 2026-12-29: "End" for a session looks once more at what goes with it. If it has more windows or
  more other connections than the question has said, nothing ends and the question comes again with
  the new numbers. A click or a key for the first question does not answer the second one.
- 2026-12-29: a tab whose session was ended while it was open offers "New session…" at once. Before,
  it did so only after another try to connect.
- 2026-12-29: a window that comes by itself (the key of a server, a question about a session, a login
  without a person, a refused new session, the list of the sessions) takes a key only if it goes down
  after half a second without typing. A key held since before does nothing there, not even "no",
  whatever else is pressed meanwhile. "Yes" in any question, "Continue" in a login and "Create" for a
  session need a press of their own, also of the mouse: the second press of a double click agrees to
  nothing, however late it comes up. A window that has its answer takes no keys from the next one.
- 2026-12-29: a session whose tab has just lost its client opens in a new tab. Before, the double
  click went to the old tab, which then said "Detached."
- 2026-12-27: the question before a login changes names only servers for which something changes. A
  server that logs in with a password is not named for another key, and one with a key not for
  another password. Another address, port, user or way to log in still asks, as before.
- 2026-12-27: `connections.json` has version 2, also inside `vault.mrx`; all other files stay at
  version 1. Files of version 1 are read. Before the first save the old file is kept as
  `connections.json.v1`, or as `vault.mrx.v1` with a master password. Setting or changing the
  master password makes no such copy. Setting it deletes `connections.json.v1`, which anybody
  can read, and removing it deletes `vault.mrx.v1`. Setting or changing it deletes a
  `vault.mrx.v1` that is there only after consent, because a former password can open it.
  To go back to an older mRemoteX, close the program and give the `.v1` file its old name; an
  older one does not open version 2 and changes nothing. All changes to the tree since the
  upgrade are lost then. `connections.json.v1` has no passwords: the old program can ask again
  for those that were changed or removed since or, right after such a change, still use the
  former ones. `vault.mrx.v1` has everything, also the passwords of that time: the old program
  uses them again, even those that were changed or removed since, and the tabs and trusted
  server keys are the old ones, too.
- 2026-12-28: `session.json` has version 2, also inside `vault.mrx`. It can keep tabs of tmux
  sessions, up to ten last folders for each server, changed start commands and up to 1000 answers
  about the clipboard. Files of version 1 are read. The first save of anything after the update
  keeps the old file as `session.json.v1`, next to `connections.json.v1` if that has version 1,
  too. With a master password the copy is `vault.mrx.v2`; a `vault.mrx.v1` of the update before
  stays. Data of the first versions gets one copy with everything, `vault.mrx.v1`. For a change of the master password and for going back the
  new copies are the same as those with `.v1`: an older mRemoteX does not open version 2 and
  changes nothing, and gets its data back with the old names. A `session.json.v1` without
  `session.json` does not stop the tabs from being saved.
- 2026-12-28: When a server or folder is deleted and that is saved, `session.json` is written
  again without it. If the deletion cannot be saved, nothing is forgotten.
- 2026-12-26: mRemoteX needs Windows 10 version 1809 or newer, for the shells of this computer.
- 2026-12-26: "Load test" and "Copy report" are there only after a start with `--load-test`.
- 2026-12-26: The host key store in `mrx-ssh` no longer reads or writes files. It alone
  owns the list and gives it to the saver. If another program changes `known_hosts.json`
  while mRemoteX runs, a new key is refused with the advice to start mRemoteX again; the
  files are no longer merged. `known_hosts.json.lock` is not used any more. A list with a
  bad key or with two keys for one host is refused as a whole.
- 2026-12-26: The form for a connection is one line now: `user@host:port`. It asks for the
  password or the key every time and saves nothing, unless "Save to the tree" is checked.
- 2026-12-30: "New session…" with the default command `codex` starts Codex with `--no-daemon`, if
  that Codex knows it (0.156 and newer): otherwise its windows share a process, and nobody can tell
  which one waits. Any other command is typed as it is.
- 2026-12-31: A local shell of the last time starts by itself when its tab is shown for the first time,
  the one on the screen at once. Before, it waited for a click or Enter.
- 2027-01-01: Rust 1.101.0 instead of 1.100.1. The oldest version that builds the program stays 1.100.
- 2027-01-01: Updates of `serde_json` (1.0.158), `thiserror` (2.0.30), `tokio` (1.55.1), `uuid` (1.30.1) and
  of what other libraries bring along. The notes about the licenses of `uuid` and `ryu` (1.0.24) were
  checked again: their license texts are the same.
- 2027-01-01: `windows-sys` 0.101.0 instead of 0.61.2 for our own calls of Windows. Other libraries
  still bring 0.61.2 along.
- 2027-01-01: gpui-kit 1.2.0 instead of 1.1.0; GPUI itself stays 0.3.0. In a menu the item with the check
  mark is chosen when it opens, and typing the beginning of a name or Home and End go to an item. Home and
  End also work in the tree, and Left goes from a row to the one above it in the tree.
- 2027-01-01: The tests use tmux 3.8b instead of 3.8a, Qwen Code 0.36.0 and Antigravity 1.6.7.
- 2027-01-02: While an agent waits for you, a yellow button with a bell and the number stands over the tabs, on
  the right. Under the pointer it names each agent and its tab or session, and a click goes to the next one,
  as `Ctrl+Shift+J` does.
- 2027-01-02: An agent in a tab without tmux has its own row under its server, with the title of the tab. A double
  click or Enter opens the tab. Before, only the server had its icon, and nothing said which tab it was.
- 2027-01-02: The bell of a closed server or folder names those that wait in it, and a click on the bell goes to
  them.
- 2027-01-02: The tab of an agent that waits is underlined and tinted. The list of all tabs has an icon for each
  tab and says in words what the tab or its agent does.
- 2027-01-02: An agent in a tab without tmux is "maybe waiting" as soon as you have typed an answer there. Before,
  it was not counted any more, but for 10 seconds its icon still said that it needs your answer. The same goes
  for the few seconds between the next report of a hook and the change of the icon.
- 2027-01-02: A notification about a question also comes while the window is in use, if another tab or pane is
  on the screen. Before, only the number on the taskbar button told of it. It goes when somebody looks at
  the agent. The button is marked only while another window is in use. A question from before the
  start or from a time without a connection calls, too, but never twice. Only tmux 3.9 sends no time with
  a question: after a lost connection one without a text calls again. The name of a tmux session is
  cut to 30 characters in a title, so that the name of the server stays in view.
- 2027-01-02: The dark theme is softer: dark grey instead of almost black and light grey instead of almost white.
  The tab on the screen and the line over the terminal have the color of the terminal. The light theme stays,
  but for the names of the other tabs, which are paler.
- 2027-01-02: The tab on the screen has a blue line along its upper edge, the same blue as its row in the tree, and
  a brighter name. The yellow line of an agent that waits is at the lower edge, so a tab can have both. In the
  list of all tabs its name is bold, next to the check mark.
- 2027-01-02: In the tree small icons stand for the words "open" and "in use", a window and a person, and leave more
  room for the name. The words are under the pointer, and a screen reader says them as before.
- 2027-01-02: A notification shows what Claude Code, Codex or Qwen Code asks, with the command, and what Claude Code
  or Codex has said last. If the agent has not sent this text itself, the program reads it once from the screen
  of the agent, for two seconds at most. A message of a program next to an agent without hooks gets it, too.
  "Show what the agent says" in the settings turns this off.
- 2027-01-02: A notification about a question has buttons with the answers of the agent, and "Open". One press sends
  one key, and only if the same agent still shows the same question: the server checks that right before the
  key. If the question or the command does not fit whole or has hidden characters, there is only "Open". Codex
  has no such buttons for a permission yet, because its hook does not say for sure that it asks; OpenCode and
  Antigravity have none. "Answer from the notification" in the settings turns the buttons off.
- 2027-01-02: The release is built with `codegen-units = 1` and without "thin" LTO. Measured on the runner of the CI:
  the program went from 41.6 to 35.7 MB, the ZIP from 14.5 to 12.7 MB and a build after a change from 283 to 90 s.
  A terminal takes output as fast as before.
- 2027-01-02: The tests of the window take 20 s instead of 110 on the same machine, and none is gone. On Linux the
  program asked for its memory in a way that looks at every page, once in each simulated second.
- 2027-01-02: The filter of the terminal output skips plain text. Measured on Linux, a terminal takes Cyrillic text
  at 93 MB/s instead of 60 and plain text at 79 instead of 67.
- 2027-01-02: Output in a terminal does not draw the tree and the properties again. Measured on Linux with 60 servers
  in the tree, a frame takes 0.72 ms instead of 2.41. With a screen reader everything is drawn as before.
- 2027-01-02: The properties under the tree can be hidden alone, by a button in their upper right corner or in the
  menu above the tree, also at the next start. The tree gets their room, and a row under it brings them back with the
  height that they had. A new server, a copy of one, one without a user or a key and "Properties" in the menu of a row
  show them again. What was typed there is kept. Older programs refuse the settings while they are hidden.
- 2027-01-02: The same Linux tests take less time. Measured on 4 processors: `setup` 49 s instead of 75, `agents` 52
  instead of 68 although it has the tests of `mrx-core` and `mrx-term` now, `crates` 62 instead of 89. The test
  servers have tools that start faster, and only the tests of agents and tmux wait for each other.

### Fixed

- 2026-12-29: The text of a tmux session stays in its tab after the connection is lost, until the tab
  is in the session again. The line about the loss is in the last row. Before, only that line was
  left on an empty screen.
- 2026-12-29: A connection that is lost while its login waits for an answer no longer stops the other
  tabs of that server: they connect again by themselves. Only the tab with the question waits for a
  person. A refusal by the server and "Cancel" still stop them all.
- 2026-12-29: A tab that waits for another login asks as soon as somebody goes to it. The login before
  it, whose question is in a tab in the background, ends and gets another turn later. Before, the
  tab on the screen waited until somebody found that question.
- 2026-12-29: A screen reader finds the server and the state over a terminal ("Connected",
  "Trying again in 5 s. Connection lost."). The arrow next to the tabs, which lists all of them, has
  a name.
- 2026-12-29: "Yes" in a window that has just appeared takes a click only after half a second without
  one, as it takes keys. Before, somebody who went on clicking there chose something half a second
  later. The same for the question of a server that wants to copy.
- 2026-12-29: After "End session" the program asks the server once more what is in the session, and
  ends it only if that is no more than the question has said. Before, a window opened in the last
  seconds went along without a word. Without an answer nothing ends, and the program says so.
- 2026-12-29: The question before a session ends says when that can end all other sessions too: tmux
  with `exit-unattached` on ends as soon as no window shows one of its sessions.
- 2026-12-29: The line over a terminal has always one row. A text that does not fit ends with "…", and
  all of it is shown under the pointer. A long reason, as Windows can give it, took two rows, so the
  terminal jumped with every try to connect and the kept text lost its first lines. What comes next
  is before the reason now ("Trying again in 5 s. Connection lost."), so the "…" does not hide the
  countdown. Under the pointer is only the reason, because a number would stand still there.
- 2026-12-28: The import offers commands that run after login only if a new server or folder has
  one. For those that are already in the tree it says that their commands do not change. The box
  was there also when it could do nothing.
- 2026-12-28: Reading the saved passwords of mRemoteNG leaves one processor free, if there is more
  than one. On Windows 11 the window stood still for up to a second during the reading, and a
  request of UI Automation waited for its end. All processors at work are the likely cause, which is
  not yet measured again there. With eight processors reading takes about a tenth longer, with four
  a third, with two twice as long. The number of passwords that are done changes about ten times in
  a second.
- 2026-12-28: The scrollbar of the tree no longer covers the end of the grey "RDP" or "VNC".
- 2026-12-28: The question before a change of the master password names a copy from before an update,
  such as `vault.mrx.v1`, as what it is: a copy of the server list and the passwords that opens with
  the master password of that time. It said that an older password opens it, but before the first
  change that is the password of now. What is deleted, and when, is the same.
- 2026-12-27: A new folder that comes with a password at a later import keeps the user of the file,
  also if somebody has changed the user of the folder above. A server made in it later would have
  sent the password under another name, without a question.
- 2026-12-27: A connection of another protocol that has no port in mRemoteNG, or 0, comes without
  one. It got port 22.
- 2026-12-27: The import names at most five protocols that cannot be opened, the most frequent
  ones, each with at most 60 letters, and counts the others. A file could fill one line of the
  window with megabytes of text.
- 2026-12-27: After an import a folder also gets the question about a key if a folder in it logs in
  with a password, but one still nearer to the server, or the server itself, wants a key and has
  none.
- 2026-12-27: If a file of another program stops the removal of the master password, the message
  names that file. It could name a leftover of mRemoteX next to it.
- 2026-12-27: If the master password cannot be removed, and the files without encryption that were
  already written cannot be deleted again, the window names them. Before, nobody learned of them.
- 2026-12-27: Setting or changing the master password deletes a file only as it was in the list
  that the user has agreed to. If another program changes it, also while the key is made, it stays,
  the password stays as it was, and mRemoteX asks again. "Start over" compares files over 64 MB,
  too.
- 2026-12-27: Setting a master password deletes a file without encryption only as it was compared
  with the new vault. If another program changes it right before that, it stays and is named.
- 2026-12-27: A file that mRemoteX cannot read, such as a broken link, stops "Start over" and the
  setting and changing of the master password: the question says to move or delete it first.
  Before, it asked for a consent that was always refused. "Start over" deletes an unfinished file
  (`….new`) that was in its list only as it was shown, and asks about one over 64 MB.
- 2026-12-27: "Start over" also asks about a whole unfinished file if the file itself cannot be
  read. It could delete the only copy of the last save without a question.
- 2026-12-27: A click next to the window for a new server or next to the settings no longer closes
  it. What was typed there was lost. X and Esc close both as before.
- 2026-12-27: The warning about a file that an older master password still opens no longer calls
  it the former one: it can appear after a master password is set for the first time, too.
- 2026-12-26: A key file on a disk that does not answer ends the login with a reason after
  15 seconds. The tab waited forever.
- 2026-12-24: If the window cannot open, the application shows an error and exits
  with code 1 instead of staying alive invisibly. A panic also shows a message.
- 2026-12-24: More than 64 KB of output before the server confirms the shell ends
  the session with an error instead of filling the memory.
- 2026-12-24: A server can no longer hold the terminal for seconds by repeating a
  character (REP) millions of times, or fill the memory by repeating a combining
  mark. Output goes to the terminal in pieces of at most 16 KB.
- 2026-12-24: The exe starts on a clean Windows: it no longer needs VCRUNTIME140.dll.
- 2026-12-24: Two running copies of the program can no longer save different keys for
  one host: saving takes a lock (`known_hosts.json.lock`) and fails after 5 seconds.
- 2026-12-24: A paste is confirmed and encoded by the current mode of the terminal and
  not by the one that was last drawn.
- 2026-12-24: A server can no longer hold the terminal for seconds with a huge count of
  tab stops to go back (CBT).
- 2026-12-24: A release build no longer prints the message of a panic, only its
  location. A panic outside the main thread does not freeze the window.
- 2026-12-24: Separate messages for a key file that cannot be read and one that is not
  a private key, and for an accepted host key that could not be saved.
- 2026-12-24: If the font cannot be measured, the terminal keeps its size.
- 2026-12-24: Tabs that open an encrypted key file at the same time decrypt it one
  after the other: a PuTTY key can need over 100 MB for a moment. Waiting for this
  does not count as a login timeout.
- 2026-12-24: A session ends 3 seconds after the last output if the shell has exited
  and the server does not close the channel.
- 2026-12-24: The window appears before `known_hosts.json` is read, so a network drive
  that does not answer no longer hangs the start. Nothing connects until it is read,
  and the window says so.
- 2026-12-24: The report calls a flood valid only if at least 1 MB of lines of `yes`
  came and they were most of the output.
- 2026-12-24: Cursor keys, Home and End go by the current mode of the terminal and not
  by the one that was last drawn.
- 2026-12-24: If the disk does not answer while an accepted host key is saved, the
  session fails with a reason after 15 seconds. Other tabs do not wait for that disk.
- 2026-12-24: A shell that ends before the server confirms it keeps its exit status, and
  its tab closes like any other.
- 2026-12-24: After the exit of a shell only more output keeps the session open, not
  other messages of the server.
- 2026-12-24: The control line of a flood must be a whole line: "flood-420" no longer
  counts.
- 2026-12-24: Resizing full tabs no longer leaves up to twice the memory in use. What a
  resize leaves behind is freed 150 ms after the window has its new size.
- 2026-12-24: The first terminals get the size of the window at once, and the status bar
  shows this size without tabs too. Ten tabs right after the start took 54 MB more.
- 2026-12-24: The tab bar brings the active tab into view after connecting, Ctrl+Tab,
  Ctrl+Shift+Tab, a click and closing a tab. It stays where the user scrolls it.
- 2026-12-24: The terminal draws strikethrough.
- 2026-12-24: The report names the real build of Windows: for an emulated program
  Windows can name an older one.
- 2026-12-24: Backspace removes a whole letter in programs without a line editor of
  their own (cat, read): the server is told that the terminal is UTF-8.
- 2026-12-24: Block elements (U+2580 to U+259F) fill their cells exactly. With Consolas
  the shades covered the text above them. Box drawing no longer leaves its line. The
  cursor on a block element has a color that the cell does not have.
- 2026-12-24: `docs/prototype-gate.md` called the numbers of the first test (395.0, 400.3
  and 630.5 MB) results from Windows. They were taken under Wine and are removed.
- 2026-12-25: Enter, a click or Ctrl+Tab no longer overtakes letters typed just before it
  while the window is busy: a password went out without its end. A Windows message hook
  keeps the order. If it cannot start, the status bar says so.
- 2026-12-25: Ctrl+/, Ctrl+Shift+/, Ctrl+Shift+2 and Ctrl+Shift+6 work in a Russian layout.
- 2026-12-25: The license check of the sources also stops at a license name in a file
  without a copyright line, at every SPDX identifier that `deny.toml` does not allow, and
  at a vendored folder whose license file is missing. It names the file, the line and what
  to do. An exception counts only after WITH, and folder names are compared with their case.
- 2026-12-25: The tester's confirmation of build a13bc8d in `docs/prototype-gate.md`.
- 2026-12-25: Decision after the prototype: the GPUI stack stays.
- 2026-12-25: The tester's confirmation of v0.1.0-test.2 (150 % scaling, a real graphics
  card) in `docs/prototype-gate.md`.
- 2026-12-25: A terminal cell keeps at most 16 combining marks. A server could fill the
  memory with them.
- 2026-12-25: A long title is cut between two letters. Before, a letter cut in two made
  the terminal ignore the whole title.
- 2026-12-25: The preview of a paste also shows soft hyphens, tags and other characters
  that nobody sees.
- 2026-12-25: Text that the input method is still composing goes away with the focus.
- 2026-12-25: Copied text is the text on the screen: hidden characters are spaces. A new
  size of the terminal drops the selection. A double click follows a word for at most
  100 rows each way.
- 2026-12-25: A large paste is asked about again if the program has turned off bracketed
  paste in the meantime and a shell would run it.
- 2026-12-25: Parts of a turn of a precise wheel no longer count for something else after
  Shift or a change of the program's mode.
- 2026-12-25: A double click takes a whole link, with `https:` and a port, wherever it is
  clicked. Any other colon still separates words.
- 2026-12-25: Ctrl+2 to Ctrl+8 send the same control characters as in xterm. Ctrl+6 sent
  nothing.
- 2026-12-25: Copying a selection or the report waits up to a second for another program
  that has the clipboard open, and says so if it fails. Before, the old text stayed there
  without a word. Newer text of another program is not replaced, also if it comes while
  a long selection is prepared. After that second nothing is copied any more.
- 2026-12-25: Letters that a program types without scan codes, as some password managers
  do, also stay before the next key or click.
- 2026-12-26: A debug build no longer prints the text of an internal error, only its place.
  An error that ends the program is shown even if another one was shown before.
- 2026-12-26: The program says so when its last save fails while Windows ends it. A failed
  answer to a question about files is shown although the data opens after it, a newer open
  file next to encrypted data stops the program instead of looking like an error of the disk,
  and starting over says that unfinished files are removed. A window that is closing stays
  open if "Keep mine" or the start of new passwords fails meanwhile.
- 2026-12-26: A second copy that finds out late that the data folder is in use, because the
  disk was slow, also shows the first one and ends.
- 2026-12-26: When a login ends while its question is open, the question stays until the user
  closes it. Before, it vanished, and the rest of a password went to the terminal behind it.
- 2026-12-26: What is typed or pasted into a terminal before its shell has started is dropped.
  Before, it became a part of the login command.
- 2026-12-26: A password that was changed or removed while a login ran stays as it is. The
  password typed for the login is not saved then, and the window says so.
- 2026-12-26: Every question of a login names the user and the server. A tab that connects
  again no longer has the title of its last session.
- 2026-12-26: The line about the end of a session no longer covers the last line of the output.
  A terminal that is scrolled up goes to the bottom when a new session starts in it.
- 2026-12-26: A double click ends the word at a hidden character, which looks like a space. An
  empty cell that deleted characters have moved into a line is copied as a space.
- 2026-12-26: An error next to a property stays until that field is right or has its former
  text again. A password is not saved while the host, port, user or key file next to it is
  not: it went to the former server. A connection saves what was typed in the properties
  first, and does not begin if that is refused. After a click on another server the window
  says which text was dropped.
- 2026-12-26: The passphrase of a key never becomes the password for the server, or the other
  way round: the login of a quick connection clears the field when the key file comes or goes,
  and says so.
- 2026-12-26: "Keep mine" also keeps the version of another program that has removed the file
  and not yet renamed its new one. That version was lost.
- 2026-12-26: After a login with the trusted key no tab offers any more to replace that key by
  the one that was refused before.
- 2026-12-26: Enter in the window for a new server shows why the host is refused. Before, the
  window closed without a word.
- 2026-12-26: While a row of the tree is dragged, only a place that takes it is marked. A folder
  marked itself and its own content too, and dropping it there does nothing.
- 2026-12-26: Enter on a check box sends the form with the tick as it is on the screen. It
  changed the tick and sent nothing. Space still ticks the box.
- 2026-12-26: A screen reader finds the address, the fingerprints and the explanation in the
  questions about the key of a server, the reason in the questions before closing and before a
  paste, and the short messages, which it also reads aloud when they appear.
- 2026-12-26: X on a window with an open question about a change says that the question has to
  be answered first. The window stayed open without a word.
- 2026-12-26: X also waits for the question about a server that was moved in the tree, and for the
  one before deleting. The program closed, and the change was lost without a word.
- 2026-12-26: The questions about the key of a server, before closing and before a paste have
  their explanation as the description of the dialog again, besides the element inside.
- 2026-12-30: The icon of Qwen in a tab without tmux goes away with Qwen. After an answer or an error
  it does not say that it ends, so the end of its full screen counts. Without its full screen the
  icon still stays until the shell reports a new prompt.
- 2026-12-30: The menu over the tree shows Ctrl+Shift+J and not the key with the Russian letter.
- 2026-12-30: The tooltip of a tab without tmux says when the agent was done, as with tmux: the time
  when the program heard of it.
- 2026-12-30: "Agent status…" shows its changes next to the button, also in the smallest window, and
  no scrollbar covers a text. An agent that is set up has its tick.
- 2026-12-30: "Agent status…" names every file that it makes, changes or deletes, also its own ones in
  `~/.mremotex`. "Remove" deletes a file without a copy only if the program has made it and nobody has
  changed it since, and says so. A file with anything else in it always leaves a copy. Before, a
  whole file could go without the copy that the window had promised. The same holds for the script
  `agent-status.sh`, also when a new version takes its place.
- 2026-12-30: The row of an agent has the number and the name of its window and the number of its pane
  as tmux shows them. It had the internal numbers of tmux.
- 2026-12-31: `scripts/test-linux.sh --fast` runs the same tests in about half the time: those that
  need no server run beside those that do. Without `--fast` and in the CI nothing has changed.
- 2026-12-30: Update of `zbus` (5.19.2 and 6.11.0) and `zvariant` (5.15.2) for RUSTSEC-2026-0740 and
  RUSTSEC-2026-0741. Only GPUI on Linux uses them, they are not in the Windows exe. The exception
  for RUSTSEC-2026-0724 is gone from `deny.toml`: both versions of `zbus` are corrected now.
- 2026-12-31: Turning the master password off, also the way back after an error, does not erase an open
  file that another program has written at the same moment.
- 2026-12-31: "Agent status…" says how many agents were found, and both of its lists always show
  their scrollbar: Windows 11 hid it, and nobody saw that there were more agents. The window is as high
  as the screen allows, and in the smallest one the first agent is in view.
- 2026-12-31: After "Set up" and "Remove" the list in "Agent status…" is at its beginning again, where
  the outcome stands. A list that was scrolled hid it.
- 2026-12-31: The first window is wholly on the screen, with its title and above the taskbar, also on a
  screen that is smaller than the window at its scale. Before, only a saved place was moved there.
- 2026-12-31: The icon of Qwen goes away with Qwen also after an external editor has run in it. The
  editor leaves the screen that Qwen has drawn on, so its end did not change the screen any more.
- 2026-12-31: "Remove" in "Agent status…" deletes a file that the program has made also if somebody has
  added an empty line to it, and leaves a copy. An empty file stayed there, which is no JSON.
- 2026-12-31: All of the row of an agent is under the pointer, with the window and the pane: a narrow
  tree cut them off.
- 2026-12-31: Antigravity has 15 seconds to say its version to "Agent status…", the others five as
  before. Its first start on a server is slow, and the window said that it has no version.
- 2026-12-31: The first window and a saved one leave room for the lower half of the frame, too: the
  bottom of the window was under the taskbar.
- 2026-12-31: "Remove" in "Agent status…" keeps a file, without our entries, if any folder of any
  agent has a link to it. Only the first folder counted, and the link of another one led to nothing.
- 2026-12-31: The tests that read the log of sshd no longer count an earlier login from the same client
  port. One of them once said that a password had left before the answer about the key of the server.
- 2027-01-01: Update of `zbus` (5.19.3 and 6.12.0) and `zgvariant` (2.1.0) for RUSTSEC-2026-0751 and
  RUSTSEC-2026-0752. Only GPUI on Linux uses them, they are not in the Windows exe.
- 2027-01-01: "Agent status…" has no second scrollbar at its right edge any more, and the wheel moves only
  its lists. The border of the dialog was not counted, so the content was 2 pixels higher than its place.
- 2027-01-01: A screen reader says "No matches" and "Continued from the other end" by itself in the search
  of a terminal. Before, one had to look for these words beside the field.
- 2027-01-01: The text of "Copy report" names the version once, together with the commit, in the line
  `Build`.
- 2027-01-01: The checklist for stage 5 says when a tab of a server waits for Enter, after `Ctrl+Tab`, and
  that a click connects it at once.
- 2027-01-01: A long name of a server in the title of "Agent status…" no longer pushes the buttons out of the
  dialog or brings its second scrollbar back: the title shows 60 letters of it, and the lists get what is left.
- 2027-01-01: A screen reader says the end of each search in a terminal, also if it is the same as that of the
  search before.
- 2027-01-01: "Copy report" has a line `Taskbar number`: how many agents wait, which number the program gave to
  the taskbar button last and what Windows said, how often it did so, and how many new buttons there were.
- 2027-01-01: An older number of waiting agents can no longer replace a newer one on the taskbar button, if the
  number changes while the program waits for the taskbar.
- 2027-01-02: "Browse…" for a key file begins in the folder `.ssh` of the user, and that of an import in the
  folder of mRemoteNG or `.ssh`, if that folder is there. Windows showed the documents. Once a file is chosen, Windows begins where that
  one was, for keys and for each import by itself.
- 2027-01-02: The window is dark from the first start on. A theme that was chosen stays, also "Like Windows".
- 2027-01-02: The question about another login has the button "OK" instead of "Change".
- 2027-01-02: Private Bytes, Working Set, the number of tabs and the grid are at the bottom only with
  `--load-test`.
- 2027-01-02: The switches of a server or a folder that is in no folder say "Default" and "Custom": there is
  nothing to inherit.
- 2027-01-02: A tab that cannot connect again and again says so in one line, and not in one more for each try.
- 2027-01-02: The tab of a server keeps the name of the connection in front of the title that a program there
  sets. The pointer on a tab shows the name and the address.
- 2027-01-02: A public key in the place of the private one is named as such, and so is an EC key in the old
  format with a passphrase, which was asked for again and again. A mark of UTF-8 in front of a key is no error.
- 2027-01-02: "Browse…" takes the private key if somebody chooses the public one next to it, and a key that is
  set in the properties is what the login is with from then on. The saved password stays.
- 2027-01-02: The properties show the end of a long path of a key, with the name of the file, and all of it
  under the pointer.
- 2027-01-02: With tabs open the line for a quick connection takes no room: `Ctrl+Shift+N` or "Quick connection"
  in the menu above the tree opens it, and Escape or a new connection closes it.
- 2027-01-02: `Ctrl+Shift+B`, a button above the tree and the menu hide the tree and the properties, also at the
  next start. What was typed there is kept. Older programs refuse the settings while they are hidden.
- 2027-01-02: A question that comes up while the tree and the properties are being hidden has the keyboard: Enter
  and Escape went to the server.
- 2027-01-02: What is wrong with the address of a quick connection is shown as long as its line is there.
- 2027-01-02: A tab also begins with the name of its connection if the title has it only further back, where it is
  cut off.
- 2027-01-02: A key that was chosen on a slow disk does not replace what was typed or set meanwhile. The whole path
  of an inherited key is under the pointer, too.
- 2027-01-02: A push is checked in a few minutes instead of 23 to 40. The CI has more jobs at the same time, Windows
  runs only the tests that can differ there, and the exe is built only for `main`, a tag and by hand.
  `scripts/test-linux.sh` now also runs the tests of the window, and always several programs at a time:
  `--fast` is gone. The tests of a power loss look at every disk once and no longer run the same change for each.
- 2027-01-02: The window is also dark for those who update. Up to test.18 the file of the settings had "Like
  Windows" although nobody had chosen it. Who wants that theme chooses it once more; older programs refuse
  the settings with it.
- 2027-01-02: `Ctrl+D` in a tab whose session is over closes the tab, in any layout, and the last line says so.
  Not within half a second after the end, nor while the key is still held: then it was meant for the shell. A
  key that is held when its tab closes does nothing in the next one.
- 2027-01-02: The tree keeps its width when the window gets another size, and the terminal takes all of the
  difference. Before, both grew, and a program in the terminal was told two sizes, one after the other.
- 2027-01-02: Windows refuses to open a file in the moment in which it is being replaced, or while an antivirus
  looks at it. The program tries again for a second instead of taking the file for one that cannot be read.
- 2027-01-02: The name of a tab in which an agent waits is easier to read in the dark theme.
- 2027-01-02: An agent that waits in a tab without tmux is not lost any more when another one of the same kind is
  in a session of tmux that somebody has open elsewhere.
- 2027-01-02: The program no longer crashes now and then while it closes: 2 of 1000 starts on the runner of the CI.
  Windows unloaded the notification library while a thread in the background was still asking it something.
- 2027-01-02: The tree has the width from before also if the disk is slow at the start. Before, it came up with the
  usual width when the settings arrived after the first picture of the window.

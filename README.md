# mRemoteX

Native SSH connection manager with tabs, a tree of servers and local shells.

The desktop app needs Windows 10 version 1809 or newer, or Windows 11, x64.
For phones, see the [Android preview](docs/android.md).

This is an early version for tests. Do not use it for daily work yet.

![The window of mRemoteX: a tree of servers on the left, a terminal with an SSH connection on the right](docs/images/window.png)

The pictures show the program on Windows. The servers, the names and what is on the screens are invented.

## Installation

1. Download `mRemoteX-…-windows-x64.zip` from the
   [Releases](https://github.com/stufently/mRemoteX/releases) page and unpack it into a new folder.
2. Start `mRemoteX.exe`. There is no installer, and administrator rights are not needed.
3. The program is not signed, so Windows SmartScreen warns about it: "More info", then "Run anyway".

For a new version close mRemoteX and replace `mRemoteX.exe`. Your data stays, see
[Your data](#your-data).

If you use mRemoteNG: [Moving from mRemoteNG](docs/moving-from-mremoteng.md).

## What it does

- A tree of folders and servers: search, moving with the mouse, settings that a server
  inherits from its folders, a command after the login.
- SSH in tabs: login with a password, a key file (OpenSSH, PEM, PuTTY) or a one-time code. An
  unknown server key is a question, and a changed one stops the login. The tabs come back at
  the next start and connect after a click.
- Sessions of tmux 3.0 or newer on your servers: they are in the tree under their server, open in
  tabs, and come back by themselves after a lost connection, sleep or a restart. You can pin those you
  need most. A new one can start Claude, Codex, Antigravity, Qwen or OpenCode in a folder.
- What AI agents do on your servers (Claude, Codex, Antigravity, Qwen, OpenCode): the tree and the
  tabs show who works, waits for your answer or has finished, a notification of Windows calls you if
  you do not see it, and a click leads to the agent. The notification shows the question or the answer of Claude
  and Codex, and its buttons can answer a question that fits into it. A button over the tabs names all that wait. Other
  programs can call with `OSC 9` or `OSC 777`. Inside tmux before 3.9 this needs entries in the
  settings of the agents: the program shows them first, adds them only with your consent and removes
  them again.
- A terminal with colors, mouse, selection and input methods. A server can copy text to the
  clipboard, but only after you have allowed it.
- Room for the terminal: `Ctrl+Shift+B` hides the tree and the properties and brings them back, and the
  line for a quick connection is only there when you press `Ctrl+Shift+N` or have no tabs. `F11` fills the
  whole screen and brings the window back; `Shift+F11` still goes to the program in the terminal.
- Search in the terminal: `Ctrl+Shift+F`, or `Find in the terminal` in the menu above the tree. `Enter`
  goes to older matches and `Shift+Enter` to newer ones. It finds plain text on the screen and in the
  scrollback of the tab. tmux, vim and others keep their own history, so there only the screen is
  searched, and the field says so.
- Web links: `Ctrl` and a click open a link, `Ctrl+Shift` and a click copy its address. While `Ctrl` is held
  the link is underlined, and the status bar shows where it really leads. An address that an agent has broken
  over several lines is one link, and so are words with an address behind them (inside tmux from 3.4 on, in
  sessions opened from the tree). Only `http` and `https` open. If the address may be cut, a program
  has broken it over several lines, it has no `https://` in the text (`github.com/owner/repo`), or the text
  of the link names another one, mRemoteX asks first.
- Tabs with PowerShell, the Command Prompt and WSL. They come back at the next start: the one on the
  screen starts at once, the others when you first open them.
- Import from mRemoteNG (`confCons.xml`, on request with its saved passwords) and from the config of
  OpenSSH. First you see what would come, and the file itself is only read. RDP, VNC and other
  connections come as grey rows that mRemoteX does not open.
- Saved passwords, encrypted by your Windows account, or everything encrypted with a master
  password.

![Three agents under a server in the tree: one waits for an answer, one works, one has finished](docs/images/agents.png)

## Sessions of tmux that vanish after the logout

A session of tmux should outlive the connection. On some servers it ends with it, because systemd stops
everything that a user has started when the user logs out. The setting is `KillUserProcesses=` of
[logind.conf](https://www.freedesktop.org/software/systemd/man/latest/logind.conf.html). systemd itself has
it on, and the packages of Debian, Ubuntu, Fedora, AlmaLinux and Arch turn it off, but an administrator can
turn it on again. mRemoteX cannot change this from its side. To see what counts on a server:

```sh
busctl get-property org.freedesktop.login1 /org/freedesktop/login1 \
    org.freedesktop.login1.Manager KillUserProcesses
```

`b true` means that it is on. Then there are two ways:

- The administrator sets `KillUserProcesses=no` under `[Login]` in `/etc/systemd/logind.conf`, or names
  your user in `KillExcludeUsers=`, together with `root`, which is there by default. It counts after a
  restart of the server.
- Without the administrator: run `loginctl enable-linger` once, if the server lets you, and start the first
  session of tmux yourself with `systemd-run --scope --user tmux new-session -d -s main`. tmux has one
  process for all your sessions, so those that mRemoteX adds later stay too.

## Your data

It is in `%APPDATA%\mRemoteX`. With an empty file `portable.txt` next to `mRemoteX.exe` it is in the folder
`data` next to the program.

To move it to another folder or computer:

1. Close mRemoteX. A copy that is made while it runs can be incomplete.
2. Copy the whole folder, not single files. For the portable way put `portable.txt` next to
   `mRemoteX.exe` and name the folder `data`.
3. Start mRemoteX there, look at the servers, and delete the old folder only then.

Under another Windows account or on another computer:

- **With a master password** everything comes along. The program asks for the password as before.
- **Without it** Windows opens the saved passwords only for the account that saved them. The servers
  come, and the program asks for their passwords. `Start new saved passwords` lets it save them again; the
  old ones are kept as `secrets.mrx.unreadable-…`. To take them along, set a master password in
  `Settings…` before you copy. You can remove it on the new computer.
- Key files are not in this folder. Copy them yourself; if their path is another one, choose them again.

## What it does not do

Not planned for the first version: RDP, VNC, Telnet, SFTP, jump hosts and SSH agents.

## What the protection does not give

- Without a master password the list of servers is not encrypted, and any program under your
  Windows account can read the saved passwords.
- A program under your account can also read the memory of mRemoteX while it runs, with a master
  password too. A password that you type stays in the memory of the input field.
- Other programs can read a copied password while it is on the clipboard. mRemoteX clears it
  after 30 seconds and when it closes. **After a crash it stays there: copy something else.**
- Deleted files can still be in backups and on an SSD. This includes files from the time before
  the master password.
- Without a master password, somebody who changes `connections.json` under your account while
  mRemoteX is closed can send a saved password to another server that you already trust.
- If you delete a server key from `known_hosts.json` while mRemoteX runs, it stays trusted until
  the next start.
- A program under your account that types for you can, in rare cases, put a letter before an
  Enter that was pressed earlier.
- Nobody can restore a forgotten master password.

## More

- [docs/moving-from-mremoteng.md](docs/moving-from-mremoteng.md): the import from mRemoteNG and what is
  different.
- [docs/notifications.md](docs/notifications.md): notifications from your servers, and how Claude
  Code, Codex, Qwen Code, Antigravity and OpenCode can send their answer in one.
- [CHANGELOG.md](CHANGELOG.md): what has changed.
- [docs/stage1-check.md](docs/stage1-check.md), [docs/stage2-check.md](docs/stage2-check.md) (the
  import), [docs/stage3-check.md](docs/stage3-check.md) (tmux),
  [docs/stage4-check.md](docs/stage4-check.md) (agents) and
  [docs/stage5-check.md](docs/stage5-check.md) (the icon, the search, links): what to check on a real
  Windows (in Russian).
- [LICENSE](LICENSE): MIT.

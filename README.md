# mRemoteX

Native SSH connection manager with tabs, a tree of servers and local shells.

Needs Windows 10 version 1809 or newer, or Windows 11, x64.

This is an early version for tests. Do not use it for daily work yet. Test builds are on the
[Releases](https://github.com/stufently/mRemoteX/releases) page. They are not signed, so Windows
SmartScreen warns about them.

## What it does

- A tree of folders and servers: search, moving with the mouse, settings that a server
  inherits from its folders, a command after the login.
- SSH in tabs: login with a password, a key file (OpenSSH, PEM, PuTTY) or a one-time code. An
  unknown server key is a question, and a changed one stops the login. The tabs come back at
  the next start and connect after a click.
- Sessions of tmux 3.0 or newer on your servers: they are in the tree under their server, open in
  tabs, and come back by themselves after a lost connection, sleep or a restart. A new one can
  start Claude, Codex, Antigravity, Qwen or OpenCode in a folder.
- What AI agents do on your servers (Claude, Codex, Antigravity, Qwen, OpenCode): the tree and the
  tabs show who works, waits for your answer or has finished, a notification of Windows calls you, and
  a click leads to the agent. Inside tmux before 3.9 this needs entries in the settings of the
  agents: the program shows them first, adds them only with your consent and removes them again.
- A terminal with colors, mouse, selection and input methods. A server can copy text to the
  clipboard, but only after you have allowed it.
- Tabs with PowerShell, the Command Prompt and WSL.
- Import from mRemoteNG (`confCons.xml`, on request with its saved passwords) and from the config of
  OpenSSH. First you see what would come, and the file itself is only read. RDP, VNC and other
  connections come as grey rows that mRemoteX does not open.
- Saved passwords, encrypted by your Windows account, or everything encrypted with a master
  password.

Your data is in `%APPDATA%\mRemoteX`. With an empty file `portable.txt` next to
`mRemoteX.exe` it is in the folder `data` next to the program.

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

- [CHANGELOG.md](CHANGELOG.md): what has changed.
- [docs/stage1-check.md](docs/stage1-check.md), [docs/stage2-check.md](docs/stage2-check.md) (the
  import), [docs/stage3-check.md](docs/stage3-check.md) (tmux) and
  [docs/stage4-check.md](docs/stage4-check.md) (agents): what to check on a real Windows (in Russian).
- [LICENSE](LICENSE): MIT.

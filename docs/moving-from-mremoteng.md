# Moving from mRemoteNG

mRemoteX reads the connection file of mRemoteNG and puts its folders and servers into its own tree. It only
reads the file. Both programs can stay on the computer, and mRemoteNG goes on as before.

mRemoteX is a separate program, written from the beginning. It is not a version or an official
continuation of mRemoteNG, and the people of mRemoteNG have nothing to do with it.

**It opens SSH only.** RDP, VNC and the other connections come along as grey rows, but you still need
mRemoteNG, or another program, to open them.

![The import window: three folders and six servers will be added, an RDP and a VNC connection are greyed out](images/import.png)

The servers in the picture are invented.

## 1. Find the file

It is `confCons.xml`:

- of the installed mRemoteNG: `%APPDATA%\mRemoteNG\confCons.xml`. mRemoteX fills in this path itself, if the
  file is there;
- of the portable one: in the folder of `mRemoteNG.exe`;
- in another place, if you have saved it there.

You do not have to export anything. An export of mRemoteNG in the format XML works too, for example if
your connections are in an SQL database, or if you want only a part of them. An export as CSV does not.
In the export choose what goes into the file: without the user names, the passwords and the inheritance
they cannot come.

The formats of mRemoteNG 1.76 to 1.78 are known. The file can have up to 32 MB and 15,000 entries.

## 2. Import

1. In mRemoteX open the menu above the tree and choose `Import from mRemoteNG…`.
2. Choose the file. If all of it is encrypted, the program asks for its password first.
3. Read the list. Nothing has been added yet:
   - `Will be added`: the new folders and servers;
   - `Greyed out`: what comes as a grey row;
   - `Skipped`: what cannot come, and why;
   - `Already here`: what an earlier import has brought.
4. If you want them, tick `Also import saved passwords` and `Also import commands that run after login`.
   The program shows the commands. Read them: each one runs on your server after the login.
5. Press `Import`.

You can import the same file again later. What is already here is not added twice and keeps what it has.
Only a server without a password gets the saved one, if you have ticked the box. A folder counts as known by
its name and its place in the tree.

## 3. Passwords

Without the tick no password comes, and mRemoteX asks for it when you connect. With it:

- If you have set a password for the file in mRemoteNG, the program asks for it. Otherwise it needs nothing.
- mRemoteX saves the passwords encrypted by your Windows account, or with your master password if you have
  set one in `Settings…`.
- A user and a password that mRemoteNG takes from an outside password manager do not come.
- Passwords of grey rows come too. `Copy password…` in the menu of the row copies one.

**The old file keeps your passwords.** If nobody has set a password for it in mRemoteNG, every copy of it
can be opened by anybody who gets it. When you do not need mRemoteNG any more, delete `confCons.xml` and its
backup copies in the same folder.

## 4. Keys of PuTTY

mRemoteNG does not have the key in its file: it is in a saved session of PuTTY. So keys cannot come, and
after the import mRemoteX lists the folders with servers that have no password. `Choose key…` sets one key file
for all of them. A `.ppk` file works as it is, and so do keys of OpenSSH and PEM. You can also choose it
later, in the properties of a folder or a server under the tree.

SSH agents, Pageant too, are not supported yet.

## What does not work here

| In mRemoteNG | In mRemoteX |
|---|---|
| RDP, VNC, Telnet, HTTP and other protocols | A grey row with the name and the address, and the password if you ticked the box. It cannot be opened |
| SSH version 1 | Comes as SSH 2. A server that knows only version 1 does not let you in |
| A connection through an SSH tunnel | Comes without the tunnel, and a direct connection may not work |
| Domain of an RDP connection | Does not come |
| External tools, SFTP and SCP file transfer | Not there |

The import names the servers with SSH 1, with a tunnel and without a user.

## What is different

- **The terminal is a part of the program,** not a window of PuTTY. Its settings are in `Settings…`, and saved
  sessions of PuTTY do not count.
- **Copy and paste.** Selected text is copied when you release the button, and the right button pastes, as in
  PuTTY. A paste that the shell would run at once is a question first. In a program that uses the mouse,
  such as tmux, hold `Shift` to select.
- **Keys of servers.** What PuTTY has remembered does not count. At the first connection to each server mRemoteX
  shows the fingerprint and asks. A changed key stops the login.
- **Inheritance** is for each setting on its own, as before. `Own` and `Inherit` stand next to it, and the
  properties name the folder that a value comes from.
- **Tabs come back** at the next start and connect after a click or `Enter`.
- **Changes are saved by themselves.** There is no file to save.
- **tmux and AI agents** on the servers are in the tree, see the [README](../README.md).

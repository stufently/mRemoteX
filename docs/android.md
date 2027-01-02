# Android preview

For Android 9 and newer on ARM64 phones or x86-64 emulators. The Android app uses the
same SSH client, terminal parser and tmux protocol as the Windows app.

## Build and install

Run `android/build.sh` from the repository on a Linux x86-64 Docker host. It downloads
the Android SDK and NDK from Google, builds both architectures, signs a local preview,
and verifies its signature and alignment. The result is `target/apk/mRemoteX.apk`.
Open it on the phone or run `adb install -r target/apk/mRemoteX.apk` on a development
machine with adb. Keep the local preview signing key and password in `target/apk` private.
A new signing key cannot update an existing installation. Uninstalling erases app data.

## Connect

Use **Add** for a server. Tap the row for login or **•••** for editing and tmux.
Android may request local network access for LAN servers. Verify the SHA-256 fingerprint
before choosing **Trust**. A changed key blocks the connection. Passwords and key
passphrases are prompted for each login. Choose a private key through the system picker.
A refused password, a wrong passphrase or a server that asks for a code ends the login with
that reason. One-time codes are not supported.
Server profiles and accepted server keys live in private app storage without a separate
master password. Android backup and the transfer to a new phone are disabled.

Tap the terminal for the keyboard. Swipe vertically for history, pinch for font size,
and scroll the shortcut bar to reach Paste and font controls. A program on the full screen
gets the swipe as the mouse wheel if it uses the mouse, otherwise as arrow keys. In tmux
`set -g mouse on` in your own configuration makes a swipe scroll its history. Ctrl applies to one key.
In a short landscape window the shortcuts move to the right. Hide the keyboard to
restore the header. **Hosts** keeps tabs open, **×** closes the selected connection.
**Connect again** replaces a tab that has ended.
Android can suspend or terminate background apps. Use tmux to keep remote work alive.
**Browse tmux sessions** refreshes while visible and shows reports from agents already
configured on the server. Select a session to attach. Detaching returns to the list.

## One-time import

Close mRemoteX on Windows. From its [data folder](../README.md#your-data), transfer a
copy of `connections.json` or, with a master password, `vault.mrx` using a trusted method.
The vault contains sensitive data. Select **Import** and choose the copy. The limit is
8 MiB and the vault key derivation memory limit is 256 MiB. Keep the source copy private.

Only SSH profiles are added. Folder paths become groups. The effective username, port
and keepalive include inherited values. Existing IDs are skipped. The phone never writes
the source file. Passwords, key paths, automatic commands, trusted host keys and window
state are excluded. There is no background sync.

## Device checks before release

1. Test the smallest supported phone in portrait and landscape with the keyboard open.
   Compare `stty size` before and after rotation and zoom. Check Ctrl+C, Tab and arrows.
   Type with two keyboard apps, one that suggests words: nothing is lost or doubled.
   Change the dark theme of the system with a tab open: the connection stays.
2. Use a disposable SSH host. Reject its key, retry and accept the verified key. Check
   login with password and file, reopen the app, then verify a changed key is refused.
3. Import both formats, try an incorrect password, and repeat the import. Check groups,
   duplicate prevention and that login still asks for credentials.
4. Open two tabs. Attach to a dedicated test tmux session with an agent. Confirm its
   status, detach and return to it without interrupting the other tab. Swipe in `less` and in
   a tmux session with the mouse on: both scroll, and a pinch does not.

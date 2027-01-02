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
before choosing **Trust**. A changed key blocks the connection.

Choose a private key through the system picker (up to 1 MiB) or enter a password.
**Save login with biometrics** stores a copy of the password or private key and
its passphrase after a successful login. Android Keystore protects each account
with an AES-GCM key requiring strong biometric authentication for each save and
unlock. Changing biometric enrollment can invalidate a key. Use **••• → Forget
saved login** to remove it before changing the address or account. Respond to
additional SSH questions in the verification dialog. These answers are never saved.

**Reconnect** keeps the unlocked login in memory for the open tab, even without
saving it on disk. Disable it for a fresh login after every network change. The
foreground service reconnects when the default network changes and retries network
failures up to five times. A new network starts the count again, and the status says
**reconnecting** while attempts remain. A new shell starts fresh. A tmux tab can reattach only
if the session identity matches. Android may still stop the process. Close tabs
with **×** when finished. Profile metadata, trusted host keys, history and quick
commands use private app storage without a separate master password. Backup and
device transfer are disabled.

## Phone controls

- Swipe sideways between tabs. Tap for the keyboard. Hold a word and drag to
  select, then confirm **Copy**. Swipe vertically for history or to scroll a
  full-screen program. Enable mouse support in tmux to scroll its history.
- **Full** or F11 hides the app header and status. Use **Exit**, Back or F11 to restore them.
  The other function keys of a hardware keyboard go to the terminal.
- Pinch to resize text. Scroll the shortcut bar to reach Paste and font controls.
  Ctrl applies to one key. The strip moves to the right in short landscape windows.
- **Settings** changes the theme, shortcut order and quick commands. A quick
  command asks before running. Never put secrets in these commands.
- Use **•••** on a server to mark it as a favorite. **Recent** sorts servers by
  last successful connection. Wide screens show two columns.
- **Files** uses SFTP on the same connection. Browse up to 5,000 entries per
  directory, create folders, rename, delete an individual file or empty folder,
  upload a new file, or download through the Android picker. Transfers have a
  ten-minute limit. For a link, choose **Open as folder** if it points to one. A failed transfer can leave a partial file. Check before retrying.

## Sessions and alerts

Select **Browse tmux sessions** to see attachment counts, create a session or
attach. Pinned sessions come first. Within each group, sessions open on this phone
appear first with a dot. Tap one to switch to its tab. Use its **•••** to pin, rename (letters, digits, hyphens and underscores)
or end that session after confirmation. Detaching returns to the list.
The service polls while the tmux connection is open. Agent status needs reports
from configured hooks or tmux, or OSC 7501 in a plain shell. Allow Android
notifications to receive requests for input and completion notices. There is none for
the session you are looking at. Tapping one
switches to the matching open session for that account. From the session list,
confirm before attaching to a session that is not open. Answer in the terminal. Notifications omit terminal output, prompts and server names.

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
5. Save a login with a test fingerprint, reopen it, cancel an unlock and forget the login.
   Check a key followed by a second factor. Change networks while in the background,
   verify the same tmux session and check that disabled reconnect stays disconnected.
   After a reconnect choose another session and detach: the list appears.
6. Verify agent alerts and server badges. Create, pin, rename and end only a disposable
   tmux session. Round-trip a document over SFTP and compare its checksum.
7. Test a wide screen and a narrow phone, light and dark themes, selection, quick
   commands, favorites and the recent list.

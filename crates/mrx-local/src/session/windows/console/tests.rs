use std::path::PathBuf;
use std::process::Command;

use super::*;

/// A panic here would end the session without a word. No other test of this program may
/// start a console: this one kills all that its process has.
#[test]
fn a_size_for_a_dead_console_is_ignored() {
    let (_output, console_output) = io::pipe().unwrap();
    let (console_input, _input) = io::pipe().unwrap();
    let console = Console::new((80, 25), &console_input, &console_output).unwrap();
    let script = format!(
        "$all = @(Get-CimInstance Win32_Process -Filter \"ParentProcessId = {} AND \
         (Name = 'conhost.exe' OR Name = 'OpenConsole.exe')\"); \
         foreach ($one in $all) {{ Stop-Process -Force -Id $one.ProcessId }}; $all.Count",
        std::process::id()
    );
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let powershell = r"System32\WindowsPowerShell\v1.0\powershell.exe";
    let killed = Command::new(windows.join(powershell))
        .args(["-NoProfile", "-Command", &script])
        .output()
        .unwrap();
    let count = String::from_utf8_lossy(&killed.stdout).trim().to_owned();
    assert!(
        count == "1" || count == "2",
        "{count:?} consoles: {killed:?}"
    );

    console.resize((50, 20));
    // SAFETY: the console is still open here.
    let result = unsafe { ResizePseudoConsole(console.raw(), coord((60, 30))) };
    assert_ne!(
        result, 0,
        "the console still lives, so this test shows nothing"
    );
}

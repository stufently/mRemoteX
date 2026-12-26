use super::*;

#[cfg(windows)]
const ROOT: &str = r"C:\";
#[cfg(not(windows))]
const ROOT: &str = "/";

struct Fake {
    windows: PathBuf,
    files: Vec<PathBuf>,
    wsl: Option<Vec<u8>>,
}

impl Fake {
    fn new(files: &[&str], wsl: Option<&str>) -> Self {
        let root = Path::new(ROOT);
        Self {
            windows: root.join("Windows"),
            files: files
                .iter()
                .map(|file| root.join(PathBuf::from_iter(file.split('/'))))
                .collect(),
            wsl: wsl.map(|text| text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        }
    }

    fn ids(&self) -> Vec<String> {
        let shells = installed_shells(self);
        shells.into_iter().map(|shell| shell.id).collect()
    }
}

impl System for Fake {
    fn variable(&self, name: &str) -> Option<OsString> {
        match name {
            "SystemRoot" => Some(self.windows.clone().into()),
            "ProgramFiles" => Some(Path::new(ROOT).join("Program Files").into()),
            _ => None,
        }
    }

    fn is_file(&self, path: &Path) -> bool {
        self.files.iter().any(|file| file == path)
    }

    fn wsl_list(&self, wsl: &Path) -> Option<Vec<u8>> {
        assert!(self.is_file(wsl), "{wsl:?} does not exist");
        self.wsl.clone()
    }
}

const CMD: &str = "Windows/System32/cmd.exe";
const POWERSHELL: &str = "Windows/System32/WindowsPowerShell/v1.0/powershell.exe";
const PWSH: &str = "Program Files/PowerShell/7/pwsh.exe";
const WSL: &str = "Windows/System32/wsl.exe";

#[test]
fn shells_are_found_by_their_full_paths() {
    let system = Fake::new(
        &[CMD, POWERSHELL, PWSH, WSL],
        Some("Ubuntu\r\nMy Linux\r\n"),
    );
    let shells = installed_shells(&system);
    let names: Vec<_> = shells.iter().map(|shell| shell.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Windows PowerShell",
            "PowerShell 7",
            "Command Prompt",
            "Ubuntu",
            "My Linux"
        ]
    );
    let programs: Vec<_> = shells.iter().map(|shell| shell.program.clone()).collect();
    let expected = [POWERSHELL, PWSH, CMD, WSL, WSL];
    assert_eq!(programs, Fake::new(&expected, None).files);
    assert_eq!(shells[4].id, "wsl:My Linux");
    assert_eq!(shells[4].args, ["~", "-d", "My Linux"]);
}

#[test]
fn only_what_exists_is_listed() {
    assert_eq!(Fake::new(&[CMD], None).ids(), ["cmd"]);
    assert!(Fake::new(&[], None).ids().is_empty());
}

#[test]
fn no_wsl_is_no_error() {
    // Without wsl.exe the fake does not let anybody ask for the list.
    assert_eq!(Fake::new(&[CMD], Some("Ubuntu\r\n")).ids(), ["cmd"]);
    // It failed or did not end in time.
    assert_eq!(Fake::new(&[CMD, WSL], None).ids(), ["cmd"]);
    // There are no distributions.
    assert_eq!(Fake::new(&[CMD, WSL], Some("")).ids(), ["cmd"]);
}

#[test]
fn a_relative_folder_is_not_used() {
    let mut system = Fake::new(&[], None);
    system.windows = PathBuf::from("Windows");
    system.files = vec![PathBuf::from_iter(CMD.split('/'))];
    assert!(system.ids().is_empty());
}

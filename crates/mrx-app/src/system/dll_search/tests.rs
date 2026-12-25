//! The rule holds for the whole process, so every test here is another program.

use std::path::{Path, PathBuf};
use std::{env, fs};

use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

use super::*;
use crate::test_program::{self, TestProgram, is_started_by_a_test};

/// The name that the terminal library asks for.
pub const NEXT_TO_EXE: &str = "conpty.dll";
const IN_PATH: &str = "mrx-in-path.dll";

pub fn loads(name: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: the name ends with NUL. The DLLs here are parts of Windows.
    unsafe {
        let module: HMODULE = LoadLibraryW(name.as_ptr());
        // Otherwise the next call would find it in the memory.
        !module.is_null() && FreeLibrary(module) != 0
    }
}

/// A DLL that loads anywhere.
pub fn plant(folder: &Path, name: &str) {
    let system = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32");
    fs::copy(system.join("version.dll"), folder.join(name)).unwrap();
}

#[test]
fn foreign_dlls_are_not_loaded() {
    let program = TestProgram::copy_as(test_program::NAME);
    plant(program.folder(), NEXT_TO_EXE);
    let path = tempfile::tempdir().unwrap();
    plant(path.path(), IN_PATH);
    let mut copy = program.command("system::dll_search::tests::a_program_with_foreign_dlls");
    copy.env("PATH", path.path());
    test_program::run(copy);
}

#[test]
#[ignore = "foreign_dlls_are_not_loaded starts it"]
fn a_program_with_foreign_dlls() {
    if !is_started_by_a_test() {
        return;
    }
    // Otherwise the test would prove nothing.
    assert!(loads(NEXT_TO_EXE) && loads(IN_PATH));
    only_system_dlls().unwrap();
    assert!(!loads(NEXT_TO_EXE), "loaded from the folder of the exe");
    assert!(!loads(IN_PATH), "loaded from PATH");
    assert!(loads("msftedit.dll"), "a DLL of Windows is not found");
}

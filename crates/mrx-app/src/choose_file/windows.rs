//! The file dialog of Windows, which begins in a folder.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use mrx_core::OriginSource;
use tokio::sync::oneshot;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, IShellItem,
    SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{GUID, HSTRING, Result};

use super::Wanted;
use crate::clipboard::windows::Handle;

/// Windows keeps the last folder under this name. Never change one: the folder would be forgotten.
fn memory(wanted: Wanted) -> GUID {
    GUID::from_u128(match wanted {
        Wanted::Key => 0x3d5b537c_3872_4a6c_95b8_dd47e08e12e5,
        Wanted::Import(OriginSource::SshConfig) => 0x6359fb7b_ad2a_49a7_92e2_4a390ecfa5ee,
        Wanted::Import(OriginSource::MremoteNg) => 0x646e5567_75a5_4eff_b7ce_adf2aedfe0ff,
    })
}

/// None: nobody has chosen a file.
type Answer = Result<Option<PathBuf>>;

/// On a thread of its own: the dialog sends messages to its owner, which must be able to answer.
/// An error of the receiver: there is no thread.
pub fn ask(owner: Handle, wanted: Wanted, folder: Option<PathBuf>) -> oneshot::Receiver<Answer> {
    let (done, answer) = oneshot::channel();
    // The dialog keeps its owner from being clicked, but it takes a moment to open.
    let Some(only) = OnlyOne::begin() else {
        let _ = done.send(Ok(None));
        return answer;
    };
    // A pointer does not go to another thread.
    let owner = owner as usize;
    let dialog = thread::Builder::new().name("file-dialog".into());
    let _ = dialog.spawn(move || {
        let _only = only;
        let owner = HWND(owner as *mut c_void);
        let _ = done.send(open(Some(owner), memory(wanted), folder.as_deref()));
    });
    answer
}

static IS_OPEN: AtomicBool = AtomicBool::new(false);

struct OnlyOne;

impl OnlyOne {
    fn begin() -> Option<Self> {
        (!IS_OPEN.swap(true, Ordering::AcqRel)).then(|| Self)
    }
}

impl Drop for OnlyOne {
    fn drop(&mut self) {
        IS_OPEN.store(false, Ordering::Release);
    }
}

/// Waits for the user. `folder` counts until a file is chosen: then Windows begins where that one
/// was. Call it on a thread without COM.
pub fn open(owner: Option<HWND>, memory: GUID, folder: Option<&Path>) -> Answer {
    let _com = Com::begin()?;
    // SAFETY: COM has begun on this thread and ends after the dialog. Everything that a call gets
    // lives until its end.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        // First of all: the rest of the dialog belongs to this name then.
        let remembers = dialog.SetClientGuid(&raw const memory).is_ok();
        dialog.SetOptions(FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        // Without a folder it is a dialog all the same. It may not exist.
        if let Some(folder) = folder
            && let Ok(folder) =
                SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder), None)
        {
            // Without a memory of its own the last folder of all dialogs would come first.
            let _ = match remembers {
                true => dialog.SetDefaultFolder(&folder),
                false => dialog.SetFolder(&folder),
            };
        }
        match dialog.Show(owner) {
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            shown => shown?,
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = OsString::from_wide(name.as_wide());
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok(Some(path.into()))
    }
}

struct Com;

impl Com {
    fn begin() -> Result<Self> {
        // SAFETY: `drop` ends it, on the same thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: `begin` has begun it.
        unsafe { CoUninitialize() };
    }
}

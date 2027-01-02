//! Pictures that are pasted into a terminal.

pub const SENDING_PICTURE: &str = "Sending the picture…";
pub const STILL_SENDING_PICTURE: &str =
    "The last picture is still on its way. Paste again after it.";
pub const INSERT_PATH: &str = "Insert path";

pub const PICTURE_TOO_LARGE: &str = "The picture was not sent: it is larger than 20 MB";
pub const PICTURE_UNKNOWN: &str = "The picture was not sent: no agent takes a picture of this kind";
pub const PICTURE_DISK_FULL: &str = "The picture was not saved: no room on the disk";
pub const PICTURE_NOT_SAVED: &str =
    "The picture was not saved: no right to write to ~/.cache/mremotex, or a program is missing";
pub const PICTURE_NOT_SAVED_HERE: &str =
    "The picture was not saved in the folder for temporary files";
pub const PICTURE_NO_CHANNEL: &str =
    "The picture was not sent: the server allows no other command on this connection";
pub const PICTURE_TOO_SLOW: &str = "The picture was not sent: it took longer than five minutes";
pub const PICTURE_LOST: &str = "The picture was not sent: the connection ended";
pub const PICTURE_NO_WSL_PATH: &str =
    "The picture was not pasted: WSL has no path to the folder for temporary files";

/// `path` is safe to show.
pub fn picture_waits(path: &str) -> String {
    format!("The picture is there, but the terminal shows something else now: {path}")
}

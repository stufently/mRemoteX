//! Puts a picture that a person has pasted on a server: an agent there takes it by its path.

use std::fmt;

use mrx_tmux::{Mark, Script};

const SAVE: &str = include_str!("picture/save.sh");

/// What the agents take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl Kind {
    /// By the first bytes: whoever has copied the picture can call it anything.
    pub fn of(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some(Self::Png),
            [0xff, 0xd8, 0xff, ..] => Some(Self::Jpeg),
            [b'G', b'I', b'F', b'8', ..] => Some(Self::Gif),
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => Some(Self::Webp),
            _ => None,
        }
    }

    /// Of the name of the file.
    pub fn ending(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }
}

pub struct Picture {
    pub kind: Kind,
    pub bytes: Vec<u8>,
}

/// Without the picture.
impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture ({:?}, {} bytes)", self.kind, self.bytes.len())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotSaved {
    /// No room on the disk, or not for this user.
    Full,
    /// No right, not all of the picture has come, or a program is missing.
    Failed,
}

/// Writes the picture to a new file, which has its name only when it is whole. Each mark makes
/// another name. A failure leaves nothing behind.
pub fn script(picture: &Picture, mark: &Mark) -> Script {
    let (n, random) = (mark.as_str(), random(mark));
    let (kind, size) = (picture.kind.ending(), picture.bytes.len());
    let about = format!("n={n} random={random} kind={kind} size={size}\n");
    Script::plain(mark, &[&about, SAVE]).with_data(&picture.bytes)
}

/// The path of the file. It is from the server: clean it for the screen.
pub fn read(kind: Kind, mark: &Mark, stdout: &[u8]) -> Result<String, NotSaved> {
    let text = str::from_utf8(stdout).map_err(|_| NotSaved::Failed)?;
    let mut parts = text.split(mark.as_str());
    let end = format!("-{}.{}", random(mark), kind.ending());
    let path = parts
        .clone()
        .find_map(|part| part.strip_prefix("SAVED")?.strip_suffix('\n'));
    let path = path.filter(|path| {
        path.starts_with('/') && path.ends_with(&end) && !path.contains(char::is_control)
    });
    match path {
        Some(path) => Ok(path.to_owned()),
        None if parts.any(|part| part == "FULL\n") => Err(NotSaved::Full),
        None => Err(NotSaved::Failed),
    }
}

fn random(mark: &Mark) -> &str {
    mark.as_str().trim_start_matches("MRX")
}

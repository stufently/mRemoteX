//! A picture from the clipboard on its way to an agent, which takes it by its path. Neither the
//! picture nor the path may get into a log, an error or a `Debug`.

pub mod folder;
pub mod path;

use std::io::Cursor;

use gpui_kit::{Image, SharedString, Task};
use image::ImageFormat;
use mrx_agent_setup::picture::{Kind, NotSaved, Picture};
use mrx_ssh::ExecError;

use crate::strings;

const MAX_SIZE: usize = 20 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    TooLarge,
    Unknown,
    NotSavedHere,
    NoWslPath,
    Server(NotSaved),
    Command(ExecError),
}

impl Problem {
    pub fn text(self) -> &'static str {
        match self {
            Self::TooLarge => strings::PICTURE_TOO_LARGE,
            Self::Unknown => strings::PICTURE_UNKNOWN,
            Self::NotSavedHere => strings::PICTURE_NOT_SAVED_HERE,
            Self::NoWslPath => strings::PICTURE_NO_WSL_PATH,
            Self::Server(NotSaved::Full) => strings::PICTURE_DISK_FULL,
            Self::Server(NotSaved::Failed) => strings::PICTURE_NOT_SAVED,
            Self::Command(ExecError::NoChannel) => strings::PICTURE_NO_CHANNEL,
            Self::Command(ExecError::Timeout) => strings::PICTURE_TOO_SLOW,
            Self::Command(ExecError::Lost | ExecError::TooLong) => strings::PICTURE_LOST,
        }
    }
}

/// As an agent takes it. Can take a second: not on the thread of the window.
pub fn prepare(image: Image) -> Result<Picture, Problem> {
    let picture = match Kind::of(image.bytes()) {
        Some(kind) => Picture {
            kind,
            bytes: image.bytes,
        },
        None => Picture {
            kind: Kind::Png,
            bytes: png(image.bytes())?,
        },
    };
    match picture.bytes.len() {
        0..=MAX_SIZE => Ok(picture),
        _ => Err(Problem::TooLarge),
    }
}

fn png(bytes: &[u8]) -> Result<Vec<u8>, Problem> {
    let image = image::load_from_memory(bytes).map_err(|_| Problem::Unknown)?;
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| Problem::Unknown)?;
    Ok(png.into_inner())
}

/// What a tab says about its last picture.
pub enum Said {
    Sending,
    Failed(Problem),
    /// The picture is there, but nobody has typed its path. Ready to paste.
    Waits(String),
}

/// The last picture that was pasted into a tab.
#[derive(Default)]
pub struct Pasted {
    pub said: Option<Said>,
    /// Another one makes a screen reader say the same text again.
    pub turn: usize,
    pub task: Option<Task<()>>,
}

impl Pasted {
    pub fn is_sending(&self) -> bool {
        matches!(self.said, Some(Said::Sending))
    }

    pub fn say(&mut self, said: Option<Said>) {
        self.said = said;
        self.turn += 1;
    }

    /// Safe to show.
    pub fn text(&self) -> Option<SharedString> {
        Some(match self.said.as_ref()? {
            Said::Sending => strings::SENDING_PICTURE.into(),
            Said::Failed(problem) => problem.text().into(),
            Said::Waits(path) => strings::picture_waits(&crate::visible::visible_text(path)).into(),
        })
    }
}

#[cfg(test)]
mod tests;

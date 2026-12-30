//! OpenCode has a file of its own instead of entries.

use mrx_agent::hook::plugin::{REVISION, TEXT};
use zeroize::Zeroizing;

use super::{Change, MAX_FILE, Refused, Setup};

pub(super) fn plan(old: Option<&[u8]>) -> Result<Change, Refused> {
    let state = state(old)?;
    let (new, added) = match (state, old) {
        (Setup::SetUp, Some(old)) => (old, Vec::new()),
        _ => (TEXT.as_bytes(), TEXT.lines().map(str::to_owned).collect()),
    };
    Ok(Change {
        new: Some(Zeroizing::new(new.to_vec())),
        added,
        state,
        warnings: Vec::new(),
    })
}

pub(super) fn remove(old: Option<&[u8]>) -> Result<Change, Refused> {
    Ok(Change {
        new: None,
        added: Vec::new(),
        state: state(old)?,
        warnings: Vec::new(),
    })
}

fn state(old: Option<&[u8]>) -> Result<Setup, Refused> {
    let Some(old) = old else {
        return Ok(Setup::NotSetUp);
    };
    if old.len() > MAX_FILE {
        return Err(Refused::TooLarge);
    }
    // Without our first line it is the file of somebody else.
    let revision = revision(old, "// mRemoteX, revision ").ok_or(Refused::UnknownShape)?;
    // Another computer can have a newer program. Its file does all that ours does.
    let is_done = old == TEXT.as_bytes() || revision > REVISION;
    Ok(if is_done {
        Setup::SetUp
    } else {
        Setup::NeedsUpdate
    })
}

/// The number in the first line of a file that this program has written.
pub(crate) fn revision(text: &[u8], start: &str) -> Option<u32> {
    let rest = text.strip_prefix(start.as_bytes())?;
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let (digits, rest) = rest.split_at(digits);
    let number = std::str::from_utf8(digits).ok()?.parse().ok();
    number.filter(|_| rest.starts_with(b"."))
}

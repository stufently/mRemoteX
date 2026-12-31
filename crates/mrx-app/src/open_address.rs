//! The only way out to the browser.

use gpui_kit::{App, Window};
use mrx_term::{Doubt, WebAddress};

use crate::question::{self, Question};
use crate::strings;
use crate::visible::visible_text;

/// Most of a host in one line. A name can have 253 characters.
const HOST_CHARS: usize = 60;

/// The system starts whatever belongs to the text it gets, also programs. So it gets only what
/// `WebAddress` has let through. Call this after a click of a person, nowhere else.
pub fn open_address(address: &WebAddress, cx: &mut App) {
    cx.open_url(address.as_str());
}

/// Opens it if the person says so. The address is there as a whole.
pub fn ask_first(address: WebAddress, doubt: Doubt, window: &mut Window, cx: &mut App) {
    let question = Question {
        title: strings::OPEN_LINK_TITLE.into(),
        text: vec![strings::link_doubt(doubt).into()],
        names: vec![visible_text(address.as_str())],
        agree: ("open-link", strings::OPEN_LINK),
    };
    question::ask(question, window, cx, move |yes, _, cx| {
        if yes {
            open_address(&address, cx);
        }
    });
}

/// For one line, which can be cut at its end. The end of a long host says whose it is.
pub fn in_one_line(address: &WebAddress) -> String {
    let (text, host) = (visible_text(address.as_str()), address.host());
    match host.len().checked_sub(HOST_CHARS) {
        // It is in ASCII.
        Some(extra) if extra > 0 => text.replacen(host, &format!("…{}", &host[extra..]), 1),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    /// How often this is in the sources of all crates.
    fn count(folder: &Path, text: &str) -> usize {
        let entries = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path());
        let counts = entries.map(|path| match path.extension() {
            _ if path.is_dir() => count(&path, text),
            Some(extension) if extension == "rs" => {
                fs::read_to_string(path).unwrap().matches(text).count()
            }
            _ => 0,
        });
        counts.sum()
    }

    #[test]
    fn only_one_function_opens_an_address() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        // In two parts, or this test would find itself.
        for (call, times) in [
            (concat!(".open_", "url("), 1),
            // The parts of the kit that open an address by themselves.
            (concat!(".hr", "ef("), 0),
            (concat!("Text", "View::"), 0),
            (concat!("ShellEx", "ecute"), 0),
            // The kit writes an address that it could not open into the log, which nobody reads.
            (concat!("set_", "logger"), 0),
            (concat!("set_", "boxed_logger"), 0),
        ] {
            assert_eq!(count(crates, call), times, "{call}");
        }
    }
}

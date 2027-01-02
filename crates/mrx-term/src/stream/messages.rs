//! What a program tells the person at the terminal: `OSC 9;text` and `OSC 777;notify;title;text`.
//! `OSC 9` and a number is something else, such as the progress of ConEmu: `OSC 9;4;1;50`.

/// Most bytes of one message. The rest is left out: nobody shows so much.
const MAX_LEN: usize = 1024;

/// The text is as the program has sent it, so clean it before you show it. There is no `Debug`: it
/// can have a secret.
pub struct Message {
    /// Never empty, and the text is not empty either.
    pub title: Option<String>,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// OSC 9.
    Text,
    /// OSC 777. Other commands than `notify` are no messages.
    Command,
}

pub(super) struct Messages {
    is_on: bool,
    /// What has arrived of the string.
    part: Option<(Form, Vec<u8>)>,
    /// Only the last one: a newer one takes its place anyway.
    last: Option<Message>,
}

impl Messages {
    pub(super) fn new(is_on: bool) -> Self {
        Self {
            is_on,
            part: None,
            last: None,
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.is_on
    }

    pub(super) fn take(&mut self) -> Option<Message> {
        self.last.take()
    }

    pub(super) fn begin(&mut self, form: Form) {
        self.part = Some((form, Vec::new()));
    }

    pub(super) fn push(&mut self, byte: u8) {
        if let Some((_, text)) = &mut self.part
            && text.len() < MAX_LEN
        {
            // A line break or a tab.
            text.push(byte.max(b' '));
        }
    }

    pub(super) fn finish(&mut self) {
        let Some((form, text)) = self.part.take() else {
            return;
        };
        let text = String::from_utf8_lossy(&text);
        let message = match form {
            Form::Text => plain(&text),
            Form::Command => titled(&text),
        };
        self.last = message.or(self.last.take());
    }

    pub(super) fn forget(&mut self) {
        self.part = None;
    }
}

fn plain(text: &str) -> Option<Message> {
    let text = text.trim();
    let first = text.split(';').next()?;
    let is_number = first.bytes().all(|byte| byte.is_ascii_digit());
    (!is_number).then(|| Message {
        title: None,
        text: text.to_owned(),
    })
}

fn titled(text: &str) -> Option<Message> {
    let text = text.strip_prefix("notify;")?;
    let (title, text) = text.split_once(';').unwrap_or((text, ""));
    let [title, text] = [title, text].map(|part| Some(part.trim()).filter(|part| !part.is_empty()));
    Some(Message {
        title: title.filter(|_| text.is_some()).map(str::to_owned),
        text: text.or(title)?.to_owned(),
    })
}

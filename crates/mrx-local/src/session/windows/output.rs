//! The thread that reads what the console prints.

use std::io::{PipeReader, Read};
use std::sync::mpsc::SyncSender;

use super::super::MAX_OUTPUT;
use super::Event;

/// Reads until the console has closed the pipe or nobody needs the output.
pub(super) fn read(mut pipe: PipeReader, events: &SyncSender<Event>) {
    let mut buffer = vec![0; MAX_OUTPUT];
    while let Ok(read @ 1..) = pipe.read(&mut buffer) {
        if events.send(Event::Output(buffer[..read].to_vec())).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Write as _, pipe};
    use std::sync::mpsc::sync_channel;
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// The documentation of `ReadFile` says that an empty write can look like the end.
    #[test]
    fn an_empty_write_is_not_the_end() {
        let (reader, mut writer) = pipe().unwrap();
        let (sender, events) = sync_channel(1);
        thread::spawn(move || read(reader, &sender));
        for text in ["one", "", "two"] {
            // The reader has to wait already, and has to see each write alone.
            thread::sleep(Duration::from_millis(200));
            // Not `write_all`, which skips an empty text.
            assert_eq!(writer.write(text.as_bytes()).unwrap(), text.len());
        }
        drop(writer);
        let mut all = Vec::new();
        while let Ok(Event::Output(bytes)) = events.recv() {
            all.extend_from_slice(&bytes);
        }
        assert_eq!(all, b"onetwo");
    }
}

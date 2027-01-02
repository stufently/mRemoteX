//! What the output has for others than the screen.

use mrx_agent::program::ProgramEvent;

use super::TerminalModel;
use crate::stream::{Copied, Message, Programs};

impl TerminalModel {
    /// The last text for the clipboard since the last call.
    pub fn take_copied(&mut self) -> Option<Copied> {
        self.filter.take_copied()
    }

    /// What programs have said about themselves since the last call, the oldest first. Of too much
    /// only the newest is there.
    pub fn take_programs(&mut self) -> Vec<ProgramEvent> {
        self.filter.take_programs()
    }

    /// The last message of a program to the person at the terminal since the last call.
    pub fn take_message(&mut self) -> Option<Message> {
        self.filter.take_message()
    }

    /// The terminal is for something else from now on, such as a session of tmux.
    pub fn set_programs(&mut self, programs: Programs) {
        self.filter.set_programs(programs);
    }
}

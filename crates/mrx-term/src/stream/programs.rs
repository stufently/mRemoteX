//! What programs say about themselves (OSC 7501), and what ends it: the prompt of the shell after
//! them (OSC 133;A) or a full reset of the terminal (RIS). For some the end of the alternate screen
//! counts, too. `mrx-agent` reads the reports and knows for which.

use std::collections::VecDeque;

use mrx_agent::program::{ANSWER, MAX_SEQUENCE, ProgramEvent};

/// How a report begins.
const START: &[u8] = b"\x1b]7501;";

/// Most events that wait for `take`. The oldest of too many goes: the state counts, not the way.
const MAX_EVENTS: usize = 64;

/// What to do with the reports of programs.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Programs {
    /// Take them, and tell a program that asks that it can send them. For a shell on a server.
    Answer,
    /// Throw them away without an answer. For tmux: it would pass on what the active pane says,
    /// and the poll knows all panes.
    Drop,
    /// They are like every other sequence that nobody knows. For a shell of this computer.
    #[default]
    Ignore,
}

/// The part of the sequence that has arrived.
enum Part {
    Report(Vec<u8>),
    Mark {
        len: usize,
        is_prompt: bool,
    },
    /// Too long, not wanted, or no sequence at all.
    Nothing,
}

pub(super) struct Reports {
    programs: Programs,
    part: Part,
    events: VecDeque<ProgramEvent>,
}

impl Reports {
    pub(super) fn new(programs: Programs) -> Self {
        Self {
            programs,
            part: Part::Nothing,
            events: VecDeque::new(),
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.programs != Programs::Ignore
    }

    pub(super) fn take(&mut self) -> Vec<ProgramEvent> {
        std::mem::take(&mut self.events).into()
    }

    pub(super) fn begin_report(&mut self) {
        self.begin(Part::Report(Vec::new()));
    }

    pub(super) fn begin_mark(&mut self) {
        self.begin(Part::Mark {
            len: 0,
            is_prompt: false,
        });
    }

    fn begin(&mut self, part: Part) {
        self.part = match self.programs {
            Programs::Answer => part,
            Programs::Drop | Programs::Ignore => Part::Nothing,
        };
    }

    pub(super) fn push(&mut self, byte: u8) {
        match &mut self.part {
            Part::Report(report) if START.len() + report.len() == MAX_SEQUENCE => {
                self.part = Part::Nothing;
            }
            Part::Report(report) => report.push(byte),
            Part::Mark { len, is_prompt } => {
                match *len {
                    0 => *is_prompt = byte == b'A',
                    // What follows are options.
                    1 => *is_prompt &= byte == b';',
                    _ => {}
                }
                *len += 1;
            }
            Part::Nothing => {}
        }
    }

    /// The sequence is complete. Gives the answer, if it was a question.
    pub(super) fn finish(&mut self, end: &[u8]) -> Option<&'static str> {
        match std::mem::replace(&mut self.part, Part::Nothing) {
            Part::Report(report) if report == b"?" => return Some(ANSWER),
            Part::Report(mut report) if START.len() + report.len() + end.len() <= MAX_SEQUENCE => {
                report.shrink_to_fit();
                self.add(ProgramEvent::Report(report));
            }
            Part::Mark {
                is_prompt: true, ..
            } => self.reset(),
            Part::Report(_) | Part::Mark { .. } | Part::Nothing => {}
        }
        None
    }

    /// Nothing of before counts any more.
    pub(super) fn reset(&mut self) {
        if self.programs == Programs::Answer {
            self.events.clear();
            self.events.push_back(ProgramEvent::Prompt);
        }
    }

    pub(super) fn leave_screen(&mut self) {
        // Once more says nothing new, and must not drive reports out.
        let is_new = self.events.back() != Some(&ProgramEvent::ScreenLeft);
        if self.programs == Programs::Answer && is_new {
            self.add(ProgramEvent::ScreenLeft);
        }
    }

    fn add(&mut self, event: ProgramEvent) {
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub(super) fn forget(&mut self) {
        self.part = Part::Nothing;
    }
}

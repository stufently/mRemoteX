//! The search and the change. Each is one script in the queue of the server.

use std::time::Duration;

use gpui_kit::{Context, Point, Window};
use mrx_agent_setup::find::{self, Found, Place};
use mrx_agent_setup::write;
use mrx_ssh::{ExecError, ExecLimits};
use mrx_tmux::{Mark, Script};

use super::outcome::Sent;
use super::shown::Shown;
use super::{AgentSetup, Busy};
use crate::strings;
use crate::tmux::{Printed, new_mark};

/// The slowest agent alone has 15 seconds to say its version.
const SEARCH: ExecLimits = ExecLimits {
    time: Duration::from_secs(30),
    bytes: find::MAX_ANSWER,
};
/// A slow disk must not end it in the middle.
const CHANGE: ExecLimits = ExecLimits {
    time: Duration::from_secs(60),
    bytes: 1024 * 1024,
};

type Then = fn(&mut AgentSetup, Mark, Printed, &mut Window, &mut Context<AgentSetup>);

impl AgentSetup {
    /// `then` gets the answer, unless the window has gone. `false`: the script has not gone out.
    fn run(
        &mut self,
        busy: Busy,
        script: impl FnOnce(&Mark) -> Script,
        limits: ExecLimits,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        (self.busy, self.problem) = (Some(busy), None);
        cx.notify();
        let Some(mark) = new_mark() else {
            // Nothing has run.
            self.busy = None;
            self.problem = Some(strings::search_failed(ExecError::NoChannel).into());
            return false;
        };
        let (server, script) = (self.server, script(&mark));
        let printed = self.sessions.update(cx, |sessions, cx| {
            sessions.run(server, &self.account, script, limits, cx)
        });
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let printed = printed.await.unwrap_or(Err(ExecError::Lost));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                then(this, mark, printed, window, cx);
                cx.notify();
            });
        }));
        true
    }

    pub(super) fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let mut places = self.typed.clone();
        if let Some(sent) = &self.sent {
            // Also those that only an agent has named that ran at that time.
            places.extend(sent.work.steps.iter().filter_map(|step| step.place()));
        }
        let script = move |mark: &Mark| find::script(&places, mark);
        self.run(Busy::Looking, script, SEARCH, Self::on_found, window, cx);
    }

    fn on_found(&mut self, mark: Mark, printed: Printed, _: &mut Window, cx: &mut Context<Self>) {
        self.task = None;
        let found = match printed {
            Ok(printed) => find::read(&mark, printed).map_err(strings::setup_problem),
            Err(error) => Err(strings::search_failed(error).to_owned()),
        };
        match found {
            Ok(found) => self.take(found),
            Err(problem) => {
                // What is on the screen can be out of date, but not what the person wants.
                if let Some(shown) = self.shown.take() {
                    self.left_out = shown.left_out;
                }
                self.problem = Some(match self.sent {
                    Some(_) => format!("{} {problem}", strings::END_UNKNOWN).into(),
                    None => problem.into(),
                });
            }
        }
        self.show_again(cx);
    }

    fn take(&mut self, found: Found) {
        if let Some(sent) = self.sent.take() {
            self.outcomes = sent.outcomes(&found);
            // They stand at the beginning.
            self.scroll.set_offset(Point::default());
        }
        let left_out = match self.shown.take() {
            Some(before) => before.left_out,
            None => std::mem::take(&mut self.left_out),
        };
        self.shown = Some(Shown {
            found,
            goal: self.goal,
            left_out,
        });
        if let (Some(shown), Some(place)) = (&mut self.shown, self.named.take()) {
            shown.choose_only(&place);
        }
    }

    /// Another folder of the agent that is chosen under the list.
    pub(super) fn look_in_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        cx.notify();
        let typed = self.folder.read(cx).text().to_string().trim().to_owned();
        let Some(place) = Place::new(self.folder_agent, &typed) else {
            self.folder_problem = Some(strings::BAD_FOLDER);
            return;
        };
        self.folder_problem = None;
        self.outcomes.clear();
        if !self.typed.contains(&place) {
            self.typed.push(place.clone());
        }
        self.named = Some(place);
        self.look(window, cx);
    }

    /// Writes what is on the screen, and nothing else.
    pub(super) fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(shown), None) = (&self.shown, self.busy) else {
            return;
        };
        let work = shown.work(&self.typed_agents());
        if work.files() == 0 {
            return;
        }
        self.outcomes.clear();
        let sent = Sent {
            goal: self.goal,
            work,
            said: Vec::new(),
        };
        let script = |mark: &Mark| {
            let work = &sent.work;
            write::script(&work.steps, work.hook, &work.forget, mark)
        };
        if self.run(Busy::Writing, script, CHANGE, Self::on_written, window, cx) {
            self.guard = Some(self.workspace.read(cx).questions.hold());
            self.sent = Some(sent);
        }
    }

    fn on_written(
        &mut self,
        mark: Mark,
        printed: Printed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.guard = None;
        if let Err(ExecError::NoChannel) = printed {
            self.sent = None;
            self.problem = Some(strings::NOTHING_WRITTEN.into());
            return self.show_again(cx);
        }
        if let Some(sent) = &mut self.sent {
            let printed = printed.unwrap_or_default();
            let said = write::read(&sent.work.steps, &mark, &printed);
            sent.said = said.into_iter().map(|(_, written)| written).collect();
        }
        self.look(window, cx);
    }
}

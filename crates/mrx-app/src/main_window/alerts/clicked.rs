//! A click on a notification leads to what it is about.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};

use crate::agents::waiting::Place;
use crate::alerts::{About, Alert, News};
use crate::main_window::MainWindow;
use crate::main_window::agents::AgentTarget;
use crate::{readable, strings};

impl MainWindow {
    pub(super) fn alert_clicked(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.telling.clicks += 1;
        window.activate_window();
        cx.dismiss_system_notification(tag).detach();
        let number = tag.parse().ok();
        let alert = number.and_then(|number| {
            self.telling.questions.end(number);
            self.telling.alerts.clicked(number)
        });
        // An open question is about something else.
        if window.has_active_dialog(cx) {
            return window.push_notification(readable::info(strings::ALERT_BEHIND_DIALOG), cx);
        }
        match alert.and_then(|alert| self.target_of_alert(&alert, cx)) {
            Some(target) => self.go_to_agent(target, window, cx),
            None => window.push_notification(readable::info(strings::ALERT_PLACE_GONE), cx),
        }
    }

    fn target_of_alert(&self, alert: &Alert, cx: &Context<Self>) -> Option<AgentTarget> {
        let place = match &alert.news {
            News::Agents(about) => self.first_of(about, cx)?,
            News::Message(speaker) => Place::Tab(speaker.tab),
        };
        self.target_of_place(place, cx)
    }

    pub(super) fn target_of_place(&self, place: Place, cx: &Context<Self>) -> Option<AgentTarget> {
        match place {
            Place::Pane(pane) => self.target_of(pane, cx),
            Place::Tab(id) => {
                let mut tabs = self.tabs.iter();
                tabs.any(|tab| tab.id == id).then_some(AgentTarget::Tab(id))
            }
        }
    }

    /// The one that waits longest now, or one whose end nobody has seen.
    fn first_of(&self, about: &[About], cx: &Context<Self>) -> Option<Place> {
        let agents = self.stage.agents()?.read(cx);
        let waiting = agents.waiting();
        let mut waiting = waiting.iter();
        let waits = waiting.find(|agent| about.iter().any(|about| about.is_question(agent)));
        let mut ended = agents.ended().iter();
        let has_ended = ended.find(|agent| about.iter().any(|about| about.is_end(agent)));
        let place = waits.map(|agent| agent.place);
        let place = place.or(has_ended.map(|agent| agent.place));
        place.or(about.first().map(|about| about.place))
    }
}

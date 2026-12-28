use mrx_ssh::HostKeyPrompt as _;
use tokio::sync::mpsc;

use super::*;

type Answer = oneshot::Receiver<bool>;

struct Fixture {
    prompt: WindowPrompt,
    asked: mpsc::UnboundedReceiver<Asked>,
    notices: Notices,
}

impl Fixture {
    fn new() -> Self {
        let (prompt, asked) = WindowPrompt::new();
        Self {
            prompt,
            asked,
            notices: Notices::default(),
        }
    }

    fn ask(&mut self, port: u16, algorithm: &str, fingerprint: &str) -> Answer {
        self.ask_from(None, port, algorithm, fingerprint)
    }

    fn ask_from(
        &mut self,
        from: Option<u64>,
        port: u16,
        algorithm: &str,
        fingerprint: &str,
    ) -> Answer {
        let answer = self.prompt.ask(HostKeyQuestion {
            host: HostId::new("web-01", port),
            algorithm: algorithm.into(),
            fingerprint: fingerprint.into(),
        });
        self.notices.ask(self.asked.try_recv().unwrap(), from);
        answer
    }

    fn first(&self) -> u64 {
        self.notices.next(None).unwrap().0
    }
}

#[test]
fn an_answer_counts_for_one_key_of_one_server() {
    let mut fixture = Fixture::new();
    let mut same: Vec<_> = (0..10).map(|_| fixture.ask(22, "ed25519", "A")).collect();
    let mut others = [
        fixture.ask(22, "ed25519", "B"),
        fixture.ask(2222, "ed25519", "A"),
        fixture.ask(22, "rsa", "A"),
    ];
    assert_eq!(fixture.notices.entries.len(), 4);

    let first = fixture.first();
    fixture.notices.resolve(first, true);
    assert!(same.iter_mut().all(|answer| answer.try_recv() == Ok(true)));
    for other in &mut others {
        assert_eq!(other.try_recv(), Err(oneshot::error::TryRecvError::Empty));
    }
    // A second answer to the same question reaches nobody.
    fixture.notices.resolve(first, true);
    assert_eq!(fixture.notices.entries.len(), 3);
    for other in &mut others {
        let id = fixture.first();
        fixture.notices.resolve(id, false);
        assert_eq!(other.try_recv(), Ok(false));
    }
    assert!(fixture.notices.next(None).is_none());
}

#[test]
fn a_question_without_sessions_disappears() {
    let mut fixture = Fixture::new();
    let first = fixture.ask(22, "ed25519", "A");
    let second = fixture.ask(22, "ed25519", "A");
    drop(first);
    fixture.notices.drop_abandoned();
    assert!(fixture.notices.has_questions());
    drop(second);
    let host = HostId::new("web-01", 22);
    fixture
        .notices
        .changed(host.clone(), "A".into(), "B".into(), None);
    fixture.notices.changed(host, "A".into(), "B".into(), None);
    fixture.notices.drop_abandoned();
    assert!(!fixture.notices.has_questions());
    // The changed key stays until the user has seen it, once.
    assert_eq!(fixture.notices.entries.len(), 1);
    let id = fixture.first();
    fixture.notices.resolve(id, false);
    assert!(fixture.notices.next(None).is_none());
}

/// The login of the person has ended, so the question belongs to the other tab alone.
#[test]
fn a_question_is_shown_only_for_a_session_that_waits() {
    let mut fixture = Fixture::new();
    let by_person = fixture.ask(22, "ed25519", "A");
    let _alone = fixture.ask_from(Some(1), 22, "ed25519", "A");
    drop(by_person);
    fixture.notices.drop_abandoned();
    assert!(fixture.notices.next(None).is_none());
    assert!(fixture.notices.next(Some(1)).is_some());
}

/// It would take the keyboard from the tab that is left.
#[test]
fn a_notice_that_nobody_has_seen_goes_with_its_tab() {
    let mut notices = Notices::default();
    let host = HostId::new("web-01", 22);
    for from in [Some(1), Some(2)] {
        notices.changed(host.clone(), "A".into(), "B".into(), from);
    }
    notices.forget(1);
    assert!(notices.next(Some(1)).is_none());
    assert!(notices.next(Some(2)).is_some());
    notices.forget(2);
    assert!(notices.entries.is_empty());
    // Somebody has brought it by a click, so it stays without the tab.
    notices.changed(host, "A".into(), "B".into(), None);
    notices.forget(1);
    assert!(notices.next(None).is_some());
}

#[test]
fn no_window_means_no() {
    let Fixture { prompt, asked, .. } = Fixture::new();
    drop(asked);
    let mut answer = prompt.ask(HostKeyQuestion {
        host: HostId::new("web-01", 22),
        algorithm: "ed25519".into(),
        fingerprint: "A".into(),
    });
    assert_eq!(answer.try_recv(), Err(oneshot::error::TryRecvError::Closed));
}

#[test]
fn a_question_about_replacing_waits_for_the_user() {
    let mut notices = Notices::default();
    let host = HostId::new("web-01", 22);
    let expected = Notice::Replace {
        host: host.clone(),
        old: "A".into(),
        new: "B".into(),
    };
    notices.replace(host.clone(), "A".into(), "B".into());
    notices.replace(host, "A".into(), "B".into());
    notices.drop_abandoned();
    assert_eq!(notices.entries.len(), 1);
    let id = notices.next(None).unwrap().0;
    assert_eq!(notices.resolve(id, true), Some(expected));
    assert_eq!(notices.resolve(id, true), None);
}

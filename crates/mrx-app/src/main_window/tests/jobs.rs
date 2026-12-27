//! Jobs that are not saves of the document, together with others.

use mrx_store::{DataFile, Warning};

use super::*;
use crate::saver::{Changed, MasterChange, News, NotChanged, NotSaved};

fn outside(file: DataFile) -> NotSaved {
    NotSaved::Outside {
        file,
        only_copy: None,
    }
}

fn failed() -> NotSaved {
    NotSaved::Failed("the disk is full".into())
}

/// A new key was refused because the vault has changed.
fn refuse_a_key(
    news: &tokio::sync::mpsc::UnboundedSender<News>,
    file: DataFile,
    cx: &mut TestAppContext,
) {
    news.send(News::Keys(Err(outside(file)))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn new_secrets_do_not_hide_a_refused_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    let unreadable = vec![Warning::SecretsUnreadable];
    news.send(News::Warnings(unreadable)).unwrap();
    refuse_a_key(&news, DataFile::KnownHosts, cx);
    let key = "has changed known_hosts.json";
    // Neither the error nor the success of the new passwords is about the key.
    for answer in [Err(failed()), Ok(())] {
        let has_failed = answer.is_err();
        fixture.click("new-secrets", cx);
        jobs.next().unwrap().send(answer).unwrap();
        let texts = fixture.texts(cx);
        assert!(texts.contains(key), "{texts}");
        let secrets = texts.contains("The unreadable passwords are still in place");
        assert_eq!(secrets, has_failed, "{texts}");
        if has_failed {
            // Nor is a refused or a saved key about the passwords.
            refuse_a_key(&news, DataFile::KnownHosts, cx);
            assert!(fixture.texts(cx).contains("still in place"));
            news.send(News::Keys(Ok(()))).unwrap();
            let texts = fixture.texts(cx);
            assert!(
                texts.contains("still in place") && !texts.contains(key),
                "{texts}"
            );
            refuse_a_key(&news, DataFile::KnownHosts, cx);
        }
    }
}

#[gpui_kit::test]
async fn closing_stays_open_after_a_failed_answer(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    let unreadable = vec![Warning::SecretsUnreadable];
    news.send(News::Warnings(unreadable)).unwrap();
    refuse_a_key(&news, DataFile::Vault, cx);
    fixture.choose("keep-mine", cx);
    for text in ["the disk is full", "still in place"] {
        assert!(!fixture.close(cx));
        jobs.next().unwrap().send(Err(failed())).unwrap();
        assert!(!fixture.is_gone(cx), "{text}");
        let texts = fixture.texts(cx);
        assert!(texts.contains(text), "{texts}");
        assert!(!texts.contains(strings::SAVING_BEFORE_CLOSE), "{texts}");
        if text == "the disk is full" {
            fixture.click("new-secrets", cx);
        }
    }
    // It was shown, and nothing is lost.
    assert!(fixture.close(cx));
}

/// The tasks that wait for the answers can run in another order than the jobs.
#[gpui_kit::test]
async fn each_job_gets_its_own_answer(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    refuse_a_key(&news, DataFile::Vault, cx);
    fixture.choose("keep-mine", cx);
    fixture.add_server("a", cx);
    let (kept, saved) = (jobs.next().unwrap(), jobs.next().unwrap());
    saved.send(Ok(())).unwrap();
    cx.run_until_parked();
    // The other job is still running.
    let workspace = fixture.workspace(cx).unwrap();
    assert!(workspace.read_with(cx, |workspace, _| workspace.is_saving()));
    kept.send(Ok(())).unwrap();
    let texts = fixture.texts(cx);
    assert!(!texts.contains("has changed vault.mrx"), "{texts}");
    assert!(workspace.read_with(cx, |workspace, _| workspace.is_saved()));

    // Of the saves only the last one counts.
    fixture.add_server("b", cx);
    fixture.add_server("c", cx);
    let (first, last) = (jobs.next().unwrap(), jobs.next().unwrap());
    last.send(Ok(())).unwrap();
    cx.run_until_parked();
    first.send(Err(failed())).unwrap();
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |workspace, _| workspace.is_saved()));
}

/// It was on the screen before the user closed the window.
#[gpui_kit::test]
async fn an_error_from_before_does_not_stop_closing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    refuse_a_key(&news, DataFile::Vault, cx);
    fixture.choose("keep-mine", cx);
    jobs.next().unwrap().send(Err(failed())).unwrap();
    assert!(fixture.texts(cx).contains("the disk is full"));
    fixture.add_server("a", cx);
    assert!(!fixture.close(cx));
    jobs.next().unwrap().send(Ok(())).unwrap();
    assert!(fixture.is_gone(cx));
}

/// The key was saved in another way, so nothing is left to show.
#[gpui_kit::test]
async fn an_error_about_nothing_does_not_stop_closing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    refuse_a_key(&news, DataFile::Vault, cx);
    fixture.choose("keep-mine", cx);
    assert!(!fixture.close(cx));
    news.send(News::Keys(Ok(()))).unwrap();
    cx.run_until_parked();
    jobs.next().unwrap().send(Err(failed())).unwrap();
    assert!(fixture.is_gone(cx));
}

#[gpui_kit::test]
async fn an_older_keep_mine_does_not_hide_a_later_save(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    let changed = outside(DataFile::Connections);
    jobs.next().unwrap().send(Err(changed)).unwrap();
    cx.run_until_parked();
    fixture.choose("keep-mine", cx);
    fixture.add_server("b", cx);
    let (kept, saved) = (jobs.next().unwrap(), jobs.next().unwrap());
    let later = NotSaved::Failed("the later reason".into());
    saved.send(Err(later)).unwrap();
    cx.run_until_parked();
    kept.send(Err(failed())).unwrap();
    let texts = fixture.texts(cx);
    assert!(texts.contains("the later reason"), "{texts}");
}

/// The vault was changed outside: the way on is the same as for a save.
#[gpui_kit::test]
async fn keep_mine_helps_a_change_of_the_master_password(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| {
        let old = "correct horse battery".into();
        workspace.change_master(MasterChange::TurnOff { old }, cx);
    });
    let (.., answer) = jobs.master().unwrap();
    let result = Err(NotChanged::Store(outside(DataFile::Vault)));
    let is_on = true;
    assert!(answer.send(Changed::new(is_on, result)).is_ok());
    let text = "has changed vault.mrx";
    assert!(fixture.texts(cx).contains(text));
    // The second try works. The first one fails while the window is closing.
    fixture.choose("keep-mine", cx);
    assert!(!fixture.close(cx));
    let again = outside(DataFile::Vault);
    jobs.next().unwrap().send(Err(again)).unwrap();
    assert!(!fixture.is_gone(cx));
    assert!(fixture.texts(cx).contains(text));
    fixture.choose("keep-mine", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    let texts = fixture.texts(cx);
    assert!(!texts.contains(text), "{texts}");
    assert!(workspace.read_with(cx, |workspace, _| workspace.is_saved()));
}

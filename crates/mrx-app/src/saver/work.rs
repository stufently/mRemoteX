//! The loop of the thread.

use std::sync::mpsc::Receiver;

use mrx_store::Part;
use tokio::sync::mpsc;

use super::folder::Folder;
use super::{Flags, Job, News, NotChanged};

/// An answer is dropped if there is no store: nothing was saved.
pub(super) fn work(
    folder: &mut Folder,
    jobs: &Receiver<Job>,
    news: &mpsc::UnboundedSender<News>,
    flags: &Flags,
) {
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Save(part, answer) => {
                let is_document = matches!(part, Part::Connections { .. });
                let Some(saved) = folder.save(part) else {
                    continue;
                };
                if is_document {
                    let mut document = flags.document();
                    document.done += 1;
                    document.failed = saved.as_ref().err().cloned();
                }
                let _ = answer.send(saved.map(|warnings| {
                    if !warnings.is_empty() {
                        let _ = news.send(News::Warnings(warnings));
                    }
                }));
            }
            Job::KeepMine(file, answer) => {
                folder.keep_mine(file).map(|kept| answer.send(kept));
            }
            Job::NewSecrets(answer) => {
                folder.new_secrets().map(|done| answer.send(done));
            }
            Job::Answer(given, answer) => {
                folder.answer(given).map(|step| answer.send(step).is_ok());
            }
            Job::ExtraFiles(answer) => {
                folder.extra_files().map(|extra| answer.send(extra).is_ok());
            }
            Job::Master(first, change, answer) => {
                let Some(changed) = folder.change_master(first, change, news) else {
                    continue;
                };
                // A document that was not saved before is saved now, or this says why not.
                flags.document().failed = match &changed.result {
                    Err(NotChanged::DocumentNotSaved(reason)) => Some(reason.clone()),
                    _ => None,
                };
                let _ = answer.send(changed);
            }
            Job::Settings(settings, answer) => {
                folder
                    .save_settings(&settings)
                    .map(|saved| answer.send(saved));
            }
            Job::Session(session, answer) => {
                let Some(saved) = folder.save(Part::Session(session)) else {
                    continue;
                };
                let _ = answer.send(saved.is_ok());
                if let Ok(warnings) = saved
                    && !warnings.is_empty()
                {
                    let _ = news.send(News::Warnings(warnings));
                }
            }
            Job::End => return,
        }
    }
}

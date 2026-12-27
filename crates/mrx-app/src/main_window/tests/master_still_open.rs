//! Removing the master password stops halfway and leaves open files: whatever else is said, the
//! user learns which ones.

use mrx_store::{DataFile, Warning};

use super::files::{MASTER, folder};
use super::*;
use crate::saver::{Changed, NotChanged, NotSaved};
use crate::settings::{self, Kind};

#[gpui_kit::test]
async fn open_files_are_named_with_and_without_the_dialog(cx: &mut TestAppContext) {
    let outside = NotSaved::Outside {
        file: DataFile::Vault,
        only_copy: None,
    };
    let failed = NotSaved::Failed("the disk is full".into());
    for (reason, why, stays) in [
        (outside, "has changed vault.mrx", false),
        (NotSaved::RestartNeeded, "was interrupted", false),
        (failed, "the disk is full", true),
    ] {
        for names in [&["connections.json", "session.json.new"][..], &[]] {
            let context = format!("{why}, {names:?}");
            let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
            let workspace = fixture.workspace(cx).unwrap();
            fixture.window(cx, |window, cx| {
                settings::open_master(Kind::TurnOff, workspace.clone(), window, cx)
            });
            fixture.type_into("master-old", MASTER, cx);
            fixture.press("enter", cx);
            let (.., answer) = jobs.master().unwrap();
            let names: Vec<_> = names.iter().map(ToString::to_string).collect();
            let changed = Changed {
                still_open: names.clone(),
                ..Changed::new(true, Err(NotChanged::Store(reason.clone())))
            };
            assert!(answer.send(changed).is_ok());
            cx.run_until_parked();

            assert_eq!(fixture.has_dialog(cx), stays, "{context}");
            let texts = fixture.texts(cx);
            assert!(texts.contains(why), "{context}: {texts}");
            let about = strings::still_open(&names);
            // The line in the window stays when the dialog goes.
            let expected = match names.is_empty() {
                true => 0,
                false => 1 + usize::from(stays),
            };
            assert_eq!(
                texts.matches(&about).count(),
                expected,
                "{context}: {texts}"
            );
            let warnings = workspace.read_with(cx, |this, _| this.warnings.clone());
            let line = (!names.is_empty()).then_some(Warning::StillOpen(names));
            assert_eq!(warnings, Vec::from_iter(line), "{context}");
        }
    }
}

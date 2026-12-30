//! Every file that a change touches has its name in the window.

use mrx_core::Agent;

use super::agent_host::*;
use super::*;

const COPIED: &str = "Before that the file is copied to ";

#[gpui_kit::test]
async fn the_window_names_every_file(cx: &mut TestAppContext) {
    let new = Host::of(&[Agent::OpenCode]);
    let old = Host::of(&[Agent::Claude]);
    let ours = new.clone().with_all();
    let mut edited = ours.clone();
    edited.all[0].text.as_mut().unwrap().push_str("// mine\n");
    let becomes_copy = strings::file_becomes_copy("mremotex.js");
    // What a change can say, and which of it is there.
    let all = [
        strings::FOLDERS_COME,
        COPIED,
        strings::LINES_GO,
        strings::FILE_GOES,
        strings::NAME_FOR_A_MOMENT,
        &becomes_copy,
        strings::FOLDERS_GO,
    ];
    let rows: [(&str, &Host, bool, &[&str]); 5] = [
        ("a new file", &new, false, &[strings::FOLDERS_COME]),
        ("a file of the person", &old, false, &[COPIED]),
        (
            "our lines in it",
            &old.clone().with_all(),
            true,
            &[COPIED, strings::LINES_GO],
        ),
        (
            "our file",
            &ours,
            true,
            &[
                strings::FILE_GOES,
                strings::NAME_FOR_A_MOMENT,
                strings::FOLDERS_GO,
            ],
        ),
        (
            "our file with a change",
            &edited,
            true,
            &[&becomes_copy, strings::FOLDERS_GO],
        ),
    ];
    for (case, host, is_removal, there) in rows {
        let (fixture, _, _server, _) = setting_up(host, cx).await;
        if is_removal {
            fixture.click("goal-remove", cx);
        }
        // Only what is on the screen is drawn.
        let mut texts = fixture.texts(cx);
        fixture.click("setup-changes", cx);
        loop {
            fixture.press("pagedown", cx);
            let more = fixture.texts(cx);
            if texts.ends_with(&more) {
                break;
            }
            texts.push_str(&more);
        }
        for text in all {
            let is_there = texts.contains(text);
            assert_eq!(is_there, there.contains(&text), "{case}: {text}\n\n{texts}");
        }
        let path = host.all[0].path();
        for text in [
            path.as_str(),
            strings::SCRIPT_PATH,
            strings::SCRIPT_BECOMES_COPY,
            strings::OWN_FILES,
            strings::LOCK,
            strings::NEW_NAME,
        ] {
            assert!(texts.contains(text), "{case}: {text}\n\n{texts}");
        }
        let label = fixture.button_label("setup-write", cx);
        assert!(label.ends_with(" (2 files)"), "{case}: {label}");
    }
}

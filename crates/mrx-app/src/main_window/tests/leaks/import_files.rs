//! Files of other programs with the password in every name, address and path. None of them can be
//! imported, and the window says why.

use mrx_core::OriginSource;
use mrx_import::{ConfCons, OpenError, SshConfigError};

use super::super::import::use_computer;
use super::super::*;
use super::{SECRET, tell};
use crate::import::{Computer, ReadError};

const FULL: &str = include_str!("../../../../../mrx-import/tests/data/full.xml");

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    // Not in the data folder: that one is searched.
    let home = tempfile::tempdir().unwrap();
    use_computer(home.path(), cx);
    let mut computer = cx.update(|cx| cx.global::<Computer>().clone());
    computer.env.insert("TOKEN".into(), SECRET.into());
    cx.set_global(computer);
    try_password(fixture, home.path(), cx);

    let node = format!(
        "<Node Name=\"{SECRET}\" Type=\"Connection\" Protocol=\"SSH2\" Hostname=\"{SECRET}\" \
         Username=\"{SECRET}\" Password=\"{SECRET}\""
    );
    let root = format!("<Connections Name=\"{SECRET}\" ConfVersion=\"2.6\"");
    let xml = [
        (format!("<{SECRET}/>"), OpenError::NotConfCons),
        (
            format!("{root}>\n{node}{SECRET}"),
            OpenError::Damaged { line: 0, column: 0 },
        ),
    ];
    for (text, expected) in xml {
        let error = ConfCons::open(text.as_bytes()).err().unwrap();
        let is_same = std::mem::discriminant(&error) == std::mem::discriminant(&expected);
        assert!(is_same, "{error}");
        tell("import file", format!("{error} {error:?}"));
        refuse(OriginSource::MremoteNg, home.path(), &text, fixture, cx);
    }
    let config = format!("Host {SECRET}\nHostName \"{SECRET}\nInclude ${{TOKEN}}/x");
    refuse(OriginSource::SshConfig, home.path(), &config, fixture, cx);
    for error in [
        ReadError::NotFound,
        ReadError::NotAFile,
        ReadError::Unreadable,
        ReadError::MremoteNg(OpenError::EncryptedOtherwise),
        ReadError::SshConfig(SshConfigError::Damaged { line: 1 }),
    ] {
        let text = strings::read_error(error);
        tell("import file", format!("{error:?} {text}"));
    }
}

/// The path is on the screen, so only the message is told.
fn refuse(
    source: OriginSource,
    home: &std::path::Path,
    content: &str,
    fixture: &Fixture,
    cx: &mut TestAppContext,
) {
    let path = home.join(SECRET);
    std::fs::write(&path, content).unwrap();
    fixture.open_import(source, cx);
    fixture.wait_for_import(cx);
    fixture.name_file(&path, cx);
    assert!(fixture.has("import-broken", cx), "it was taken");
    let said = fixture.window(cx, |window, _| {
        let element = window.find("import-broken");
        element.value().or(element.label()).unwrap().to_owned()
    });
    tell("import file", said);
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
}

/// The user takes the wrong password for the one of the file.
fn try_password(fixture: &Fixture, home: &std::path::Path, cx: &mut TestAppContext) {
    let file = ConfCons::open(FULL.as_bytes()).unwrap();
    let error = file.key(Some(&SECRET.into())).err().unwrap();
    tell("import file", format!("{error} {error:?}"));
    let path = home.join("full.xml");
    std::fs::write(&path, FULL).unwrap();
    fixture.open_import(OriginSource::MremoteNg, cx);
    fixture.wait_for_import(cx);
    fixture.name_file(&path, cx);
    fixture.type_into("import-password", SECRET, cx);
    super::window::texts("import file", fixture, cx);
    fixture.press("enter", cx);
    super::window::texts("import file", fixture, cx);
    fixture.wait_for_import(cx);
    let shown = super::window::texts("import file", fixture, cx);
    assert!(shown.contains(strings::WRONG_MREMOTENG_PASSWORD));
    fixture.press("escape", cx);
    super::window::texts("import file", fixture, cx);
}

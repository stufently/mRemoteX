//! A list of an import with the password in every text, which the tree refuses.

use std::rc::Rc;

use mrx_core::{
    Command, CommandError, Document, Import, ImportNode, ImportOptions, LoginChange, NodeKind,
    Origin, OriginSource, Props,
};
use secrecy::SecretString;

use super::super::*;
use super::{SECRET, tell};

pub fn run() {
    let folder = |password: String| ImportNode {
        origin: Origin {
            source: OriginSource::MremoteNg,
            key: SECRET.to_owned(),
        },
        parent: None,
        name: SECRET.to_owned(),
        description: SECRET.to_owned(),
        kind: NodeKind::Folder,
        own: Props {
            user: Some(SECRET.to_owned()),
            login_command: Some(SECRET.to_owned()),
            ..Props::default()
        },
        password: Some(SecretString::from(password)),
        expects: None,
    };
    // The same origin twice, and a password of two lines.
    let twice = vec![folder(SECRET.to_owned()), folder(SECRET.to_owned())];
    let two_lines = vec![folder(format!("{SECRET}\n{SECRET}"))];
    for (nodes, expected) in [
        (twice, CommandError::BadImport),
        (two_lines, CommandError::BadPassword),
    ] {
        let import = Rc::new(Import {
            nodes,
            skip_empty_folders: false,
        });
        let options = ImportOptions {
            commands: true,
            fill_passwords: true,
        };
        let mut document = Document::default();
        let planned = document.plan_import(&import, options).err();
        let command = Command::Import { import, options };
        let refused = document.apply(command, LoginChange::Refuse).err();
        for error in [planned, refused] {
            let error = error.expect("a bad list was taken");
            assert!(error == expected);
            let shown = strings::command_failed(&error);
            tell("import", format!("{error} {error:?} {shown}"));
        }
    }
}

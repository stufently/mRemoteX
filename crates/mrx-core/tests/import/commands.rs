//! A command out of a file runs only if somebody has asked for it.

use mrx_core::Document;

use crate::common::set_props;
use crate::file::{COMMANDS, PLAIN, expected, heir, prod, web};
use crate::logins::{later, user};
use crate::look::{id, own, resolved};

#[test]
fn commands_need_their_option() {
    let folder = || {
        let mut folder = prod(None);
        folder.own.login_command = Some("sudo -i".to_owned());
        folder
    };
    let new = || {
        let mut new = heir("new", "prod");
        expected(&mut new).command = Some("sudo -i".to_owned());
        new
    };
    let (doc, _) = later(folder, |_| (), new(), PLAIN);
    assert!(own(&doc, "prod").login_command.is_none());
    assert!(own(&doc, "new").login_command.is_none());

    let (doc, _) = later(folder, |_| (), new(), COMMANDS);
    assert_eq!(resolved(&doc, "new").login_command.value, user("sudo -i"));
    assert!(own(&doc, "new").login_command.is_none());

    let change = |doc: &mut Document| {
        let prod = id(doc, "prod");
        set_props(doc, prod, |own| own.login_command = Some("reboot".into()));
    };
    let (doc, _) = later(folder, change, new(), PLAIN);
    assert_eq!(resolved(&doc, "new").login_command.value, None);
    let (doc, _) = later(folder, change, new(), COMMANDS);
    assert_eq!(resolved(&doc, "new").login_command.value, user("sudo -i"));
    let (doc, _) = later(folder, change, web("new", Some("prod")), COMMANDS);
    assert_eq!(resolved(&doc, "new").login_command.value, None);
    assert_eq!(own(&doc, "new").login_command, user(""));
}

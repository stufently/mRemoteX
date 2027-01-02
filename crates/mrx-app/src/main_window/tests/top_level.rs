//! What the properties say about a node that is in no folder.

use super::*;

/// There is nothing that it could inherit from.
#[gpui_kit::test]
async fn a_node_without_a_folder_has_defaults(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let folder = fixture.folder(None, "EU", cx);
    fixture.server(None, "alone", cx);
    fixture.server(Some(folder), "inside", cx);
    fixture.double_click_row("EU", cx);
    for (name, inherit, own) in [
        ("alone", "Default", "Custom"),
        ("EU", "Default", "Custom"),
        ("inside", "Inherit", "Own"),
    ] {
        fixture.select(name, cx);
        for (ids, expected) in [
            (
                &[
                    "prop-port-inherit",
                    "prop-user-inherit",
                    "prop-auth-inherit",
                    "prop-password-inherit",
                    "prop-key-inherit",
                    "prop-command-inherit",
                    "prop-keepalive-inherit",
                ][..],
                inherit,
            ),
            (
                &[
                    "prop-port-own",
                    "prop-user-own",
                    "prop-key-own",
                    "prop-command-own",
                    "prop-keepalive-own",
                ],
                own,
            ),
        ] {
            for id in ids {
                assert_eq!(fixture.label_of(id, cx), expected, "{name}: {id}");
            }
        }
    }
}

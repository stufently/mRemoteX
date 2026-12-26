//! A search while the tree changes.

use mrx_core::Command;

use super::*;

#[gpui_kit::test]
async fn a_search_follows_the_changes_of_the_tree(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let [eu, us, asia] = ["EU", "US", "Asia"].map(|name| fixture.folder(None, name, cx));
    let a = fixture.server(Some(eu), "web-a", cx);
    let b = fixture.server(Some(us), "db-b", cx);
    fixture.server(Some(us), "web-c", cx);
    fixture.type_into("tree-search", "web", cx);
    assert_eq!(fixture.rows(cx), ["EU", "web-a", "US", "web-c"]);
    // The user has closed this one.
    fixture.double_click_row("EU", cx);
    let rename = |id, name: &str| Command::Rename {
        id,
        name: name.into(),
    };
    fixture.run(rename(b, "web-b"), cx);
    assert_eq!(fixture.rows(cx), ["EU", "US", "web-b", "web-c"]);
    let host = "nothing.example".to_owned();
    fixture.run(Command::SetHost { id: b, host }, cx);
    fixture.run(rename(b, "db-b"), cx);
    assert_eq!(fixture.rows(cx), ["EU", "US", "web-c"]);
    // A folder that was not there before is open.
    let (parent, index) = (Some(asia), 0);
    fixture.run(
        Command::Move {
            id: a,
            parent,
            index,
        },
        cx,
    );
    assert_eq!(fixture.rows(cx), ["US", "web-c", "Asia", "web-a"]);
    fixture.run(Command::Remove { id: a }, cx);
    assert_eq!(fixture.rows(cx), ["US", "web-c"]);
}

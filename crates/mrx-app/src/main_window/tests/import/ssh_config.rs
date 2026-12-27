//! The config of OpenSSH as a source.

use super::*;

const CONFIG: &str = "\
Host web-01
  HostName 192.0.2.10
  User admin
Host bad
  HostName a@b
Host *
  Include .ssh
";

#[gpui_kit::test]
async fn the_config_of_this_user_can_be_imported(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    use_computer(fixture.dir.path(), cx);
    std::fs::create_dir(fixture.dir.path().join(".ssh")).unwrap();
    fixture.file(".ssh/config", CONFIG);
    fixture.open_import(OriginSource::SshConfig, cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["1 server", "bad: the address is not valid"], cx);
    assert!(!fixture.has("import-passwords", cx), "there are none in it");
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    // It names its keys itself.
    fixture.does_not_show(&["PuTTY", "Choose key"], cx);
    let tree = fixture.tree(cx);
    let web = tree.get(tree.find("web-01")[0]).unwrap();
    assert_eq!(web.own.user.as_deref(), Some("admin"));
    fixture.wait_until_saved(cx);
}

#[gpui_kit::test]
async fn a_config_that_is_not_there_says_so(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    use_computer(fixture.dir.path(), cx);
    fixture.open_import(OriginSource::SshConfig, cx);
    fixture.wait_for_import(cx);
    fixture.shows(&[strings::choose_import_file(OriginSource::SshConfig)], cx);
    fixture.name_file(Path::new("missing-config"), cx);
    fixture.shows(&["The file is not there or cannot be read."], cx);
}

use super::*;

#[test]
fn erase_spares_the_target_of_a_link() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, OLD).unwrap();
    let names = ["soft", "hard"].map(|name| dir.path().join(name));
    link(&target, &names[0]);
    fs::hard_link(&target, &names[1]).unwrap();

    for name in ["soft", "hard"] {
        assert_eq!(disk.erase(name).unwrap(), Erased::LinkOnly, "{name}");
        assert_eq!(fs::read(&target).unwrap(), OLD, "{name}");
    }
    assert!(disk.list().unwrap().is_empty());
}

#[test]
fn nothing_is_written_through_a_link() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, OLD).unwrap();
    link(&target, &dir.path().join("connections.json.new"));
    replace(&mut disk, TREE, NEW).unwrap();
    assert_eq!(fs::read(&target).unwrap(), OLD);
    let file = dir.path().join("connections.json");
    assert!(!file.is_symlink());
    assert_eq!(fs::read(file).unwrap(), NEW);
}

#[test]
fn a_link_to_nothing_is_not_an_empty_store() {
    let (dir, disk) = real_disk();
    link(&dir.path().join("gone"), &dir.path().join("vault.mrx"));
    assert!(disk.read("vault.mrx").is_err());
    assert_eq!(disk.read("connections.json").unwrap(), None);
}

#[test]
fn finish_names_what_it_cannot_clean_up() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, NEW).unwrap();
    fs::write(dir.path().join("connections.json"), OLD).unwrap();
    fs::hard_link(&target, dir.path().join("connections.json.new")).unwrap();
    fs::create_dir(dir.path().join("connections.json.bak.new")).unwrap();
    let left = Leftovers {
        links: vec!["connections.json.new".to_owned()],
        not_erased: vec!["connections.json.bak.new".to_owned()],
    };
    assert_eq!(finish(&mut disk, TREE).unwrap(), left);
    assert_eq!(fs::read(&target).unwrap(), NEW);
}

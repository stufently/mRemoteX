//! Erasing only what somebody has seen.

use super::link::link;
use super::*;
use mrx_store::Fingerprint;

#[test]
fn only_the_expected_content_is_erased() {
    let (dir, mut disk) = real_disk();
    let sum_of = |disk: &RealDisk, content: &[u8]| {
        fs::write(dir.path().join("other"), content).unwrap();
        disk.fingerprint("other").unwrap()
    };
    let (old, new) = (sum_of(&disk, OLD), sum_of(&disk, NEW));
    assert!(old.is_some() && old != new && sum_of(&disk, b"").is_none());
    assert_eq!(disk.fingerprint("gone").unwrap(), None);
    let path = dir.path().join("file");
    for (content, expected, erased) in [
        (Some(OLD), &old, true),
        (Some(OLD), &new, false),
        (Some(OLD), &None, false),
        (Some(b"".as_slice()), &old, true),
        (Some(b""), &None, true),
        (None, &old, true),
        (None, &None, true),
    ] {
        let context = format!("{:?} {}", content.map(<[u8]>::len), expected.is_some());
        let _ = fs::remove_file(&path);
        if let Some(content) = content {
            fs::write(&path, content).unwrap();
        }
        let files = content.map(|content| ("file", content.to_vec()));
        let mut memory = FailingDisk::new(files);
        for disk in [&mut disk as &mut dyn Disk, &mut memory] {
            let result = disk.erase_if("file", expected.as_ref()).unwrap();
            assert_eq!(result, erased.then_some(Erased::Data), "{context}");
            let left = content.filter(|_| !erased);
            assert_eq!(disk.read("file").unwrap().as_deref(), left, "{context}");
        }
        assert_eq!(path.exists(), !erased, "{context}");
    }
}

/// The reason matters only for the file that was seen. Otherwise a new question comes.
#[test]
fn a_file_that_cannot_be_written_is_compared_all_the_same() {
    let (dir, mut disk) = real_disk();
    let path = dir.path().join("file");
    fs::write(&path, NEW).unwrap();
    let new = disk.fingerprint("file").unwrap();
    fs::write(&path, OLD).unwrap();
    let old = disk.fingerprint("file").unwrap();
    let before = fs::metadata(&path).unwrap().permissions();
    let mut read_only = before.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    // An administrator can write it.
    if fs::File::options().write(true).open(&path).is_err() {
        assert_eq!(disk.erase_if("file", new.as_ref()).unwrap(), None);
        assert!(disk.erase_if("file", old.as_ref()).is_err());
    }
    assert_eq!(fs::read(&path).unwrap(), OLD);
    fs::set_permissions(&path, before).unwrap();
}

/// Only its name can go, and only if it leads to what was seen.
#[test]
fn a_link_is_compared_by_what_it_leads_to() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir_in(dir.path().parent().unwrap()).unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, OLD).unwrap();
    link(&target, &dir.path().join("soft"));
    fs::hard_link(&target, dir.path().join("hard")).unwrap();
    link(&dir.path().join("gone"), &dir.path().join("nowhere"));
    let old: Fingerprint = disk.fingerprint("hard").unwrap().unwrap();
    assert_eq!(disk.erase_if("nowhere", Some(&old)).unwrap(), None);
    for name in ["soft", "hard"] {
        assert_eq!(disk.erase_if(name, None).unwrap(), None, "{name}");
        fs::write(&target, NEW).unwrap();
        assert_eq!(disk.erase_if(name, Some(&old)).unwrap(), None, "{name}");
        assert_eq!(disk.read(name).unwrap().as_deref(), Some(NEW), "{name}");
        fs::write(&target, OLD).unwrap();
        let erased = disk.erase_if(name, Some(&old)).unwrap();
        assert_eq!(erased, Some(Erased::LinkOnly), "{name}");
        assert_eq!(fs::read(&target).unwrap(), OLD, "{name}");
    }
    assert_eq!(disk.list().unwrap(), ["nowhere"]);
}

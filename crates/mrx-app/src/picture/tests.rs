use std::fs::{self, File};
use std::time::{Duration, SystemTime};

use gpui_kit::ImageFormat;

use super::*;

/// A screenshot as Windows has it: one blue pixel, 32 bits, and nobody has set its alpha.
fn screenshot() -> Vec<u8> {
    let mut bmp = b"BM".to_vec();
    for number in [58_u32, 0, 54, 40, 1, 1] {
        bmp.extend(number.to_le_bytes());
    }
    bmp.extend([1, 0, 32, 0]);
    bmp.extend([0; 24]);
    bmp.extend([255, 0, 0, 0]);
    bmp
}

/// What breaks: an agent gets a picture that it cannot read, one that nobody sees because it is
/// transparent, one larger than it takes, or a path that it reads as two words; or the folder for
/// temporary files loses a file of somebody else, or keeps our pictures for ever.
#[test]
fn an_agent_can_read_the_picture_and_its_path() {
    let of = |format, bytes| prepare(Image::from_bytes(format, bytes));
    let made = of(ImageFormat::Bmp, screenshot()).unwrap();
    assert_eq!(made.kind, Kind::Png);
    let pixel = image::load_from_memory(&made.bytes).unwrap().to_rgba8();
    assert_eq!(pixel.get_pixel(0, 0).0, [0, 0, 255, 255]);

    // As it is, whatever the clipboard calls it.
    let jpeg = [&[0xff, 0xd8, 0xff][..], b"rest"].concat();
    let same = of(ImageFormat::Png, jpeg.clone()).unwrap();
    assert_eq!((same.kind, same.bytes), (Kind::Jpeg, jpeg));
    let mut large = b"GIF89a".to_vec();
    large.resize(20 * 1024 * 1024, 0);
    assert!(of(ImageFormat::Gif, large.clone()).is_ok());
    large.push(0);
    assert_eq!(of(ImageFormat::Gif, large).unwrap_err(), Problem::TooLarge);
    let svg = of(ImageFormat::Svg, b"<svg/>".to_vec());
    assert_eq!(svg.unwrap_err(), Problem::Unknown);

    for (given, expected) in [
        ("/home/щ/a-1_2.png", "/home/щ/a-1_2.png"),
        ("/home/it's me/a.png", r"'/home/it'\''s me/a.png'"),
        ("/home/$(x)/a.png", "'/home/$(x)/a.png'"),
    ] {
        assert_eq!(path::posix(given), expected);
    }
    let here = r"C:\Users\Ivan P\a.png";
    assert_eq!(path::windows(here), format!("\"{here}\""));
    assert_eq!(path::windows(r"C:\T\a.png"), r"C:\T\a.png");
    assert_eq!(path::wsl(here).unwrap(), "/mnt/c/Users/Ivan P/a.png");
    assert_eq!(path::wsl(r"\\host\share\a.png"), None);

    // For a program of this computer.
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("images");
    fs::create_dir(&folder).unwrap();
    let days = |days: u64| SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
    let old = days(8);
    let make = |name: &str, time| {
        let file = File::create(folder.join(name)).unwrap();
        file.set_modified(time).unwrap();
    };
    let ours = [
        "paste-1700000000-0123456789abcdef.png",
        "paste-1700000000-0123456789abcdef.jpg",
        "paste-1700000000-fedcba9876543210.png",
    ];
    make(ours[0], old);
    make(ours[1], SystemTime::now());
    make(ours[2], days(6));
    make("paste-of-mine.png", old);
    let picture = Picture {
        kind: Kind::Gif,
        bytes: b"GIF89a \0 rest".to_vec(),
    };
    let saved = folder::save(&folder, &picture).unwrap();
    assert!(fs::read(&saved).unwrap() == picture.bytes);
    assert_eq!(saved.extension().unwrap(), "gif");
    let left = |name: &str| folder.join(name).exists();
    assert!(!left(ours[0]) && left("paste-of-mine.png"));
    assert!(left(ours[1]) && left(ours[2]), "one of this week is gone");
    // Not into what somebody else has put there.
    let file = root.path().join("file");
    fs::write(&file, "").unwrap();
    assert!(folder::save(&file, &picture).is_err());
}

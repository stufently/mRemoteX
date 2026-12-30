use super::*;
use crate::strings;

/// White is "#", the background "." and nothing " ".
fn drawn(text: &str, side: usize) -> Vec<String> {
    let pixels = pixels(text, side);
    let rows = pixels.chunks(side * 4).map(|row| {
        let letters = row.chunks(4).map(|pixel| match pixel {
            [_, _, _, 0] => ' ',
            [0xff, 0xff, 0xff, _] => '#',
            _ => '.',
        });
        letters.collect()
    });
    rows.collect()
}

#[test]
fn a_small_button_shows_the_number() {
    let three = [
        "  ............  ",
        " .............. ",
        "................",
        ".....######.....",
        ".....######.....",
        ".........##.....",
        ".........##.....",
        ".....######.....",
        ".....######.....",
        ".........##.....",
        ".........##.....",
        ".....######.....",
        ".....######.....",
        "................",
        " .............. ",
        "  ............  ",
    ];
    assert_eq!(drawn("3", 16), three);
    let many = drawn("9+", 16);
    assert_eq!(many[3], ".######.........");
    assert_eq!(many[7], ".######..######.");
}

/// The pictures of the usual display scales.
#[test]
fn no_digit_is_cut_off() {
    for side in [16, 20, 24, 28, 32, 48] {
        for count in 1..=10 {
            let text = strings::number_on_button(count).unwrap();
            let rows = drawn(&text, side);
            assert_eq!(rows.len(), side);
            assert!(rows.concat().contains('#'), "{text} at {side}");
            let is_free = |row: &String| !row.contains('#');
            assert!(is_free(&rows[0]) && is_free(&rows[side - 1]), "{rows:#?}");
            let has_margin = |row: &String| !row.starts_with('#') && !row.ends_with('#');
            assert!(rows.iter().all(has_margin), "{rows:#?}");
        }
    }
}

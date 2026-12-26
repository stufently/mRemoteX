use std::ptr;

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

use super::*;

/// Asks Windows how it reads a command line.
fn words(line: &[u16]) -> Vec<String> {
    assert_eq!(line.last(), Some(&0));
    let mut count = 0;
    // SAFETY: the line ends with NUL. The result has `count` texts that end with NUL, and
    // they are freed once, after they are copied.
    unsafe {
        let words = CommandLineToArgvW(line.as_ptr(), &mut count);
        assert_ne!(words, ptr::null_mut());
        let texts = (0..count as usize).map(|index| {
            let word = *words.add(index);
            let length = (0..).take_while(|at| *word.add(*at) != 0).count();
            String::from_utf16(std::slice::from_raw_parts(word, length)).unwrap()
        });
        let texts = texts.collect();
        LocalFree(words.cast());
        texts
    }
}

#[test]
fn windows_reads_the_same_words() {
    let program = r"C:\Program Files\Some Shell\shell.exe";
    let args = [
        "",
        "~",
        "-d",
        "My Linux",
        "Дебиан",
        r"C:\folder\",
        r"C:\two words\",
        r"\\server\share\\",
        "a\"b",
        r#"a\"b"#,
        r#"two \\"words\\"#,
        "\"",
        "tab\tand\nline",
        "%TEMP% & echo ^x",
    ];
    let args = args.map(str::to_owned);
    let line = command_line(Path::new(program), &args).unwrap();
    let words = words(&line);
    assert_eq!(words[0], program);
    assert_eq!(words[1..], args);
}

#[test]
fn a_line_that_windows_would_cut_is_an_error() {
    let line = |arg: String| command_line(Path::new(r"C:\a.exe"), &[arg]);
    assert!(line("one\0two".to_owned()).is_err());
    // Eleven more for the program in quotes and the space, and one for the NUL.
    assert_eq!(line("x".repeat(32755)).unwrap().len(), 32767);
    assert!(line("x".repeat(32756)).is_err());
}

#[test]
fn the_environment_is_sorted_and_has_each_name_once() {
    let variables = [("b", "2"), ("Term", "dumb"), ("=C:", r"C:\x"), ("A", "1=1")];
    let variables = variables.map(|(name, value)| (name.into(), value.into()));
    let block = environment(variables.into_iter(), ("TERM", "xterm"));
    let text = String::from_utf16(&block).unwrap();
    assert_eq!(text, "=C:=C:\\x\0A=1=1\0b=2\0TERM=xterm\0\0");
}

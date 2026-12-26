use super::*;

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn wsl_names_are_read() {
    let list = "Ubuntu\r\nMy Linux\r\ndocker-desktop\r\ndocker-desktop-data\r\nДебиан\r\n\r\n";
    let expected = ["Ubuntu", "My Linux", "Дебиан"];
    assert_eq!(parse_wsl_list(&utf16(list)), expected);
    assert_eq!(parse_wsl_list(&utf16(&format!("\u{feff}{list}"))), expected);
}

#[test]
fn a_broken_list_gives_no_broken_names() {
    assert!(parse_wsl_list(&[]).is_empty());
    assert!(parse_wsl_list(b"\n").is_empty());
    // Half a character at the end, a lone surrogate, a control character.
    let mut list = utf16("Ubuntu\r\na\u{1b}b\r\n");
    list.extend([0x00, 0xd8, 0x0a, 0x00, 0x41]);
    assert_eq!(parse_wsl_list(&list), ["Ubuntu"]);
}

#[cfg(unix)]
mod commands {
    use super::*;

    const SHORT: Duration = Duration::from_millis(500);

    fn sh(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn the_output_of_a_command_is_read() {
        assert_eq!(output_of(sh("printf list"), LIMIT).unwrap(), b"list");
        assert_eq!(output_of(Command::new("/no/such/wsl"), LIMIT), None);
    }

    #[test]
    fn an_error_text_is_not_a_list() {
        assert_eq!(output_of(sh("printf 'no WSL here'; exit 1"), LIMIT), None);
    }

    #[test]
    fn a_command_that_hangs_is_ended() {
        let folder = tempfile::tempdir().unwrap();
        for (name, script) in [
            ("silent", "echo $$ >\"$0\"; exec sleep 60"),
            // It has closed its output and goes on.
            ("closed", "echo $$ >\"$0\"; exec sleep 60 >&-"),
        ] {
            let file = folder.path().join(name);
            let mut command = sh(script);
            command.arg(&file);
            let start = Instant::now();
            assert_eq!(output_of(command, SHORT), None);
            let took = start.elapsed();
            assert!(took >= SHORT && took < LIMIT, "{name}: {took:?}");

            let pid = std::fs::read_to_string(&file).unwrap();
            let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()));
            // Ended, though maybe not collected yet.
            let ended = stat.map_or(true, |stat| stat.contains(") Z "));
            assert!(ended, "{name} still runs");
        }
    }

    #[test]
    fn a_child_with_the_pipe_does_not_hold_the_list() {
        let start = Instant::now();
        assert_eq!(output_of(sh("sleep 3 & echo list"), SHORT), None);
        assert!(start.elapsed() < LIMIT);
    }
}

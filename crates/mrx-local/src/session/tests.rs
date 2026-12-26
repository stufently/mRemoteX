use super::*;

#[test]
fn an_error_is_one_line_of_text() {
    let error = io::Error::other(format!("no\r\n\x1b[2J{}", "x".repeat(1000)));
    let LocalEnd::Failed(text) = LocalEnd::failed(&error) else {
        panic!("not an error");
    };
    assert!(text.starts_with("no   [2Jx"));
    assert_eq!(text.len(), MAX_DETAIL);
}

#[test]
fn commands_do_not_pile_up_after_the_end() {
    let handle = LocalHandle {
        shared: Arc::default(),
    };
    handle.send(b"before".to_vec());
    handle.shared.end();
    handle.send(b"after".to_vec());
    let commands = handle.shared.take();
    assert!(commands.closed && commands.input.is_empty());
}

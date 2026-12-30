//! A new session: what goes into the script and what the answer means.

use mrx_tmux::create::{BadName, CreateProblem, Created, NewSession, read, script};

use super::{KEY, N, mark, marked, text};

fn new(name: &str, folder: &str, command: &str) -> NewSession {
    NewSession {
        name: name.to_owned(),
        folder: folder.to_owned(),
        command: command.to_owned(),
    }
}

fn script_of(name: &str, folder: &str, command: &str) -> String {
    text(&script(&new(name, folder, command), &mark()).unwrap())
}

#[test]
fn a_name_and_a_folder_are_one_word() {
    for (typed, name, folder) in [
        ("it's", r"'it'\''s'", r"'it'\''s'"),
        ("a;", r"'a\;'", "'a;'"),
        (";", r"'\;'", "';'"),
        (
            "#(touch /tmp/pwn) #{pid}",
            "'##(touch /tmp/pwn) ##{pid}'",
            "'#(touch /tmp/pwn) #{pid}'",
        ),
        ("#[x]", "'###{?1,,}[x]'", "'#[x]'"),
        ("$ $1", "'$ $1'", "'$ $1'"),
        ("-x", "'-x'", "'-x'"),
        ("$0", "'$0'", "'$0'"),
        ("☃", "'☃'", "'☃'"),
    ] {
        let script = script_of(typed, typed, "");
        assert!(script.contains(&format!(" -s {name} \\; ")), "{typed}");
        assert!(script.contains(&format!("\nd={folder}\n")), "{typed}");
        assert!(!script.contains("send-keys"), "{typed}");
    }
}

/// After it a login shell can say something of its own.
#[test]
fn the_errors_of_tmux_have_an_end() {
    let script = script_of("x", "", "");
    let (_, after) = script.split_once("tmux -u new-session").unwrap();
    assert!(after.contains(&format!("\necho {N}END >&2\n")), "{script}");
}

#[test]
fn a_command_is_one_line_as_typed() {
    for (typed, word) in [
        ("claude --continue", "'claude --continue'"),
        ("echo 'a' #{pid};", r"'echo '\''a'\'' #{pid}\;'"),
        (r"find . -exec ls {} \;", r"'find . -exec ls {} \\;'"),
        ("a\nb\u{1b}c\0", "'abc'"),
        // Only the default is more than it says. With anything else a person has a reason.
        (
            "codex",
            r"'sh -c '\''codex --no-daemon -V >/dev/null 2>&1 </dev/null && exec codex --no-daemon; exec codex'\'''",
        ),
        ("codex ", "'codex '"),
        ("codex --yolo", "'codex --yolo'"),
    ] {
        let script = script_of("x", "", typed);
        let keys = format!(r"send-keys -l -- {word} \; send-keys Enter");
        assert!(script.contains(&keys), "{typed}: {script}");
    }
}

#[test]
fn bad_names() {
    for (name, problem) in [
        ("", BadName::Empty),
        ("a.b", BadName::Character('.')),
        ("a:b", BadName::Character(':')),
        (r"a\b", BadName::Character('\\')),
        ("a\nb", BadName::Character('\n')),
        ("a\u{9b}b", BadName::Character('\u{9b}')),
        // tmux 3.4 makes "\$HOME" of it.
        ("$HOME", BadName::Character('$')),
        ("a$", BadName::Character('$')),
        ("a${b", BadName::Character('$')),
        (&"щ".repeat(101), BadName::TooLong),
    ] {
        assert_eq!(
            script(&new(name, "", ""), &mark()),
            Err(CreateProblem::BadName(problem))
        );
    }
    script_of(&"щ".repeat(100), "$HOME", "");
}

/// Without the NUL it would be another folder, which may be there.
#[test]
fn a_folder_with_a_nul_is_refused() {
    assert!(script(&new("x", "~/a\0b", ""), &mark()) == Err(CreateProblem::NoFolder));
}

#[test]
fn a_printed_session_is_there_whatever_the_status() {
    for (status, incomplete) in [("~R0\n~END\n", false), ("~R1\n~END\n", true), ("", true)] {
        let stdout = marked(&format!(
            "Hello\n~BEGIN\n~<812~1798300000~$3~1798300100~>\n{status}"
        ));
        let created = read(&mark(), &stdout, b"no such option");
        assert_eq!(
            created,
            Ok(Created {
                key: KEY,
                incomplete
            })
        );
    }
    // A number that was cut is not the number of the session. But tmux had one to print.
    for status in ["", "\n~R1\n~END\n"] {
        let cut = marked(&format!("~BEGIN\n~<812~1798300000~$3~17983{status}"));
        let errors = marked("~R\nlost server\n~END\n");
        assert_eq!(read(&mark(), &cut, &errors), Err(CreateProblem::Unknown));
    }
}

#[test]
fn why_nothing_was_created() {
    let refused = |reason: &str| CreateProblem::Refused(reason.to_owned());
    for (stdout, stderr, problem) in [
        ("~BEGIN\n~NOTMUX\n", "", CreateProblem::NoTmux),
        ("~BEGIN\n~NOFOLDER\n", "", CreateProblem::NoFolder),
        (
            "~BEGIN\n~R1\n~END\n",
            "rc: noise\n~R\nduplicate session: work\n~END\n",
            CreateProblem::NameTaken,
        ),
        // Written by the login shell, when it begins and when it ends.
        (
            "~BEGIN\n~R1\n~END\n",
            "duplicate session: work\n~R\n~END\nduplicate session: work\n",
            refused(""),
        ),
        (
            "~BEGIN\n~R1\n~END\n",
            "~R\nbad session name: x\n~END\nlogout\n",
            refused("bad session name: x"),
        ),
        // Its last session has just ended, and tmux with it.
        (
            "~BEGIN\n~R1\n~END\n",
            "~R\nserver exited unexpectedly\n~END\n",
            CreateProblem::TmuxEnded,
        ),
        // Nobody knows where the errors of tmux end.
        (
            "~BEGIN\n~R1\n~END\n",
            "~R\nduplicate session: work\n",
            CreateProblem::Unknown,
        ),
        (
            "~BEGIN\n~R1\n~END\n",
            "duplicate session: work\n",
            CreateProblem::Unknown,
        ),
        (
            "~BEGIN\n~R1\n~END\n",
            "rc: noise\n~R\nbad session name: x\n\n~END\n",
            refused("bad session name: x"),
        ),
        ("~BEGIN\n", "", CreateProblem::Unknown),
        // tmux did it and has not said which one: another try could make a second one.
        ("~BEGIN\n~R0\n~END\n", "~R\n~END\n", CreateProblem::Unknown),
        // Nothing at all, or only the errors of a script that ran.
        ("", "", CreateProblem::Unknown),
        ("\n", " \n", CreateProblem::Unknown),
        ("", "~R\nduplicate session: work\n", CreateProblem::Unknown),
        (
            "This account is currently not available.\n",
            "",
            refused("This account is currently not available."),
        ),
    ] {
        let created = read(&mark(), &marked(stdout), &marked(stderr));
        assert!(created == Err(problem), "{stdout} {stderr}: {created:?}");
    }
    let long = "щ".repeat(10_000);
    let created = read(&mark(), b"", long.as_bytes());
    assert!(created == Err(refused(&"щ".repeat(300))));
}

#[test]
fn debug_shows_no_name() {
    let new = new("hunter2", "hunter2", "hunter2");
    let script = script(&new, &mark()).unwrap();
    let problem = CreateProblem::Refused("bad session name: hunter2".to_owned());
    let text = format!("{new:?} {script:?} {problem:?}");
    assert!(!text.contains("hunter2"), "{text}");
}

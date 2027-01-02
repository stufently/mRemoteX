//! A pasted picture on its way to a file of the server.

use mrx_agent_setup::picture::{Kind, NotSaved, Picture, read, script};
use mrx_tmux::Mark;

use super::stand::{SHELLS, Stand, mark};

const FILES: &str = r#"cd "$HOME/.cache/mremotex/images" 2>/dev/null || exit 0
for file in .[!.]* * */*; do [ ! -e "$file" ] || echo "$file"; done"#;

/// All bytes, also the zero, which no shell can keep, and more than any buffer on the way.
fn picture(kind: Kind) -> Picture {
    let bytes = (0..300_000_u32).map(|number| (number % 251 + number / 256) as u8);
    Picture {
        kind,
        bytes: bytes.collect(),
    }
}

impl Stand {
    async fn save(&self, picture: &Picture, mark: &Mark, first: &str) -> Result<String, NotSaved> {
        let output = self.run_with_data(script(picture, mark), first).await;
        read(picture.kind, mark, &output.stdout)
    }
}

/// What breaks: a byte that is lost or changed on the way, a file that others can read, a file of
/// somebody that is overwritten or cleaned away, a login shell that reads the command in another way.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_picture_arrives_as_it_is_and_touches_nothing_else() {
    let cases = [
        (SHELLS[0], "mrx", Kind::Png),
        (SHELLS[1], "mrx-fish", Kind::Jpeg),
        (SHELLS[2], "mrx-tcsh", Kind::Webp),
    ];
    for (shell, user, kind) in cases {
        let stand = Stand::of(shell, user).await;
        let old = |random: &str, ending| format!("paste-20200101-000000-{random}.{ending}");
        let (ours, short) = (old("0123456789abcdef", "png"), old("0123", "png"));
        let part = format!(".{}", old("0123456789abcdef", "part"));
        let link = old("fedcba9876543210", "png");
        let (young, deep) = (old("0011223344556677", "png"), format!("deep/{ours}"));
        stand
            .sh(&format!(
                "i=\"$HOME/.cache/mremotex/images\"; mkdir -p \"$i/deep\"; cd \"$i\"; chmod 755 .\n\
                 touch {ours} {part} {short} mine.png {deep}\n\
                 /usr/bin/touch -d '8 days ago' {ours} {part} {short} mine.png {deep}\n\
                 /usr/bin/touch -d '6 days ago' {young}\n\
                 ln -s mine.png {link}; /usr/bin/touch -h -d '8 days ago' {link}"
            ))
            .await;
        let (sent, mark) = (picture(kind), mark());
        let time = r#"date() { echo 20270102-030405; }"#;
        let path = stand.save(&sent, &mark, time).await.expect(shell);
        let random = mark.as_str().trim_start_matches("MRX");
        let name = format!("paste-20270102-030405-{random}.{}", kind.ending());
        assert_eq!(
            path,
            format!("{}/.cache/mremotex/images/{name}", stand.home())
        );

        let print = format!(
            r#"cd "$HOME/.cache/mremotex/images"; stat -c %a . {name}; od -An -v -tu1 {name}"#
        );
        let print = stand.sh(&print).await;
        let (rights, bytes) = print.split_at(8);
        assert_eq!(rights, "700\n600\n", "{shell}");
        let bytes: Vec<u8> = bytes
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert!(bytes == sent.bytes, "{shell}: other bytes");

        // The same name once more.
        let other = Picture {
            kind,
            bytes: b"other".to_vec(),
        };
        let again = stand.save(&other, &mark, time).await;
        assert_eq!(again, Err(NotSaved::Failed), "{shell}");
        let size = format!(r#"wc -c <"$HOME/.cache/mremotex/images/{name}""#);
        assert_eq!(stand.sh(&size).await.trim(), "300000", "{shell}");
        let mut left = vec!["deep", &deep, "mine.png", &link, &short, &young, &name];
        left.sort_unstable();
        let files = stand.sh(FILES).await;
        let mut files: Vec<_> = files.lines().collect();
        files.sort_unstable();
        assert_eq!(files, left, "{shell}");
    }
}

/// What breaks: half of a picture or an empty file stays, a link leads the picture out of the folder,
/// or the person is told a path that has nothing.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_picture_that_cannot_be_saved_leaves_nothing() {
    let full =
        "cat() { command cat | head -c 1000; echo 'cat: No space left on device' >&2; return 1; }";
    let cases = [
        ("a full disk", full, NotSaved::Full),
        // What the system itself does in the middle of the file.
        ("a limit", "ulimit -f 8", NotSaved::Failed),
        ("half of it", "cat() { head -c 1000; }", NotSaved::Failed),
        ("no program", "cat() { nothing-here; }", NotSaved::Failed),
        (
            "no name",
            "ln() { return 1; }; mv() { return 1; }",
            NotSaved::Failed,
        ),
        ("no home", "HOME=", NotSaved::Failed),
        (
            "no right",
            r#"rm -rf "$HOME/.cache/mremotex"; chmod 500 "$HOME/.cache""#,
            NotSaved::Failed,
        ),
        (
            "a link inside",
            r#"chmod 700 "$HOME/.cache"; mkdir "$HOME/away" "$HOME/.cache/mremotex"; ln -s "$HOME/away" "$HOME/.cache/mremotex/images""#,
            NotSaved::Failed,
        ),
        (
            "a link",
            r#"rm -rf "$HOME/.cache/mremotex"; ln -s "$HOME/away" "$HOME/.cache/mremotex""#,
            NotSaved::Failed,
        ),
    ];
    for shell in SHELLS {
        let stand = Stand::new(shell).await;
        for (name, first, expected) in cases {
            let saved = stand.save(&picture(Kind::Png), &mark(), first).await;
            assert_eq!(saved, Err(expected), "{shell}: {name}");
            assert_eq!(stand.sh(FILES).await, "", "{shell}: {name}");
        }
        let away = stand.sh(r#"ls -A "$HOME/away""#).await;
        assert_eq!(away, "", "{shell}");
    }
}

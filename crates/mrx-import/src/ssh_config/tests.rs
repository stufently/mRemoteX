//! Compares with the real `ssh`: `ssh -G` prints what counts for a name and connects to
//! nobody. It needs a name for the current user in `/etc/passwd`, and `$HOME` as its home.

mod ssh;

use ssh::{Folder, machine, ours, theirs};

#[test]
#[ignore = "needs tests/fixture"]
fn servers_get_what_ssh_uses() {
    let machine = machine();
    let folder = Folder::new(&machine);
    folder.write("1.conf", "User one\nHost web\n Port 1\n IdentityFile one\n");
    folder.write(
        "2.conf",
        "Host db\n User two\nMatch all\nIdentityFile two\n",
    );
    folder.write("a-b", "Host inner\n Port 7\nHost *\nUser ab\n");
    for (text, count) in [
        ("Host web\n Port 2222\nHost *\n Port 22\n User x\n", 1),
        ("Host *\n Port 22\nHost web\n Port 2222\n", 1),
        (
            "host=web\nPORT = 5\nuser\t=\t\"a\"\n\"HostName\" X.Example # c\n",
            1,
        ),
        (
            "Host w1 w2 !w2 *x\n Port 4\nHost w? !w1\n User q\nHost w2\n",
            2,
        ),
        ("Host web WEB\n HostName %h.Example\nHost WEB\n Port 9\n", 2),
        (
            "Host web\n User %u-%h-%n-%%-%d-%p\n HostName 192.0.2.1\n Port ssh\n",
            1,
        ),
        ("Host web\n User $a${HOME}\n", 1),
        ("Host \"a\" 'c' d\".\"e\n HostName x\n", 3),
        (
            "Host web # User no\n User \"it's\" #x\nHost # none\n Port 1\n",
            1,
        ),
        (
            "IdentityFile a\nHost web\n IdentityFile \"~/b c\"\n IdentityFile a\n",
            1,
        ),
        (
            "Host web\n IdentityFile \"C:\\\\Users\\a b\\\\key\"\nIdentityFile none\n",
            1,
        ),
        ("Host web\n IdentityFile C:\\Users\\a\\ b\\'c\n", 1),
        ("Host web db\nInclude @/*.conf\nUser last\nPort 6\n", 2),
        (
            "Host web\n Include @/a-b\n Port 8\nHost db\n User y\nHost inner\n",
            3,
        ),
        (
            "Include @/?.conf @/a-b @/none ~/.ssh/@/1.conf\nHost web\n",
            3,
        ),
        (
            "Include %d/.ssh/@/1.conf\nInclude ${HOME}/.ssh/@/2.conf\n",
            2,
        ),
        (
            "Host web\nMatch user nobody\n Port 7\n Include @/1.conf\nMatch ALL\n User z\n",
            1,
        ),
        (
            "Match !all\n Port 7\nHost web\r\n User z\r\nMatch \"all\" # x\nPort 3 \u{c}\n",
            1,
        ),
        (
            "Host web\n ProxyCommand nc \"%h\" %p\n SendEnv A B\n Port 3\n",
            1,
        ),
        ("Host web\n HostName fe80::A%%EthernetA\n", 1),
        ("Host web\n ProxyCommand none %h %p\n", 1),
        ("Host web\n ProxyCommand NONE \nProxyJump j\n", 1),
        ("Host web\n ProxyCommand = none # x\n", 1),
        ("Host web\n ProxyCommand \"none\"\n", 1),
        ("Host web\n ProxyCommand # x\n", 1),
        (
            "Host web\n ProxyJump none\nProxyJump j\nHost *\n ProxyCommand x\n",
            1,
        ),
        (
            "Host web\n ProxyJump none\nProxyCommand none\nProxyCommand x\n",
            1,
        ),
        (
            "Host web\n ProxyJump none\nHost *\n ProxyJump j\n ProxyCommand x\n",
            1,
        ),
        ("Host web\n ProxyJump none # x\n", 1),
        ("Host web\n HostName FE80::A\nHost ::1\n", 2),
        ("Host web\n User =x\nUser ==y\n", 1),
    ] {
        let file = folder.write("config", text);
        let ours = ours(&file, &machine).expect(text);
        assert_eq!(ours.len(), count, "{text}");
        for (name, answer) in ours {
            let theirs = theirs(&file, &name, !answer.keys.is_empty());
            assert_eq!(Some(answer), theirs, "{name} in {text}");
        }
    }
}

#[test]
#[ignore = "needs tests/fixture"]
fn ssh_refuses_what_is_damaged() {
    let machine = machine();
    let folder = Folder::new(&machine);
    folder.write("again", "Include @/again\n");
    for text in [
        "Host web\n User \"a\n",
        "Host web\n User a b\n",
        "Host web\n User \"\"\n",
        "Host web\n ForwardAgent\n",
        "Host web\n ProxyCommand sh -c \"x\n",
        "Host web\n ProxyJump # x\n",
        "Host web\nMatch user nobody\n Port 1 2\n",
        "Host web \"\"\n",
        "Host web\nMatch # all\n",
        "Host web\nInclude @/again\n",
    ] {
        let file = folder.write("config", text);
        assert_eq!(theirs(&file, "web", false), None, "{text}");
        assert!(ours(&file, &machine).is_none(), "{text}");
    }
}

/// Files out of random lines, the same ones each time.
#[test]
#[ignore = "needs tests/fixture"]
fn random_files_are_read_alike() {
    const LINES: [&str; 28] = [
        "Host a b",
        "Host b !a",
        "Host c a*",
        "Host * !c",
        "Host ?",
        "Host ab a?",
        "Match all",
        "Match user nobody",
        "Match host never",
        "Port 1",
        "Port=2",
        "User x%n",
        "User 'y'",
        "User \"z z\"",
        "HostName %h.one",
        "HostName two",
        "IdentityFile k1",
        "IdentityFile k2",
        "IdentityFile none",
        "# Host d",
        "Compression yes",
        "ProxyJump none",
        "ProxyJump j",
        "ProxyCommand none",
        "ProxyCommand none x",
        "Include @/first",
        "Include @/second",
        "Include @/f* @/s*",
    ];
    let machine = machine();
    let folder = Folder::new(&machine);
    let mut state = 1_u32;
    let mut random = |below: usize| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) as usize % below
    };
    let mut compared = 0;
    for _ in 0..150 {
        // The included files include nothing.
        let mut lines = |kinds: usize| -> String {
            let lines = (0..3 + random(12)).map(|_| LINES[random(kinds)]);
            lines.flat_map(|line| [line, "\n"]).collect()
        };
        folder.write("first", &lines(25));
        folder.write("second", &lines(25));
        let text = lines(28);
        let file = folder.write("config", &text);
        for (name, answer) in ours(&file, &machine).expect(&text) {
            let theirs = theirs(&file, &name, !answer.keys.is_empty());
            assert_eq!(Some(answer), theirs, "{name} in {text}");
            compared += 1;
        }
    }
    assert!(compared > 200, "{compared}");
}

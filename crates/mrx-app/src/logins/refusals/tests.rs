use mrx_core::{Command, LoginChange, Props, SecretKind};

use super::*;

fn run(document: &mut Document, command: Command) -> Option<NodeId> {
    document.apply(command, LoginChange::Allow).unwrap()
}

fn save(document: &mut Document, id: NodeId, password: &str) {
    let kind = SecretKind::Password;
    let value = Some(password.into());
    run(document, Command::SetSecret { id, kind, value });
}

/// A server with this password.
fn server(document: &mut Document, host: &str, password: &str) -> NodeId {
    let command = Command::AddServer {
        parent: None,
        name: host.into(),
        host: host.into(),
    };
    let id = run(document, command).unwrap();
    let props = Props {
        user: Some("admin".into()),
        ..Props::default()
    };
    run(document, Command::SetProps { id, props });
    save(document, id, password);
    id
}

#[test]
fn another_spelling_of_the_address_is_the_same_login() {
    for [one, other] in [
        ["web-01.example", "WEB-01.Example"],
        ["::1", "0:0:0:0:0:0:0:1"],
    ] {
        let mut document = Document::default();
        let first = server(&mut document, one, "s3cret");
        let second = server(&mut document, other, "s3cret");
        let mut refusals = Refusals::default();
        let verdict = refusals.verdict_for(first, &document);
        refusals.started(Who::Tab(1), first, &document, verdict.clone());
        verdict.refused();
        refusals.follow(&document);

        // The second one still has the password that was refused.
        save(&mut document, first, "0ther");
        refusals.follow(&document);
        let accounts = [first, second].map(|id| Target::of(&document, id).unwrap().account());
        for account in &accounts {
            assert!(!refusals.may_send_saved(account, &document), "{one}");
        }
        save(&mut document, second, "0ther");
        assert!(refusals.may_send_saved(&accounts[0], &document));
    }
}

#[test]
fn a_refusal_is_about_one_login_and_one_password() {
    let mut document = Document::default();
    let servers = ["web-01", "web-02"].map(|host| server(&mut document, host, "s3cret"));
    let mut refusals = Refusals::default();
    let refuse = |refusals: &mut Refusals, id, document: &Document| {
        let verdict = refusals.verdict_for(id, document);
        refusals.started(Who::Tab(1), id, document, verdict.clone());
        verdict.refused();
        refusals.follow(document);
    };
    // They wait for their turn while the first one logs in.
    let waits = |refusals: &mut Refusals, id, document: &Document| {
        let account = Target::of(document, id).unwrap().account();
        refusals.queue.want(Who::Tab(2), account);
    };
    let may_send = |refusals: &Refusals, document: &Document| {
        servers.map(|id| {
            let account = Target::of(document, id).unwrap().account();
            refusals.may_send_saved(&account, document)
        })
    };
    waits(&mut refusals, servers[0], &document);
    refuse(&mut refusals, servers[0], &document);
    assert_eq!(refusals.take_stopped(), [Who::Tab(2)]);
    assert_eq!(may_send(&refusals, &document), [false, true]);
    refuse(&mut refusals, servers[1], &document);
    assert_eq!(may_send(&refusals, &document), [false, false]);

    // Another password can be wrong, too, and that does not make the first one right.
    let before = refusals.verdict_for(servers[0], &document);
    refusals.started(Who::Tab(1), servers[0], &document, before.clone());
    save(&mut document, servers[0], "0ther");
    waits(&mut refusals, servers[0], &document);
    before.refused();
    refusals.follow(&document);
    assert_eq!(refusals.take_stopped(), [], "it has the new one");
    assert_eq!(may_send(&refusals, &document), [true, false]);
    refuse(&mut refusals, servers[0], &document);
    assert_eq!(may_send(&refusals, &document), [false, false]);
    save(&mut document, servers[0], "s3cret");
    assert_eq!(may_send(&refusals, &document), [false, false]);
}

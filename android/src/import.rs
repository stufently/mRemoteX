//! One-way projection. No command, secret, Windows path or host trust crosses into the phone.
use mrx_core::NodeKind;
use mrx_store::{
    Content, KeySlot, connections_from_json, read_header, unwrap_with_password, vault_from_json,
};
use serde_json::{Value, json};

pub fn profiles(bytes: &[u8], password: String) -> Option<Value> {
    let tree = if let Ok(file) = read_header(bytes) {
        let vault = file.expect(Content::Vault).ok()?;
        // Reserve headroom for the OS, UI and terminal history on a phone.
        if !matches!(vault.slot(), KeySlot::Argon2id{kdf,..} if kdf.m_kib<=262144) {
            return None;
        }
        let key = unwrap_with_password(vault.slot(), &password.into()).ok()?;
        vault_from_json(&vault.open(&key).ok()?).ok()?.0.tree
    } else {
        connections_from_json(bytes).ok()?
    };
    let mut list = Vec::new();
    for node in tree.nodes() {
        let NodeKind::Server { host, .. } = &node.kind else {
            continue;
        };
        let props = tree.resolve(node.id)?;
        let mut path = Vec::new();
        let mut parent = node.parent;
        while let Some(id) = parent {
            let folder = tree.get(id)?;
            path.push(folder.name.as_str());
            parent = folder.parent;
        }
        path.reverse();
        list.push(json!({"id":node.id,"name":node.name,"host":host,"user":props.user.value.unwrap_or_default(),
            "port":props.port.value,"folder":path.join(" / "),"keep":props.keepalive_secs.value}));
    }
    Some(json!({"profiles":list}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mrx_core::{Command, Document, LoginChange, Props, SecretKind};
    use mrx_store::{DataKey, Kdf, connections_to_json, seal, vault_to_json, wrap_with_password};

    #[test]
    fn no_secret_leaves_the_program() {
        let mut doc = Document::default();
        let mut apply = |cmd| doc.apply(cmd, LoginChange::Refuse).unwrap();
        let folder = apply(Command::AddFolder {
            parent: None,
            name: "Ops".into(),
        })
        .unwrap();
        let marker = "excluded-test-data";
        apply(Command::SetProps {
            id: folder,
            props: Props {
                port: Some(2222),
                user: Some("tester".into()),
                login_command: Some(marker.into()),
                ..Props::default()
            },
        });
        let id = apply(Command::AddServer {
            parent: Some(folder),
            name: "Lab".into(),
            host: "example.org".into(),
        })
        .unwrap();
        apply(Command::SetSecret {
            id,
            kind: SecretKind::Password,
            value: Some(marker.to_owned().into()),
        });
        let expected = json!({"profiles":[{"id":id,"name":"Lab","host":"example.org","folder":"Ops",
            "user":"tester","port":2222,"keep":mrx_core::DEFAULT_KEEPALIVE_SECS}]});
        let open = connections_to_json(&doc.tree).unwrap();
        assert!(profiles(&open, String::new()).unwrap() == expected);
        let key = DataKey::random().unwrap();
        let slot = wrap_with_password(&key, &marker.to_owned().into(), Kdf::MIN).unwrap();
        let plain = vault_to_json(&doc, &Default::default()).unwrap();
        let vault = seal(Content::Vault, &slot, &key, &plain).unwrap();
        assert!(profiles(&vault, marker.into()).unwrap() == expected);
        assert!(profiles(&vault, String::new()).is_none());
    }
}

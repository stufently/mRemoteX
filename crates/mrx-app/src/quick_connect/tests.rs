use super::*;

fn chosen(user: &str, key_file: &str, secret: &str) -> Option<Chosen> {
    Chosen::new(user, key_file, secret.into(), false)
}

#[test]
fn the_user_is_trimmed_but_not_the_secret() {
    let chosen = chosen(" admin\t", " ", " p ss ").unwrap();
    assert_eq!(chosen.user, "admin");
    let AuthMethod::Password(Some(password)) = chosen.auth() else {
        panic!("not a password");
    };
    assert_eq!(password.expose_secret(), " p ss ");
    assert!(self::chosen("  ", "", "secret").is_none());
}

#[test]
fn a_key_file_makes_the_secret_its_passphrase() {
    let key = |path: &str, secret: &str| {
        let AuthMethod::KeyFiles { paths, passphrase } =
            chosen("admin", path, secret).unwrap().auth()
        else {
            panic!("not a key");
        };
        let passphrase = passphrase.map(|secret| secret.expose_secret().to_owned());
        (paths, passphrase)
    };
    assert_eq!(key("a/id_ed25519", ""), (vec!["a/id_ed25519".into()], None));
    // "Copy as path" in the Windows Explorer adds the quotes.
    let quoted = key(" \"C:\\my keys\\id\" ", " phrase");
    let path = PathBuf::from("C:\\my keys\\id");
    assert_eq!(quoted, (vec![path], Some(" phrase".into())));
}

/// The server is asked first what it wants to know.
#[test]
fn an_empty_password_is_asked_for_later() {
    let auth = chosen("admin", "", "").unwrap().auth();
    assert!(matches!(auth, AuthMethod::Password(None)));
}

//! The connect form: what the user types and what becomes of it.

mod view;

use std::path::PathBuf;
use std::time::Duration;

use mrx_ssh::{AuthMethod, ConnectRequest, PtySize, Timeouts};
use secrecy::{ExposeSecret, SecretString};

pub use view::{Connect, ConnectForm, Target};

const DEFAULT_PORT: u16 = 22;
/// Until the settings have one.
const KEEPALIVE: Duration = Duration::from_secs(30);

/// The fields as they are. No `Debug`: one of them is a secret.
pub struct FormInput {
    pub host: String,
    pub port: String,
    pub user: String,
    pub key_path: String,
    pub secret: SecretString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FormError {
    HostEmpty,
    UserEmpty,
    BadPort,
    SecretOrKeyRequired,
}

/// With a key file the secret is its passphrase and may be empty. Without one it
/// is the password.
pub fn parse_form(
    input: &FormInput,
    size: PtySize,
    connect_limit: Duration,
) -> Result<ConnectRequest, FormError> {
    let host = input.host.trim();
    if host.is_empty() {
        return Err(FormError::HostEmpty);
    }
    let port = match input.port.trim() {
        "" => DEFAULT_PORT,
        port => match port.parse() {
            Ok(0) | Err(_) => return Err(FormError::BadPort),
            Ok(port) => port,
        },
    };
    let user = input.user.trim();
    if user.is_empty() {
        return Err(FormError::UserEmpty);
    }
    // "Copy as path" in the Windows Explorer puts the path in quotes.
    let key_path = input.key_path.trim().trim_matches('"');
    let secret = (!input.secret.expose_secret().is_empty()).then(|| input.secret.clone());
    let auth = if !key_path.is_empty() {
        AuthMethod::KeyFiles {
            paths: vec![PathBuf::from(key_path)],
            passphrase: secret,
        }
    } else {
        AuthMethod::Password(Some(secret.ok_or(FormError::SecretOrKeyRequired)?))
    };
    Ok(ConnectRequest {
        host: host.to_owned(),
        port,
        user: user.to_owned(),
        auth,
        size,
        timeouts: Timeouts {
            tcp: connect_limit,
            ..Timeouts::default()
        },
        keepalive: Some(KEEPALIVE),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(7);
    const SIZE: PtySize = PtySize {
        cols: 120,
        rows: 30,
    };

    fn input() -> FormInput {
        FormInput {
            host: "web-01".into(),
            port: String::new(),
            user: "admin".into(),
            key_path: String::new(),
            secret: "secret".into(),
        }
    }

    fn error(input: &FormInput) -> Option<FormError> {
        parse_form(input, SIZE, LIMIT).err()
    }

    fn request(input: &FormInput) -> ConnectRequest {
        // No `unwrap`: it needs `Debug`, which a request must not have.
        match parse_form(input, SIZE, LIMIT) {
            Ok(request) => request,
            Err(error) => panic!("refused: {error:?}"),
        }
    }

    #[test]
    fn form_defaults_port_to_22() {
        for (port, expected) in [("", 22), ("  ", 22), (" 2222 ", 2222), ("65535", 65535)] {
            let request = request(&FormInput {
                port: port.into(),
                ..input()
            });
            assert_eq!(request.keepalive, Some(Duration::from_secs(30)));
            assert_eq!(request.timeouts.tcp, LIMIT);
            assert_eq!(request.port, expected, "{port:?}");
            assert_eq!(request.size, SIZE);
        }
    }

    #[test]
    fn form_rejects_port_0_and_65536() {
        for port in ["0", "65536", "-1", "ssh"] {
            let input = FormInput {
                port: port.into(),
                ..input()
            };
            assert_eq!(error(&input), Some(FormError::BadPort), "{port:?}");
        }
    }

    #[test]
    fn form_trims_host_and_user_but_not_secret() {
        let request = request(&FormInput {
            host: " web-01\t".into(),
            user: " admin ".into(),
            secret: " p ss ".into(),
            ..input()
        });
        assert_eq!(request.host, "web-01");
        assert_eq!(request.user, "admin");
        let AuthMethod::Password(Some(password)) = request.auth else {
            panic!("not a password");
        };
        assert_eq!(password.expose_secret(), " p ss ");

        let host = FormInput {
            host: "  ".into(),
            ..input()
        };
        assert_eq!(error(&host), Some(FormError::HostEmpty));
        let user = FormInput {
            user: "  ".into(),
            ..input()
        };
        assert_eq!(error(&user), Some(FormError::UserEmpty));
    }

    #[test]
    fn form_chooses_key_or_password() {
        let key = |path: &str, secret: &str| {
            let request = request(&FormInput {
                key_path: path.into(),
                secret: secret.into(),
                ..input()
            });
            let AuthMethod::KeyFiles { paths, passphrase } = request.auth else {
                panic!("not a key");
            };
            let [path] = &paths[..] else {
                panic!("not one key");
            };
            let passphrase = passphrase.map(|secret| secret.expose_secret().to_owned());
            (path.to_str().unwrap().to_owned(), passphrase)
        };
        assert_eq!(key("a/id_ed25519", ""), ("a/id_ed25519".into(), None));
        // "Copy as path" in the Windows Explorer adds the quotes.
        let quoted = key(" \"C:\\my keys\\id\" ", " phrase");
        assert_eq!(quoted, ("C:\\my keys\\id".into(), Some(" phrase".into())));

        assert!(matches!(request(&input()).auth, AuthMethod::Password(_)));
        let nothing = FormInput {
            secret: "".into(),
            ..input()
        };
        assert_eq!(error(&nothing), Some(FormError::SecretOrKeyRequired));
    }
}

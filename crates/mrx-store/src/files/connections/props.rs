//! The own settings of a folder or a server.

use std::path::PathBuf;

use mrx_core::{AuthKind, Props, SecretId, SecretSource};
use serde::{Deserialize, Serialize};

/// No field: the value is inherited.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct PropsJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auth: Option<AuthJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key_files: Option<Vec<PathBuf>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<SecretJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    passphrase: Option<SecretJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    login_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keepalive_secs: Option<u32>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AuthJson {
    Password,
    KeyFile,
}

/// `"ask"` or `{"saved": "<id>"}`. The secret itself is in another file.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SecretJson {
    Ask,
    Saved(SecretId),
}

impl From<&Props> for PropsJson {
    fn from(own: &Props) -> Self {
        Self {
            port: own.port,
            user: own.user.clone(),
            auth: own.auth.map(|auth| match auth {
                AuthKind::Password => AuthJson::Password,
                AuthKind::KeyFile => AuthJson::KeyFile,
            }),
            key_files: own.key_files.clone(),
            password: own.password.map(SecretJson::from),
            passphrase: own.passphrase.map(SecretJson::from),
            login_command: own.login_command.clone(),
            keepalive_secs: own.keepalive_secs,
        }
    }
}

impl From<PropsJson> for Props {
    fn from(own: PropsJson) -> Self {
        Self {
            port: own.port,
            user: own.user,
            auth: own.auth.map(|auth| match auth {
                AuthJson::Password => AuthKind::Password,
                AuthJson::KeyFile => AuthKind::KeyFile,
            }),
            key_files: own.key_files,
            password: own.password.map(SecretSource::from),
            passphrase: own.passphrase.map(SecretSource::from),
            login_command: own.login_command,
            keepalive_secs: own.keepalive_secs,
        }
    }
}

impl From<SecretSource> for SecretJson {
    fn from(source: SecretSource) -> Self {
        match source {
            SecretSource::Ask => Self::Ask,
            SecretSource::Saved(id) => Self::Saved(id),
        }
    }
}

impl From<SecretJson> for SecretSource {
    fn from(source: SecretJson) -> Self {
        match source {
            SecretJson::Ask => Self::Ask,
            SecretJson::Saved(id) => Self::Saved(id),
        }
    }
}

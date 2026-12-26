//! Login with private keys.

use std::sync::Arc;

use russh::client::Handler;
use russh::keys::{HashAlg, PrivateKey, PrivateKeyWithHashAlg};
use russh::{MethodKind, MethodSet};

use super::{Login, Step, lost};
use crate::error::SshError;

impl<H: Handler> Login<'_, H> {
    /// Offers each key once. A server may want several of them.
    pub(super) async fn with_keys(&mut self, keys: Vec<Arc<PrivateKey>>) -> Result<Step, SshError> {
        let mut accepted = false;
        let mut left = MethodSet::empty();
        for key in keys {
            left = match self.send_key(key).await? {
                Step::Done => return Ok(Step::Done),
                Step::Refused(methods) => methods,
                Step::GoOn(methods) => {
                    accepted = true;
                    methods
                }
            };
            if !left.contains(&MethodKind::PublicKey) {
                break;
            }
        }
        Ok(match accepted {
            true => Step::GoOn(left),
            false => Step::Refused(left),
        })
    }

    async fn send_key(&mut self, key: Arc<PrivateKey>) -> Result<Step, SshError> {
        let hash = if key.algorithm().is_rsa() {
            // No answer about the algorithms: SHA-512 is what all but very
            // old servers accept.
            let best = self.server.best_supported_rsa_hash().await.map_err(lost)?;
            best.unwrap_or(Some(HashAlg::Sha512))
        } else {
            None
        };
        let key = PrivateKeyWithHashAlg::new(key, hash);
        let user = self.account.user.clone();
        let result = self.server.authenticate_publickey(user, key).await;
        self.check(result.map_err(lost)?)
    }
}

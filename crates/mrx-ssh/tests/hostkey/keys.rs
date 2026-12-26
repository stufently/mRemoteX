//! Keys for the tests.

use mrx_core::HostRecord;
use mrx_ssh::{HostId, HostKeyStatus};
use russh::keys::PublicKey;

// Throwaway keys made by ssh-keygen, with the fingerprints from "ssh-keygen -l".
pub const ED25519: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";
pub const ED25519_FINGERPRINT: &str = "SHA256:BNQLdgjpxpXe/WE93DdGoWhC29X1bTL4rw4/LtcxBHQ";
pub const OTHER_ED25519: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX";
pub const OTHER_ED25519_FINGERPRINT: &str = "SHA256:tvmHsRDeTdbHtXiijwPwB+3g1TjRQQCjjG1PobrQ9O8";
pub const RSA: &str = "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABAQDF8yfF+kcldHJWFMahMzC08qCnzVR2zXDTqwyIDWx4qj34UEX+5CNNzsf2VGOyhzJ66jQvoXi8W+5zi+kEqb9KvRrW1pMjSofio9M0o5L18Mmy661LRk4nigGkQsm2/89q3Wpjd9XShh2KiqbozPPBKWvvsYGtBoo/Jcnl19Ka/Lcx/ohdZRxrZMoJO4Wl+ZEYz03FeN0ZC9fk7TrD5Fem8uYaKyWnjdYye0U/nIQj0UsSS0qVuymuWpRrRTv/ki7vjXQUYcLvXHvZWmErbvuIBhcRJP93h0iFIzmdiuEKMF+NnmkagTRt2I4M6g4txsbo0x/6gJ95/DIFGHp1Ii/9";
pub const RSA_FINGERPRINT: &str = "SHA256:NwooignNQmo6oFBGLmS1TnV8Fpbmnk/cqcINkC6/GK8";
pub const ECDSA: &str = "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBOm09rb3nKgWJloNPRKpA8/qgl8DNSk9HxtMJnxACWS8OPATFrXJAiyRBAEE38Oq27AF5+5hsXebncy2T51lTgs=";
pub const ECDSA_FINGERPRINT: &str = "SHA256:q0L8uyA3XxVcVa/mkJW2enFCOzf8bAn8+cYJNXLSHrc";

pub fn key(openssh: &str) -> PublicKey {
    PublicKey::from_openssh(openssh).expect("test key")
}

/// The name has a character that the text form of a key does not allow.
pub fn key_that_does_not_read_back() -> PublicKey {
    let mut blob = Vec::new();
    for field in [b"odd_name@example.com".as_slice(), b"key".as_slice()] {
        blob.extend(u32::try_from(field.len()).unwrap().to_be_bytes());
        blob.extend(field);
    }
    PublicKey::from_bytes(&blob).expect("an opaque key")
}

pub fn web() -> HostId {
    HostId::new("web-01", 22)
}

pub fn record(host: &str, port: u16, key: &str) -> HostRecord {
    HostRecord {
        host: host.to_owned(),
        port,
        key: key.to_owned(),
    }
}

pub fn changed(old_fingerprint: &str) -> HostKeyStatus {
    HostKeyStatus::Changed {
        old_fingerprint: old_fingerprint.to_owned(),
    }
}

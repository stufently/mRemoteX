//! What the root of the file says: the version and the encryption.

use roxmltree::Node;

use super::OpenError;
use super::crypto::is_sealed;

/// More would take hours.
const ITERATIONS: std::ops::RangeInclusive<u32> = 1000..=1_000_000;

pub(super) struct Header {
    /// Two numbers: 2.10 is newer than 2.9.
    pub(super) version: (u32, u32),
    /// None: by a method that is not supported.
    pub(super) encryption: Option<Encryption>,
}

/// Says nothing about the password of the file.
pub(super) struct Encryption {
    pub(super) iterations: u32,
    /// A known text. A password that opens it is the right one.
    pub(super) proof: String,
}

pub(super) fn header(root: Node) -> Result<Header, OpenError> {
    let version = version(root).ok_or(OpenError::NotConfCons)?;
    let encryption = encryption(root).filter(|_| version >= (2, 6));
    Ok(Header {
        version,
        encryption,
    })
}

fn version(root: Node) -> Option<(u32, u32)> {
    let text = root.attribute("ConfVersion")?.trim();
    let (major, minor) = text.split_once(['.', ',']).unwrap_or((text, "0"));
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// What is missing has the value that mRemoteNG would take. But every version since 2.6
/// writes the proof, and without it no password could be told from a wrong one.
fn encryption(root: Node) -> Option<Encryption> {
    let text = |name, missing| root.attribute(name).unwrap_or(missing).trim();
    let is = |name, value: &'static str| text(name, value).eq_ignore_ascii_case(value);
    let iterations = text("KdfIterations", "1000").parse().ok()?;
    let proof = text("Protected", "").to_owned();
    let is_known = is("EncryptionEngine", "AES")
        && is("BlockCipherMode", "GCM")
        && ITERATIONS.contains(&iterations)
        && is_sealed(&proof);
    is_known.then_some(Encryption { iterations, proof })
}

pub(super) fn is_true(node: Node, name: &str) -> bool {
    let value = node.attribute(name).unwrap_or_default();
    value.trim().eq_ignore_ascii_case("true")
}

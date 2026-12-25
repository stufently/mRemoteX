"""The texts in licenses/, for third-party-licenses.py."""

import hashlib
import tomllib

from license_common import ROOT, TARGET, fail

# Texts for crates whose package lacks them: <crate>-<version>.txt is the license,
# <crate>-<version>.NOTICE.txt a notice next to it, <crate>-<version>.<name> a file that the
# sources point to. The version makes sure that somebody looks again after an update.
ADDED = ROOT / "licenses"

# With +crt-static the C runtime of Microsoft is a part of the exe.
RUNTIME_FILE = "microsoft-c-runtime.html"

# The SHA-256 of every file in licenses/, so that none is cut or changed unseen. The files
# with an address are copied from there byte for byte.
PINNED = {
    # github.com/AccessKit/accesskit, LICENSE-APACHE at a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969
    "accesskit-0.24.1.LICENSE-APACHE":
        "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a",
    # github.com/AccessKit/accesskit, LICENSE-MIT at a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969
    "accesskit-0.24.1.LICENSE-MIT":
        "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3",
    # github.com/AccessKit/accesskit, LICENSE.chromium at a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969
    "accesskit-0.24.1.LICENSE.chromium":
        "845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308",
    # github.com/AccessKit/accesskit, LICENSE-APACHE at c88605b96d04431f9c3c792464a0f2f253480e94
    "accesskit_consumer-0.38.0.LICENSE-APACHE":
        "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a",
    # github.com/AccessKit/accesskit, LICENSE-MIT at c88605b96d04431f9c3c792464a0f2f253480e94
    "accesskit_consumer-0.38.0.LICENSE-MIT":
        "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3",
    # github.com/AccessKit/accesskit, LICENSE.chromium at c88605b96d04431f9c3c792464a0f2f253480e94
    "accesskit_consumer-0.38.0.LICENSE.chromium":
        "845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308",
    # github.com/AccessKit/accesskit, LICENSE-APACHE at c88605b96d04431f9c3c792464a0f2f253480e94
    "accesskit_windows-0.34.0.LICENSE-APACHE":
        "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a",
    # github.com/AccessKit/accesskit, LICENSE-MIT at c88605b96d04431f9c3c792464a0f2f253480e94
    "accesskit_windows-0.34.0.LICENSE-MIT":
        "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3",
    # github.com/AccessKit/accesskit, LICENSE.chromium at c88605b96d04431f9c3c792464a0f2f253480e94
    "accesskit_windows-0.34.0.LICENSE.chromium":
        "845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308",
    "aws-lc-rs-1.20.0.NOTICE.txt":
        "38959e06d4e48e85ff548e145c944ea8094d227d8ce7fb8cdba0de478de128a5",
    "aws-lc-sys-0.48.0.NOTICE.txt":
        "2ee0ea477fa1b4ff8d8c5a07855c734adcde9db6d95a24ed38651a29fa2f6349",
    # github.com/dtolnay/thiserror, LICENSE-APACHE at 2.0.3
    "derive_more-2.1.1.LICENSE-APACHE":
        "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a",
    # github.com/dtolnay/thiserror, LICENSE-MIT at 2.0.3
    "derive_more-2.1.1.LICENSE-MIT":
        "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3",
    # github.com/servo/html5ever, COPYRIGHT at 28f2d2f3ba4c2dd96da0bafe4c935cc4dd65f7a1
    "html5ever-0.27.0.COPYRIGHT":
        "c6b91503fc0a9852e688b56eef715dba9a1ab4b074e86875af2471ce0163b2e5",
    # github.com/servo/html5ever, COPYRIGHT at 9089fc7ad88aa2021a9e1222769a80d0976736bc
    "markup5ever-0.12.1.COPYRIGHT":
        "c6b91503fc0a9852e688b56eef715dba9a1ab4b074e86875af2471ce0163b2e5",
    # github.com/servo/html5ever, COPYRIGHT at 28f2d2f3ba4c2dd96da0bafe4c935cc4dd65f7a1
    "markup5ever_rcdom-0.3.0.COPYRIGHT":
        "c6b91503fc0a9852e688b56eef715dba9a1ab4b074e86875af2471ce0163b2e5",
    "microsoft-c-runtime.html":
        "973cdece66ea69348997ae5810caf2cf8f0b590be34a89652a2ef4bb35d4f62e",
    "read-fonts-0.41.0.NOTICE.txt":
        "6ad2c8a8f6acfda312eebe0cf7c8670dd88d4e9f6f0acb34e4f0a888d0cef828",
    "resvg-0.49.0.NOTICE.txt":
        "dfc1d59cc47181de1710e2933cfdd51085157346e6a6584b8b67ea0298c4ef4b",
    # github.com/rust-scraper/ego-tree, LICENSE at v0.6.2
    "roxmltree-0.21.3.NOTICE.txt":
        "89330566bd22652fe92a5e0c577e92ee873850b7cd057a8ea30650dc2f6db7cf",
    "rust-i18n-macro-4.2.4.txt":
        "d6fde6c28ecbccfc7f6d97c0badbb14bbea2cc8f5e81a8c1537204bdfed9a6d5",
    "rust-i18n-support-4.2.4.txt":
        "d6fde6c28ecbccfc7f6d97c0badbb14bbea2cc8f5e81a8c1537204bdfed9a6d5",
    # The package has no license file and its repository cannot be read, so the copyright
    # line is not known. This file names the authors from the manifest instead.
    "seahash-4.1.0.txt":
        "324db45ca7d9f5135a3f86847030667f5d3b30c9aaa2d13b306d50d1fd3aed57",
    "skrifa-0.44.0.NOTICE.txt":
        "487cc9d969f9bbaf1c8bdafa339070bf3f3c20566a78461410e3ef7a5a4eaae2",
    "taffy-0.16.1.txt":
        "f97daf1a0124413dccf399a4e6626b4b74acd05282f80b6d64ac82225650b77a",
    # github.com/Lokathor/wide, LICENSE-ZLIB.md at v0.7.24
    "tiny-skia-0.12.0.NOTICE.txt":
        "c43b9a9b1387ed53d2c49263838261129a010e280e3a174a792242c3e2c98db9",
    # github.com/uuid-rs/uuid, COPYRIGHT at 168eb39ed1e20b7d5c45c2e1ee4570015d6e11ca
    "uuid-1.30.0.COPYRIGHT":
        "b4b2c0de2a05de3372d5c828128413ce82bb7dba2272487b7729f09cc3d3519d",
    # github.com/servo/html5ever, COPYRIGHT at 17f3d6356a9f50aa6c35272c99c15db1c8c2ef6e
    "xml5ever-0.18.1.COPYRIGHT":
        "c6b91503fc0a9852e688b56eef715dba9a1ab4b074e86875af2471ce0163b2e5",
}


def added_files():
    """The files in licenses/ by name, after a check that they are the pinned ones."""
    added = {path.name: path.read_bytes() for path in ADDED.iterdir()}
    if difference := PINNED.keys() ^ added.keys():
        fail(f"PINNED in scripts/license_files.py and licenses/ differ in {sorted(difference)}")
    for name, data in added.items():
        if hashlib.sha256(data).hexdigest() != PINNED[name]:
            fail(f"licenses/{name} was changed: read it, then update its SHA-256 in PINNED")
    return {name: data.decode("utf-8") for name, data in added.items()}


def microsoft_runtime(added):
    """The section about the C runtime of Microsoft, if the exe has it inside."""
    config = tomllib.loads((ROOT / ".cargo/config.toml").read_text("utf-8"))
    flags = config.get("target", {}).get(TARGET, {}).get("rustflags", [])
    if "+crt-static" not in str(flags):
        return ""
    text = added.pop(RUNTIME_FILE, None)
    if not text:
        fail(f"the exe has the C runtime of Microsoft inside, but there is no licenses/{RUNTIME_FILE}")
    return text

#!/usr/bin/env python3
"""Writes the licenses of everything inside mRemoteX.exe into one HTML file.

Usage: third-party-licenses.py CARGO_ABOUT OUTPUT.html

cargo-about finds the crates of the Windows build and the texts of their
licenses. It is silent about what it did not find, so this script adds the
notices that it misses and fails if a license still has no text.
"""

import hashlib
import html
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

import source_notices

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = "crates/mrx-app/Cargo.toml"
TARGET = "x86_64-pc-windows-msvc"

# Texts for crates whose package lacks them: <crate>-<version>.txt is the license,
# <crate>-<version>.NOTICE.txt a notice next to it, <crate>-<version>.<name> a file that the
# sources point to. The version makes sure that somebody looks again after an update.
ADDED = ROOT / "licenses"

# The canonical text of any other license has a blank instead of the copyright line.
COMPLETE_WITHOUT_CRATE_TEXT = {"Apache-2.0"}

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

MIT_START = "Permission is hereby granted"
MIT_END = "DEALINGS IN THE SOFTWARE."
# The icons inside the exe are not a crate of their own. This crate brings them with
# their licenses: ISC for Lucide and MIT for the part of it that comes from Feather.
ICONS_CRATE = "gpui-kit-assets"
ICONS_SENTENCES = (
    "Lucide Icons and Contributors",
    "Permission to use, copy, modify, and/or distribute this software for any purpose",
    'THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES',
    "derived from the Feather project",
    "Cole Bemis",
)

# With +crt-static the C runtime of Microsoft is a part of the exe.
RUNTIME_FILE = "microsoft-c-runtime.html"

# The Independent JPEG Group asks for this sentence, see the notice of the crate image.
IJG_SENTENCE = "This software is based in part on the work of the Independent JPEG Group."

NOTICE_NAME = re.compile(
    r"licen[sc]e|copying|copyright|notice|authors|credits|patents|third.?party|^ofl", re.I
)
# Files that have such a name but are code, data or pictures.
NOT_A_NOTICE = {
    ".bin", ".c", ".cc", ".css", ".go", ".h", ".js", ".json", ".lib", ".pl", ".png",
    ".py", ".rs", ".sh", ".snap", ".svg", ".toml", ".ts", ".yaml", ".yml",
}  # fmt: skip
# Not compiled into the exe.
UNUSED_DIRECTORY = re.compile(r"^(.*[-_])?(tests?|examples?|bench(es)?|fuzz)$", re.I)
# The other half of "MIT OR Apache-2.0", when the first half is already there.
ALTERNATIVE_NAME = re.compile(
    r"^(unlicense|licen[sc]e[-_.]?(mit|apache.*|zlib|boost|bsd|0bsd|cc0))(\.(md|txt))?$", re.I
)


def fail(message):
    sys.exit(f"error: {message}")


def output_of(*command):
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8")
    if result.returncode != 0:
        fail(f"{Path(command[0]).name} failed, see above")
    return result.stdout


def normalized(text):
    return " ".join(text.split())


def mit_text():
    """The MIT license without its copyright line, from our own file LICENSE."""
    text = (ROOT / "LICENSE").read_text("utf-8").strip()
    if MIT_START not in text or not normalized(text).endswith(MIT_END):
        fail("LICENSE is not the MIT license")
    return text[text.index(MIT_START) :]


def mit_body():
    return normalized(mit_text())


def added_files():
    """The files in licenses/ by name, after a check that they are the pinned ones."""
    added = {path.name: path.read_bytes() for path in ADDED.iterdir()}
    if difference := PINNED.keys() ^ added.keys():
        fail(f"PINNED and licenses/ differ in {sorted(difference)}")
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


def check_icons(crates, texts):
    if not any(name == ICONS_CRATE for name, _ in crates):
        fail(f"{ICONS_CRATE} is gone: where do the icons come from now?")
    parts = (*ICONS_SENTENCES, mit_body())
    if not any(all(part in text for part in parts) for text in texts):
        fail(f"no license text of the Lucide and Feather icons in {ICONS_CRATE}")


def check_accepted():
    """about.toml, deny.toml and reviewed_sources.py must allow the same licenses."""
    about = tomllib.loads((ROOT / "about.toml").read_text("utf-8"))
    deny = tomllib.loads((ROOT / "deny.toml").read_text("utf-8"))
    difference = set(about["accepted"]) ^ set(deny["licenses"]["allow"])
    if difference:
        fail(f"about.toml and deny.toml differ in {sorted(difference)}")
    difference = source_notices.ACCEPTED_SPDX ^ set(deny["licenses"]["allow"])
    if difference:
        fail(f"ACCEPTED_SPDX in reviewed_sources.py and deny.toml differ in {sorted(difference)}")


def check_complete(crates):
    """Cargo itself must not know a crate that cargo-about left out."""
    tree = output_of(
        "cargo", "tree", "--locked", "--manifest-path", MANIFEST, "--target", TARGET,
        "--edges", "normal", "--prefix", "none", "--format", "{p}",
    )  # fmt: skip
    expected = set()
    for line in filter(None, tree.splitlines()):
        name, version, *rest = line.split()
        if not any(part.startswith(f"({ROOT}") for part in rest):
            expected.add((name, version.removeprefix("v")))
    missing = expected - set(crates)
    if not expected or missing:
        fail(f"cargo-about left out {sorted(missing) or 'everything'}")


def files_in(package):
    for path in sorted(package.rglob("*")):
        inside = path.relative_to(package)
        if path.is_file() and not any(UNUSED_DIRECTORY.match(part) for part in inside.parts[:-1]):
            yield path


def notices_in(package, files):
    for path in files:
        if NOTICE_NAME.search(path.name) and path.suffix.lower() not in NOT_A_NOTICE:
            yield path.relative_to(package).as_posix(), path.read_text("utf-8", errors="replace")


def standard_library():
    """The notices that Rust ships for its standard library, a part of every exe."""
    sysroot = Path(output_of("rustc", "--print", "sysroot").strip())
    page = (sysroot / "share/doc/rust/COPYRIGHT-library.html").read_text("utf-8")
    body = re.search(r"<body>(.*)</body>", page, re.S)
    # The sources that are copied from Rust need these two licenses, see source_notices.py.
    parts = ("Copyright", mit_body(), "Apache License")
    if not body or not all(part in normalized(html.unescape(body[1])) for part in parts):
        fail("the notices of the Rust standard library were not understood")
    return body[1]


def collect(data):
    """Returns the crates, the license texts, the further notices and the Microsoft section."""
    crates = {}
    for entry in data["crates"]:
        package = entry["package"]
        crates[package["name"], package["version"]] = {
            "root": Path(package["manifest_path"]).parent,
            "expression": entry["license"],
            "used": set(),
            "incomplete": set(),
        }

    texts = {}  # normalized text: (text, licenses, crates)
    for entry in data["licenses"]:
        users = {(user["crate"]["name"], user["crate"]["version"]) for user in entry["used_by"]}
        for user in users:
            crates[user]["used"].add(entry["id"])
        if not entry["source_path"] and entry["id"] not in COMPLETE_WITHOUT_CRATE_TEXT:
            for user in users:
                crates[user]["incomplete"].add(entry["id"])
            continue
        text = texts.setdefault(normalized(entry["text"]), (entry["text"], set(), set()))
        text[1].add(entry["id"])
        text[2].update(users)

    notices = {}  # normalized text: (text, [(crate, file)])
    added = added_files()
    for crate, info in sorted(crates.items()):
        if not info["used"]:
            fail(f"no license was found for {crate}")
        prefix = f"{crate[0]}-{crate[1]}."
        own = {name.removeprefix(prefix): added.pop(name) for name in list(added) if name.startswith(prefix)}
        license_text = own.get("txt")
        # No other license was needed here yet.
        if license_text and info["incomplete"] != {"MIT"}:
            fail(f"licenses/{prefix}txt: {crate} lacks {sorted(info['incomplete'])}, not MIT")
        for text in own.values():
            notices.setdefault(normalized(text), (text, []))[1].append((crate, "added by mRemoteX"))
        if info["incomplete"] and not license_text:
            fail(f"no text of {sorted(info['incomplete'])} for {crate}: see about.toml and licenses/")
        files = list(files_in(info["root"]))
        license_files = list(notices_in(info["root"], files))
        for name, text in license_files:
            if not ALTERNATIVE_NAME.match(name) and normalized(text) not in texts:
                notices.setdefault(normalized(text), (text, []))[1].append((crate, name))
        license_files += [("" if name in ("txt", "NOTICE.txt") else name, text) for name, text in own.items()]
        for name, text in source_notices.notices(crate, info["root"], files, license_files, mit_text()):
            notices.setdefault(normalized(text), (text, []))[1].append((crate, name))
    source_notices.check_known(crates)
    runtime = microsoft_runtime(added)
    check_icons(crates, [*texts, *notices])
    if added:
        fail(f"no crate for {sorted(added)} in licenses/: was it updated?")
    return crates, list(texts.values()), list(notices.values()), runtime


def link(crate):
    name, version = crate
    return f'<a href="https://crates.io/crates/{name}/{version}">{name} {version}</a>'


def render(crates, texts, notices, runtime):
    page = [
        '<!DOCTYPE html>\n<html lang="en">\n<head>\n<meta charset="utf-8">',
        "<title>mRemoteX: third-party licenses</title>",
        "<style>body { font-family: sans-serif; max-width: 60em; margin: 1em auto; padding: 0 1em }",
        "pre { white-space: pre-wrap; background: #f4f4f4; padding: 1em }</style>",
        "</head>\n<body>\n<h1>mRemoteX: third-party licenses</h1>",
        "<p>mRemoteX itself has the MIT license, see the file LICENSE. mRemoteX.exe is built "
        "from it, the crates below, the Lucide icons and the Rust standard library.</p>",
        f"<p>{IJG_SENTENCE}</p>",
        '<ul><li><a href="#crates">Crates</a></li><li><a href="#texts">License texts</a></li>'
        '<li><a href="#notices">Further notices</a></li>'
        '<li><a href="#rust">Rust standard library</a></li></ul>',
    ]
    if runtime:
        page.append(f'<h2 id="microsoft">Microsoft C runtime</h2>\n{runtime}')
    mpl = sorted(crate for crate, info in crates.items() if "MPL-2.0" in info["used"])
    if mpl:
        page.append(
            "<h2>Source code under the Mozilla Public License 2.0</h2>\n<p>These crates are used "
            "without changes. Their source code is available at no charge:</p>\n<ul>"
        )
        for name, version in mpl:
            source = f"https://static.crates.io/crates/{name}/{name}-{version}.crate"
            page.append(
                f'<li>{link((name, version))}, source code: <a href="{source}">{source}</a> '
                "(a .tar.gz archive)</li>"
            )
        page.append("</ul>")

    page.append(
        '<h2 id="crates">Crates</h2>\n<table>\n'
        "<tr><th>Crate</th><th>Its license</th><th>Used under</th></tr>"
    )
    for crate, info in sorted(crates.items()):
        used = html.escape(", ".join(sorted(info["used"])))
        page.append(
            f"<tr><td>{link(crate)}</td><td>{html.escape(info['expression'])}</td><td>{used}</td></tr>"
        )
    page.append('</table>\n<h2 id="texts">License texts</h2>')
    for text, licenses, users in sorted(texts, key=lambda entry: (sorted(entry[1]), sorted(entry[2]))):
        page.append(f"<h3>{html.escape(', '.join(sorted(licenses)))}</h3>")
        page.append(f"<p>For {', '.join(link(user) for user in sorted(users))}</p>")
        page.append(f"<pre>{html.escape(text)}</pre>")
    page.append('<h2 id="notices">Further notices</h2>')
    for text, sources in notices:
        names = ", ".join(f"{link(crate)}: {html.escape(name)}" for crate, name in sources)
        page.append(f"<h3>{names}</h3>\n<pre>{html.escape(text)}</pre>")
    page.append(f'<div id="rust">{standard_library()}</div>\n</body>\n</html>\n')
    return "\n".join(page)


def main():
    if len(sys.argv) != 3:
        fail(__doc__)
    check_accepted()
    data = json.loads(
        output_of(
            sys.argv[1], "generate", "--locked", "--fail", "--format", "json",
            "--config", "about.toml", "--manifest-path", MANIFEST,
        )  # fmt: skip
    )
    try:
        crates, texts, notices, runtime = collect(data)
    except source_notices.UnknownNotice as problem:
        fail(problem)
    check_complete(crates)
    Path(sys.argv[2]).write_text(render(crates, texts, notices, runtime), "utf-8")
    print(f"{len(crates)} crates, {len(texts)} license texts, {len(notices)} further notices")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Writes the licenses of everything inside mRemoteX.exe into one HTML file.

Usage: third-party-licenses.py CARGO_ABOUT OUTPUT.html

cargo-about finds the crates of the Windows build and the texts of their
licenses. It is silent about what it did not find, so this script adds the
notices that it misses and fails if a license still has no text.
"""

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
# <crate>-<version>.NOTICE.txt a notice next to it. The version makes sure that
# somebody looks again after an update.
ADDED = ROOT / "licenses"

# The canonical text of any other license has a blank instead of the copyright line.
COMPLETE_WITHOUT_CRATE_TEXT = {"Apache-2.0"}

# The notices that must be there, with the last sentence of each license text in them. It
# shows that the file was not cut off. The last one is the end of the file.
REQUIRED_NOTICES = {
    "aws-lc-rs-1.20.0": ("Amazon.com, Inc. or its affiliates. All Rights Reserved.", "Copyright Brian Smith"),
    "aws-lc-sys-0.48.0": ("Copyright Amazon.com, Inc. or its affiliates. All Rights Reserved.",),
    "read-fonts-0.41.0": ("and the license of Adobe are in the notice of skrifa.",),
    "resvg-0.49.0": ("EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.",),
    "skrifa-0.44.0": ("--- end of FTL.TXT ---", "Copyright 2007-2014 Adobe", "and you accept them fully."),
}

MIT_START = "Permission is hereby granted"
MIT_END = "DEALINGS IN THE SOFTWARE."
# The package has no license file and its repository cannot be read, so the copyright
# line is not known. licenses/ names the authors from the manifest instead.
NO_COPYRIGHT_LINE = {("seahash", "4.1.0")}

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
RUNTIME_SENTENCES = (
    "Owner: Microsoft Corporation.",
    "These parts are not under the MIT license of mRemoteX.",
    "libcmt.lib",
    "libvcruntime.lib",
    "libucrt.lib",
    'href="https://aka.ms/VisualStudioLicenses"',
    'href="https://learn.microsoft.com/en-us/legal/windows-sdk/license"',
)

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


def require(sentences, text, what):
    missing = [sentence for sentence in sentences if sentence not in normalized(text)]
    if missing:
        fail(f"{what} does not say {missing}")


def mit_text():
    """The MIT license without its copyright line, from our own file LICENSE."""
    text = (ROOT / "LICENSE").read_text("utf-8").strip()
    if MIT_START not in text or not normalized(text).endswith(MIT_END):
        fail("LICENSE is not the MIT license")
    return text[text.index(MIT_START) :]


def mit_body():
    return normalized(mit_text())


def check_mit(crate, text, what):
    if mit_body() not in normalized(text):
        fail(f"{what} does not have the whole MIT license")
    if crate not in NO_COPYRIGHT_LINE and not re.search(
        r"^Copyright .*\w", text.split(MIT_START)[0], re.M
    ):
        fail(f"{what} has no copyright line")


def check_notice(path):
    text = path.read_text("utf-8")
    sentences = REQUIRED_NOTICES[path.name.removesuffix(".NOTICE.txt")]
    require(("Copyright", *sentences), text, f"licenses/{path.name}")
    if not normalized(text).endswith(sentences[-1]):
        fail(f"licenses/{path.name} does not end with {sentences[-1]!r}")


def microsoft_runtime(added):
    """The section about the C runtime of Microsoft, if the exe has it inside."""
    config = tomllib.loads((ROOT / ".cargo/config.toml").read_text("utf-8"))
    flags = config.get("target", {}).get(TARGET, {}).get("rustflags", [])
    if "+crt-static" not in str(flags):
        return ""
    path = added.pop(RUNTIME_FILE, None)
    if not path:
        fail(f"the exe has the C runtime of Microsoft inside, but there is no licenses/{RUNTIME_FILE}")
    text = path.read_text("utf-8")
    require(RUNTIME_SENTENCES, text, f"licenses/{RUNTIME_FILE}")
    return text


def check_icons(crates, texts):
    if not any(name == ICONS_CRATE for name, _ in crates):
        fail(f"{ICONS_CRATE} is gone: where do the icons come from now?")
    parts = (*ICONS_SENTENCES, mit_body())
    if not any(all(part in text for part in parts) for text in texts):
        fail(f"no license text of the Lucide and Feather icons in {ICONS_CRATE}")


def check_accepted():
    """about.toml and deny.toml must allow the same licenses."""
    about = tomllib.loads((ROOT / "about.toml").read_text("utf-8"))
    deny = tomllib.loads((ROOT / "deny.toml").read_text("utf-8"))
    difference = set(about["accepted"]) ^ set(deny["licenses"]["allow"])
    if difference:
        fail(f"about.toml and deny.toml differ in {sorted(difference)}")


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
    if not body or "Copyright" not in body[1]:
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
    added = {path.name: path for path in ADDED.iterdir()}
    difference = {f"{name}.NOTICE.txt" for name in REQUIRED_NOTICES} ^ {
        name for name in added if name.endswith(".NOTICE.txt")
    }
    if difference:
        fail(f"REQUIRED_NOTICES and licenses/ differ in {sorted(difference)}")
    for crate, info in sorted(crates.items()):
        if not info["used"]:
            fail(f"no license was found for {crate}")
        license_text = added.pop(f"{crate[0]}-{crate[1]}.txt", None)
        notice = added.pop(f"{crate[0]}-{crate[1]}.NOTICE.txt", None)
        if license_text:
            # No other license was needed here yet.
            if info["incomplete"] != {"MIT"}:
                fail(f"licenses/{license_text.name}: {crate} lacks {sorted(info['incomplete'])}, not MIT")
            check_mit(crate, license_text.read_text("utf-8"), f"licenses/{license_text.name}")
        if notice:
            check_notice(notice)
        for extra in filter(None, (license_text, notice)):
            text = extra.read_text("utf-8")
            notices.setdefault(normalized(text), (text, []))[1].append((crate, "added by mRemoteX"))
        if info["incomplete"] and not license_text:
            fail(f"no text of {sorted(info['incomplete'])} for {crate}: see about.toml and licenses/")
        files = list(files_in(info["root"]))
        license_files = list(notices_in(info["root"], files))
        for name, text in license_files:
            if not ALTERNATIVE_NAME.match(name) and normalized(text) not in texts:
                notices.setdefault(normalized(text), (text, []))[1].append((crate, name))
        own = [text for _, text in license_files]
        for name, text in source_notices.notices(crate, info["root"], files, own, mit_text()):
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

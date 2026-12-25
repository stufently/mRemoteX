#!/usr/bin/env python3
"""Writes the licenses of everything inside mRemoteX.exe into one HTML file.

Usage: third-party-licenses.py CARGO_ABOUT OUTPUT.html

cargo-about finds the crates of the Windows build and the texts of their
licenses. It is silent about what it did not find, so this script adds the
notices that it misses and fails if a license still has no text.
"""

import json
import re
import sys
import tomllib
from pathlib import Path

import source_notices
from license_common import ROOT, TARGET, fail, mit_body, mit_text, normalized, output_of
from license_files import added_files, microsoft_runtime
from license_page import render

MANIFEST = "crates/mrx-app/Cargo.toml"

# The canonical text of any other license has a blank instead of the copyright line.
COMPLETE_WITHOUT_CRATE_TEXT = {"Apache-2.0"}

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

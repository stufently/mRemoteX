"""Finds license texts inside the source files of a crate.

Some files come from other projects and have their own license in a comment, which
no license file repeats. Every such text must be known here: it is printed, or there
is a reason why not. An unknown one stops the build: read it, then add it.
"""

import re
from fnmatch import fnmatch

SOURCE = {
    ".rs", ".c", ".cc", ".cpp", ".h", ".hpp", ".inc", ".s", ".asm", ".hlsl", ".wgsl", ".glsl",
}  # fmt: skip
LICENSE_TEXT = re.compile(
    r"Redistribution and use in source and binary|Permission is hereby granted"
    r"|Permission to (use, )?copy, modify|Independent JPEG Group|provided 'as-is'"
    r"|GNU (Lesser |Library |Affero )?General Public|Mozilla Public License",
    re.I,
)
# A quick look before the search above, which needs the text without line breaks.
MAYBE = re.compile(rb"permission|redistribution|jpeg|provided|public", re.I)
COMMENT_SIGNS = re.compile(r"^[\s/*#;!]+", re.M)

# Crate and version: the files whose license text is printed. The version makes sure
# that somebody looks again after an update. The terms of the Independent JPEG Group, W3C,
# Sun (libm, crypto-primes) and NeuQuant (color_quant) were read and accepted: they only ask
# to keep the notice. They are not in about.toml because cargo-about does not see them.
PRINTED = {
    # Used under its BSD license and not under the GPL, as LICENSE of the crate says.
    ("aws-lc-sys", "0.48.0"): ["aws-lc/third_party/jitterentropy/*"],
    ("color_quant", "1.1.0"): ["src/lib.rs"],
    ("crypto-primes", "0.7.2"): ["src/hazmat/libm.rs"],
    # The names of the cursors come from a W3C document.
    ("cursor-icon", "1.2.0"): ["src/lib.rs"],
    ("futures-channel", "0.3.34"): ["src/mpsc/queue.rs"],
    ("image", "0.25.10"): ["src/codecs/jpeg/transform.rs"],
    ("libm", "0.2.16"): ["src/math/*"],
    ("schemars", "1.2.3"): ["src/_private/regex_syntax.rs"],
    ("sha1_smol", "1.0.1"): ["src/simd.rs"],
}
NOT_PRINTED = {
    ("encoding_rs", "0.8.44"): {
        "src/data.rs": "the text of LICENSE-WHATWG, which is printed",
        "src/lib.rs": "the same",
    },
    ("pxfm", "0.2.3"): {
        "src/bessel/j1f_coeffs.rs": "only the license of pxfm, a later (c) is code and not a copyright",
    },
    ("qoi", "0.4.1"): {"ext/qoi/*": "the C original, not compiled"},
}
# Files that only name the license. The search does not find these: they come from
# reading the comments about the origin of code.
SHORT = {
    ("aws-lc-sys", "0.48.0"): {
        "aws-lc/third_party/jitterentropy/jitterentropy-library/src/jitterentropy-gcd.c": [
            "Joshua E. Hill",
        ],
    },
    ("gpui", "0.3.0"): {"src/platform.rs": ["Copyright (c) Microsoft Corporation."]},
    ("gpui_renderer_d3d11", "0.3.0"): {
        "src/shaders.hlsl": ["Copyright (c) 2017 Eric Lengyel.", "Copyright (c) Microsoft Corporation."],
    },
    ("libm", "0.2.16"): {"src/math/cbrt.rs": ["Alexei Sibidanov."]},
}


class UnknownNotice(Exception):
    pass


def plain(text):
    return " ".join(COMMENT_SIGNS.sub("", text).split())


def comments(source):
    """The comments of a file. Blank lines do not end one, documentation does."""
    lines, inside = [], False
    for line in [*source.splitlines(), "end"]:
        start = line.strip()
        if inside or start.startswith("/*"):
            lines.append(re.sub(r"^\s*(/\*+|\*(?!/))? ?|\s*\*+/\s*$", "", line))
            inside = "*/" not in line
        elif re.match(r"//(?![/!])|;|#+( |$)", start):
            lines.append(re.sub(r"^\s*(//|;+|#+) ?", "", line))
        elif start:
            if any(lines):
                yield "\n".join(lines).strip("\n")
            lines = []
        else:
            lines.append("")


def holder(line):
    """What is left of a copyright line without the word itself, the years and the rest."""
    line = re.sub(
        r"\bcopyright\b|\(c\)|©|\ball rights reserved\b|\b(\d{1,2}/)?\d{4}\b", " ", line, flags=re.I
    )
    return " ".join(line.split()).strip(" .,-")


def repeats(comment, license_files):
    """Whether the comment is only the license of the crate itself: the same text, with
    nothing before it but the copyright line of a holder that the license files name."""
    comment = plain(comment)
    lines = [line for text in license_files for line in text.splitlines()]
    holders = {holder(plain(line)) for line in lines if "copyright" in line.lower()} - {""}
    for text in map(plain, license_files):
        found = LICENSE_TEXT.search(text)
        if not found or text[found.start() :] not in comment:
            continue
        before, after = comment.split(text[found.start() :], 1)
        if holder(before) in holders and not re.search(r"copyright|\(c\)|©", after, re.I):
            return not LICENSE_TEXT.search(after)
    return False


def notices(crate, root, files, license_files, mit):
    """Yields (file, text) for everything in the sources of the crate that must be printed."""
    wanted = set(PRINTED.get(crate, ()))
    unused = set(NOT_PRINTED.get(crate, ()))
    short = dict(SHORT.get(crate, {}))
    missing = wanted | unused
    for path in files:
        name = path.relative_to(root).as_posix()
        if path.suffix.lower() not in SOURCE:
            continue
        data = path.read_bytes()
        if name in short:
            for holder in short.pop(name):
                text = next((c for c in comments(data.decode("utf-8")) if holder in c), None)
                if not text:
                    raise UnknownNotice(f"{name} of {crate} does not name {holder} any more")
                yield name, f"{text}\n\n{mit}" if re.search(r"\bMIT\b", text) else text
        if not MAYBE.search(data):
            continue
        source = data.decode("utf-8", errors="replace")
        if not LICENSE_TEXT.search(plain(source)):
            continue
        found = [c for c in comments(source) if LICENSE_TEXT.search(plain(c))]
        if found and all(repeats(comment, license_files) for comment in found):
            continue
        listed = {pattern for pattern in wanted | unused if fnmatch(name, pattern)}
        if not listed or not found:
            raise UnknownNotice(
                f"{name} of {crate} has a license text: read it and add it to scripts/source_notices.py"
            )
        missing -= listed
        if listed & wanted:
            yield from ((name, comment) for comment in found)
    if missing or short:
        raise UnknownNotice(f"no license text in {sorted(missing | set(short))} of {crate} any more")


def check_known(crates):
    gone = (PRINTED.keys() | NOT_PRINTED.keys() | SHORT.keys()) - set(crates)
    if gone:
        raise UnknownNotice(f"scripts/source_notices.py knows {sorted(gone)}: was it updated?")

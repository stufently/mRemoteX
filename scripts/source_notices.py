"""Finds copyright notices and license texts inside the source files of a crate.

Some files come from other projects, and no license file of the crate says so. Every
comment that names a copyright holder or a license is printed, unless it only repeats
the license files of the crate. A comment that points to a license file which is neither
in the package nor in licenses/ stops the build: get the file from the repository of the
crate and add it as licenses/<crate>-<version>.<name of the file>. So does a license that is
not permissive.
"""

import re
from fnmatch import fnmatch

SOURCE = {
    ".rs", ".c", ".cc", ".cpp", ".h", ".hpp", ".inc", ".s", ".asm", ".hlsl", ".wgsl", ".glsl",
}  # fmt: skip
# The terms of the Independent JPEG Group, W3C, Sun (libm, crypto-primes) and NeuQuant
# (color_quant) were read and accepted: they only ask to keep the notice.
LICENSE_TEXT = re.compile(
    r"Redistribution and use in source and binary|Permission is hereby granted"
    r"|Permission to (use, )?copy, modify|Independent JPEG Group|provided 'as-is'"
    r"|GNU (Lesser |Library |Affero )?General Public|Mozilla Public License",
    re.I,
)
# These stop the build, except for the files that were read.
NOT_PERMISSIVE = re.compile(
    r"\b[AL]?GPL|General Public|Mozilla Public|\bMPL\b|\bCC[- ]BY[- ](SA|NC|ND)|share.?alike|non-?commercial",
    re.I,
)
READ = {
    # Used under its BSD license and not under the GPL, as LICENSE of the crate says.
    ("aws-lc-sys", "0.48.0"): "aws-lc/third_party/jitterentropy/*",
    ("ignore", "0.4.35"): "src/default_types.rs",  # Names of license files to search for.
    # Only the paper about the algorithm has such a license.
    ("ryu", "1.0.23"): "src/lib.rs",
}
COPYRIGHT = re.compile(r"copyright|\(c\) ?\d{4}|©", re.I)
CODE_COPYRIGHT = re.compile(r"(copyright|\(c\)|©)\W.*\b(19|20)\d\d\b", re.I)
LICENSE_WORD = re.compile(r"licen[sc]e", re.I)
# A quick look before the searches above, which need the comments.
MAYBE = re.compile(
    rb"licen[sc]e|copyright|\(c\)|\xc2\xa9|permission|redistribution|jpeg|as-is|copying|notice", re.I
)
SPDX = re.compile(r"^.*SPDX-Licen[sc]e.*$", re.M | re.I)
COMMENT_SIGNS = re.compile(r"^[\s/*#;!]+", re.M)

# The name of a license file.
POINTER = re.compile(
    r"(?<![\w.-])((UN)?LICEN[SC]E|COPYING|COPYRIGHT(?! (HOLDER|OWNER))|NOTICE|PATENTS)"
    r"([-_.][A-Za-z0-9]+)*(?![\w-])|\bLicense\.(txt|md|html)\b"
)
# These sites have the well-known texts, which are printed.
WELL_KNOWN = re.compile(r"\S*\b(apache|boost|opensource|llvm)\.org/\S*")
# Files copied from Rust point to its license files. The notices of the standard library,
# which are printed, have them.
FROM_RUST = re.compile(r"The Rust Project Developers\. See the COPYRIGHT|github\.com/rust-lang/rust/")
RUST_FILES = {"copyright", "license-apache", "license-mit"}
NO_SUCH_FILE = {
    ("cursor-icon", "1.2.0"): ({"license", "notice", "patents"}, "words of the W3C license"),
    ("string_cache", "0.8.9"): ({"copyright"}, "its repository does not have it either"),
}
NOT_COMPILED = {("qoi", "0.4.1"): "ext/qoi/*"}  # The C original.


class UnknownNotice(Exception):
    pass


def plain(text):
    return " ".join(COMMENT_SIGNS.sub("", text).split())


def split(source):
    """The comments of a file and the lines of code. Blank lines do not end a comment, a
    change between documentation and other comments does."""
    found, code, lines, inside, kind = [], [], [], False, None
    for line in source.splitlines():
        start = line.strip()
        if not inside and not start:
            lines.append("")
            continue
        if not inside:
            if match := re.match(r"/\*|//|;|#+( |$)", start):
                now = "documentation" if re.match(r"//[/!]|/\*[*!](?!/)", start) else "comment"
            else:
                now, match = None, None
                code.append(line)
            if now != kind:
                found.append(lines)
                lines, kind = [], now
        if inside or start.startswith("/*"):
            lines.append(re.sub(r"^\s*(/\*+!?|\*(?!/))? ?|\s*\*+/\s*$", "", line))
            inside = "*/" not in line
        elif kind:
            lines.append(re.sub(r"^\s*(//[/!]?|;+|#+) ?", "", line))
    found.append(lines)
    return ["\n".join(lines).strip("\n") for lines in found if any(lines)], code


def holder(line):
    """What is left of a copyright line without the word itself, the years and the rest."""
    line = re.sub(
        r"\bcopyright\b|\(c\)|©|\ball rights reserved\b|\b(\d{1,2}/)?\d{4}\b", " ", line, flags=re.I
    )
    return " ".join(line.split()).strip(" .,-")


def holders(text):
    return {holder(plain(line)) for line in text.splitlines() if COPYRIGHT.search(line)}


def repeats(comment, license_files, known):
    """Whether the comment is only the license of the crate itself: the same text, with
    nothing before it but the copyright line of a holder that the license files name."""
    comment = plain(comment)
    for text in map(plain, license_files):
        found = LICENSE_TEXT.search(text)
        if not found or text[found.start() :] not in comment:
            continue
        before, after = comment.split(text[found.start() :], 1)
        if holder(before) in known and not COPYRIGHT.search(after):
            return not LICENSE_TEXT.search(after)
    return False


def must_print(comment, license_files, known):
    if LICENSE_TEXT.search(plain(comment)):
        return not repeats(comment, license_files, known)
    return not holders(comment) <= known or bool(LICENSE_WORD.search(SPDX.sub("", comment)))


def file_key(name):
    return re.sub(r"\.(txt|md)$", "", name.lower())


def pointers(comment):
    names = {file_key(match[0]) for match in POINTER.finditer(WELL_KNOWN.sub(" ", comment))}
    return names - RUST_FILES if FROM_RUST.search(plain(comment)) else names


def notices(crate, root, files, license_files, mit):
    """Yields (file, text) for everything in the sources of the crate that must be printed.
    license_files are the names and texts from the package and from licenses/."""
    texts = [text for _, text in license_files]
    known = set().union(*map(holders, texts)) - {""}
    present = {file_key(name.rsplit("/", 1)[-1]) for name, _ in license_files}
    present |= NO_SUCH_FILE.get(crate, (set(),))[0]
    has_mit = any(plain(mit) in plain(text) for text in texts)
    for path in files:
        name = path.relative_to(root).as_posix()
        if path.suffix.lower() not in SOURCE or fnmatch(name, NOT_COMPILED.get(crate, "")):
            continue
        data = path.read_bytes()
        if not MAYBE.search(data):
            continue
        comments, code = split(data.decode("utf-8", errors="replace"))
        if LICENSE_TEXT.search(plain("\n".join(code))):
            raise UnknownNotice(f"{name} of {crate} has a license text outside of a comment: read it")
        # A copyright line behind code or in a string.
        comments += [line.strip() for line in code if CODE_COPYRIGHT.search(line)]
        for comment in comments:
            if missing := pointers(comment) - present:
                raise UnknownNotice(
                    f"{name} of {crate} points to {sorted(missing)}, which is not in the package: "
                    "add the file to licenses/"
                )
            if NOT_PERMISSIVE.search(plain(comment)) and not fnmatch(name, READ.get(crate, "")):
                raise UnknownNotice(f"{name} of {crate} names a license that is not permissive: read it")
            if must_print(comment, texts, known):
                only_named = re.search(r"\bMIT\b", comment) and not LICENSE_TEXT.search(plain(comment))
                yield name, f"{comment}\n\n{mit}" if only_named and not has_mit else comment


def check_known(crates):
    gone = (NO_SUCH_FILE.keys() | NOT_COMPILED.keys() | READ.keys()) - set(crates)
    if gone:
        raise UnknownNotice(f"scripts/source_notices.py knows {sorted(gone)}: was it updated?")

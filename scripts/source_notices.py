"""Finds copyright notices and license texts inside the source files of a crate.

Some files come from other projects, and no license file of the crate says so. Every
comment that names a copyright holder or a license is printed, unless it only repeats
the license files of the crate. The build stops at a comment that points to a license file
which is neither in the package nor in licenses/, at a license that is not permissive and at
an SPDX identifier that is not in ACCEPTED_SPDX. The message says what to do.
"""

import re
from fnmatch import fnmatch
from pathlib import PurePosixPath

from reviewed_sources import (
    ACCEPTED_EXCEPTIONS, ACCEPTED_SPDX, GET_IT, NO_SUCH_FILE, NOT_COMPILED, READ, READ_IT, listed,
)  # fmt: skip
from source_comments import line_of, plain, split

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
SPDX_TAG = re.compile(r"SPDX-Licen[\w-]*\s*:?", re.I)
SPDX_OPERATORS = {"AND", "OR", "WITH"}
# These stop the build, except for the files that were read.
NOT_PERMISSIVE = re.compile(
    r"\b[AL]?GPL|General Public|Mozilla Public|\bMPL\b|\bCC[- ]BY[- ](SA|NC|ND)|share.?alike|non-?commercial",
    re.I,
)
COPYRIGHT = re.compile(r"copyright|\(c\) ?\d{4}|©", re.I)
CODE_COPYRIGHT = re.compile(r"(copyright|\(c\)|©)\W.*\b(19|20)\d\d\b", re.I)
LICENSE_WORD = re.compile(r"licen[sc]e", re.I)
# A quick look before the searches above, which need the comments.
MAYBE = re.compile(
    rb"licen[sc]e|copyright|\(c\)|\xc2\xa9|permission|redistribution|jpeg|as-is|copying|notice|spdx|"
    + NOT_PERMISSIVE.pattern.encode(),
    re.I,
)
SPDX = re.compile(r"^.*SPDX-Licen[sc]e.*$", re.M | re.I)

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
# Folders with the work of others: a license file above them is not about what is inside.
FOREIGN = {"third_party", "vendor", "external"}


class UnknownNotice(Exception):
    pass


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


def pointers(comment, folder):
    """The license files that a comment in this folder names, as paths in the package."""
    names = {match[0] for match in POINTER.finditer(WELL_KNOWN.sub(" ", comment))}
    if FROM_RUST.search(plain(comment)):
        names = {name for name in names if file_key(name) not in RUST_FILES}
    return {(PurePosixPath(folder) / name).as_posix() for name in names}


def is_present(pointer, present):
    """Whether the file is there or in a folder above, but not outside of a FOREIGN one."""
    path = PurePosixPath(pointer)
    for folder in path.parents:
        if file_key((folder / path.name).as_posix()) in present:
            return True
        if folder.name.lower() in FOREIGN:
            break
    return False


def spdx_ids(line):
    """All licenses and exceptions of the SPDX expressions in a line. It does not matter how
    they are combined: each of them must be known."""
    before, *expressions = SPDX_TAG.split(line)
    found, quotes = set(), before.count('"')
    for text in expressions:
        expression = text.split("*/")[0]
        if quotes % 2:  # Inside a string, which ends before the next code.
            expression = expression.split('"')[0]
        quotes += text.count('"')
        found |= {word.rstrip(".") for word in re.findall(r"[A-Za-z0-9][\w.:+-]*", expression)}
    return {word for word in found if word.upper() not in SPDX_OPERATORS}


def check_spdx(crate, name, source):
    for number, line in enumerate(source.splitlines(), 1):
        if unknown := spdx_ids(line) - ACCEPTED_SPDX - ACCEPTED_EXCEPTIONS:
            raise UnknownNotice(
                f"{name}:{number} of {crate} has the SPDX license {sorted(unknown)}, which is not "
                f"accepted: {READ_IT}"
            )


def check_comment(crate, name, first, comment, present):
    """Stops at a pointer to a missing file and at a license that is not permissive."""
    for pointer in sorted(pointers(comment, PurePosixPath(name).parent.as_posix())):
        if is_present(pointer, present) or listed(NO_SUCH_FILE, crate, pointer):
            continue
        number = line_of(re.compile(re.escape(PurePosixPath(pointer).name)), first, comment)
        raise UnknownNotice(
            f"{name}:{number} of {crate} points to {pointer}, which is not in the package: {GET_IT}"
        )
    if NOT_PERMISSIVE.search(plain(comment)) and not listed(READ, crate, name):
        number = line_of(NOT_PERMISSIVE, first, comment)
        raise UnknownNotice(
            f"{name}:{number} of {crate} names a license that is not permissive: {READ_IT}"
        )


def notices(crate, root, files, license_files, mit):
    """Yields (file, text) for everything in the sources of the crate that must be printed.
    license_files are the names and texts from the package and from licenses/."""
    texts = [text for _, text in license_files]
    known = set().union(*map(holders, texts)) - {""}
    present = {file_key(name) for name, _ in license_files}
    has_mit = any(plain(mit) in plain(text) for text in texts)
    for path in files:
        name = path.relative_to(root).as_posix()
        if path.suffix.lower() not in SOURCE or fnmatch(name, NOT_COMPILED.get(crate, "")):
            continue
        data = path.read_bytes()
        if not MAYBE.search(data):
            continue
        source = data.decode("utf-8", errors="replace")
        if not listed(READ, crate, name):
            check_spdx(crate, name, source)
        comments, code = split(source)
        code_text = "\n".join(line for _, line in code)
        if LICENSE_TEXT.search(plain(code_text)):
            number = next((n for n, line in code if LICENSE_TEXT.search(line)), code[0][0])
            raise UnknownNotice(
                f"{name}:{number} of {crate} has a license text outside of a comment: read it and "
                "teach scripts/source_notices.py to print it"
            )
        # A copyright line behind code or in a string.
        comments += [(number, line.strip()) for number, line in code if CODE_COPYRIGHT.search(line)]
        for first, comment in comments:
            check_comment(crate, name, first, comment, present)
            if must_print(comment, texts, known):
                only_named = re.search(r"\bMIT\b", comment) and not LICENSE_TEXT.search(plain(comment))
                yield name, f"{comment}\n\n{mit}" if only_named and not has_mit else comment


def check_known(crates):
    gone = (NO_SUCH_FILE.keys() | NOT_COMPILED.keys() | READ.keys()) - set(crates)
    if gone:
        raise UnknownNotice(f"scripts/reviewed_sources.py knows {sorted(gone)}: was it updated?")

"""Takes the comments out of a source file, for source_notices.py."""

import re

COMMENT_SIGNS = re.compile(r"^[\s/*#;!]+", re.M)


def plain(text):
    return " ".join(COMMENT_SIGNS.sub("", text).split())


def split(source):
    """The comments of a file as (number of the first line, text) and the lines of code as
    (number, line). Blank lines do not end a comment, a change between documentation and
    other comments does."""
    found, code, lines, first, inside, kind = [], [], [], 1, False, None
    for number, line in enumerate(source.splitlines(), 1):
        start = line.strip()
        if not inside and not start:
            lines.append("")
            continue
        if not inside:
            if match := re.match(r"/\*|//|;|#+( |$)", start):
                now = "documentation" if re.match(r"//[/!]|/\*[*!](?!/)", start) else "comment"
            else:
                now, match = None, None
                code.append((number, line))
            if now != kind:
                found.append((first, lines))
                lines, first, kind = [], number, now
        if inside or start.startswith("/*"):
            lines.append(re.sub(r"^\s*(/\*+!?|\*(?!/))? ?|\s*\*+/\s*$", "", line))
            inside = "*/" not in line
        elif kind:
            lines.append(re.sub(r"^\s*(//[/!]?|;+|#+) ?", "", line))
    found.append((first, lines))
    comments = []
    for first, lines in found:
        if any(lines):
            blank = next(number for number, line in enumerate(lines) if line)
            comments.append((first + blank, "\n".join(lines).strip("\n")))
    return comments, code


def line_of(pattern, first, text):
    """The number of the line with the pattern, or of the first line if the words are spread
    over several lines."""
    for number, line in enumerate(text.splitlines(), first):
        if pattern.search(line):
            return number
    return first

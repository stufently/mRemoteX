"""Reads SPDX license expressions, for source_notices.py."""

import re

TAG = re.compile(r"SPDX-Licen[\w-]*\s*:?", re.I)
WORD = re.compile(r"[A-Za-z0-9][\w.:+-]*")


def spdx_ids(line):
    """All licenses of the SPDX expressions in a line, and what follows WITH as "WITH <word>".
    It does not matter how they are combined: each of them must be known."""
    before, *expressions = TAG.split(line)
    found, quotes = set(), before.count('"')
    for text in expressions:
        expression = text.split("*/")[0]
        if quotes % 2:  # Inside a string, which ends before the next code.
            expression = expression.split('"')[0]
        quotes += text.count('"')
        after_with = after_license = False
        for word in WORD.findall(expression):
            word = word.rstrip(".")
            if after_with:
                found.add(f"WITH {word}")
                after_with = False
            elif word.upper() == "WITH":
                after_with = True
                if not after_license:
                    found.add("WITH")  # An exception to no license: not a valid expression.
                after_license = False
            else:
                after_license = word.upper() not in ("AND", "OR")
                if after_license:
                    found.add(word)
        if after_with:
            found.add("WITH")  # Nothing follows: not a valid expression.
    return found

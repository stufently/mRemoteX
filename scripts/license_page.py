"""Writes the HTML page of third-party-licenses.py."""

import html
import re
from pathlib import Path

from license_common import fail, mit_body, normalized, output_of

# The Independent JPEG Group asks for this sentence, see the notice of the crate image.
IJG_SENTENCE = "This software is based in part on the work of the Independent JPEG Group."
# These holders are named only in the sources of the crate and not in its license files:
# {crate: {file: line}}.
ATTRIBUTIONS = {
    ("aws-lc-sys", "0.48.0"): {
        f"aws-lc/third_party/jitterentropy/jitterentropy-library/src/{name}":
            "Copyright (C) 2021 - 2025, Joshua E. Hill"
        for name in ("jitterentropy-gcd.c", "jitterentropy-health.c")
    },
}  # fmt: skip


def check_attributions(notices):
    for crate, names in ATTRIBUTIONS.items():
        for name, line in names.items():
            if not any(line in text and (crate, name) in sources for text, sources in notices):
                fail(
                    f'"{line}" from {name} of {crate} is not in the page: read the file, then print '
                    "the line or update ATTRIBUTIONS in scripts/license_page.py"
                )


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


def link(crate):
    name, version = crate
    return f'<a href="https://crates.io/crates/{name}/{version}">{name} {version}</a>'


def render(crates, texts, notices, runtime):
    check_attributions(notices)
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

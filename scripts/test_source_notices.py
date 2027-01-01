"""Tests of source_notices.py. Every test is a crate of one file.

Usage: python3 -I -B scripts/test_source_notices.py
"""

import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))  # Python does not do this with -I.

import license_page  # noqa: E402
import reviewed_sources  # noqa: E402
import source_notices  # noqa: E402

CRATE = ("example", "1.0.0")
MIT = "Permission is hereby granted, free of charge"


def look(name, text, license_files=("LICENSE",), crate=CRATE):
    """What is printed for a crate that has only this file and these license files."""
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder, name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, "utf-8")
        files = [(file, "The terms.") for file in license_files]
        return list(source_notices.notices(crate, Path(folder), [path], files, MIT))


class SourceNotices(unittest.TestCase):
    def assert_stops(self, name, text, *words, **options):
        with self.assertRaises(source_notices.UnknownNotice) as caught:
            look(name, text, **options)
        for word in words:
            self.assertIn(word, str(caught.exception))

    def test_gpl_header_without_copyright_stops(self):
        for header in (
            "// Distributed under the terms of the GNU GPL v3\n",
            "// Shared as CC BY-SA 4.0\n",
            "// For non-commercial use\n",
        ):
            with self.subTest(header):
                self.assert_stops("src/a.rs", f"fn a() {{}}\n\n{header}", "src/a.rs:3 ", "READ")

    def test_words_spread_over_lines_name_the_comment(self):
        text = "int x;\n/*\n * Under the GNU General\n * Public License.\n */\n"
        self.assert_stops("a.c", text, "a.c:3 ")

    def test_spdx_behind_code_is_read(self):
        self.assert_stops(
            "a.c", "int y;\nint x; /* SPDX-License-Identifier: GPL-2.0 */\n", "a.c:2 ", "GPL-2.0", "READ"
        )
        self.assertEqual(look("a.c", "int x; /* SPDX-License-Identifier: MIT */\n"), [])

    def test_unknown_spdx_id_stops(self):
        for expression, unknown in (
            ("LicenseRef-Foo", "LicenseRef-Foo"),
            ("SSPL-1.0", "SSPL-1.0"),
            ("EUPL-1.2", "EUPL-1.2"),
            ("MIT AND Foo-1.0", "Foo-1.0"),
            ("(MIT OR Apache-2.0) AND Foo-1.0", "Foo-1.0"),
            ("Apache-2.0 WITH Foo-exception", "WITH Foo-exception"),
            ("Apache-2.0 WITH MIT", "WITH MIT"),
            ("Apache-2.0 WITH", "WITH"),
            ("WITH LLVM-exception", "WITH"),
            ("MIT OR WITH LLVM-exception", "WITH"),
            ("Apache-2.0 WITH LLVM-exception WITH LLVM-exception", "'WITH'"),
            ("LLVM-exception", "LLVM-exception"),
            ("MIT OR LLVM-exception", "LLVM-exception"),
            ("Apache-2.0 WITH LLVM-exception LLVM-exception", "'LLVM-exception'"),
            # Which license is used is a choice that a person writes into READ.
            ("GPL-2.0 OR MIT", "GPL-2.0"),
        ):
            with self.subTest(expression):
                self.assert_stops("a.rs", f"// SPDX-License-Identifier: {expression}\n", "a.rs:1 ", unknown)

    def test_known_spdx_ids_pass(self):
        for expression in (
            "MIT",
            "MIT OR Apache-2.0",
            "(MIT OR Apache-2.0) AND Zlib",
            "Apache-2.0 WITH LLVM-exception",
            "MIT OR (Apache-2.0 WITH LLVM-exception)",
        ):
            with self.subTest(expression):
                self.assertEqual(look("a.rs", f"// SPDX-License-Identifier: {expression}\n"), [])

    def test_spdx_ids(self):
        for line, expected in (
            ("/* SPDX-License-Identifier: MIT OR Apache-2.0 */ int x;", {"MIT", "Apache-2.0"}),
            ("/* SPDX-License-Identifier: MIT */ /* SPDX-License-Identifier: ISC */", {"MIT", "ISC"}),
            ("// SPDX-Licenser-Identifier: MIT", {"MIT"}),
            ("// spdx-license-identifier: MIT/ISC.", {"MIT", "ISC"}),
            ('// SPDX-License-Identifier: "SSPL-1.0"', {"SSPL-1.0"}),
            ("// SPDX-License-Identifier: Apache-2.0 with Foo OR ISC", {"Apache-2.0", "WITH Foo", "ISC"}),
            ('write("// SPDX-License-Identifier: SSPL-1.0"); next', {"SSPL-1.0"}),
            ("// The MIT license", set()),
        ):
            with self.subTest(line):
                self.assertEqual(source_notices.spdx_ids(line), expected)

    def test_spdx_text_in_a_string_is_not_a_license(self):
        self.assertEqual(look("a.rs", 'let s = "SPDX-License-Identifier: ";\n'), [])

    def test_read_file_passes(self):
        # The file of this crate in READ, whose version changes with each update.
        (crate,) = (crate for crate in reviewed_sources.READ if crate[0] == "ryu")
        text = "// SPDX-License-Identifier: SSPL-1.0\n// GPL\n"
        self.assertEqual(look("src/lib.rs", text, crate=crate), [])
        self.assert_stops("src/other.rs", text, crate=crate)

    def test_pointer_in_a_subfolder_needs_that_file(self):
        for folder in ("third_party", "vendor", "external"):
            with self.subTest(folder):
                name, text = f"{folder}/x/a.c", "int x;\n// see the LICENSE file\n"
                self.assert_stops(name, text, f"{name}:2 ", f"{folder}/x/LICENSE", "NO_SUCH_FILE")
                files = ("LICENSE", f"{folder}/x/LICENSE")
                self.assertEqual(len(look(name, text, files)), 1)

    def test_pointer_finds_a_file_above(self):
        text = "// see the LICENSE file\n"
        for name, file in (
            ("a.c", "LICENSE.md"),
            ("src/deep/a.c", "LICENSE"),
            ("third_party/x/src/a.c", "third_party/x/LICENSE.txt"),
            ("third_party/x/a.c", "third_party/LICENSE"),
        ):
            with self.subTest(name):
                self.assertEqual(len(look(name, text, (file,))), 1)

    def test_only_the_name_of_the_file_may_differ_in_case(self):
        text = "// see the LICENSE file\n"
        self.assertEqual(len(look("vendor/x/a.c", text, ("vendor/x/License.TXT",))), 1)
        self.assert_stops("vendor/x/a.c", text, "vendor/x/LICENSE", license_files=("vendor/X/LICENSE",))

    def test_pointer_does_not_look_below_or_beside(self):
        text = "// see the LICENSE file\n"
        self.assert_stops("src/a.c", text, "src/LICENSE", license_files=("src/x/LICENSE", "doc/LICENSE"))

    def test_pointers(self):
        found = source_notices.pointers("See LICENSE-MIT and COPYING.txt", "src/x")
        self.assertEqual(found, {"src/x/LICENSE-MIT", "src/x/COPYING.txt"})
        self.assertEqual(source_notices.pointers("See LICENSE", ""), {"LICENSE"})

    def test_license_text_outside_of_a_comment_names_the_line(self):
        self.assert_stops("a.rs", 'fn a() {}\nlet s = "Permission is hereby granted";\n', "a.rs:2 ")

    def test_attributions_must_be_printed(self):
        notices = [
            (f"{line}\nAll rights reserved.", [(CRATE, "other.c"), (crate, name)])
            for crate, names in license_page.ATTRIBUTIONS.items()
            for name, line in names.items()
        ]
        self.assertEqual(len(notices), 2)
        license_page.check_attributions(notices)
        for number, (text, sources) in enumerate(notices):
            for changed in ([], [("Copyright", sources)], [(text, sources[:1])]):
                with self.subTest(sources=sources, changed=changed):
                    with self.assertRaisesRegex(SystemExit, "Joshua E. Hill"):
                        license_page.check_attributions(notices[:number] + changed + notices[number + 1 :])

    def test_accepted_licenses_are_those_of_deny_toml(self):
        deny = tomllib.loads((SCRIPTS.parent / "deny.toml").read_text("utf-8"))
        self.assertEqual(source_notices.ACCEPTED_SPDX, set(deny["licenses"]["allow"]))


if __name__ == "__main__":
    unittest.main()

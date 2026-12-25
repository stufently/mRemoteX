"""What a person has decided about licenses in the sources of crates, for source_notices.py.

An entry names the version of the crate, so somebody looks again after an update.
"""

from fnmatch import fnmatch

# The same licenses as in deny.toml, third-party-licenses.py checks this.
ACCEPTED_SPDX = frozenset({
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "MPL-2.0", "0BSD",
    "Unicode-3.0", "CC0-1.0", "BSL-1.0",
})  # fmt: skip
# This exception only takes away duties of the Apache license.
ACCEPTED_EXCEPTIONS = frozenset({"WITH LLVM-exception"})

# Files whose license a person has read and chosen: {crate: {files: reason}}.
READ = {
    ("aws-lc-sys", "0.48.0"): {
        "aws-lc/third_party/jitterentropy/*":
            "used under its BSD license and not under the GPL, as LICENSE of the crate says",
        "aws-lc/third_party/s2n-bignum/*":
            "Apache-2.0 OR ISC OR MIT-0: used under Apache-2.0",
    },
    ("ignore", "0.4.35"): {"src/default_types.rs": "names of license files to search for"},
    ("ryu", "1.0.23"): {"src/lib.rs": "only the paper about the algorithm has such a license"},
}  # fmt: skip

# Pointers that need no file: {crate: {paths as in the message: reason}}.
NO_SUCH_FILE = {
    ("aws-lc-sys", "0.48.0"): {
        "aws-lc/third_party/jitterentropy/jitterentropy-library/src/LICENSE":
            "LICENSE of the crate has the BSD license and the line of Stephan Mueller. It lacks "
            "Joshua E. Hill: the comments of the sources are printed, see ATTRIBUTIONS",
        "aws-lc/third_party/s2n-bignum/LICENSE":
            "s2n-bignum_aws-lc.h is under Apache-2.0, and LICENSE of the crate has the text",
    },
    ("cursor-icon", "1.2.0"): {
        "src/LICENSE": "a word of the W3C license",
        "src/NOTICE": "a word of the W3C license",
        "src/PATENTS": "a word of the W3C license",
    },
    ("string_cache", "0.8.9"): {"src/COPYRIGHT": "its repository does not have it either"},
    ("uuid", "1.30.0"): {
        "src/external/COPYRIGHT": "src/external is code of uuid itself, licenses/ has the file",
        "src/external/LICENSE-APACHE": "src/external is code of uuid itself, the file is at the top",
        "src/external/LICENSE-MIT": "src/external is code of uuid itself, the file is at the top",
    },
}  # fmt: skip
NOT_COMPILED = {("qoi", "0.4.1"): "ext/qoi/*"}  # The C original.

# What the messages of source_notices.py ask for.
READ_IT = (
    "read the file. If it may be used under a license that deny.toml allows, add it to READ in "
    "scripts/reviewed_sources.py with the reason. If not, stop and ask the owner"
)
GET_IT = (
    "get it from the repository of the crate and add it as "
    "licenses/<crate>-<version>.<name of the file>. If that does not help because the folder has "
    "the work of others, or if no file is needed, also add this path to NO_SUCH_FILE in "
    "scripts/reviewed_sources.py with the reason"
)


def listed(table, crate, name):
    return any(fnmatch(name, pattern) for pattern in table.get(crate, {}))

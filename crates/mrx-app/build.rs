//! Puts the icon and the version of the program into the exe: `windows/mremotex.rc`.

use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=windows");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let [major, minor, patch] = ["MAJOR", "MINOR", "PATCH"]
        .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap());
    // A file and no macros on a command line: each resource compiler reads quotes there in its
    // own way. The folder is one of those where they look.
    let version = format!(
        "#define VERSION_NUMBERS {major},{minor},{patch},0\n\
         #define VERSION_TEXT \"{major}.{minor}.{patch}\"\n"
    );
    let folder = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&folder).join("mremotex-version.h"), version).unwrap();
    let windows = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows");
    // Not "optional": without a resource compiler there would be an exe without an icon.
    embed_resource::compile(
        windows.join("mremotex.rc"),
        embed_resource::ParamsIncludeDirs([&windows]),
    )
    .manifest_required()
    .unwrap();
}

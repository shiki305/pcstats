//! Embeds `pc-monitor.manifest` into the executable.
//!
//! The manifest is what makes Windows show the UAC prompt: it declares
//! `requireAdministrator`, so the process always starts elevated and PawnIO
//! opens on the first try. The linker flags do this without pulling in a
//! resource-compiling dependency.

use std::path::Path;

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("pc-monitor.manifest");
    let manifest = manifest
        .to_str()
        .expect("manifest path is valid UTF-8")
        .replace('/', "\\");

    // MSVC `link.exe`: embed our manifest in the image instead of generating
    // the default one. `/MANIFESTUAC:NO` suppresses the linker's own
    // asInvoker fragment, which would otherwise clash with the
    // `requireAdministrator` level in ours and fail the merge in mt.exe.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
    println!("cargo:rerun-if-changed=pc-monitor.manifest");
}

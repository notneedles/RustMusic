//! Embeds the icon and the version information in the Windows executable, so Explorer, the
//! taskbar and the window show the RustMusic icon. Other targets need nothing here: the window
//! icon is set at run time.
//!
//! Also lists the extension packages of `vendor/extensions` for the program, which carries them
//! (see `bundled_extensions.rs` in `OUT_DIR`). Only the packages in that folder itself: the ones
//! in `vendor/extensions/later` wait for a release whose files may be larger.

use std::path::{Path, PathBuf};

const ICON: &str = "../../assets/icon.ico";
/// The `.fext` packages that come with RustMusic, installed into Flacora on its first start.
const EXTENSIONS: &str = "../../vendor/extensions";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={EXTENSIONS}");
    list_bundled_extensions();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
}

/// Writes `bundled_extensions.rs`: `BUNDLED_EXTENSIONS`, each `.fext` package of
/// `vendor/extensions` by name, with its bytes (`include_bytes!`). No folder, no packages.
#[allow(clippy::panic)] // a build script reports failure by panicking
fn list_bundled_extensions() {
    let (Ok(manifest), Ok(out)) = (
        std::env::var("CARGO_MANIFEST_DIR"),
        std::env::var("OUT_DIR"),
    ) else {
        panic!("cargo sets CARGO_MANIFEST_DIR and OUT_DIR for build scripts");
    };
    let folder = Path::new(&manifest).join(EXTENSIONS);
    let mut packages: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_file()
                        && path
                            .extension()
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("fext"))
                })
                .collect()
        })
        .unwrap_or_default();
    packages.sort();
    let mut code = String::from(
        "/// The extension packages of `vendor/extensions` (listed by build.rs).\n\
         static BUNDLED_EXTENSIONS: &[(&str, &[u8])] = &[\n",
    );
    for package in &packages {
        let Some(name) = package.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let path = package.to_string_lossy();
        code.push_str(&format!("    ({name:?}, include_bytes!({path:?})),\n"));
    }
    code.push_str("];\n");
    let generated = Path::new(&out).join("bundled_extensions.rs");
    if let Err(error) = std::fs::write(&generated, code) {
        panic!("cannot write {}: {error}", generated.display());
    }
}

#[cfg(windows)]
#[allow(clippy::panic)] // a build script reports failure by panicking
fn embed_windows_resources() {
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("ProductName", "RustMusic")
        .set("FileDescription", "RustMusic")
        .set("InternalName", "rustmusic")
        .set("OriginalFilename", "rustmusic.exe");
    if let Err(error) = resource.compile() {
        panic!("cannot embed the Windows resources: {error}");
    }
}

/// The resource tools only run on Windows; a Windows target built elsewhere gets no icon.
#[cfg(not(windows))]
fn embed_windows_resources() {
    println!("cargo:warning=the Windows icon is only embedded when building on Windows");
}

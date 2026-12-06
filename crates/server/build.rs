//! Embeds the icon and the version information in the Windows executable, so Explorer and the
//! taskbar show the RustMusic icon. Other targets need nothing: their programs are plain
//! command-line files, which cannot carry an icon.

const ICON: &str = "../../assets/icon.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
}

#[cfg(windows)]
fn embed_windows_resources() {
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("ProductName", "RustMusic")
        .set("FileDescription", "RustMusic local music library server")
        .set("InternalName", "rustmusic-server")
        .set("OriginalFilename", "rustmusic-server.exe");
    // Into the `rustmusic-server` program only: the desktop player depends on this crate for
    // `rustmusic --server`, and its program carries its own resources.
    if let Err(error) = resource.compile_for("rustmusic-server") {
        panic!("cannot embed the Windows resources: {error}");
    }
}

/// The resource tools only run on Windows; a Windows target built elsewhere gets no icon.
#[cfg(not(windows))]
fn embed_windows_resources() {
    println!("cargo:warning=the Windows icon is only embedded when building on Windows");
}

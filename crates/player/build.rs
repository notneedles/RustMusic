//! Embeds the icon and the version information in the Windows executable, so Explorer, the
//! taskbar and the window show the RustMusic icon. Other targets need nothing here: the window
//! icon is set at run time.

const ICON: &str = "../../assets/icon.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
}

#[cfg(windows)]
#[allow(clippy::panic)] // a build script reports failure by panicking
fn embed_windows_resources() {
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("ProductName", "RustMusic")
        .set("FileDescription", "RustMusic music player")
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

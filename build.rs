//! Embeds the icon and the version information in the Windows executable, so Explorer and the
//! taskbar show the RustMusic icon. Other targets need nothing: their programs are plain
//! command-line files, which cannot carry an icon.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
}

#[cfg(windows)]
fn embed_windows_resources() {
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("ProductName", "RustMusic")
        .set("FileDescription", "RustMusic local music library server")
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

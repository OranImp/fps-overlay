//! Embeds the icon, the manifest (administrator rights, per-monitor DPI awareness) and the
//! version information into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico")
        .set_manifest_file("app.manifest")
        .set("ProductName", "FPS Overlay")
        .set("FileDescription", "FPS Overlay")
        .set("CompanyName", "FPS Overlay")
        .set("LegalCopyright", "Copyright (c) 2026 OranImp. MIT License.")
        .set("OriginalFilename", "FpsOverlay.exe");
    if let Err(error) = res.compile() {
        panic!("cannot embed the Windows resources: {error}");
    }
}

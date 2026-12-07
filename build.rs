// Puts the icon, the manifest and the file properties (Explorer > Properties > Details) into CaptionShot.exe.
fn main() {
    println!("cargo:rerun-if-changed=packaging/captionshot.ico");
    println!("cargo:rerun-if-changed=packaging/CaptionShot.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("packaging/captionshot.ico")
        .set_manifest_file("packaging/CaptionShot.manifest")
        .set("CompanyName", "alokstates")
        .set("FileDescription", "CaptionShot - screenshots with captions")
        .set("ProductName", "CaptionShot")
        .set("InternalName", "CaptionShot")
        .set("OriginalFilename", "CaptionShot.exe")
        .set("LegalCopyright", "Copyright (c) 2026 alokstates. MIT License.");
    // FileVersion and ProductVersion come from Cargo.toml's version.
    res.compile().expect("could not embed the Windows resources");
}

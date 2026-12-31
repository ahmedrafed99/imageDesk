//! Embeds the icon in the Windows executables.
//! assets/icon.ico is made from assets/icon.svg by tools/make-icon.ps1.

fn main() {
    const ICON: &str = "assets/icon.ico";
    println!("cargo:rerun-if-changed={ICON}");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    if windows && std::path::Path::new(ICON).exists() {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(ICON);
        resource.compile().expect("cannot embed the icon");
    }
}

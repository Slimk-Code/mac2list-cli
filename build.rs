use std::env;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let icon = Path::new("assets/icon.ico");
    if !icon.exists() {
        println!(
            "cargo:warning=assets/icon.ico not found - building without an app icon \
             (drop your .ico there and rebuild)"
        );
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let major = env::var("CARGO_PKG_VERSION_MAJOR").unwrap_or_else(|_| "0".into());
    let minor = env::var("CARGO_PKG_VERSION_MINOR").unwrap_or_else(|_| "0".into());
    let patch = env::var("CARGO_PKG_VERSION_PATCH").unwrap_or_else(|_| "0".into());
    let numeric = format!("{major}.{minor}.{patch}.0");

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon.to_str().expect("icon path is not valid UTF-8"));
    resource.set("ProductName", "Mac2List");
    resource.set("FileDescription", &format!("Mac2List v{version}"));
    resource.set("FileVersion", &numeric);
    resource.set("ProductVersion", &numeric);
    resource.set("OriginalFilename", "mac2list.exe");

    if let Err(error) = resource.compile() {
        println!("cargo:warning=could not embed the app icon: {error}");
    }
}

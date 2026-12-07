use std::env;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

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

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon.to_str().expect("icon path is not valid UTF-8"));
    resource.set("ProductName", "Mac2List");
    resource.set("FileDescription", "Mac2List V1.0");
    resource.set("FileVersion", "1.0.0.0");
    resource.set("ProductVersion", "1.0.0.0");
    resource.set("OriginalFilename", "mac2list.exe");

    if let Err(error) = resource.compile() {
        println!("cargo:warning=could not embed the app icon: {error}");
    }
}

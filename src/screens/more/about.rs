use crate::ui::{self, FRAME_WIDTH, MARGIN};

pub fn render() {
    let version = env!("CARGO_PKG_VERSION");

    ui::clear();
    ui::header("More / About", &format!("v{version}"));
    println!("{MARGIN}Mac2List");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));
    println!("{MARGIN}Version      {version}");
    println!(
        "{MARGIN}Platform     {} {}",
        platform(),
        std::env::consts::ARCH
    );
    println!("{MARGIN}License      MIT");
    println!("{MARGIN}Repository   github.com/Slimk-Code/mac2list-cli");

    ui::pad_body(6);
    ui::footer_back("");
}

fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    }
}

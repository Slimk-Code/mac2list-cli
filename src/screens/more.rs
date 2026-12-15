use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::ui::{self, FRAME_WIDTH, MARGIN};

pub fn render(from_mac: bool) {
    let menu = if from_mac {
        "[1-3] Select  |  [X] Xtream"
    } else {
        "[1-3] Select  |  [M] MAC"
    };

    ui::clear();
    ui::header("More", ui::APP_NAME);

    let header = format!("[#] {:<35}   {}", "Action", "Status");
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));
    println!();

    println!("{MARGIN}[1] {:<35}   Coming soon", "Find in all providers");
    println!("{MARGIN}[2] {:<35}   Coming soon", "Scan all providers");
    println!();
    println!();
    println!();
    println!("{MARGIN}[3] {:<35}   Coming soon", "Settings");

    ui::pad_body(9);
    ui::footer_back(menu);
}

pub fn coming_soon(feature: &str) {
    println!();
    println!();
    println!("{MARGIN}[i] {feature} — will be coded next time.");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

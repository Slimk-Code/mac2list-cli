use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::ui::{self, FRAME_WIDTH, MARGIN};

pub fn render(from_mac: bool) {
    let menu = if from_mac {
        "[1-3] Select  |  [X] Xtream  |  [B] Back  |  [Q] Quit"
    } else {
        "[1-3] Select  |  [M] MAC  |  [B] Back  |  [Q] Quit"
    };

    ui::clear();
    ui::header(&format!("{} — More", ui::APP_NAME));

    let header = format!("[#] {:<35}   {}", "Action", "Status");
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));
    println!();

    println!(
        "{MARGIN}[1] {:<35}   {}",
        "Find in all providers", "Coming soon"
    );
    println!(
        "{MARGIN}[2] {:<35}   {}",
        "Scan all providers", "Coming soon"
    );
    println!();
    println!();
    println!();
    println!("{MARGIN}[3] {:<35}   {}", "Settings", "Coming soon");

    ui::footer(menu);
}

pub fn coming_soon(feature: &str) {
    println!();
    println!();
    println!("{MARGIN}[i] {feature} — will be coded next time.");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

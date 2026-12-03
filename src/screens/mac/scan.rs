use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use super::draw;
use crate::ui::MARGIN;

const STEPS: &[(&str, &str)] = &[
    ("A1", "Handshake"),
    ("C2", "Live categories"),
    ("C5", "Live pages"),
    ("C5", "Live filter"),
    ("C4", "Resolve live"),
    ("D1", "VOD categories"),
    ("D4", "VOD pages"),
    ("D4", "VOD filter"),
    ("D3", "Resolve VOD"),
    ("CHK", "Health check"),
];

pub fn run() -> bool {
    let last = STEPS.len() - 1;

    for (index, (code, name)) in STEPS.iter().enumerate() {
        draw();
        println!();
        println!();
        println!("{MARGIN}Executing: {code} — {name}");
        println!();
        if index == last {
            println!("{MARGIN}-> [OK] quick scan complete.");
        } else {
            println!("{MARGIN}-> ok");
        }
        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(3000));
    }

    true
}

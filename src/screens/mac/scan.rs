use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use super::draw;
use crate::core::steps::{self, Scan};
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

pub fn run(portal: &str, mac: &str) -> Result<(), String> {
    let mut scan = Scan::new(portal, mac);
    let last = STEPS.len() - 1;

    for (index, (code, name)) in STEPS.iter().copied().enumerate() {
        draw();
        println!();
        println!();
        println!("{MARGIN}Executing: {code} — {name}");
        println!();

        let step = match (code, name) {
            ("A1", _) => Some(steps::handshake::run(&mut scan)),
            ("C2", _) => Some(steps::live::categories(&mut scan)),
            ("C5", "Live pages") => Some(fetch_pages(&mut scan)),
            ("C5", "Live filter") => Some(steps::live::filter(&mut scan)),
            _ => None,
        };

        match step {
            Some(Ok(line)) => println!("{MARGIN}-> {line}"),
            Some(Err(err)) => {
                println!("{MARGIN}-> [!] {name} failed — {}.", err.detail);
                let _ = std::io::stdout().flush();
                sleep(Duration::from_millis(3000));
                return Err(err.line());
            }
            None => {
                if index == last {
                    println!("{MARGIN}-> [OK] quick scan complete.");
                } else {
                    println!("{MARGIN}-> ok");
                }
            }
        }

        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(3000));
    }

    Ok(())
}

fn fetch_pages(scan: &mut Scan) -> Result<String, steps::StepError> {
    let mut bar = |done: usize, total: usize| {
        print!("\r{MARGIN}-> Fetching: [{done}/{total}]");
        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(100));
    };

    let result = steps::live::pages(scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    result
}

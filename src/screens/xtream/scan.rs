use std::io::Write;
use std::thread::sleep;
use std::time::{Duration, Instant};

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
    ("B1", "Expiry"),
];

pub struct Outcome {
    pub error: Option<String>,
    pub health: String,
    pub expiry: String,
}

pub fn run(portal: &str, username: &str) -> Outcome {
    let mut scan = Scan::new(portal, username);
    let mut health = "-".to_string();

    for (code, name) in STEPS.iter().copied() {
        draw(0);
        println!();
        println!();
        println!("{MARGIN}Executing: {code} — {name}");
        println!();

        let step = match (code, name) {
            ("A1", _) => Some(steps::handshake::run(&mut scan)),
            ("C2", _) => Some(steps::live::categories(&mut scan)),
            ("C5", "Live pages") => Some(run_fetch(&mut scan, steps::live::pages)),
            ("C5", "Live filter") => Some(steps::live::filter(&mut scan)),
            ("C4", "Resolve live") => Some(run_resolve(&mut scan, steps::live::resolve)),
            ("D1", _) => Some(steps::vod::categories(&mut scan)),
            ("D4", "VOD pages") => Some(run_fetch(&mut scan, steps::vod::pages)),
            ("D4", "VOD filter") => Some(steps::vod::filter(&mut scan)),
            ("D3", _) => Some(run_resolve(&mut scan, steps::vod::resolve)),
            ("CHK", _) => Some(run_check(&mut scan, &mut health)),
            ("B1", _) => Some(Ok(steps::expiry::run(&mut scan))),
            _ => None,
        };

        match step {
            Some(Ok(line)) => println!("{MARGIN}-> {line}"),
            Some(Err(err)) => {
                println!("{MARGIN}-> [!] {name} failed — {}.", err.detail);
                let _ = std::io::stdout().flush();
                sleep(Duration::from_millis(1500));
                return Outcome {
                    error: Some(err.line()),
                    health,
                    expiry: scan.expiry.clone(),
                };
            }
            None => println!("{MARGIN}-> ok"),
        }

        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(1500));
    }

    println!("{MARGIN}-> [OK] quick scan complete.");

    Outcome {
        error: None,
        health,
        expiry: scan.expiry.clone(),
    }
}

type PagesStep = fn(&mut Scan, &mut dyn FnMut(usize, usize)) -> Result<String, steps::StepError>;
type ResolveStep =
    fn(&mut Scan, &mut dyn FnMut(usize, usize, usize)) -> Result<String, steps::StepError>;

fn run_fetch(scan: &mut Scan, step: PagesStep) -> Result<String, steps::StepError> {
    let mut last: Option<Instant> = None;
    let mut bar = |done: usize, total: usize| {
        let now = Instant::now();
        let due = last.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(100));
        if !due && done != total {
            return;
        }
        last = Some(now);

        let line = format!("{MARGIN}-> Fetching: [{done}/{total}]");
        print!("\r{:<60}", line);
        let _ = std::io::stdout().flush();
    };

    let result = step(scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    result
}

fn run_resolve(scan: &mut Scan, step: ResolveStep) -> Result<String, steps::StepError> {
    let mut last: Option<Instant> = None;
    let mut bar = |done: usize, total: usize, fails: usize| {
        let now = Instant::now();
        let due = last.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(300));
        if !due && done != total {
            return;
        }
        last = Some(now);

        let mut line = format!("{MARGIN}-> Resolving: [{done}/{total}]");
        if fails > 0 {
            line.push_str(&format!("  |  {fails} failed"));
        }
        print!("\r{:<60}", line);
        let _ = std::io::stdout().flush();
    };

    let result = step(scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    result
}

fn run_check(scan: &mut Scan, health: &mut String) -> Result<String, steps::StepError> {
    let mut last: Option<Instant> = None;
    let mut bar = |side: &'static str, done: usize, total: usize, fails: usize| {
        let now = Instant::now();
        let due = last.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(500));
        if !due {
            return;
        }
        last = Some(now);

        let mut line = format!("{MARGIN}-> Checking {side}: [{done}/{total}]");
        if fails > 0 {
            line.push_str(&format!("  |  {fails} failed"));
        }
        print!("\r{:<60}", line);
        let _ = std::io::stdout().flush();
    };

    let result = steps::health::run(&mut *scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    if let Some(percent) = scan.health {
        *health = format!("{percent}%");
    }

    result
}

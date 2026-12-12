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
    ("CHK", "Metrics"),
    ("B1", "Expiry"),
];

const HEALTH_STEPS: &[(&str, &str)] = &[
    ("A1", "Handshake"),
    ("C2", "Live categories"),
    ("C5", "Live pages"),
    ("C5", "Live filter"),
    ("C4", "Resolve live"),
    ("D1", "VOD categories"),
    ("D4", "VOD pages"),
    ("D4", "VOD filter"),
    ("D3", "Resolve VOD"),
];

pub struct Outcome {
    pub error: Option<String>,
    pub health: String,
    pub lifetime: String,
    pub speed: String,
    pub expiry: String,
}

pub fn run(portal: &str, username: &str) -> Outcome {
    run_steps(portal, username, STEPS, true)
}

pub fn run_health(portal: &str, username: &str) -> Outcome {
    run_steps(portal, username, HEALTH_STEPS, false)
}

fn run_steps(
    portal: &str,
    username: &str,
    plan: &[(&str, &str)],
    with_lifetime: bool,
) -> Outcome {
    let mut scan = Scan::new(portal, username);
    let mut health = "-".to_string();
    let mut lifetime = "-".to_string();
    let mut speed = "-".to_string();

    for (code, name) in plan.iter().copied() {
        if with_lifetime {
            draw(0);
        } else {
            super::provider::draw(portal, username);
        }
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
            ("CHK", _) => Some(run_metrics(
                &mut scan,
                &mut health,
                &mut lifetime,
                &mut speed,
            )),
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
                    lifetime,
                    speed,
                    expiry: scan.expiry.clone(),
                };
            }
            None => println!("{MARGIN}-> ok"),
        }

        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(1500));
    }

    if !with_lifetime {
        let percent = steps::health::percent(&scan);
        scan.health = Some(percent);
        health = format!("{percent}%");
        println!("{MARGIN}-> [OK] health {percent}%.");
    }

    println!(
        "{MARGIN}-> [OK] {} complete.",
        if with_lifetime {
            "quick scan"
        } else {
            "health scan"
        }
    );

    Outcome {
        error: None,
        health,
        lifetime,
        speed,
        expiry: scan.expiry.clone(),
    }
}

type PagesStep = fn(&mut Scan, &mut dyn FnMut(usize, usize)) -> Result<String, steps::StepError>;
type ResolveStep =
    fn(&mut Scan, &mut dyn FnMut(usize, usize, usize, usize)) -> Result<String, steps::StepError>;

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
    let mut bar = |done: usize, total: usize, fails: usize, alive: usize| {
        let now = Instant::now();
        let due = last.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(300));
        if !due && done != total {
            return;
        }
        last = Some(now);

        let mut line = format!("{MARGIN}-> Resolving: [{done}/{total}]  alive: {alive}");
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

fn run_metrics(
    scan: &mut Scan,
    health: &mut String,
    lifetime: &mut String,
    speed: &mut String,
) -> Result<String, steps::StepError> {
    let percent = steps::health::percent(scan);
    scan.health = Some(percent);
    *health = format!("{percent}%");

    let mut bar = |done: usize, total: usize, avg: Option<f64>, rate: Option<f64>| {
        let text = match avg {
            Some(value) => format!("{value:.1}s"),
            None => "-".to_string(),
        };
        let rate_text = match rate {
            Some(value) => steps::metrics::format_speed(value),
            None => "-".to_string(),
        };
        let line = format!("{MARGIN}-> Metrics: [{done}/{total}]  avg: {text}  {rate_text}");
        print!("\r{:<72}", line);
        let _ = std::io::stdout().flush();
    };

    let metrics = steps::metrics::run(scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    *lifetime = metrics.lifetime.clone();
    *speed = metrics.speed.clone();

    Ok(format!(
        "[OK] health {percent}% — lifetime {} — speed {}.",
        metrics.lifetime, metrics.speed
    ))
}

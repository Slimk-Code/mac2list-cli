use std::io::Write;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::draw;
use crate::core::steps::{self, Scan};
use crate::core::utils::domain_of;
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

    let header = format!(
        "{} scan: {} - {}",
        if with_lifetime { "Fast" } else { "Health" },
        domain_of(portal),
        username
    );
    let total = plan.iter().filter(|(_, name)| !is_filter(name)).count();
    let mut step_no = 0usize;

    if with_lifetime {
        draw(0);
    } else {
        super::provider::draw(portal, username);
    }
    println!();
    println!();
    println!("{MARGIN}{header}");
    println!();

    for (code, name) in plan.iter().copied() {
        let filter = is_filter(name);

        if !filter {
            step_no += 1;
        }

        let prefix = if filter {
            format!("-> {}: ", phrase(name))
        } else {
            format!("-> step {step_no}/{total} — {}: ", phrase(name))
        };

        if code == "CHK" {
            let probe = format!("{MARGIN}{prefix}");
            print!("\r{probe:<110}");
            let _ = std::io::stdout().flush();
        }

        let step = match (code, name) {
            ("A1", _) => Some(steps::handshake::run(&mut scan)),
            ("C2", _) => Some(steps::live::categories(&mut scan)),
            ("C5", "Live pages") => Some(run_fetch(&mut scan, &prefix, steps::live::pages)),
            ("C5", "Live filter") => Some(steps::live::filter(&mut scan)),
            ("C4", "Resolve live") => Some(run_resolve(&mut scan, &prefix, steps::live::resolve)),
            ("D1", _) => Some(steps::vod::categories(&mut scan)),
            ("D4", "VOD pages") => Some(run_fetch(&mut scan, &prefix, steps::vod::pages)),
            ("D4", "VOD filter") => Some(steps::vod::filter(&mut scan)),
            ("D3", _) => Some(run_resolve(&mut scan, &prefix, steps::vod::resolve)),
            ("CHK", _) => Some(run_metrics(
                &mut scan,
                &prefix,
                &mut health,
                &mut lifetime,
                &mut speed,
            )),
            ("B1", _) => Some(Ok(steps::expiry::run(&mut scan))),
            _ => None,
        };

        match step {
            Some(Ok(line)) => {
                if !filter {
                    let text = format!("{MARGIN}{prefix}{}", clean(&line));
                    print!("\r{text:<110.110}");
                }
            }
            Some(Err(err)) => {
                if filter {
                    println!();
                }
                let text = format!("{MARGIN}{prefix}failed - {}.", err.detail);
                print!("\r{text:<110.110}");
                let _ = std::io::stdout().flush();
                println!();
                sleep(Duration::from_millis(1500));
                return Outcome {
                    error: Some(err.line()),
                    health,
                    lifetime,
                    speed,
                    expiry: scan.expiry.clone(),
                };
            }
            None => {
                if !filter {
                    let text = format!("{MARGIN}{prefix}ok");
                    print!("\r{text:<110.110}");
                }
            }
        }

        if !filter {
            let _ = std::io::stdout().flush();
            sleep(Duration::from_millis(1500));
        }
    }

    println!();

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

fn run_fetch(
    scan: &mut Scan,
    prefix: &str,
    step: PagesStep,
) -> Result<String, steps::StepError> {
    let mut last: Option<Instant> = None;
    let mut bar = |done: usize, total: usize| {
        let now = Instant::now();
        let due = last.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(100));
        if !due && done != total {
            return;
        }
        last = Some(now);

        let line = format!("{MARGIN}{prefix}[{done}/{total}]");
        print!("\r{:<110}", line);
        let _ = std::io::stdout().flush();
    };

    let result = step(scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    result
}

fn run_resolve(
    scan: &mut Scan,
    prefix: &str,
    step: ResolveStep,
) -> Result<String, steps::StepError> {
    let mut last: Option<Instant> = None;
    let mut bar = |done: usize, total: usize, fails: usize, alive: usize| {
        let now = Instant::now();
        let due = last.is_none_or(|at| now.duration_since(at) >= Duration::from_millis(300));
        if !due && done != total {
            return;
        }
        last = Some(now);

        let mut line = format!("{MARGIN}{prefix}[{done}/{total}]  alive: {alive}");
        if fails > 0 {
            line.push_str(&format!("  |  {fails} failed"));
        }
        print!("\r{:<110}", line);
        let _ = std::io::stdout().flush();
    };

    let result = step(scan, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

    result
}

fn run_metrics(
    scan: &mut Scan,
    prefix: &str,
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
        let line = format!("{MARGIN}{prefix}[{done}/{total}]  avg: {text}  {rate_text}");
        print!("\r{:<110}", line);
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

fn is_filter(name: &str) -> bool {
    matches!(name, "Live filter" | "VOD filter")
}

fn phrase(name: &str) -> &str {
    match name {
        "Handshake" => "handshake",
        "Live categories" => "live categories",
        "Live pages" => "fetching live pages",
        "Live filter" => "filtering live channels",
        "Resolve live" => "resolving live links",
        "VOD categories" => "VOD categories",
        "VOD pages" => "fetching VOD pages",
        "VOD filter" => "filtering VOD titles",
        "Resolve VOD" => "resolving VOD links",
        "Metrics" => "measuring metrics",
        "Expiry" => "checking expiry",
        other => other,
    }
}

fn clean(result: &str) -> &str {
    result.trim_start_matches("[OK] ").trim_end_matches('.')
}

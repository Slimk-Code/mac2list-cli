use std::io::Read;
use std::time::{Duration, Instant};

use super::Scan;

const MAX_CONNECTIONS: usize = 10;
const TOTAL_BUDGET_SECS: u64 = 60;
const PER_CONNECTION_CAP_SECS: u64 = 30;

enum Sample {
    Closed(f64),
    Cut,
}

/// Measures the live-stream lifetime (first body chunk -> last body chunk) across the
/// alive links and returns the display value ("-", "12.3s" or "30+").
pub fn run(scan: &Scan, progress: &mut dyn FnMut(usize, usize, Option<f64>)) -> String {
    let links = &scan.lifetime_links;
    if links.is_empty() {
        return "-".to_string();
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(PER_CONNECTION_CAP_SECS))
        .build();

    let total_start = Instant::now();
    let mut samples: Vec<f64> = Vec::new();
    let mut cut_any = false;
    let mut index = 0usize;

    while samples.len() < MAX_CONNECTIONS
        && total_start.elapsed() < Duration::from_secs(TOTAL_BUDGET_SECS)
    {
        let url = &links[index % links.len()];

        match measure(&agent, url) {
            Sample::Closed(lifetime) => samples.push(lifetime),
            Sample::Cut => {
                samples.push(PER_CONNECTION_CAP_SECS as f64);
                cut_any = true;
            }
        }

        index += 1;
        progress(samples.len(), MAX_CONNECTIONS, Some(average(&samples)));
    }

    if samples.is_empty() {
        return "-".to_string();
    }

    if cut_any {
        "30+".to_string()
    } else {
        format!("{:.1}s", average(&samples))
    }
}

fn average(samples: &[f64]) -> f64 {
    samples.iter().sum::<f64>() / samples.len() as f64
}

fn measure(agent: &ureq::Agent, url: &str) -> Sample {
    let start = Instant::now();

    let response = match agent.get(url).call() {
        Ok(response) => response,
        Err(_) => return Sample::Cut,
    };

    let mut reader = response.into_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut first: Option<Instant> = None;
    let mut last: Option<Instant> = None;

    loop {
        // We enforce the cap ourselves: a stream still open at 30 s is cut by us.
        // A stream that closes on its own returns `Ok(0)` and stays a clean sample.
        if start.elapsed() >= Duration::from_secs(PER_CONNECTION_CAP_SECS) {
            return Sample::Cut;
        }

        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(_) => {
                let now = Instant::now();

                if first.is_none() {
                    first = Some(now);
                }

                last = Some(now);
            }
            Err(_) => return Sample::Cut,
        }
    }

    match (first, last) {
        (Some(first), Some(last)) => {
            Sample::Closed(last.duration_since(first).as_secs_f64())
        }
        _ => Sample::Cut,
    }
}

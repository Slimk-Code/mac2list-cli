use std::io::Read;
use std::time::{Duration, Instant};

use super::Scan;

const MAX_CONNECTIONS: usize = 10;
const TOTAL_BUDGET_SECS: u64 = 60;
const PER_CONNECTION_CAP_SECS: u64 = 30;

pub struct Metrics {
    pub lifetime: String,
    pub speed: String,
}

struct Sample {
    lifetime: f64,
    bytes: u64,
    capped: bool,
}

/// Measures live-stream lifetime (first body chunk -> last body chunk) and throughput
/// across the alive links.
///
/// A connection we stop at the 30 s cap counts as 30 s. A connection that ends on its
/// own (or breaks) counts its real measured lifetime. `30+` is shown only when every
/// sampled connection was cut by us at the cap.
pub fn run(
    scan: &Scan,
    progress: &mut dyn FnMut(usize, usize, Option<f64>, Option<f64>),
) -> Metrics {
    let links = &scan.metric_links;
    if links.is_empty() {
        return Metrics {
            lifetime: "-".to_string(),
            speed: "-".to_string(),
        };
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(PER_CONNECTION_CAP_SECS))
        .build();

    let total_start = Instant::now();
    let mut samples: Vec<Sample> = Vec::new();
    let mut index = 0usize;

    while samples.len() < MAX_CONNECTIONS
        && total_start.elapsed() < Duration::from_secs(TOTAL_BUDGET_SECS)
    {
        let url = &links[index % links.len()];

        samples.push(measure(&agent, url));

        index += 1;
        progress(
            samples.len(),
            MAX_CONNECTIONS,
            Some(average_lifetime(&samples)),
            total_speed(&samples),
        );
    }

    if samples.is_empty() {
        return Metrics {
            lifetime: "-".to_string(),
            speed: "-".to_string(),
        };
    }

    Metrics {
        lifetime: display_lifetime(&samples),
        speed: display_speed(total_speed(&samples)),
    }
}

fn average_lifetime(samples: &[Sample]) -> f64 {
    samples.iter().map(|sample| sample.lifetime).sum::<f64>() / samples.len() as f64
}

/// Bytes per second, using the same lifetimes as the average (a capped connection is 30 s).
fn total_speed(samples: &[Sample]) -> Option<f64> {
    let seconds: f64 = samples.iter().map(|sample| sample.lifetime).sum();
    if seconds <= 0.0 {
        return None;
    }

    let bytes: u64 = samples.iter().map(|sample| sample.bytes).sum();
    Some(bytes as f64 / seconds)
}

fn display_lifetime(samples: &[Sample]) -> String {
    if samples.iter().all(|sample| sample.capped) {
        return "30+".to_string();
    }

    format!("{:.1}s", average_lifetime(samples))
}

fn display_speed(speed: Option<f64>) -> String {
    match speed {
        Some(bytes_per_sec) => format_speed(bytes_per_sec),
        None => "-".to_string(),
    }
}

pub(crate) fn format_speed(bytes_per_sec: f64) -> String {
    let bps = bytes_per_sec * 8.0;

    if bps >= 1_000_000.0 {
        format!("{:.1}Mbps", bps / 1_000_000.0)
    } else if bps >= 1_000.0 {
        format!("{:.0}Kbps", bps / 1_000.0)
    } else {
        format!("{bps:.0}bps")
    }
}

fn measure(agent: &ureq::Agent, url: &str) -> Sample {
    let start = Instant::now();

    let response = match agent.get(url).call() {
        Ok(response) => response,
        Err(_) => {
            return Sample {
                lifetime: start.elapsed().as_secs_f64(),
                bytes: 0,
                capped: false,
            };
        }
    };

    let mut reader = response.into_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut first: Option<Instant> = None;
    let mut last: Option<Instant> = None;
    let mut bytes = 0u64;

    loop {
        // We enforce the cap ourselves: a stream still open at 30 s is cut by us.
        // A stream that closes on its own returns `Ok(0)` and stays a clean sample.
        if start.elapsed() >= Duration::from_secs(PER_CONNECTION_CAP_SECS) {
            return Sample {
                lifetime: PER_CONNECTION_CAP_SECS as f64,
                bytes,
                capped: true,
            };
        }

        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let now = Instant::now();

                if first.is_none() {
                    first = Some(now);
                }

                last = Some(now);
                bytes += n as u64;
            }
            Err(_) => {
                let lifetime = match (first, last) {
                    (Some(first), Some(last)) => last.duration_since(first).as_secs_f64(),
                    _ => start.elapsed().as_secs_f64(),
                };
                return Sample {
                    lifetime,
                    bytes,
                    capped: false,
                };
            }
        }
    }

    match (first, last) {
        (Some(first), Some(last)) => Sample {
            lifetime: last.duration_since(first).as_secs_f64(),
            bytes,
            capped: false,
        },
        _ => Sample {
            lifetime: start.elapsed().as_secs_f64(),
            bytes,
            capped: false,
        },
    }
}

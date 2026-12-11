use std::io::Read;
use std::time::Duration;

use super::{Scan, StepError};

const TIMEOUT_SECS: u64 = 5;
pub(crate) const ALIVE_TARGET: usize = 10;

#[allow(dead_code)]
pub fn run(
    scan: &mut Scan,
    progress: &mut dyn FnMut(&'static str, usize, usize, usize),
) -> Result<String, StepError> {
    let total_links = scan
        .live_channels
        .iter()
        .filter(|live| !live.channel.resolved_url.is_empty())
        .count()
        + scan
            .vod_movies
            .iter()
            .filter(|vod| !vod.movie.resolved_url.is_empty())
            .count();

    if total_links == 0 {
        scan.health = Some(0);
        return Err(StepError::new("check", "empty"));
    }

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(TIMEOUT_SECS))
        .build();

    let (live_alive, live_checked, live_error) = {
        let links: Vec<&str> = scan
            .live_channels
            .iter()
            .map(|live| live.channel.resolved_url.as_str())
            .filter(|url| !url.is_empty())
            .collect();
        check_side(&agent, "live", &links, &mut *progress)
    };

    let (vod_alive, vod_checked, vod_error) = {
        let links: Vec<&str> = scan
            .vod_movies
            .iter()
            .map(|vod| vod.movie.resolved_url.as_str())
            .filter(|url| !url.is_empty())
            .collect();
        check_side(&agent, "VOD", &links, &mut *progress)
    };

    let checked = live_checked + vod_checked;
    let alive = live_alive + vod_alive;
    let first_error = live_error.or(vod_error);

    // Each side stops at ALIVE_TARGET alive; both sides at the target means 100%.
    // Otherwise health is alive / checked links, not total links.
    let percent = if live_alive >= ALIVE_TARGET && vod_alive >= ALIVE_TARGET {
        100
    } else if checked > 0 {
        alive * 100 / checked
    } else {
        0
    };

    scan.health = Some(percent);

    if checked == 0 {
        return Err(StepError::new("check", "empty"));
    }

    if alive == 0 {
        return Err(StepError::new(
            "check",
            first_error.unwrap_or_else(|| "unknown".to_string()),
        ));
    }

    Ok(format!("[OK] health {percent}%."))
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(TIMEOUT_SECS))
        .build()
}

pub(crate) fn percent(scan: &Scan) -> usize {
    if scan.live_alive >= ALIVE_TARGET && scan.vod_alive >= ALIVE_TARGET {
        100
    } else {
        let checked = scan.live_checked + scan.vod_checked;
        let alive = scan.live_alive + scan.vod_alive;

        if checked > 0 {
            alive * 100 / checked
        } else {
            0
        }
    }
}

fn check_side(
    agent: &ureq::Agent,
    label: &'static str,
    links: &[&str],
    progress: &mut dyn FnMut(&'static str, usize, usize, usize),
) -> (usize, usize, Option<String>) {
    let total = links.len();
    let mut alive = 0usize;
    let mut checked = 0usize;
    let mut failed = 0usize;
    let mut first_error: Option<String> = None;

    for &url in links {
        if alive >= ALIVE_TARGET {
            break;
        }

        checked += 1;

        match check_link(agent, url) {
            Ok(()) => alive += 1,
            Err(reason) => {
                failed += 1;
                if first_error.is_none() {
                    first_error = Some(reason);
                }
            }
        }

        progress(label, checked, total, failed);
    }

    (alive, checked, first_error)
}

pub(crate) fn check_link(agent: &ureq::Agent, url: &str) -> Result<(), String> {
    let response = match agent.get(url).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _)) => return Err(format!("HTTP {code}")),
        Err(ureq::Error::Transport(err)) => {
            let text = err.to_string().to_lowercase();
            return Err(if text.contains("timeout") || text.contains("timed out") {
                "timeout".to_string()
            } else {
                "connection".to_string()
            });
        }
    };

    if response.status() != 200 {
        return Err(format!("HTTP {}", response.status()));
    }

    let mut buf = [0u8; 32768];
    let mut reader = response.into_reader();

    match reader.read(&mut buf) {
        Ok(0) => Err("no-data".to_string()),
        Ok(_) => Ok(()),
        Err(_) => Err("no-data".to_string()),
    }
}

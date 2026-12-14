use std::io::Read;
use std::time::Duration;

use super::Scan;

const TIMEOUT_SECS: u64 = 5;
pub(crate) const ALIVE_TARGET: usize = 10;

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

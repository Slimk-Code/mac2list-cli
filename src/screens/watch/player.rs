use std::io::Write;
use std::net::TcpListener;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::Duration;

use crate::ui::MARGIN;

const REWIND_SECONDS: u64 = 3;
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const NEAR_END_SECONDS: u64 = 5;
const RESET_MAX_TIME: u64 = 5;

struct Status {
    time: u64,
    length: u64,
}

/// Plays a VOD URL with VLC's HTTP interface. VLC stays open while we poll;
/// when it reconnects and restarts near 0, we seek it back to `last - 3`.
pub fn play(vlc: &str, url: &str) {
    let port = free_port();
    let password = format!("mac2list{port}");
    let auth = format!("Basic {}", base64(&format!(":{password}")));

    let spawned = Command::new(vlc)
        .arg("--repeat")
        .arg("--extraintf")
        .arg("http")
        .arg("--http-host")
        .arg("127.0.0.1")
        .arg("--http-port")
        .arg(port.to_string())
        .arg("--http-password")
        .arg(&password)
        .arg(url)
        .spawn();

    let mut child = match spawned {
        Ok(child) => child,
        Err(_) => {
            println!("{MARGIN}[!] Could not launch VLC.");
            return;
        }
    };

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(700))
        .build();
    let base = format!("http://127.0.0.1:{port}/requests/status.json");

    let mut last = 0u64;
    let mut length = 0u64;
    let mut grace = 0u8;

    loop {
        if exited(&mut child) {
            break;
        }

        sleep(POLL_INTERVAL);

        if exited(&mut child) {
            break;
        }

        let Some(status) = fetch(&agent, &base, &auth) else {
            continue;
        };
        if status.length > 0 {
            length = status.length;
        }
        let time = status.time;

        if grace > 0 {
            grace -= 1;
            if time >= last.saturating_sub(REWIND_SECONDS) {
                last = time;
            }
            print_status(time, length);
            continue;
        }

        // Natural end: VLC repeats from 0, do not seek back.
        if length > 0 && last >= length.saturating_sub(NEAR_END_SECONDS) && time <= RESET_MAX_TIME {
            last = time;
            print_status(time, length);
            continue;
        }

        // Stream reconnected and restarted near 0: continue from last - 3.
        if time <= RESET_MAX_TIME && last >= time + NEAR_END_SECONDS {
            let target = last.saturating_sub(REWIND_SECONDS);
            if send_seek(&agent, &base, &auth, target) {
                last = target;
                grace = 2;
                print_status(target, length);
                continue;
            }
        }

        last = time;
        print_status(time, length);
    }

    println!();
}

fn exited(child: &mut Child) -> bool {
    matches!(child.try_wait(), Ok(Some(_)))
}

fn fetch(agent: &ureq::Agent, base: &str, auth: &str) -> Option<Status> {
    let body = agent
        .get(base)
        .set("Authorization", auth)
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let value: serde_json::Value = serde_json::from_str(&body).ok()?;

    Some(Status {
        time: seconds(value.get("time")),
        length: seconds(value.get("length")),
    })
}

fn send_seek(agent: &ureq::Agent, base: &str, auth: &str, target: u64) -> bool {
    let url = format!("{base}?command=seek&val={target}");
    match agent.get(&url).set("Authorization", auth).call() {
        Ok(response) => {
            let _ = response.into_string();
            true
        }
        Err(_) => false,
    }
}

fn seconds(value: Option<&serde_json::Value>) -> u64 {
    let Some(value) = value else {
        return 0;
    };

    value
        .as_u64()
        .or_else(|| value.as_f64().map(|number| number.max(0.0) as u64))
        .unwrap_or(0)
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .ok()
        .and_then(|listener| listener.local_addr().ok())
        .map(|address| address.port())
        .unwrap_or(8080)
}

fn base64(input: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let bytes = input.as_bytes();
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);

    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = *chunk.get(1).unwrap_or(&0) as u32;
        let third = *chunk.get(2).unwrap_or(&0) as u32;
        let combined = (first << 16) | (second << 8) | third;

        output.push(TABLE[((combined >> 18) & 63) as usize] as char);
        output.push(TABLE[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            output.push(TABLE[((combined >> 6) & 63) as usize] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(TABLE[(combined & 63) as usize] as char);
        } else {
            output.push('=');
        }
    }

    output
}

fn print_status(time: u64, length: u64) {
    let text = if length > 0 {
        format!("Playing  {} / {}", clock(time), clock(length))
    } else {
        format!("Playing  {}", clock(time))
    };

    print!("\r{MARGIN}{text:<45}");
    let _ = std::io::stdout().flush();
}

fn clock(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

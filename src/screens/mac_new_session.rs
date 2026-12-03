use std::io::Write;
use std::time::Duration;

use crate::ui::{self, MARGIN};

const TITLE: &str = "Mac2List Advanced v1.2 — Page 1/1 — 0 saved";
const MENU: &str = "[N] New session | [X] Xtream2List | [Q] Quit";

const MSG_PROVIDER_EMPTY: &str = "[!] Provider cannot be empty.";
const MSG_MAC_EMPTY: &str = "[!] MAC cannot be empty.";
const MSG_MAC_INVALID: &str = "[!] Invalid MAC address format. Use format: 00:1A:79:XX:XX:XX";
const NOTICE_SECS: u64 = 2;

pub fn run() -> Option<(String, String)> {
    let provider = loop {
        render(None);
        let value = ask("Provider")?;
        if value.is_empty() {
            notice(MSG_PROVIDER_EMPTY);
            continue;
        }
        break value;
    };

    let mac = loop {
        render(Some(&provider));
        let value = ask("MAC")?;
        if value.is_empty() {
            notice(MSG_MAC_EMPTY);
            continue;
        }
        if !valid_mac(&value) {
            notice(MSG_MAC_INVALID);
            continue;
        }
        break value;
    };

    Some((provider, mac))
}

fn render(provider: Option<&str>) {
    ui::clear();
    ui::header(TITLE);
    ui::section("No saved sessions.");
    ui::footer(MENU);
    println!();
    println!();
    if let Some(value) = provider {
        println!("{MARGIN}Provider : {value}");
    }
}

fn ask(label: &str) -> Option<String> {
    print!("{MARGIN}{label} : ");
    let _ = std::io::stdout().flush();

    let mut input = String::new();
    if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
        return None;
    }
    Some(input.trim().to_string())
}

fn notice(text: &str) {
    println!();
    println!("{MARGIN}{text}");
    let _ = std::io::stdout().flush();
    std::thread::sleep(Duration::from_secs(NOTICE_SECS));
}

fn valid_mac(mac: &str) -> bool {
    let bytes = mac.as_bytes();
    if bytes.len() != 17 {
        return false;
    }
    for (i, byte) in bytes.iter().enumerate() {
        if matches!(i, 2 | 5 | 8 | 11 | 14) {
            if *byte != b':' && *byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

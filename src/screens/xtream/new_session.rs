use std::io::Write;
use std::time::Duration;

use crate::ui::MARGIN;

const MSG_URL_EMPTY: &str = "[!] URL cannot be empty.";
const MSG_USERNAME_EMPTY: &str = "[!] Username cannot be empty.";
const NOTICE_SECS: u64 = 2;

pub fn run() -> Option<(String, String, String)> {
    let portal = loop {
        render(None, None);
        let value = ask("URL")?;
        if value.is_empty() {
            notice(MSG_URL_EMPTY);
            continue;
        }
        break value;
    };

    let username = loop {
        render(Some(&portal), None);
        let value = ask("Username")?;
        if value.is_empty() {
            notice(MSG_USERNAME_EMPTY);
            continue;
        }
        break value;
    };

    render(Some(&portal), Some(&username));
    let password = ask("Password")?;

    Some((portal, username, password))
}

fn render(portal: Option<&str>, username: Option<&str>) {
    super::draw(0);
    println!();
    println!();
    if let Some(value) = portal {
        println!("{MARGIN}URL : {value}");
    }
    if let Some(value) = username {
        println!("{MARGIN}Username : {value}");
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

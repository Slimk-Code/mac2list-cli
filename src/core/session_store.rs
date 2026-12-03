use std::fs;
use std::io;
use std::path::PathBuf;

use serde::Serialize;

#[derive(Serialize)]
pub struct SessionRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub portal: String,
    pub mac: String,
}

pub fn session_id(portal: &str, mac: &str) -> String {
    let clean = portal.trim().trim_end_matches('/');
    let clean = clean
        .strip_prefix("https://")
        .or_else(|| clean.strip_prefix("http://"))
        .unwrap_or(clean);

    let safe_portal: String = clean
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();

    let safe_mac: String = mac
        .trim()
        .to_uppercase()
        .chars()
        .filter(|c| *c != ':')
        .collect();

    format!("{safe_portal}_{safe_mac}")
}

pub fn save(portal: &str, mac: &str) -> io::Result<PathBuf> {
    let dir = sessions_dir()?;
    fs::create_dir_all(&dir)?;

    let record = SessionRecord {
        kind: "mac".to_string(),
        portal: portal.trim().to_string(),
        mac: mac.trim().to_uppercase(),
    };

    let path = dir.join(format!("{}.json", session_id(portal, mac)));
    let json = serde_json::to_string_pretty(&record).map_err(io::Error::other)?;
    fs::write(&path, json)?;

    Ok(path)
}

fn sessions_dir() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let parent = exe
        .parent()
        .ok_or_else(|| io::Error::other("executable has no parent directory"))?;
    Ok(parent.join("data").join("sessions"))
}

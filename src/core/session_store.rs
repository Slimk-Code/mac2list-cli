use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct SessionRecord {
    pub session: Session,
    pub status: Status,
}

#[derive(Serialize, Deserialize)]
pub struct Session {
    #[serde(rename = "type")]
    pub kind: String,
    pub portal: String,
    pub mac: String,
}

#[derive(Serialize, Deserialize)]
pub struct Status {
    pub scraped: String,
    pub error: String,
    pub error_type: String,
}

impl SessionRecord {
    pub fn new(portal: &str, mac: &str) -> Self {
        Self {
            session: Session {
                kind: "mac".to_string(),
                portal: portal.trim().to_string(),
                mac: mac.trim().to_uppercase(),
            },
            status: Status {
                scraped: "No".to_string(),
                error: "No".to_string(),
                error_type: "-".to_string(),
            },
        }
    }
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

pub fn save(record: &SessionRecord) -> io::Result<PathBuf> {
    let dir = sessions_dir()?;
    fs::create_dir_all(&dir)?;

    let path = dir.join(format!(
        "{}.json",
        session_id(&record.session.portal, &record.session.mac)
    ));
    let json = serde_json::to_string_pretty(record).map_err(io::Error::other)?;
    fs::write(&path, json)?;

    Ok(path)
}

pub fn save_status(
    portal: &str,
    mac: &str,
    scraped: &str,
    error: &str,
    error_type: &str,
) -> io::Result<PathBuf> {
    let dir = sessions_dir()?;
    let path = dir.join(format!("{}.json", session_id(portal, mac)));

    let mut record = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<SessionRecord>(&text)
            .unwrap_or_else(|_| SessionRecord::new(portal, mac)),
        Err(_) => SessionRecord::new(portal, mac),
    };
    record.status.scraped = scraped.to_string();
    record.status.error = error.to_string();
    record.status.error_type = error_type.to_string();

    let json = serde_json::to_string_pretty(&record).map_err(io::Error::other)?;
    fs::write(&path, json)?;

    Ok(path)
}

pub fn delete(portal: &str, mac: &str) -> io::Result<()> {
    let dir = sessions_dir()?;
    let path = dir.join(format!("{}.json", session_id(portal, mac)));
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

pub fn list() -> io::Result<Vec<SessionRecord>> {
    let dir = sessions_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut records = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(record) = serde_json::from_str::<SessionRecord>(&text) else {
            continue;
        };
        if record.session.kind == "mac" {
            records.push(record);
        }
    }

    records.sort_by(|a, b| a.session.portal.cmp(&b.session.portal));
    Ok(records)
}

fn sessions_dir() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let parent = exe
        .parent()
        .ok_or_else(|| io::Error::other("executable has no parent directory"))?;
    Ok(parent.join("data").join("sessions"))
}

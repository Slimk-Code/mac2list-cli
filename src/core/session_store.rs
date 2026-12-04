use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct SessionRecord {
    pub session: Session,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Data::is_empty")]
    pub data: Data,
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
    #[serde(default = "default_health")]
    pub health: String,
    #[serde(default = "default_expiry")]
    pub expiry: String,
}

fn default_health() -> String {
    "-".to_string()
}

fn default_expiry() -> String {
    "-".to_string()
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Data {
    #[serde(default)]
    pub scraped_at: i64,
    #[serde(default)]
    pub live: Section,
    #[serde(default)]
    pub vod: Section,
    #[serde(default)]
    pub series: Section,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Section {
    #[serde(default)]
    pub grand_total: usize,
    #[serde(default)]
    pub categories: Vec<Category>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub total_items: usize,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fetched: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub failed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<Channel>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub cmd: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resolved_url: String,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Data {
    pub fn is_empty(&self) -> bool {
        self.scraped_at == 0
            && self.live.categories.is_empty()
            && self.vod.categories.is_empty()
            && self.series.categories.is_empty()
    }

    pub fn scraped_sections(&self) -> usize {
        if self.scraped_at > 0 {
            return 3;
        }

        [&self.live, &self.vod, &self.series]
            .iter()
            .filter(|section| !section.categories.is_empty())
            .count()
    }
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
                health: "-".to_string(),
                expiry: "-".to_string(),
            },
            data: Data::default(),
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
    health: &str,
    expiry: &str,
) -> io::Result<PathBuf> {
    let mut record = load(portal, mac).unwrap_or_else(|| SessionRecord::new(portal, mac));
    record.status.scraped = scraped.to_string();
    record.status.error = error.to_string();
    record.status.error_type = error_type.to_string();
    record.status.health = health.to_string();
    record.status.expiry = expiry.to_string();

    save(&record)
}

pub fn save_data(portal: &str, mac: &str, data: &Data) -> io::Result<PathBuf> {
    let mut record = load(portal, mac).unwrap_or_else(|| SessionRecord::new(portal, mac));
    record.data = data.clone();

    save(&record)
}

pub fn load(portal: &str, mac: &str) -> Option<SessionRecord> {
    let dir = sessions_dir().ok()?;
    let path = dir.join(format!("{}.json", session_id(portal, mac)));
    let text = fs::read_to_string(&path).ok()?;
    serde_json::from_str::<SessionRecord>(&text).ok()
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

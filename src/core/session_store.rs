use std::collections::BTreeMap;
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct Status {
    pub scraped: String,
    pub error: String,
    pub error_type: String,
    #[serde(default = "default_health")]
    pub health: String,
    #[serde(default = "default_lifetime")]
    pub lifetime: String,
    #[serde(default = "default_speed")]
    pub speed: String,
    #[serde(default = "default_expiry")]
    pub expiry: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub exported_at: i64,
}

fn default_health() -> String {
    "-".to_string()
}

fn default_lifetime() -> String {
    "-".to_string()
}

fn default_speed() -> String {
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Channel>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub cmd: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resolved_url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seasons: Vec<Season>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Season {
    #[serde(default)]
    pub season_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub episodes: Vec<u32>,
    #[serde(default)]
    pub cmd: String,
    #[serde(default, flatten)]
    pub resolved: BTreeMap<String, String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

impl Section {
    pub fn resolved_channels(&self) -> usize {
        self.categories
            .iter()
            .flat_map(|category| category.channels.iter())
            .filter(|channel| !channel.resolved_url.trim().is_empty())
            .count()
    }

    pub fn resolved_items(&self) -> usize {
        self.categories
            .iter()
            .flat_map(|category| category.items.iter())
            .filter(|item| !item.resolved_url.trim().is_empty())
            .count()
    }

    pub fn resolved_series(&self) -> usize {
        self.categories
            .iter()
            .flat_map(|category| category.items.iter())
            .filter(|item| item.seasons.iter().any(|season| !season.resolved.is_empty()))
            .count()
    }
}

impl Season {
    /// Season number, derived from `season_id` ("34369:1"), then `name`
    /// ("Season 1"), then the position in the list.
    pub fn number(&self, index: usize) -> u32 {
        if let Some((_, number)) = self.season_id.rsplit_once(':') {
            if let Ok(number) = number.trim().parse::<u32>() {
                return number;
            }
        }

        if let Some(rest) = self.name.trim().strip_prefix("Season ") {
            if let Ok(number) = rest.trim().parse::<u32>() {
                return number;
            }
        }

        (index + 1) as u32
    }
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
        Self::with_session("mac", portal, &mac.trim().to_uppercase(), "")
    }

    pub fn new_xtream(portal: &str, username: &str, password: &str) -> Self {
        Self::with_session("xtream", portal, username.trim(), password.trim())
    }

    fn with_session(kind: &str, portal: &str, account: &str, password: &str) -> Self {
        Self {
            session: Session {
                kind: kind.to_string(),
                portal: portal.trim().to_string(),
                mac: account.to_string(),
                password: password.to_string(),
            },
            status: Status {
                scraped: "No".to_string(),
                error: "No".to_string(),
                error_type: "-".to_string(),
                health: "-".to_string(),
                lifetime: "-".to_string(),
                speed: "-".to_string(),
                expiry: "-".to_string(),
                exported_at: 0,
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
    lifetime: &str,
    speed: &str,
    expiry: &str,
) -> io::Result<PathBuf> {
    let mut record = load(portal, mac).unwrap_or_else(|| SessionRecord::new(portal, mac));
    record.status.scraped = scraped.to_string();
    record.status.error = error.to_string();
    record.status.error_type = error_type.to_string();
    record.status.health = health.to_string();
    record.status.lifetime = lifetime.to_string();
    record.status.speed = speed.to_string();
    record.status.expiry = expiry.to_string();

    save(&record)
}

/// Updates only the health percentage, leaving lifetime/expiry/scrape state untouched.
pub fn save_health(portal: &str, mac: &str, health: &str) -> io::Result<PathBuf> {
    let mut record = load(portal, mac).unwrap_or_else(|| SessionRecord::new(portal, mac));
    record.status.health = health.to_string();

    save(&record)
}

pub fn save_data(portal: &str, mac: &str, data: &Data) -> io::Result<PathBuf> {
    let mut record = load(portal, mac).unwrap_or_else(|| SessionRecord::new(portal, mac));
    record.data = data.clone();

    save(&record)
}

pub fn mark_exported(portal: &str, mac: &str, at: i64) -> io::Result<PathBuf> {
    let mut record = load(portal, mac).unwrap_or_else(|| SessionRecord::new(portal, mac));
    record.status.exported_at = at;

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

pub fn list(kind: &str) -> io::Result<Vec<SessionRecord>> {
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
        if record.session.kind == kind {
            records.push(record);
        }
    }

    records.sort_by(|a, b| {
        let (tier_a, product_a, speed_a, step_a) = metric_key(a);
        let (tier_b, product_b, speed_b, step_b) = metric_key(b);

        tier_a
            .cmp(&tier_b)
            .then_with(|| product_b.total_cmp(&product_a))
            .then_with(|| speed_b.total_cmp(&speed_a))
            .then_with(|| step_a.cmp(&step_b))
            .then_with(|| a.session.portal.cmp(&b.session.portal))
            .then_with(|| a.session.mac.cmp(&b.session.mac))
    });
    Ok(records)
}

/// Sort key: scanned sessions first, best `lifetime * speed` on top. Failures and
/// unscanned (pending) sessions share the bottom group; failures are ordered by
/// how early the step failed, pending sessions follow.
fn metric_key(record: &SessionRecord) -> (u8, f64, f64, u8) {
    let status = &record.status;

    if status.error == "Yes" || status.scraped != "Yes" {
        let step = if status.error == "Yes" {
            step_rank(&status.error_type)
        } else {
            4
        };
        return (1, 0.0, 0.0, step);
    }

    let lifetime = lifetime_secs(&status.lifetime).unwrap_or(0.0);
    let speed = speed_bps(&status.speed).unwrap_or(0.0);

    (0, lifetime * speed, speed, 0)
}

/// Seconds from a `Status.lifetime` value: `30+` counts as 30, `18.4s` as 18.4.
fn lifetime_secs(lifetime: &str) -> Option<f64> {
    let seconds = lifetime.trim().trim_end_matches('+').trim_end_matches('s');
    seconds
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// Bits per second from a `Status.speed` value: `12.4Mbps`, `850Kbps`, `0bps`.
fn speed_bps(speed: &str) -> Option<f64> {
    let speed = speed.trim();
    let (number, factor) = if let Some(number) = speed.strip_suffix("Mbps") {
        (number, 1_000_000.0)
    } else if let Some(number) = speed.strip_suffix("Kbps") {
        (number, 1_000.0)
    } else if let Some(number) = speed.strip_suffix("bps") {
        (number, 1.0)
    } else {
        return None;
    };

    number
        .trim()
        .parse::<f64>()
        .ok()
        .map(|value| value * factor)
        .filter(|value| value.is_finite())
}

fn step_rank(error_type: &str) -> u8 {
    let step = error_type
        .split(" - ")
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();

    match step.as_str() {
        "handshake" => 0,
        "live" => 1,
        "vod" => 2,
        "check" => 3,
        _ => 4,
    }
}

pub fn data_dir() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let parent = exe
        .parent()
        .ok_or_else(|| io::Error::other("executable has no parent directory"))?;
    Ok(parent.join("data"))
}

fn sessions_dir() -> io::Result<PathBuf> {
    Ok(data_dir()?.join("sessions"))
}

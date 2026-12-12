pub mod expiry;
pub mod handshake;
pub mod health;
pub mod lifetime;
pub mod live;
pub mod vod;

use serde_json::Value;

use crate::core::client::Client;

pub struct Scan {
    pub portal: Client,
    pub live_categories: Vec<Category>,
    pub live_pages: Vec<LivePage>,
    #[allow(dead_code)]
    pub live_channels: Vec<LiveChannel>,
    pub vod_categories: Vec<Category>,
    pub vod_pages: Vec<VodPage>,
    pub vod_movies: Vec<VodMovie>,
    pub live_checked: usize,
    pub live_alive: usize,
    pub vod_checked: usize,
    pub vod_alive: usize,
    pub lifetime_links: Vec<String>,
    pub health: Option<usize>,
    pub expiry: String,
}

pub struct Category {
    pub id: String,
    #[allow(dead_code)]
    pub title: String,
}

pub struct LivePage {
    pub category_id: String,
    pub channels: Vec<Channel>,
}

#[derive(Clone)]
pub struct Channel {
    #[allow(dead_code)]
    pub id: String,
    pub name: String,
    #[allow(dead_code)]
    pub cmd: String,
    #[allow(dead_code)]
    pub logo: String,
    pub resolved_url: String,
}

#[allow(dead_code)]
pub struct LiveChannel {
    pub category_id: String,
    pub channel: Channel,
}

pub type Movie = Channel;

pub struct VodPage {
    pub category_id: String,
    pub items: Vec<Movie>,
}

pub struct VodMovie {
    #[allow(dead_code)]
    pub category_id: String,
    pub movie: Movie,
}

impl Scan {
    pub fn new(portal: &str, mac: &str) -> Self {
        Self {
            portal: Client::new(portal, mac),
            live_categories: Vec::new(),
            live_pages: Vec::new(),
            live_channels: Vec::new(),
            vod_categories: Vec::new(),
            vod_pages: Vec::new(),
            vod_movies: Vec::new(),
            live_checked: 0,
            live_alive: 0,
            vod_checked: 0,
            vod_alive: 0,
            lifetime_links: Vec::new(),
            health: None,
            expiry: "-".to_string(),
        }
    }
}

pub struct StepError {
    pub kind: &'static str,
    pub detail: String,
}

impl StepError {
    pub fn new(kind: &'static str, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    pub fn line(&self) -> String {
        format!("{} - {}", self.kind, self.detail)
    }
}

pub(crate) const MAX_CATEGORIES: usize = 10;

pub(crate) fn categories_of(data: &Value) -> Vec<Category> {
    let list = match data.get("js") {
        Some(Value::Array(items)) => items.as_slice(),
        Some(js) => js
            .get("data")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]),
        None => &[],
    };

    list.iter()
        .filter_map(|item| {
            let id = item
                .get("id")
                .or_else(|| item.get("category_id"))
                .and_then(value_text)?;
            let title = item
                .get("title")
                .or_else(|| item.get("name"))
                .or_else(|| item.get("category_name"))
                .and_then(value_text)
                .unwrap_or_else(|| "Unknown".to_string());
            Some(Category { id, title })
        })
        .collect()
}

pub(crate) fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub(crate) fn item_of(item: &Value) -> Option<Channel> {
    let map = item.as_object()?;
    let name = map
        .get("name")
        .or_else(|| map.get("title"))
        .and_then(value_text)
        .unwrap_or_default();
    let cmd = map.get("cmd").and_then(value_text).unwrap_or_default();
    let logo = map
        .get("logo")
        .or_else(|| map.get("stream_icon"))
        .or_else(|| map.get("screenshot_uri"))
        .and_then(value_text)
        .unwrap_or_default();
    let id = map
        .get("id")
        .or_else(|| map.get("stream_id"))
        .and_then(value_text)
        .unwrap_or_default();

    Some(Channel {
        id,
        name,
        cmd,
        logo,
        resolved_url: String::new(),
    })
}

pub(crate) fn page_items(data: &Value) -> Option<Vec<Channel>> {
    let map = data.as_object()?;
    match map.get("js") {
        None => Some(Vec::new()),
        Some(Value::Object(js)) => Some(
            js.get("data")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(item_of).collect())
                .unwrap_or_default(),
        ),
        Some(_) => None,
    }
}

pub(crate) fn extract_cmd(data: &Value) -> Option<String> {
    match data.get("js") {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Object(js)) => js.get("cmd").and_then(value_text),
        _ => None,
    }
}

pub(crate) fn strip_ffmpeg(url: &str) -> String {
    url.strip_prefix("ffmpeg ").unwrap_or(url).to_string()
}

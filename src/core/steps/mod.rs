pub mod handshake;
pub mod live;

use crate::core::portal::Portal;

pub struct Scan {
    pub portal: Portal,
    pub live_categories: Vec<Category>,
    pub live_pages: Vec<LivePage>,
    #[allow(dead_code)]
    pub live_channels: Vec<LiveChannel>,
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
}

#[allow(dead_code)]
pub struct LiveChannel {
    pub category_id: String,
    pub channel: Channel,
}

impl Scan {
    pub fn new(portal: &str, mac: &str) -> Self {
        Self {
            portal: Portal::new(portal, mac),
            live_categories: Vec::new(),
            live_pages: Vec::new(),
            live_channels: Vec::new(),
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

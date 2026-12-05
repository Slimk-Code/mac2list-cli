use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::client::Client;
use super::session_store::{Category, Data, Section};
use super::steps::categories_of;

pub struct Report {
    pub data: Data,
    pub failed: Vec<(&'static str, String)>,
}

enum Kind {
    Live,
    Vod,
    Series,
}

impl Kind {
    fn label(&self) -> &'static str {
        match self {
            Kind::Live => "Live",
            Kind::Vod => "VOD",
            Kind::Series => "Series",
        }
    }

    fn list_query(&self) -> &'static str {
        match self {
            Kind::Live => "type=itv&action=get_genres&JsHttpRequest=1-xml",
            Kind::Vod => "type=vod&action=get_categories&JsHttpRequest=1-xml",
            Kind::Series => "type=series&action=get_categories&JsHttpRequest=1-xml",
        }
    }

    fn probe_query(&self, id: &str) -> String {
        match self {
            Kind::Live => {
                format!("type=itv&action=get_ordered_list&genre={id}&p=1&JsHttpRequest=1-xml")
            }
            Kind::Vod => {
                format!("type=vod&action=get_ordered_list&category={id}&p=1&JsHttpRequest=1-xml")
            }
            Kind::Series => {
                format!("type=series&action=get_ordered_list&category={id}&p=1&JsHttpRequest=1-xml")
            }
        }
    }
}

pub fn run(
    portal: &str,
    mac: &str,
    progress: &mut dyn FnMut(&'static str, usize, usize),
) -> Result<Report, String> {
    let mut client = Client::new(portal, mac);
    client.handshake()?;

    let mut data = Data::default();
    let mut failed = Vec::new();

    data.live = match fetch_section(&client, Kind::Live, &mut *progress) {
        Ok(section) => section,
        Err(reason) => {
            failed.push(("Live", reason));
            Section::default()
        }
    };

    data.vod = match fetch_section(&client, Kind::Vod, &mut *progress) {
        Ok(section) => section,
        Err(reason) => {
            failed.push(("VOD", reason));
            Section::default()
        }
    };

    data.series = match fetch_section(&client, Kind::Series, &mut *progress) {
        Ok(section) => section,
        Err(reason) => {
            failed.push(("Series", reason));
            Section::default()
        }
    };

    if failed.is_empty() {
        data.scraped_at = now_unix();
    }

    Ok(Report { data, failed })
}

fn fetch_section(
    client: &Client,
    kind: Kind,
    progress: &mut dyn FnMut(&'static str, usize, usize),
) -> Result<Section, String> {
    let label = kind.label();
    progress(label, 0, 0);

    let payload = client.fetch_json(kind.list_query())?;
    let mut categories: Vec<Category> = categories_of(&payload)
        .into_iter()
        .map(|category| Category {
            id: category.id,
            title: category.title,
            total_items: 0,
            fetched: false,
            failed: false,
            channels: Vec::new(),
            items: Vec::new(),
        })
        .collect();

    let probe_total = categories
        .iter()
        .filter(|category| category.id != "*")
        .count();

    if probe_total > 0 {
        progress(label, 0, probe_total);
    }

    let mut grand_total = 0usize;

    if let Some(wildcard) = categories.iter().find(|category| category.id == "*") {
        if let Some(total) = probe(client, &kind, &wildcard.id) {
            grand_total = total;
        }
    }

    let mut done = 0usize;
    for category in categories.iter_mut() {
        if category.id == "*" {
            continue;
        }

        if let Some(total) = probe(client, &kind, &category.id) {
            category.total_items = total;
        }

        done += 1;
        progress(label, done, probe_total);
    }

    if grand_total == 0 {
        grand_total = categories
            .iter()
            .filter(|category| category.id != "*")
            .map(|category| category.total_items)
            .sum();
    }

    Ok(Section {
        grand_total,
        categories,
    })
}

fn probe(client: &Client, kind: &Kind, id: &str) -> Option<usize> {
    let payload = client.fetch_json(&kind.probe_query(id)).ok()?;
    total_items(&payload)
}

fn total_items(payload: &Value) -> Option<usize> {
    let js = payload.get("js")?;

    if let Some(value) = js.get("total_items") {
        let parsed = value
            .as_u64()
            .map(|number| number as usize)
            .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()));

        if let Some(total) = parsed {
            if total > 0 {
                return Some(total);
            }
        }
    }

    js.get("data")?.as_array().map(Vec::len)
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

pub fn time_ago(timestamp: i64) -> String {
    if timestamp <= 0 {
        return "never".to_string();
    }

    let seconds = now_unix().saturating_sub(timestamp);

    if seconds < 60 {
        "just now".to_string()
    } else if seconds < 3_600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{} hours ago", seconds / 3_600)
    } else {
        format!("{} days ago", seconds / 86_400)
    }
}

use std::thread::sleep;
use std::time::Duration;

use serde_json::Value;

use super::portal::Portal;
use super::session_store::{self, Channel, Data, Section};
use super::steps::item_of;

const ATTEMPTS: usize = 3;
const RETRY_DELAY_MS: u64 = 1000;

#[derive(Clone, Copy)]
pub enum Kind {
    Live,
    Vod,
    Series,
}

pub struct Summary {
    pub ok: usize,
    pub failed: usize,
    pub items: usize,
    pub failed_pages: usize,
}

/// Progress event emitted around every category fetched by the engine.
pub enum Update {
    Start { index: usize, total: usize },
    Done { failed_pages: usize },
}

struct Page {
    items: Vec<Channel>,
    total_items: usize,
    per_page: usize,
    failed_pages: usize,
}

/// Fetch every page of the picked categories, retry failed pages once, and
/// save the session after each category.
pub fn run(
    kind: Kind,
    portal: &str,
    mac: &str,
    ids: &[String],
    update: &mut dyn FnMut(Update),
) -> Result<Summary, String> {
    let mut record =
        session_store::load(portal, mac).ok_or_else(|| "session not found".to_string())?;

    let mut client = Portal::new(portal, mac);
    client.handshake()?;

    let total = ids.len();
    let mut summary = Summary {
        ok: 0,
        failed: 0,
        items: 0,
        failed_pages: 0,
    };

    for (index, id) in ids.iter().enumerate() {
        update(Update::Start {
            index: index + 1,
            total,
        });

        let result = fetch_category(kind, &client, id);
        let mut failed_pages = 0usize;

        if let Some(category) = section_mut(&mut record.data, kind)
            .categories
            .iter_mut()
            .find(|category| &category.id == id)
        {
            match result {
                Ok(page) => {
                    let ok = page.failed_pages == 0;
                    let count = page.items.len();
                    failed_pages = page.failed_pages;
                    summary.items += count;
                    summary.failed_pages += failed_pages;

                    if ok {
                        summary.ok += 1;
                    } else {
                        summary.failed += 1;
                    }

                    *bucket_mut(category, kind) = page.items;
                    category.total_items = page.total_items;
                    category.fetched = ok;
                    category.failed = !ok;
                }
                Err(_) => {
                    summary.failed += 1;
                    category.fetched = false;
                    category.failed = true;
                }
            }
        }

        session_store::save(&record).map_err(|error| error.to_string())?;
        update(Update::Done { failed_pages });
    }

    Ok(summary)
}

fn fetch_category(kind: Kind, client: &Portal, id: &str) -> Result<Page, String> {
    let first = client.fetch_json(&kind.query(id, 1))?;
    let mut page = parse_page(&first).ok_or_else(|| "no data".to_string())?;

    let per_page = if page.per_page == 0 {
        page.items.len().max(1)
    } else {
        page.per_page
    };
    let pages = page.total_items.div_ceil(per_page).max(1);

    let mut failed_pages: Vec<usize> = Vec::new();

    for number in 2..=pages {
        match fetch_page(kind, client, id, number) {
            Some(items) => page.items.extend(items),
            None => failed_pages.push(number),
        }
    }

    if !failed_pages.is_empty() {
        let mut still_failed = Vec::new();

        for number in failed_pages {
            match fetch_page(kind, client, id, number) {
                Some(items) => page.items.extend(items),
                None => still_failed.push(number),
            }
        }

        failed_pages = still_failed;
    }

    if page.total_items == 0 {
        page.total_items = page.items.len();
    }

    Ok(Page {
        items: page.items,
        total_items: page.total_items,
        per_page: page.per_page,
        failed_pages: failed_pages.len(),
    })
}

fn fetch_page(kind: Kind, client: &Portal, id: &str, number: usize) -> Option<Vec<Channel>> {
    for attempt in 0..ATTEMPTS {
        if let Ok(payload) = client.fetch_json(&kind.query(id, number)) {
            if let Some(page) = parse_page(&payload) {
                if !page.items.is_empty() {
                    return Some(page.items);
                }
            }
        }

        if attempt + 1 < ATTEMPTS {
            sleep(Duration::from_millis(RETRY_DELAY_MS));
        }
    }

    None
}

fn parse_page(payload: &Value) -> Option<Page> {
    let js = payload.get("js")?.as_object()?;
    let items = js
        .get("data")
        .and_then(Value::as_array)
        .map(|array| array.iter().filter_map(item_of).map(stored).collect())
        .unwrap_or_default();

    Some(Page {
        items,
        total_items: number(js.get("total_items")).unwrap_or(0),
        per_page: number(js.get("max_page_items")).unwrap_or(0),
        failed_pages: 0,
    })
}

fn stored(channel: super::steps::Channel) -> Channel {
    Channel {
        id: channel.id,
        name: channel.name,
        cmd: channel.cmd,
        resolved_url: String::new(),
        seasons: Vec::new(),
    }
}

fn number(value: Option<&Value>) -> Option<usize> {
    let value = value?;

    value
        .as_u64()
        .map(|number| number as usize)
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

fn section_mut(data: &mut Data, kind: Kind) -> &mut Section {
    match kind {
        Kind::Live => &mut data.live,
        Kind::Vod => &mut data.vod,
        Kind::Series => &mut data.series,
    }
}

fn bucket_mut(category: &mut session_store::Category, kind: Kind) -> &mut Vec<Channel> {
    match kind {
        Kind::Live => &mut category.channels,
        Kind::Vod | Kind::Series => &mut category.items,
    }
}

impl Kind {
    fn query(&self, id: &str, page: usize) -> String {
        match self {
            Kind::Live => format!(
                "type=itv&action=get_ordered_list&genre={id}&p={page}&JsHttpRequest=1-xml"
            ),
            Kind::Vod => format!(
                "type=vod&action=get_ordered_list&category={id}&fav=0&sortby=added&hd=0&p={page}&JsHttpRequest=1-xml"
            ),
            Kind::Series => format!(
                "type=series&action=get_ordered_list&category={id}&fav=0&sortby=added&hd=0&p={page}&JsHttpRequest=1-xml"
            ),
        }
    }
}

use serde_json::Value;

use crate::core::filters;

use super::{Category, Channel, LiveChannel, LivePage, Scan, StepError};

const MAX_CATEGORIES: usize = 50;
const MAX_CHANNELS: usize = 50;

pub fn categories(scan: &mut Scan) -> Result<String, StepError> {
    let data = scan
        .portal
        .fetch_json("type=itv&action=get_genres&JsHttpRequest=1-xml")
        .map_err(|reason| StepError::new("live", reason))?;

    let mut categories = categories_of(&data);
    categories.retain(|category| category.id != "*");
    categories.truncate(MAX_CATEGORIES);

    let count = categories.len();
    scan.live_categories = categories;

    Ok(format!("[OK] {count} live categories."))
}

pub fn pages(
    scan: &mut Scan,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<String, StepError> {
    let total = scan.live_categories.len();
    if total == 0 {
        scan.live_pages = Vec::new();
        return Ok("[OK] 0 live pages.".to_string());
    }

    let mut pages = Vec::with_capacity(total);
    let mut fetched = 0usize;
    let mut first_error: Option<String> = None;

    for (index, category) in scan.live_categories.iter().enumerate() {
        let query = format!(
            "type=itv&action=get_ordered_list&genre={}&p=1&JsHttpRequest=1-xml",
            category.id
        );

        match scan.portal.fetch_json(&query) {
            Ok(data) => match page_channels(&data) {
                Some(channels) => {
                    pages.push(LivePage {
                        category_id: category.id.clone(),
                        channels,
                    });
                    fetched += 1;
                }
                None => {
                    if first_error.is_none() {
                        first_error = Some("no channel".to_string());
                    }
                }
            },
            Err(reason) => {
                if first_error.is_none() {
                    first_error = Some(reason);
                }
            }
        }

        progress(index + 1, total);
    }

    scan.live_pages = pages;

    if fetched == 0 {
        return Err(StepError::new(
            "live",
            first_error.unwrap_or_else(|| "no channel".to_string()),
        ));
    }

    Ok(format!("[OK] {fetched} live pages."))
}

pub fn filter(scan: &mut Scan) -> Result<String, StepError> {
    let all: Vec<(String, Channel)> = scan
        .live_pages
        .iter()
        .flat_map(|page| {
            page.channels
                .iter()
                .cloned()
                .map(|channel| (page.category_id.clone(), channel))
        })
        .collect();

    let mut kept: Vec<(String, Channel)> = all
        .iter()
        .filter(|(_, channel)| filters::channel_name_ok(&channel.name))
        .take(MAX_CHANNELS)
        .cloned()
        .collect();

    if kept.len() < MAX_CHANNELS {
        let fill = all
            .iter()
            .filter(|(_, channel)| filters::channel_name_clean(&channel.name))
            .take(MAX_CHANNELS - kept.len())
            .cloned();
        kept.extend(fill);
    }

    let count = kept.len();
    scan.live_channels = kept
        .into_iter()
        .map(|(category_id, channel)| LiveChannel {
            category_id,
            channel,
        })
        .collect();

    Ok(format!("[OK] {count} live channels."))
}

fn page_channels(data: &Value) -> Option<Vec<Channel>> {
    let map = data.as_object()?;
    match map.get("js") {
        None => Some(Vec::new()),
        Some(Value::Object(js)) => Some(
            js.get("data")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(channel_of).collect())
                .unwrap_or_default(),
        ),
        Some(_) => None,
    }
}

fn channel_of(item: &Value) -> Option<Channel> {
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
    })
}

fn categories_of(data: &Value) -> Vec<Category> {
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

fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

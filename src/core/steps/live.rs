use crate::core::filters;

use super::{
    categories_of, extract_cmd, health, page_items, strip_ffmpeg, Channel, LiveChannel, LivePage,
    Scan, StepError, MAX_CATEGORIES,
};

const MAX_CHANNELS: usize = 20;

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
            Ok(data) => match page_items(&data) {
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

pub fn resolve(
    scan: &mut Scan,
    progress: &mut dyn FnMut(usize, usize, usize, usize),
) -> Result<String, StepError> {
    let total = scan.live_channels.len();
    if total == 0 {
        return Err(StepError::new("live", "no channel"));
    }

    let agent = health::agent();
    let mut alive = 0usize;
    let mut dead = 0usize;
    let mut unresolved = 0usize;
    let mut checked = 0usize;
    let mut links = Vec::new();

    for (index, live) in scan.live_channels.iter_mut().enumerate() {
        let cmd = live.channel.cmd.clone();

        if cmd.is_empty() {
            unresolved += 1;
        } else {
            let params = [
                ("type", "itv"),
                ("action", "create_link"),
                ("cmd", cmd.as_str()),
                ("series", ""),
                ("forced_storage", "undefined"),
                ("disable_ad", "0"),
                ("download", "0"),
                ("JsHttpRequest", "1-xml"),
            ];

            match scan.portal.fetch_json_pairs(&params) {
                Ok(data) => match extract_cmd(&data) {
                    Some(server_cmd) => {
                        let filled = fill_stream_id(&server_cmd, &live.channel.id);
                        let url = strip_ffmpeg(&filled);
                        live.channel.resolved_url = url.clone();

                        checked += 1;

                        if health::check_link(&agent, &url).is_ok() {
                            alive += 1;
                            links.push(url);
                        } else {
                            dead += 1;
                        }
                    }
                    None => unresolved += 1,
                },
                Err(_) => unresolved += 1,
            }
        }

        progress(index + 1, total, dead + unresolved, alive);

        if alive >= health::ALIVE_TARGET {
            break;
        }
    }

    scan.live_checked = checked;
    scan.live_alive = alive;
    scan.lifetime_links = links;

    Ok(format!(
        "[OK] {alive}/{checked} live healthy ({unresolved} unresolved)."
    ))
}

pub(crate) fn fill_stream_id(url: &str, id: &str) -> String {
    let bytes = url.as_bytes();
    let mut search = 0;

    while let Some(found) = url[search..].find("stream=") {
        let index = search + found;
        let preceded = index > 0 && matches!(bytes[index - 1], b'?' | b'&');

        if preceded {
            let value_start = index + "stream=".len();
            let rest = &url[value_start..];
            let value_len = rest.find('&').unwrap_or(rest.len());

            if value_len != 0 {
                return url.to_string();
            }

            let mut out = String::with_capacity(url.len() + id.len());
            out.push_str(&url[..value_start]);
            out.push_str(id);
            out.push_str(rest);
            return out;
        }

        search = index + "stream=".len();
    }

    url.to_string()
}

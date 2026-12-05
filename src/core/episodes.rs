use std::collections::BTreeMap;

use serde_json::Value;

use super::portal::Portal;
use super::session_store::{self, Channel, Data, Season};
use super::steps::{extract_cmd, strip_ffmpeg, value_text};

pub struct Summary {
    pub ok: usize,
    pub failed: usize,
}

/// Progress event emitted around every series / episode handled by the engine.
pub enum Update {
    Start { index: usize, total: usize },
    Done { failed: bool },
}

struct Job {
    series: String,
    season: usize,
    episode: u32,
    cmd: String,
}

/// Fetch the season/episode list for every picked series and save after each.
pub fn fetch(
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
    let mut summary = Summary { ok: 0, failed: 0 };

    for (position, id) in ids.iter().enumerate() {
        update(Update::Start {
            index: position + 1,
            total,
        });

        let failed = match fetch_one(&client, id) {
            Ok(seasons) => match series_mut(&mut record.data, id) {
                Some(item) => {
                    item.seasons = seasons;
                    summary.ok += 1;
                    false
                }
                None => {
                    summary.failed += 1;
                    true
                }
            },
            Err(_) => {
                summary.failed += 1;
                true
            }
        };

        session_store::save(&record).map_err(|error| error.to_string())?;
        update(Update::Done { failed });
    }

    Ok(summary)
}

/// Resolve every episode of the picked series and save after each episode.
pub fn resolve(
    portal: &str,
    mac: &str,
    ids: &[String],
    update: &mut dyn FnMut(Update),
) -> Result<Summary, String> {
    let mut record =
        session_store::load(portal, mac).ok_or_else(|| "session not found".to_string())?;

    let mut client = Portal::new(portal, mac);
    client.handshake()?;

    let jobs = jobs_for(&record.data, ids);
    let total = jobs.len();
    let mut summary = Summary { ok: 0, failed: 0 };

    for (position, job) in jobs.iter().enumerate() {
        update(Update::Start {
            index: position + 1,
            total,
        });

        let failed = resolve_job(&client, &mut record.data, job).is_err();

        if failed {
            summary.failed += 1;
        } else {
            summary.ok += 1;
        }

        session_store::save(&record).map_err(|error| error.to_string())?;
        update(Update::Done { failed });
    }

    Ok(summary)
}

/// Number of episodes the given series contribute, used by the screen to show
/// the progress total before the handshake starts.
pub fn episode_total(data: &Data, ids: &[String]) -> usize {
    ids.iter()
        .filter_map(|id| series(data, id))
        .map(|item| {
            item.seasons
                .iter()
                .map(|season| season.episodes.len())
                .sum::<usize>()
        })
        .sum()
}

fn fetch_one(client: &Portal, id: &str) -> Result<Vec<Season>, ()> {
    let query = format!(
        "type=series&action=get_ordered_list&movie_id={id}\
         &season_id=0&episode_id=0&row=0&JsHttpRequest=1-xml"
    );

    let payload = client.fetch_json(&query).map_err(|_| ())?;
    Ok(seasons_of(&payload))
}

fn resolve_job(client: &Portal, data: &mut Data, job: &Job) -> Result<(), ()> {
    if job.cmd.is_empty() {
        return Err(());
    }

    let item = series_mut(data, &job.series).ok_or(())?;
    let season = item.seasons.get_mut(job.season).ok_or(())?;

    let episode = job.episode.to_string();
    let params = [
        ("type", "vod"),
        ("action", "create_link"),
        ("cmd", job.cmd.as_str()),
        ("series", episode.as_str()),
        ("forced_storage", "undefined"),
        ("disable_ad", "0"),
        ("download", "0"),
        ("JsHttpRequest", "1-xml"),
    ];

    let payload = client.fetch_json_pairs(&params).map_err(|_| ())?;
    let url = extract_cmd(&payload).ok_or(())?;

    season.resolved.insert(
        format!("resolved_ep_{}", job.episode),
        strip_ffmpeg(&url),
    );
    Ok(())
}

fn jobs_for(data: &Data, ids: &[String]) -> Vec<Job> {
    let mut jobs = Vec::new();

    for id in ids {
        let Some(item) = series(data, id) else {
            continue;
        };

        for (season_index, season) in item.seasons.iter().enumerate() {
            for &episode in &season.episodes {
                jobs.push(Job {
                    series: id.clone(),
                    season: season_index,
                    episode,
                    cmd: season.cmd.clone(),
                });
            }
        }
    }

    jobs
}

fn seasons_of(payload: &Value) -> Vec<Season> {
    payload
        .get("js")
        .and_then(|js| js.get("data"))
        .and_then(Value::as_array)
        .map(|array| array.iter().filter_map(season_of).collect())
        .unwrap_or_default()
}

fn season_of(value: &Value) -> Option<Season> {
    let map = value.as_object()?;
    let season_id = map.get("id").and_then(value_text).unwrap_or_default();
    let name = map
        .get("name")
        .and_then(value_text)
        .unwrap_or_else(|| "Unknown".to_string());
    let episodes = map
        .get("series")
        .and_then(Value::as_array)
        .map(|array| array.iter().filter_map(episode_number).collect())
        .unwrap_or_default();
    let cmd = map.get("cmd").and_then(value_text).unwrap_or_default();

    Some(Season {
        season_id,
        name,
        episodes,
        cmd,
        resolved: BTreeMap::new(),
    })
}

fn episode_number(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .map(|number| number as u32)
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

fn series<'a>(data: &'a Data, id: &str) -> Option<&'a Channel> {
    data.series
        .categories
        .iter()
        .flat_map(|category| category.items.iter())
        .find(|item| item.id == id)
}

fn series_mut<'a>(data: &'a mut Data, id: &str) -> Option<&'a mut Channel> {
    data.series
        .categories
        .iter_mut()
        .flat_map(|category| category.items.iter_mut())
        .find(|item| item.id == id)
}

use super::client::Client;
use super::session_store::{self, Category, Channel, Data, Section};
use super::steps::{extract_cmd, live::fill_stream_id, strip_ffmpeg};

#[derive(Clone)]
pub struct Target {
    pub category: String,
    pub index: usize,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Live,
    Vod,
}

pub struct Summary {
    pub ok: usize,
    pub failed: usize,
}

/// Progress event emitted around every item resolved by the engine.
pub enum Update {
    Start { index: usize, total: usize },
    Done { failed: bool },
}

/// Resolve the picked items one by one and save the session after each one.
pub fn run(
    kind: Kind,
    portal: &str,
    mac: &str,
    targets: &[Target],
    update: &mut dyn FnMut(Update),
) -> Result<Summary, String> {
    let mut record =
        session_store::load(portal, mac).ok_or_else(|| "session not found".to_string())?;

    let mut client = Client::new(portal, mac);
    client.handshake()?;

    let total = targets.len();
    let mut summary = Summary { ok: 0, failed: 0 };

    for (position, target) in targets.iter().enumerate() {
        update(Update::Start {
            index: position + 1,
            total,
        });

        let failed = resolve_one(kind, &client, &mut record.data, target).is_err();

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

fn resolve_one(
    kind: Kind,
    client: &Client,
    data: &mut Data,
    target: &Target,
) -> Result<(), ()> {
    let category = section_mut(data, kind)
        .categories
        .iter_mut()
        .find(|category| category.id == target.category)
        .ok_or(())?;
    let item = items_mut(category, kind).get_mut(target.index).ok_or(())?;

    let cmd = item.cmd.clone();
    if cmd.is_empty() {
        return Err(());
    }

    let action_type = match kind {
        Kind::Live => "itv",
        Kind::Vod => "vod",
    };

    let params = [
        ("type", action_type),
        ("action", "create_link"),
        ("cmd", cmd.as_str()),
        ("series", ""),
        ("forced_storage", "undefined"),
        ("disable_ad", "0"),
        ("download", "0"),
        ("JsHttpRequest", "1-xml"),
    ];

    let payload = client.fetch_json_pairs(&params).map_err(|_| ())?;
    let server_cmd = extract_cmd(&payload).ok_or(())?;
    let mut url = server_cmd;

    if matches!(kind, Kind::Live) {
        url = fill_stream_id(&url, &item.id);
    }

    item.resolved_url = strip_ffmpeg(&url);
    Ok(())
}

fn section_mut(data: &mut Data, kind: Kind) -> &mut Section {
    match kind {
        Kind::Live => &mut data.live,
        Kind::Vod => &mut data.vod,
    }
}

fn items_mut(category: &mut Category, kind: Kind) -> &mut Vec<Channel> {
    match kind {
        Kind::Live => &mut category.channels,
        Kind::Vod => &mut category.items,
    }
}

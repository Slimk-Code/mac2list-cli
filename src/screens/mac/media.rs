use crate::core::session_store::{self, Data, Section};
use crate::sections;
use crate::ui;

#[derive(Clone, Copy)]
pub enum MediaKind {
    Live,
    Vod,
    Series,
}

impl MediaKind {
    fn title(&self) -> &'static str {
        match self {
            MediaKind::Live => "Live Channels",
            MediaKind::Vod => "VOD Movies",
            MediaKind::Series => "Series",
        }
    }
}

pub fn render(kind: MediaKind, portal: &str, mac: &str) {
    let data = session_store::load(portal, mac)
        .map(|record| record.data)
        .unwrap_or_default();

    let rows = rows(kind, &data);
    let title = format!("Mac2List Advanced v1.2 — {}", kind.title());
    let footer = format!("[1-{}] Pick step  |  [B] Back", rows.len());

    ui::clear();
    ui::header(&title);
    sections::media_menu::render(&rows);
    ui::footer(&footer);
}

fn rows(kind: MediaKind, data: &Data) -> Vec<sections::media_menu::Row> {
    match kind {
        MediaKind::Live => {
            let (resolved, channels) = channel_count(&data.live);
            vec![
                row(
                    "Channels by genre (all pages)",
                    format!("{}/{} categories", fetched_count(&data.live), category_count(&data.live)),
                ),
                row(
                    "Resolve live stream URL",
                    format!("{resolved}/{channels} channels"),
                ),
            ]
        }
        MediaKind::Vod => vec![
            row(
                "VOD by category (all pages)",
                format!("0/{} categories", category_count(&data.vod)),
            ),
            row("Resolve VOD stream URL", "0/0 movies".to_string()),
        ],
        MediaKind::Series => vec![
            row(
                "Series by category (all pages)",
                format!("0/{} categories", category_count(&data.series)),
            ),
            row("Episodes list", "0/0 series".to_string()),
            row("Resolve episode stream URL", "0/0 episodes".to_string()),
        ],
    }
}

fn category_count(section: &Section) -> usize {
    section
        .categories
        .iter()
        .filter(|category| category.id != "*")
        .count()
}

fn fetched_count(section: &Section) -> usize {
    section
        .categories
        .iter()
        .filter(|category| category.fetched)
        .count()
}

fn channel_count(section: &Section) -> (usize, usize) {
    let total = section
        .categories
        .iter()
        .map(|category| category.channels.len())
        .sum();
    let resolved = section
        .categories
        .iter()
        .flat_map(|category| category.channels.iter())
        .filter(|channel| !channel.resolved_url.is_empty())
        .count();

    (resolved, total)
}

fn row(title: &str, status: String) -> sections::media_menu::Row {
    sections::media_menu::Row {
        title: title.to_string(),
        status,
    }
}

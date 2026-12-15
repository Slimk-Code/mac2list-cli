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

pub fn render(kind: MediaKind, portal: &str, username: &str) {
    let data = session_store::load(portal, username)
        .map(|record| record.data)
        .unwrap_or_default();

    let rows = rows(kind, &data);
    let footer = format!("[1-{}] #", rows.len());

    let section = match kind {
        MediaKind::Live => &data.live,
        MediaKind::Vod => &data.vod,
        MediaKind::Series => &data.series,
    };
    let provider = sections::session_list::provider_label(portal, "xtream", username);
    let left = format!("{provider} / {}", kind.title());
    let right = format!("{} categories", fetched_count(section));

    ui::clear();
    ui::header(&left, &right);
    sections::media_menu::render(&rows);
    let gaps = rows.iter().filter(|row| row.gap_before).count();
    ui::pad_body(2 + rows.len() + gaps);
    ui::footer_back(&footer);
}

fn rows(kind: MediaKind, data: &Data) -> Vec<sections::media_menu::Row> {
    match kind {
        MediaKind::Live => {
            let (resolved, channels) = channel_count(&data.live);
            vec![
                row(
                    "Channels by genre (all pages)",
                    format!(
                        "{}/{} categories",
                        fetched_count(&data.live),
                        category_count(&data.live)
                    ),
                ),
                row(
                    "Resolve live stream URL",
                    format!("{resolved}/{channels} channels"),
                ),
                row_gap("Watch", format!("{resolved} ch")),
            ]
        }
        MediaKind::Vod => {
            let (resolved, movies) = item_count(&data.vod);
            vec![
                row(
                    "VOD by category (all pages)",
                    format!(
                        "{}/{} categories",
                        fetched_count(&data.vod),
                        category_count(&data.vod)
                    ),
                ),
                row(
                    "Resolve VOD stream URL",
                    format!("{resolved}/{movies} movies"),
                ),
                row_gap("Watch", format!("{resolved} movies")),
            ]
        }
        MediaKind::Series => {
            let (fetched_series, total_series) = series_count(&data.series);
            let (resolved_episodes, total_episodes) = episode_count(&data.series);
            vec![
                row(
                    "Series by category (all pages)",
                    format!(
                        "{}/{} categories",
                        fetched_count(&data.series),
                        category_count(&data.series)
                    ),
                ),
                row(
                    "Episodes list",
                    format!("{fetched_series}/{total_series} series"),
                ),
                row(
                    "Resolve episode stream URL",
                    format!("{resolved_episodes}/{total_episodes} episodes"),
                ),
                row_gap("Watch", format!("{fetched_series} series")),
            ]
        }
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

fn item_count(section: &Section) -> (usize, usize) {
    let total = section
        .categories
        .iter()
        .map(|category| category.items.len())
        .sum();
    let resolved = section
        .categories
        .iter()
        .flat_map(|category| category.items.iter())
        .filter(|item| !item.resolved_url.is_empty())
        .count();

    (resolved, total)
}

fn series_count(section: &Section) -> (usize, usize) {
    let total = section
        .categories
        .iter()
        .map(|category| category.items.len())
        .sum();
    let fetched = section
        .categories
        .iter()
        .flat_map(|category| category.items.iter())
        .filter(|item| !item.seasons.is_empty())
        .count();

    (fetched, total)
}

fn episode_count(section: &Section) -> (usize, usize) {
    let mut total = 0usize;
    let mut resolved = 0usize;

    for item in section
        .categories
        .iter()
        .flat_map(|category| category.items.iter())
    {
        for season in &item.seasons {
            total += season.episodes.len();
            for episode in &season.episodes {
                if season
                    .resolved
                    .contains_key(&format!("resolved_ep_{episode}"))
                {
                    resolved += 1;
                }
            }
        }
    }

    (resolved, total)
}

fn row(title: &str, status: String) -> sections::media_menu::Row {
    sections::media_menu::Row {
        title: title.to_string(),
        status,
        gap_before: false,
    }
}

fn row_gap(title: &str, status: String) -> sections::media_menu::Row {
    sections::media_menu::Row {
        title: title.to_string(),
        status,
        gap_before: true,
    }
}

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use crate::core::session_store::{self, Data, Section};
use crate::core::settings::{self, Settings};
use crate::sections;
use crate::ui::{self, FRAME_WIDTH, MARGIN};

use super::PAGE_SIZE;
use super::media::MediaKind;

pub fn run(portal: &str, username: &str) {
    let vlc = vlc_path();

    loop {
        let data = load_data(portal, username);
        show(&data, &vlc);

        let choice = read_choice();
        match choice.as_str() {
            "B" => return,
            "1" => browse(portal, username, MediaKind::Live, &vlc),
            "2" => browse(portal, username, MediaKind::Vod, &vlc),
            "3" => browse(portal, username, MediaKind::Series, &vlc),
            _ => invalid(),
        }
    }
}

fn show(data: &Data, vlc: &Option<String>) {
    ui::clear();
    ui::header(&format!("{} — Watch", ui::APP_NAME));
    sections::watch_menu::render(&info(data));

    if vlc.is_none() {
        println!("{MARGIN}[i] VLC not configured — playback disabled.");
        println!();
    }

    ui::footer("[B] Back");
}

fn info(data: &Data) -> sections::watch_menu::Info {
    sections::watch_menu::Info {
        live: data.live.resolved_channels(),
        movies: data.vod.resolved_items(),
        series: data.series.resolved_series(),
    }
}

fn browse(portal: &str, username: &str, kind: MediaKind, vlc: &Option<String>) {
    let data = load_data(portal, username);
    let items = match kind {
        MediaKind::Live => live_items(&data.live),
        MediaKind::Vod => movie_items(&data.vod),
        MediaKind::Series => series_items(&data.series),
    };

    if items.is_empty() {
        empty(kind);
        return;
    }

    let title = title(kind);
    let pages = items.len().div_ceil(PAGE_SIZE).max(1);
    let mut page = 0usize;

    loop {
        draw(title, page, pages, &items);

        let choice = read_choice();
        match choice.as_str() {
            "B" => return,
            "" if pages > 1 => page = (page + 1) % pages,
            _ => {
                let Ok(number) = choice.parse::<usize>() else {
                    invalid();
                    continue;
                };

                let start = page * PAGE_SIZE;
                let shown = (items.len() - start).min(PAGE_SIZE);
                if number == 0 || number > shown {
                    invalid();
                    continue;
                }

                play(vlc, &items[start + number - 1]);
                sleep(Duration::from_millis(800));
            }
        }
    }
}

fn draw(title: &str, page: usize, pages: usize, items: &[Item]) {
    let total = items.len();
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    let shown = end - start;

    ui::clear();
    ui::header(&format!(
        "{title} — Page {}/{} — {} total",
        page + 1,
        pages,
        total
    ));
    println!("{MARGIN}{:<4} {}", "#", "Name");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (offset, item) in items[start..end].iter().enumerate() {
        println!("{MARGIN}{:<4} {}", offset + 1, clip(&item.text, 50));
    }

    let mut menu = String::new();
    if pages > 1 {
        menu.push_str("[Enter] Next page  |  ");
    }
    menu.push_str(&format!("[1-{shown}] Play  |  [B] Back"));
    ui::footer(&menu);
}

struct Item {
    text: String,
    urls: Vec<(String, String)>,
}

fn live_items(section: &Section) -> Vec<Item> {
    section
        .categories
        .iter()
        .filter(|category| category.id != "*")
        .flat_map(|category| category.channels.iter())
        .filter(|channel| !channel.resolved_url.trim().is_empty())
        .map(|channel| Item {
            text: channel.name.clone(),
            urls: vec![(channel.name.clone(), channel.resolved_url.clone())],
        })
        .collect()
}

fn movie_items(section: &Section) -> Vec<Item> {
    section
        .categories
        .iter()
        .filter(|category| category.id != "*")
        .flat_map(|category| category.items.iter())
        .filter(|item| !item.resolved_url.trim().is_empty())
        .map(|item| Item {
            text: item.name.clone(),
            urls: vec![(item.name.clone(), item.resolved_url.clone())],
        })
        .collect()
}

fn series_items(section: &Section) -> Vec<Item> {
    let mut items = Vec::new();

    for category in &section.categories {
        if category.id == "*" {
            continue;
        }

        for series in &category.items {
            let mut urls = Vec::new();
            let mut total = 0usize;

            for (index, season) in series.seasons.iter().enumerate() {
                let number = season.number(index);
                for &episode in &season.episodes {
                    total += 1;

                    let key = format!("resolved_ep_{episode}");
                    let Some(url) = season.resolved.get(&key) else {
                        continue;
                    };
                    if url.trim().is_empty() {
                        continue;
                    }

                    urls.push((
                        format!("{} S{}E{:02}", series.name, number, episode),
                        url.clone(),
                    ));
                }
            }

            if urls.is_empty() {
                continue;
            }

            items.push(Item {
                text: format!("{} ({}/{})", series.name, urls.len(), total),
                urls,
            });
        }
    }

    items
}

fn play(vlc: &Option<String>, item: &Item) {
    let Some(vlc) = vlc else {
        println!();
        println!("{MARGIN}[i] VLC not configured — playback disabled.");
        sleep(Duration::from_millis(1200));
        return;
    };

    if item.urls.is_empty() {
        return;
    }

    println!();
    println!("{MARGIN}Playing...");

    let launched = if item.urls.len() == 1 {
        Command::new(vlc)
            .arg("--repeat")
            .arg(&item.urls[0].1)
            .spawn()
    } else {
        match temp_playlist(&item.urls) {
            Ok(path) => Command::new(vlc).arg("--loop").arg(path).spawn(),
            Err(_) => {
                println!("{MARGIN}[!] Could not write temp playlist.");
                return;
            }
        }
    };

    if launched.is_err() {
        println!("{MARGIN}[!] Could not launch VLC.");
    }
}

fn temp_playlist(urls: &[(String, String)]) -> std::io::Result<PathBuf> {
    let dir = session_store::data_dir()?.join("output");
    std::fs::create_dir_all(&dir)?;

    let path = dir.join("temp_series_vlc.m3u");
    let mut lines = vec!["#EXTM3U".to_string()];
    for (label, url) in urls {
        lines.push(format!("#EXTINF:-1,{label}"));
        lines.push(url.clone());
    }

    let mut text = lines.join("\n");
    text.push('\n');
    std::fs::write(&path, text)?;

    Ok(path)
}

fn vlc_path() -> Option<String> {
    let settings = settings::load();
    if is_vlc(&settings.vlc_path) {
        return Some(settings.vlc_path.trim().to_string());
    }

    println!();
    println!();
    println!("{MARGIN}VLC not configured. Enter path to vlc.exe");
    println!("{MARGIN}Example: C:\\Program Files\\VideoLAN\\VLC\\vlc.exe");
    println!();
    print!("{MARGIN}> ");
    let _ = std::io::stdout().flush();

    let mut input = String::new();
    if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
        return None;
    }

    let path = input.trim().trim_matches('"').trim().to_string();
    if !is_vlc(&path) {
        println!();
        println!("{MARGIN}Invalid path, VLC playback disabled.");
        sleep(Duration::from_millis(1500));
        return None;
    }

    let updated = Settings {
        vlc_path: path.clone(),
    };
    match settings::save(&updated) {
        Ok(_) => {
            println!();
            println!("{MARGIN}-> [OK] VLC path saved.");
            sleep(Duration::from_millis(800));
        }
        Err(_) => {
            println!();
            println!("{MARGIN}-> [!] Could not save settings.");
            sleep(Duration::from_millis(1500));
        }
    }

    Some(path)
}

fn is_vlc(path: &str) -> bool {
    let path = path.trim();
    !path.is_empty() && Path::new(path).is_file()
}

fn empty(kind: MediaKind) {
    let (title, message) = match kind {
        MediaKind::Live => (
            "Live Channels",
            "No channels available. Fetch channels first (Scrape → Live).",
        ),
        MediaKind::Vod => (
            "VOD Movies",
            "No movies available. Fetch movies first (Scrape → VOD).",
        ),
        MediaKind::Series => (
            "Series",
            "No series available. Fetch series first (Scrape → Series).",
        ),
    };

    ui::clear();
    ui::header(&format!("{} — {title}", ui::APP_NAME));
    println!("{MARGIN}{message}");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

fn title(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Live => "Live Channels",
        MediaKind::Vod => "VOD Movies",
        MediaKind::Series => "Series",
    }
}

fn load_data(portal: &str, username: &str) -> Data {
    session_store::load(portal, username)
        .map(|record| record.data)
        .unwrap_or_default()
}

fn read_choice() -> String {
    let mut input = String::new();
    if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
        return "B".to_string();
    }
    input.trim().to_uppercase()
}

fn invalid() {
    println!("{MARGIN}Invalid choice.");
    sleep(Duration::from_millis(500));
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars().take(max).collect()
    }
}

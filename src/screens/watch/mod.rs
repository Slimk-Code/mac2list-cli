use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use crate::core::session_store::{self, Data, Section};
use crate::core::settings::{self, Settings};
use crate::screens::media_kind::MediaKind;
use crate::sections;
use crate::ui::{self, FRAME_WIDTH, MARGIN};

mod player;

const PAGE_SIZE: usize = 15;

#[derive(Clone, Copy)]
pub enum Provider {
    Mac,
    Xtream,
}

impl Provider {
    fn kind(self) -> &'static str {
        match self {
            Provider::Mac => "mac",
            Provider::Xtream => "xtream",
        }
    }
}

pub fn run(kind: MediaKind, portal: &str, account: &str, provider: Provider) {
    let vlc = vlc_path();
    browse(portal, account, kind, provider, &vlc);
}

fn browse(portal: &str, account: &str, kind: MediaKind, provider: Provider, vlc: &Option<String>) {
    let data = load_data(portal, account);
    let items = match kind {
        MediaKind::Live => live_items(&data.live),
        MediaKind::Vod => movie_items(&data.vod),
        MediaKind::Series => series_items(&data.series),
    };

    if items.is_empty() {
        empty(portal, account, kind, provider);
        return;
    }

    let provider = sections::session_list::provider_label(portal, provider.kind(), account);
    let context = format!("{provider} / {} / Watch", kind.title());
    let pages = items.len().div_ceil(PAGE_SIZE).max(1);
    let mut page = 0usize;

    loop {
        draw(&context, page, pages, &items, right_label(kind));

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

                play(vlc, &items[start + number - 1], kind);
                sleep(Duration::from_millis(800));
            }
        }
    }
}

fn draw(left: &str, page: usize, pages: usize, items: &[Item], right_label: &str) {
    let total = items.len();
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    let shown = end - start;

    ui::clear();
    ui::header(left, &format!("Page {}/{}", page + 1, pages));
    println!("{MARGIN}{:<4} {:<48} {:<10}", "#", "Name", right_label);
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (offset, item) in items[start..end].iter().enumerate() {
        println!(
            "{MARGIN}{:<4} {:<48} {:<10}",
            offset + 1,
            clip(&item.name, 48),
            clip(&item.right, 10)
        );
    }

    ui::pad_body(2 + shown);
    let mut menu = String::new();
    if pages > 1 {
        menu.push_str("[Enter] Next page  |  ");
    }
    menu.push_str(&format!("[1-{shown}] Play"));
    ui::footer_back(&menu);
}

struct Item {
    name: String,
    right: String,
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
            name: channel.name.clone(),
            right: channel.id.chars().take(8).collect(),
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
            name: item.name.clone(),
            right: item.id.chars().take(8).collect(),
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
                name: series.name.clone(),
                right: total.to_string(),
                urls,
            });
        }
    }

    items
}

fn play(vlc: &Option<String>, item: &Item, kind: MediaKind) {
    let Some(vlc) = vlc else {
        println!();
        println!("{MARGIN}[i] VLC not configured — playback disabled.");
        sleep(Duration::from_millis(1200));
        return;
    };

    if item.urls.is_empty() {
        return;
    }

    if matches!(kind, MediaKind::Vod) && item.urls.len() == 1 {
        player::play(vlc, &item.urls[0].1);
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

fn empty(portal: &str, account: &str, kind: MediaKind, provider: Provider) {
    let message = match kind {
        MediaKind::Live => "No channels available. Fetch channels first (Scrape → Live).",
        MediaKind::Vod => "No movies available. Fetch movies first (Scrape → VOD).",
        MediaKind::Series => "No series available. Fetch series first (Scrape → Series).",
    };

    let label = sections::session_list::provider_label(portal, provider.kind(), account);
    ui::clear();
    ui::header(&format!("{label} / {} / Watch", kind.title()), "Empty");
    println!("{MARGIN}{message}");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

fn right_label(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Live | MediaKind::Vod => "ID",
        MediaKind::Series => "Episodes",
    }
}

fn load_data(portal: &str, account: &str) -> Data {
    session_store::load(portal, account)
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

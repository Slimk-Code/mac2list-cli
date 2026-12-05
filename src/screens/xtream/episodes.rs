use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::episodes::{self, Update};
use crate::core::session_store::{self, Channel, Data};
use crate::ui::{FRAME_WIDTH, MARGIN};

use super::picker::{self, Entry, Picker};

const PAUSE_MS: u64 = 1500;
const LINE_WIDTH: usize = FRAME_WIDTH;

/// [2] Episodes list — fetch the season/episode list for the picked series.
pub fn fetch(portal: &str, username: &str) {
    let mut page = 0usize;

    let picker = Picker {
        title: "Available Series",
        right_label: "ID",
        action: "Fetch",
        empty_message: "No series available. Fetch series first.",
    };

    loop {
        let mut prepare = || {
            let data = session_store::load(portal, username)
                .map(|record| record.data)
                .unwrap_or_default();
            fetch_entries(&data)
        };

        let Some(selection) = picker::choose(&picker, &mut prepare, page) else {
            return;
        };
        page = selection.page;

        if selection.keys.is_empty() {
            continue;
        }

        println!();
        println!();
        counter("Fetching", 1, selection.keys.len(), 0);

        let mut index = 0usize;
        let mut total = 0usize;
        let mut failed_total = 0usize;

        let outcome = {
            let mut update = |event: Update| match event {
                Update::Start {
                    index: current_index,
                    total: current_total,
                } => {
                    index = current_index;
                    total = current_total;
                    counter("Fetching", index, total, failed_total);
                }
                Update::Done { failed } => {
                    if failed {
                        failed_total += 1;
                    }
                    counter("Fetching", index, total, failed_total);
                }
            };

            episodes::fetch(portal, username, &selection.keys, &mut update)
        };

        println!();
        println!();

        match outcome {
            Ok(summary) => {
                if summary.failed > 0 {
                    println!(
                        "{MARGIN}-> [OK] Fetched {}/{} series. {} failed.",
                        summary.ok,
                        summary.ok + summary.failed,
                        summary.failed
                    );
                } else {
                    println!(
                        "{MARGIN}-> [OK] Fetched {}/{} series.",
                        summary.ok, summary.ok
                    );
                }
            }
            Err(reason) => {
                println!("{MARGIN}[!] {reason}");
            }
        }

        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(PAUSE_MS));
    }
}

/// [3] Resolve episode stream URL — resolve every episode of the picked series.
pub fn resolve(portal: &str, username: &str) {
    let mut page = 0usize;

    let picker = Picker {
        title: "Select Series",
        right_label: "Episodes",
        action: "Resolve",
        empty_message: "No episodes available. Fetch episodes first.",
    };

    loop {
        let mut prepare = || {
            let data = session_store::load(portal, username)
                .map(|record| record.data)
                .unwrap_or_default();
            resolve_entries(&data)
        };

        let Some(selection) = picker::choose(&picker, &mut prepare, page) else {
            return;
        };
        page = selection.page;

        if selection.keys.is_empty() {
            continue;
        }

        let data = session_store::load(portal, username)
            .map(|record| record.data)
            .unwrap_or_default();
        let expected = episodes::episode_total(&data, &selection.keys);

        if expected == 0 {
            println!();
            println!("{MARGIN}-> [!] No episodes found.");
            let _ = std::io::stdout().flush();
            sleep(Duration::from_millis(PAUSE_MS));
            continue;
        }

        println!();
        println!();
        counter("Resolving", 1, expected, 0);

        let mut index = 0usize;
        let mut total = 0usize;
        let mut failed_total = 0usize;

        let outcome = {
            let mut update = |event: Update| match event {
                Update::Start {
                    index: current_index,
                    total: current_total,
                } => {
                    index = current_index;
                    total = current_total;
                    counter("Resolving", index, total, failed_total);
                }
                Update::Done { failed } => {
                    if failed {
                        failed_total += 1;
                    }
                    counter("Resolving", index, total, failed_total);
                }
            };

            episodes::resolve(portal, username, &selection.keys, &mut update)
        };

        println!();
        println!();

        match outcome {
            Ok(summary) => {
                if summary.failed > 0 {
                    println!(
                        "{MARGIN}-> [OK] Resolved {}/{} episodes. {} failed.",
                        summary.ok,
                        summary.ok + summary.failed,
                        summary.failed
                    );
                } else {
                    println!(
                        "{MARGIN}-> [OK] Resolved {}/{} episodes.",
                        summary.ok, summary.ok
                    );
                }
            }
            Err(reason) => {
                println!("{MARGIN}[!] {reason}");
            }
        }

        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(PAUSE_MS));
    }
}

fn fetch_entries(data: &Data) -> Vec<Entry<String>> {
    let mut pending = Vec::new();
    let mut fetched = Vec::new();

    for category in &data.series.categories {
        for item in &category.items {
            let done = !item.seasons.is_empty();
            let entry = Entry {
                key: item.id.clone(),
                status: if done { "[x]" } else { "[]" },
                name: item.name.chars().take(38).collect(),
                right: item.id.chars().take(8).collect(),
                pending: !done,
                select_all: !done,
                gap_before: false,
            };

            if done {
                fetched.push(entry);
            } else {
                pending.push(entry);
            }
        }
    }

    let mut entries = pending;
    entries.extend(fetched);
    picker::mark_gap(&mut entries);

    entries
}

fn resolve_entries(data: &Data) -> Vec<Entry<String>> {
    let mut pending = Vec::new();
    let mut resolved = Vec::new();

    for category in &data.series.categories {
        for item in &category.items {
            let count = episode_count(item);
            if count == 0 {
                continue;
            }

            let done = item
                .seasons
                .iter()
                .any(|season| !season.resolved.is_empty());
            let entry = Entry {
                key: item.id.clone(),
                status: if done { "[x]" } else { "[]" },
                name: item.name.chars().take(38).collect(),
                right: count.to_string(),
                pending: !done,
                select_all: !done,
                gap_before: false,
            };

            if done {
                resolved.push(entry);
            } else {
                pending.push(entry);
            }
        }
    }

    let mut entries = pending;
    entries.extend(resolved);
    picker::mark_gap(&mut entries);

    entries
}

fn episode_count(item: &Channel) -> usize {
    item.seasons
        .iter()
        .map(|season| season.episodes.len())
        .sum()
}

fn counter(label: &str, index: usize, total: usize, failed: usize) {
    let mut text = format!("  {label}: [{index}/{total}]");
    if failed > 0 {
        text.push_str(&format!("  |  {failed} failed"));
    }

    let clipped: String = text.chars().take(LINE_WIDTH).collect();
    print!("\r{:<width$}", clipped, width = LINE_WIDTH);
    let _ = std::io::stdout().flush();
}

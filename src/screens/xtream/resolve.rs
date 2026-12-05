use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::resolve::{self, Target, Update};
use crate::core::session_store::{self, Channel, Data, Section};
use crate::ui::{FRAME_WIDTH, MARGIN};

use super::media::MediaKind;
use super::picker::{self, Entry, Picker};

const PAUSE_MS: u64 = 1500;
const LINE_WIDTH: usize = FRAME_WIDTH;

pub fn run(kind: MediaKind, portal: &str, username: &str) {
    let section = match kind {
        MediaKind::Live => resolve::Kind::Live,
        MediaKind::Vod => resolve::Kind::Vod,
        MediaKind::Series => {
            println!("{MARGIN}[!] Resolve is not available for series yet.");
            let _ = std::io::stdout().flush();
            sleep(Duration::from_millis(PAUSE_MS));
            return;
        }
    };

    let mut page = 0usize;

    let picker = Picker {
        title: "Resolve Link",
        right_label: "ID",
        action: "Resolve",
        empty_message: "No items available. Fetch items first.",
    };

    loop {
        let mut prepare = || {
            let data = session_store::load(portal, username)
                .map(|record| record.data)
                .unwrap_or_default();
            entries(kind, &data)
        };

        let Some(selection) = picker::choose(&picker, &mut prepare, page) else {
            return;
        };
        page = selection.page;

        if selection.keys.is_empty() {
            continue;
        }

        // The picker has already repainted itself so the typed selection is
        // gone; keep it on screen while the counter updates underneath.
        println!();
        println!();

        // Show progress immediately — the handshake happens after this.
        counter(1, selection.keys.len(), 0);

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
                    counter(index, total, failed_total);
                }
                Update::Done { failed } => {
                    if failed {
                        failed_total += 1;
                    }
                    counter(index, total, failed_total);
                }
            };

            resolve::run(section, portal, username, &selection.keys, &mut update)
        };

        // Finish the counter line, leave one blank line, then print the result.
        println!();
        println!();

        match outcome {
            Ok(summary) => {
                if summary.failed > 0 {
                    println!(
                        "{MARGIN}-> [OK] Resolved {}/{} items. {} failed.",
                        summary.ok,
                        summary.ok + summary.failed,
                        summary.failed
                    );
                } else {
                    println!(
                        "{MARGIN}-> [OK] Resolved {}/{} items.",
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

fn entries(kind: MediaKind, data: &Data) -> Vec<Entry<Target>> {
    let section = section_of(kind, data);
    let mut pending = Vec::new();
    let mut resolved = Vec::new();

    for category in &section.categories {
        let items: &[Channel] = match kind {
            MediaKind::Live => &category.channels,
            MediaKind::Vod => &category.items,
            MediaKind::Series => &category.items,
        };

        for (index, item) in items.iter().enumerate() {
            let is_pending = item.resolved_url.is_empty();
            let entry = Entry {
                key: Target {
                    category: category.id.clone(),
                    index,
                },
                status: if is_pending { "[]" } else { "[x]" },
                name: item.name.chars().take(38).collect(),
                right: item.id.chars().take(8).collect(),
                pending: is_pending,
                select_all: is_pending,
                gap_before: false,
            };

            if is_pending {
                pending.push(entry);
            } else {
                resolved.push(entry);
            }
        }
    }

    let mut entries = pending;
    entries.extend(resolved);
    picker::mark_gap(&mut entries);

    entries
}

fn section_of<'a>(kind: MediaKind, data: &'a Data) -> &'a Section {
    match kind {
        MediaKind::Live => &data.live,
        MediaKind::Vod => &data.vod,
        MediaKind::Series => &data.series,
    }
}

fn counter(index: usize, total: usize, failed: usize) {
    let mut text = format!("  Resolving: [{index}/{total}]");
    if failed > 0 {
        text.push_str(&format!("  |  {failed} failed"));
    }

    let clipped: String = text.chars().take(LINE_WIDTH).collect();
    print!("\r{:<width$}", clipped, width = LINE_WIDTH);
    let _ = std::io::stdout().flush();
}
